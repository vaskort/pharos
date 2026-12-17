use crate::TraceArgs;
use crate::analyze::{analyze_lockfile, safe_range_for, vulnerability_reports};
use crate::audit::{PackageFindings, group_findings};
use crate::lockfile::{find_lockfiles, no_lockfiles_message};
use crate::osv::{OsvClient, PackageVersion, find_vulnerabilities_with};
use crate::progress::spinner;
use crate::registry::RegistryCache;
use crate::remediation::SafeRange;
use crate::render::audit_text::print_advisories;
use crate::render::trace_text::print_lockfile_report;
use crate::report::{LockfileReport, Report, ReportPackage, VulnerabilityReport};

#[derive(Debug, PartialEq)]
pub(crate) struct PackageSpec<'a> {
    name: &'a str,
    version: &'a str, // the cleaned/validated version string
}

#[derive(Debug, PartialEq)]
pub(crate) enum ParseError {
    Empty,
    MissingVersion,
    InvalidVersion(String),
}

pub(crate) fn parse_package<'a>(input: &'a str) -> Result<PackageSpec<'a>, ParseError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(ParseError::Empty);
    }

    if let Some((package_name, package_version)) = input.rsplit_once("@") {
        let package_version = package_version.strip_prefix('v').unwrap_or(package_version);
        if package_version.starts_with(|c: char| c.is_ascii_digit()) {
            Ok(PackageSpec {
                name: package_name,
                version: package_version,
            })
        } else {
            Err(ParseError::InvalidVersion(package_version.to_string()))
        }
    } else {
        Err(ParseError::MissingVersion)
    }
}

/// Runs single-package mode: finds one package version in every lockfile and
/// reports its dependency chains and remediation.
pub(crate) fn run(args: &TraceArgs) {
    let scan = &args.scan;
    let spec = match parse_package(&args.package) {
        Ok(spec) => spec,
        Err(e) => {
            match e {
                ParseError::Empty => eprintln!("No package provided."),
                ParseError::MissingVersion => {
                    eprintln!("Missing version. Use: pharos-cli trace pkg@1.2.3")
                }
                ParseError::InvalidVersion(v) => eprintln!(
                    "Invalid version '{}'. Please provide an exact semver version (e.g. 1.2.3)",
                    v
                ),
            }
            std::process::exit(1);
        }
    };
    let safe_range = match args.fixed.as_deref() {
        Some(fixed) => match SafeRange::parse(fixed, spec.version) {
            Ok(range) => Some(range),
            Err(err) => {
                eprintln!("Invalid --fixed value: {}", err);
                std::process::exit(1);
            }
        },
        None => None,
    };

    let lockfiles = find_lockfiles(&scan.path, scan.recursive);
    if lockfiles.is_empty() {
        eprintln!("{}", no_lockfiles_message(&scan.path, scan.recursive));
        std::process::exit(2);
    }

    // Without --fixed, ask OSV.dev which version fixes this package so that parent
    // upgrades can be verified instead of only suggested.
    let mut vulnerabilities: Vec<VulnerabilityReport> = Vec::new();
    let safe_range = match safe_range {
        Some(range) => Some(range),
        None if args.no_osv => None,
        None => match lookup_advisories(spec.name, spec.version) {
            Ok(Some(group)) => {
                vulnerabilities = vulnerability_reports(&group);
                safe_range_for(&group)
            }
            Ok(None) => {
                eprintln!(
                    "note: OSV.dev lists no known advisories for {}@{}; pass --fixed to verify a fix",
                    spec.name, spec.version
                );
                None
            }
            Err(err) => {
                eprintln!(
                    "note: OSV lookup failed ({}); remediation is not verified. Pass --fixed to verify a fix, or --no-osv to skip the lookup",
                    err
                );
                None
            }
        },
    };
    let package = ReportPackage {
        name: spec.name.to_string(),
        version: spec.version.to_string(),
        fixed_range: safe_range
            .as_ref()
            .map(|range| range.normalized().to_string()),
    };

    if scan.json {
        let mut registry_cache = RegistryCache::default();
        let progress = spinner("Tracing dependency chains…");
        let lockfile_reports: Vec<LockfileReport> = lockfiles
            .iter()
            .map(|(lockfile_type, path)| {
                progress.set_message(format!("Tracing {}…", path.display()));
                analyze_lockfile(
                    lockfile_type,
                    path,
                    spec.name,
                    spec.version,
                    safe_range.as_ref(),
                    scan.no_registry,
                    &mut registry_cache,
                )
            })
            .collect();
        progress.finish_and_clear();
        let report = Report {
            schema_version: 1,
            package,
            vulnerabilities,
            lockfiles: lockfile_reports,
        };

        match serde_json::to_string_pretty(&report) {
            Ok(output) => println!("{}", output),
            Err(err) => {
                eprintln!("Failed to serialize JSON output: {}", err);
                std::process::exit(1);
            }
        }

        return;
    }

    if !vulnerabilities.is_empty() {
        print_advisories(&package, &vulnerabilities);
    }

    let mut registry_cache = RegistryCache::default();
    for (lockfile_type, path) in &lockfiles {
        let progress = spinner(format!("Tracing {}…", path.display()));
        let report = analyze_lockfile(
            lockfile_type,
            path,
            spec.name,
            spec.version,
            safe_range.as_ref(),
            scan.no_registry,
            &mut registry_cache,
        );
        progress.finish_and_clear();
        print_lockfile_report(&report, spec.name, spec.version);
    }
}

/// Asks OSV.dev for the advisories affecting one package version.
fn lookup_advisories(name: &str, version: &str) -> Result<Option<PackageFindings>, String> {
    let package = PackageVersion {
        name: name.to_string(),
        version: version.to_string(),
    };
    // Held until the function returns; dropping it clears the line, even on an early `?`.
    let _progress = spinner(format!("Looking up {}@{} on OSV.dev…", name, version));
    let client = OsvClient::new()?;
    let findings = find_vulnerabilities_with(&client, &[package])?;
    Ok(group_findings(findings).into_iter().next())
}

#[cfg(test)]
#[path = "trace_tests.rs"]
mod tests;
