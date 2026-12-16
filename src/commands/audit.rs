use crate::analyze::{audit_package, lockfile_type_name};
use crate::audit::{collect_audit_packages, group_findings};
use crate::lockfile::{find_lockfiles, parse_dependency_entries, parse_lockfile};
use crate::osv::{OsvClient, find_vulnerabilities_with};
use crate::registry::RegistryCache;
use crate::render::audit_table::render_audit_table;
use crate::render::audit_text::print_audit_finding;
use crate::render::trace_text::print_lockfile_report;
use crate::report::{AuditFinding, AuditReport, LockfileReport, LockfileStatus};
use crate::{AuditArgs, EXIT_VULNERABILITIES_FOUND};
use colored::Colorize;

/// Runs `pharos audit`: finds vulnerable packages via OSV.dev, then traces each one
/// with the same analysis as the single-package mode. Never returns.
pub(crate) fn run(args: &AuditArgs) -> ! {
    let scan = &args.scan;
    let lockfiles = find_lockfiles(&scan.path, scan.recursive);
    if lockfiles.is_empty() {
        eprintln!("No lockfiles found in {}", scan.path);
        std::process::exit(2);
    }

    let mut packages = Vec::new();
    let mut skipped_non_public = 0;
    let mut lockfile_errors = Vec::new();
    for (lockfile_type, path) in &lockfiles {
        let graph = parse_lockfile(path)
            .and_then(|content| parse_dependency_entries(lockfile_type, &content));
        match graph {
            Ok(graph) => {
                let collected = collect_audit_packages(&graph, &args.exclude_scopes);
                packages.extend(collected.packages);
                skipped_non_public += collected.skipped_non_public;
            }
            Err(err) => lockfile_errors.push(LockfileReport {
                path: path.display().to_string(),
                lockfile_type: lockfile_type_name(lockfile_type),
                status: LockfileStatus::Error,
                chains: Vec::new(),
                error: Some(format!(
                    "Failed to parse {}: {}",
                    lockfile_type.file_name(),
                    err
                )),
            }),
        }
    }

    if skipped_non_public > 0 {
        // stderr keeps stdout (and --json) clean while making sure a clean result
        // is never mistaken for "everything was checked".
        eprintln!(
            "note: {} not sent to OSV.dev because the lockfile resolves {} from a non-public registry",
            if skipped_non_public == 1 {
                "1 package was".to_string()
            } else {
                format!("{} packages were", skipped_non_public)
            },
            if skipped_non_public == 1 {
                "it"
            } else {
                "them"
            }
        );
    }

    let findings =
        OsvClient::new().and_then(|client| find_vulnerabilities_with(&client, &packages));
    let groups = match findings {
        Ok(findings) => group_findings(findings),
        Err(err) => {
            eprintln!("Failed to query OSV.dev: {}", err);
            std::process::exit(1);
        }
    };

    if !scan.json {
        for report in &lockfile_errors {
            print_lockfile_report(report, "", "");
        }
        if groups.is_empty() && lockfile_errors.is_empty() {
            println!(
                "{}",
                format!(
                    "✓ No known vulnerabilities found in {} packages",
                    packages.len()
                )
                .green()
            );
        }
    }

    let lockfile_errors_found = !lockfile_errors.is_empty();
    let mut registry_cache = RegistryCache::default();
    let audit_findings: Vec<AuditFinding> = groups
        .iter()
        .map(|group| audit_package(group, &lockfiles, scan.no_registry, &mut registry_cache))
        .collect();

    if !scan.json {
        if !audit_findings.is_empty() {
            println!("\n{}", render_audit_table(&audit_findings));
        }
        if args.details {
            for finding in &audit_findings {
                print_audit_finding(finding);
            }
        }
    } else {
        let report = AuditReport {
            schema_version: 1,
            source: "osv.dev",
            findings: audit_findings,
            lockfile_errors,
        };
        match serde_json::to_string_pretty(&report) {
            Ok(output) => println!("{}", output),
            Err(err) => {
                eprintln!("Failed to serialize JSON output: {}", err);
                std::process::exit(1);
            }
        }
    }

    // Findings take precedence; otherwise an unparsed lockfile means we cannot report all-clear.
    let exit_code = match (groups.is_empty(), lockfile_errors_found) {
        (false, _) => EXIT_VULNERABILITIES_FOUND,
        (true, true) => 1,
        (true, false) => 0,
    };
    std::process::exit(exit_code);
}
