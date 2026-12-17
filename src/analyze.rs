use crate::audit::PackageFindings;
use crate::lockfile::{LockFileType, parse_dependency_entries, parse_lockfile};
use crate::manifest::{ManifestDependency, read_package_json_dependencies};
use crate::registry::{RegistryCache, find_parent_versions};
use crate::remediation::{
    DependencyOwner, PackageManager, RemediationPlan, RemediationStatus, SafeRange,
    build_remediation,
};
use crate::report::{
    AuditFinding, ChainLinkReport, ChainOwnerGroup, ChainReport, LockfileReport, LockfileStatus,
    ReportPackage, VulnerabilityReport,
};
use crate::search::{ChainLink, DependencyChain, find_dependency_chains, package_exists};
use std::path::Path;

struct RemediationRequest<'a> {
    package_name: &'a str,
    package_version: &'a str,
    safe_range: Option<&'a SafeRange>,
    package_manager: PackageManager,
    no_registry: bool,
}

pub(crate) fn lockfile_type_name(lockfile_type: &LockFileType) -> String {
    match lockfile_type {
        LockFileType::Yarn => "yarn".to_string(),
        LockFileType::Npm => "npm".to_string(),
    }
}

fn package_manager(lockfile_type: &LockFileType, content: &str) -> PackageManager {
    match lockfile_type {
        LockFileType::Npm => PackageManager::Npm,
        LockFileType::Yarn
            if content
                .lines()
                .any(|line| line.contains("yarn lockfile v1")) =>
        {
            PackageManager::YarnClassic
        }
        LockFileType::Yarn => PackageManager::YarnModern,
    }
}

fn report_chain(
    chain: &DependencyChain,
    registry_cache: &RegistryCache,
    manifest_dependencies: &[ManifestDependency],
    request: &RemediationRequest<'_>,
) -> ChainReport {
    let owner = find_chain_owner(&chain.links, request.package_name, manifest_dependencies);
    let remediation = if request.no_registry {
        RemediationPlan {
            status: RemediationStatus::Unavailable,
            primary_action: None,
            alternatives: Vec::new(),
            fix_path: Vec::new(),
            warnings: vec!["Registry lookups disabled by --no-registry".to_string()],
        }
    } else {
        build_remediation(
            chain,
            request.package_name,
            request.package_version,
            request.safe_range,
            owner.as_ref(),
            request.package_manager,
            registry_cache,
        )
    };
    let fix_path = remediation.fix_path.clone();
    let recommended = fix_path.last().cloned();
    let mut warnings = chain.warnings.clone();
    warnings.extend(remediation.warnings.clone());
    let mut registry_packages = chain
        .links
        .iter()
        .map(|link| link.name.as_str())
        .collect::<Vec<_>>();
    if request.safe_range.is_some() {
        registry_packages.push(request.package_name);
    }
    registry_packages.sort_unstable();
    registry_packages.dedup();
    for package in registry_packages {
        if let Some(error) = registry_cache.error(package) {
            warnings.push(format!("Registry lookup failed for {}: {}", package, error));
        }
    }

    ChainReport {
        target_locator: chain.target_locator.clone(),
        links: chain
            .links
            .iter()
            .map(|chain_link| ChainLinkReport {
                name: chain_link.name.clone(),
                version: chain_link.version.clone(),
                locator: chain_link.locator.clone(),
                requested_as: chain_link.requested_as.clone(),
            })
            .collect(),
        owner,
        recommended,
        fix_path,
        remediation,
        warnings,
    }
}

fn find_chain_owner(
    chain: &[ChainLink],
    package_name: &str,
    manifest_dependencies: &[ManifestDependency],
) -> Option<DependencyOwner> {
    let owner_name = chain
        .last()
        .map(|chain_link| chain_link.name.as_str())
        .unwrap_or(package_name);

    manifest_dependencies
        .iter()
        .find(|dependency| dependency.name == owner_name)
        .map(|dependency| DependencyOwner {
            name: dependency.name.clone(),
            dependency_type: dependency.dependency_type.clone(),
            requested_as: dependency.requested_as.clone(),
        })
}

fn manifest_dependencies_for_lockfile(path: &Path) -> (Vec<ManifestDependency>, Option<String>) {
    let Some(parent) = path.parent() else {
        return (Vec::new(), None);
    };
    let manifest_path = parent.join("package.json");

    if !manifest_path.exists() {
        return (Vec::new(), None);
    }

    match read_package_json_dependencies(&manifest_path) {
        Ok(dependencies) => (dependencies, None),
        Err(err) => (
            Vec::new(),
            Some(format!(
                "Failed to parse package.json at {}: {}",
                manifest_path.display(),
                err
            )),
        ),
    }
}

