use crate::osv::Finding;
pub use crate::osv::PackageVersion;
use crate::search::DependencyGraph;
use node_semver::Version;
use std::collections::BTreeMap;

/// Descriptor protocols for packages that do not come from the public npm registry.
const LOCAL_SOURCE_MARKERS: [&str; 8] = [
    "@file:",
    "@link:",
    "@portal:",
    "@workspace:",
    "@git",
    "@github:",
    "@http:",
    "@https:",
];

/// All vulnerabilities affecting one installed package version.
#[derive(Debug)]
pub struct PackageFindings {
    pub package: PackageVersion,
    pub vulnerabilities: Vec<Finding>,
    /// Lowest version that fixes every vulnerability, or `None` if any has no published fix.
    pub fixed: Option<String>,
}

/// Returns the unique registry package versions in `graph` that are safe to send to OSV.
pub fn collect_audit_packages(
    graph: &DependencyGraph,
    exclude_scopes: &[String],
) -> Vec<PackageVersion> {
    let scope_prefixes: Vec<String> = exclude_scopes
        .iter()
        .map(|scope| format!("@{}/", scope.trim_start_matches('@').trim_end_matches('/')))
        .collect();

    let mut packages = Vec::new();
    for node in &graph.nodes {
        let excluded_scope = scope_prefixes
            .iter()
            .any(|prefix| node.name.starts_with(prefix.as_str()));
        let local_source = LOCAL_SOURCE_MARKERS
            .iter()
            .any(|marker| node.locator.contains(marker));
        if excluded_scope || local_source || Version::parse(&node.version).is_err() {
            continue;
        }

        let package = PackageVersion {
            name: node.name.clone(),
            version: node.version.clone(),
        };
        if !packages.contains(&package) {
            packages.push(package);
        }
    }
    packages
}

/// Groups findings by package version, sorted by package name then version.
pub fn group_findings(findings: Vec<Finding>) -> Vec<PackageFindings> {
    let mut groups: BTreeMap<PackageVersion, Vec<Finding>> = BTreeMap::new();
    for finding in findings {
        groups
            .entry(finding.package.clone())
            .or_default()
            .push(finding);
    }

    groups
        .into_iter()
        .map(|(package, vulnerabilities)| {
            let fixed = highest_fixed_version(&vulnerabilities);
            PackageFindings {
                package,
                vulnerabilities,
                fixed,
            }
        })
        .collect()
}

fn highest_fixed_version(findings: &[Finding]) -> Option<String> {
    let mut highest: Option<(Version, &str)> = None;
    for finding in findings {
        let fixed = finding.fixed.as_deref()?;
        let version = Version::parse(fixed).ok()?;
        if highest
            .as_ref()
            .is_none_or(|(current, _)| version > *current)
        {
            highest = Some((version, fixed));
        }
    }
    highest.map(|(_, fixed)| fixed.to_string())
}

#[cfg(test)]
#[path = "audit_tests.rs"]
mod tests;
