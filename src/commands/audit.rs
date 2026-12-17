use crate::analyze::{audit_package, lockfile_type_name};
use crate::audit::{collect_audit_packages, group_findings};
use crate::lockfile::{
    find_lockfiles, no_lockfiles_message, parse_dependency_entries, parse_lockfile,
};
use crate::osv::{OsvClient, find_vulnerabilities_with};
use crate::progress::spinner;
use crate::registry::RegistryCache;
use crate::render::audit_table::{link_advisories, render_audit_table};
use crate::render::audit_text::print_audit_finding;
use crate::render::trace_text::print_lockfile_report;
use crate::report::{AuditFinding, AuditReport, LockfileReport, LockfileStatus};
use crate::{AuditArgs, EXIT_VULNERABILITIES_FOUND};
use colored::Colorize;
use std::io::IsTerminal;

/// Runs `pharos audit`: finds vulnerable packages via OSV.dev, then traces each one
/// with the same analysis as the single-package mode. Never returns.
pub(crate) fn run(args: &AuditArgs) -> ! {
    let scan = &args.scan;
    let lockfiles = find_lockfiles(&scan.path, scan.recursive);
    if lockfiles.is_empty() {
        eprintln!("{}", no_lockfiles_message(&scan.path, scan.recursive));
        std::process::exit(2);
    }

    let mut packages = Vec::new();
    let mut lockfile_errors = Vec::new();
    for (lockfile_type, path) in &lockfiles {
        let graph = parse_lockfile(path)
            .and_then(|content| parse_dependency_entries(lockfile_type, &content));
        match graph {
            Ok(graph) => packages.extend(collect_audit_packages(&graph, &args.exclude_scopes)),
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

    // Nothing to send means nothing was audited, which must not look like a clean result.
    // Unparsed lockfiles are reported below instead.
    if packages.is_empty() && lockfile_errors.is_empty() {
        eprintln!(
            "warning: no packages were checked: the lockfiles contain no registry packages{}",
            if args.exclude_scopes.is_empty() {
                ""
            } else {
                " outside the excluded scopes"
            }
        );
        std::process::exit(1);
    }

    let progress = spinner(format!(
        "Checking {} packages against OSV.dev…",
        packages.len()
    ));
    let findings =
        OsvClient::new().and_then(|client| find_vulnerabilities_with(&client, &packages));
    progress.finish_and_clear();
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
    let progress = spinner("Working out fixes…");
    let audit_findings: Vec<AuditFinding> = groups
        .iter()
        .enumerate()
        .map(|(index, group)| {
            progress.set_message(format!(
                "Working out fixes ({}/{}): {}@{}",
                index + 1,
                groups.len(),
                group.package.name,
                group.package.version
            ));
            audit_package(group, &lockfiles, scan.no_registry, &mut registry_cache)
        })
        .collect();
    progress.finish_and_clear();

    if !scan.json {
        if !audit_findings.is_empty() {
            let table = render_audit_table(&audit_findings);
            // Hyperlink escape codes are only useful, and only safe, on a terminal.
            if std::io::stdout().is_terminal() {
                println!("\n{}", link_advisories(&table, &audit_findings));
            } else {
                println!("\n{}", table);
            }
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
