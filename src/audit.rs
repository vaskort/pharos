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

/// Registries whose packages are public, so their names are safe to send to OSV.
/// `registry.yarnpkg.com` is Yarn's alias for the npm registry.
const PUBLIC_REGISTRY_HOSTS: [&str; 2] = ["registry.npmjs.org", "registry.yarnpkg.com"];

/// The packages of one lockfile graph that may be sent to OSV.
#[derive(Debug, Default)]
pub struct AuditPackages {
    pub packages: Vec<PackageVersion>,
    /// Packages left out because the lockfile resolves them from a non-public registry.
    pub skipped_non_public: usize,
}

/// Whether `resolved` points at the public npm registry. A package with no
/// recorded URL is treated as public, because npm can be configured to omit it.
fn is_public_registry(resolved: Option<&str>) -> bool {
    let Some(resolved) = resolved else {
        return true;
    };
    let host = resolved
        .split_once("://")
        .map(|(_, rest)| rest)
        .and_then(|rest| rest.split('/').next());
    host.is_some_and(|host| PUBLIC_REGISTRY_HOSTS.contains(&host))
}

/// Returns the unique registry package versions in `graph` that are safe to send to OSV.
pub fn collect_audit_packages(graph: &DependencyGraph, exclude_scopes: &[String]) -> AuditPackages {
    let scope_prefixes: Vec<String> = exclude_scopes
        .iter()
        .map(|scope| format!("@{}/", scope.trim_start_matches('@').trim_end_matches('/')))
        .collect();

    let mut collected = AuditPackages::default();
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
        if !is_public_registry(node.resolved.as_deref()) {
            collected.skipped_non_public += 1;
            continue;
        }

        let package = PackageVersion {
            name: node.name.clone(),
            version: node.version.clone(),
        };
        if !collected.packages.contains(&package) {
            collected.packages.push(package);
        }
    }
    collected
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