pub(crate) fn group_chains_by_owner(chains: &[ChainReport]) -> Vec<ChainOwnerGroup> {
    let mut groups: Vec<ChainOwnerGroup> = Vec::new();

    for (index, chain) in chains.iter().enumerate() {
        if let Some(group) = groups.iter_mut().find(|group| group.owner == chain.owner) {
            group.chain_indexes.push(index);
        } else {
            groups.push(ChainOwnerGroup {
                owner: chain.owner.clone(),
                chain_indexes: vec![index],
            });
        }
    }

    groups
}

pub(crate) fn analyze_lockfile(
    lockfile_type: &LockFileType,
    path: &Path,
    package_name: &str,
    package_version: &str,
    safe_range: Option<&SafeRange>,
    no_registry: bool,
    registry_cache: &mut RegistryCache,
) -> LockfileReport {
    let path_display = path.display().to_string();
    let lockfile_type_name = lockfile_type_name(lockfile_type);

    let lockfile_content = match parse_lockfile(path) {
        Ok(content) => content,
        Err(err) => {
            return LockfileReport {
                path: path_display,
                lockfile_type: lockfile_type_name,
                status: LockfileStatus::Error,
                chains: Vec::new(),
                error: Some(format!("Failed to parse lockfile: {}", err)),
            };
        }
    };
    let graph = match parse_dependency_entries(lockfile_type, &lockfile_content) {
        Ok(graph) => graph,
        Err(err) => {
            return LockfileReport {
                path: path_display,
                lockfile_type: lockfile_type_name,
                status: LockfileStatus::Error,
                chains: Vec::new(),
                error: Some(format!(
                    "Failed to parse {}: {}",
                    lockfile_type.file_name(),
                    err
                )),
            };
        }
    };

    if !package_exists(&graph, package_name, package_version) {
        return LockfileReport {
            path: path_display,
            lockfile_type: lockfile_type_name,
            status: LockfileStatus::NotFound,
            chains: Vec::new(),
            error: None,
        };
    }

    let chains = find_dependency_chains(&graph, package_name, package_version);
    if !no_registry {
        let additional_packages = safe_range.map(|_| vec![package_name]).unwrap_or_default();
        find_parent_versions(&chains, &additional_packages, registry_cache);
    }
    let (manifest_dependencies, manifest_warning) = manifest_dependencies_for_lockfile(path);
    let package_manager = package_manager(lockfile_type, &lockfile_content);
    let remediation_request = RemediationRequest {
        package_name,
        package_version,
        safe_range,
        package_manager,
        no_registry,
    };
    let chains = chains
        .iter()
        .map(|chain| {
            let mut report = report_chain(
                chain,
                registry_cache,
                &manifest_dependencies,
                &remediation_request,
            );
            if let Some(warning) = &manifest_warning {
                report.warnings.push(warning.clone());
            }
            report
        })
        .collect();

    LockfileReport {
        path: path_display,
        lockfile_type: lockfile_type_name,
        status: LockfileStatus::Found,
        chains,
        error: None,
    }
}

/// The range of versions that fixes every advisory in `group`, or `None` when
/// any advisory has no published fix.
pub(crate) fn safe_range_for(group: &PackageFindings) -> Option<SafeRange> {
    group
        .fixed
        .as_deref()
        .and_then(|fixed| SafeRange::parse(fixed, &group.package.version).ok())
}

pub(crate) fn vulnerability_reports(group: &PackageFindings) -> Vec<VulnerabilityReport> {
    group
        .vulnerabilities
        .iter()
        .map(|finding| VulnerabilityReport {
            id: finding.vulnerability.id.clone(),
            aliases: finding.vulnerability.aliases.clone(),
            summary: finding.vulnerability.summary.clone(),
            severity: finding.vulnerability.severity().map(str::to_string),
            fixed: finding.fixed.clone(),
            malicious: finding.vulnerability.is_malicious(),
        })
        .collect()
}

pub(crate) fn audit_package(
    group: &PackageFindings,
    lockfiles: &[(LockFileType, std::path::PathBuf)],
    no_registry: bool,
    registry_cache: &mut RegistryCache,
) -> AuditFinding {
    let name = group.package.name.as_str();
    let version = group.package.version.as_str();
    let safe_range = safe_range_for(group);

    let lockfiles = lockfiles
        .iter()
        .map(|(lockfile_type, path)| {
            analyze_lockfile(
                lockfile_type,
                path,
                name,
                version,
                safe_range.as_ref(),
                no_registry,
                registry_cache,
            )
        })
        .filter(|report| matches!(report.status, LockfileStatus::Found))
        .collect();

    AuditFinding {
        package: ReportPackage {
            name: name.to_string(),
            version: version.to_string(),
            fixed_range: safe_range.map(|range| range.normalized().to_string()),
        },
        vulnerabilities: vulnerability_reports(group),
        lockfiles,
    }
}

#[cfg(test)]
#[path = "analyze_tests.rs"]
mod tests;
