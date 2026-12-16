use crate::remediation::{DependencyOwner, FixStep, RemediationPlan};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub(crate) struct Report {
    pub(crate) schema_version: u8,
    pub(crate) package: ReportPackage,
    /// Advisories OSV.dev lists for the traced package; empty when the lookup was skipped.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) vulnerabilities: Vec<VulnerabilityReport>,
    pub(crate) lockfiles: Vec<LockfileReport>,
}

#[derive(Debug, Serialize)]
pub(crate) struct AuditReport {
    pub(crate) schema_version: u8,
    pub(crate) source: &'static str,
    pub(crate) findings: Vec<AuditFinding>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) lockfile_errors: Vec<LockfileReport>,
}

#[derive(Debug, Serialize)]
pub(crate) struct AuditFinding {
    pub(crate) package: ReportPackage,
    pub(crate) vulnerabilities: Vec<VulnerabilityReport>,
    pub(crate) lockfiles: Vec<LockfileReport>,
}

#[derive(Debug, Serialize)]
pub(crate) struct VulnerabilityReport {
    pub(crate) id: String,
    pub(crate) aliases: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) severity: Option<String>,
    pub(crate) fixed: Option<String>,
    /// The package itself is malware (an OSV `MAL-` record): remove it, do not upgrade.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) malicious: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct ReportPackage {
    pub(crate) name: String,
    pub(crate) version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fixed_range: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct LockfileReport {
    pub(crate) path: String,
    pub(crate) lockfile_type: String,
    pub(crate) status: LockfileStatus,
    pub(crate) chains: Vec<ChainReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LockfileStatus {
    Found,
    NotFound,
    Error,
}

#[derive(Debug, Serialize)]
pub(crate) struct ChainReport {
    pub(crate) target_locator: String,
    pub(crate) links: Vec<ChainLinkReport>,
    pub(crate) owner: Option<DependencyOwner>,
    pub(crate) fix_path: Vec<FixStep>,
    pub(crate) recommended: Option<FixStep>,
    pub(crate) remediation: RemediationPlan,
    pub(crate) warnings: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ChainOwnerGroup {
    pub(crate) owner: Option<DependencyOwner>,
    pub(crate) chain_indexes: Vec<usize>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ChainLinkReport {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) locator: String,
    pub(crate) requested_as: String,
}
