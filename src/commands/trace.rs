use crate::TraceArgs;
use crate::analyze::analyze_lockfile;
use crate::lockfile::find_lockfiles;
use crate::registry::RegistryCache;
use crate::remediation::SafeRange;
use crate::render::trace_text::print_lockfile_report;
use crate::report::{LockfileReport, Report, ReportPackage};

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
        eprintln!("No lockfiles found in {}", scan.path);
        std::process::exit(2);
    }

    if scan.json {
        let mut registry_cache = RegistryCache::default();
        let lockfile_reports: Vec<LockfileReport> = lockfiles
            .iter()
            .map(|(lockfile_type, path)| {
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
        let report = Report {
            schema_version: 1,
            package: ReportPackage {
                name: spec.name.to_string(),
                version: spec.version.to_string(),
                fixed_range: safe_range
                    .as_ref()
                    .map(|range| range.normalized().to_string()),
            },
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

    let mut registry_cache = RegistryCache::default();
    for (lockfile_type, path) in &lockfiles {
        let report = analyze_lockfile(
            lockfile_type,
            path,
            spec.name,
            spec.version,
            safe_range.as_ref(),
            scan.no_registry,
            &mut registry_cache,
        );
        print_lockfile_report(&report, spec.name, spec.version);
    }
}

#[cfg(test)]
#[path = "trace_tests.rs"]
mod tests;
