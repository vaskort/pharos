use crate::remediation::{DependencyOwner, RemediationStatus};
use crate::report::{AuditFinding, VulnerabilityReport};
use colored::Colorize;

const HEADERS: [&str; 6] = [
    "Severity",
    "Package",
    "Advisories",
    "Owner",
    "Fix",
    "Status",
];
const COLUMN_GAP: &str = "  ";
const EMPTY_CELL: &str = "—";
/// Advisory IDs and owners shown per row before the rest is summarised as `+N`.
const MAX_LISTED: usize = 2;

/// One line of the audit summary: the cells for a single vulnerable package version.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct AuditRow {
    pub(crate) severity: String,
    pub(crate) package: String,
    pub(crate) advisories: String,
    pub(crate) owner: String,
    pub(crate) fix: String,
    pub(crate) status: String,
}

impl AuditRow {
    fn cells(&self) -> [&str; 6] {
        [
            &self.severity,
            &self.package,
            &self.advisories,
            &self.owner,
            &self.fix,
            &self.status,
        ]
    }
}

/// Lower ranks sort first. Unknown or missing severities sort last.
fn severity_rank(severity: &str) -> u8 {
    match severity {
        "CRITICAL" => 0,
        "HIGH" => 1,
        "MODERATE" => 2,
        "LOW" => 3,
        _ => 4,
    }
}

fn highest_severity(vulnerabilities: &[VulnerabilityReport]) -> String {
    vulnerabilities
        .iter()
        .filter_map(|vulnerability| vulnerability.severity.as_deref())
        .min_by_key(|severity| severity_rank(severity))
        .filter(|severity| severity_rank(severity) < severity_rank("UNKNOWN"))
        .unwrap_or("UNKNOWN")
        .to_string()
}

/// Joins the first `MAX_LISTED` items and summarises the rest as `+N`.
fn shortened_list(items: &[String]) -> String {
    if items.is_empty() {
        return EMPTY_CELL.to_string();
    }
    let listed = items
        .iter()
        .take(MAX_LISTED)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    match items.len().saturating_sub(MAX_LISTED) {
        0 => listed,
        hidden => format!("{} +{}", listed, hidden),
    }
}

fn owner_label(owner: &DependencyOwner) -> String {
    let section = match owner.dependency_type.as_str() {
        "dependencies" => "deps",
        "devDependencies" => "dev",
        "optionalDependencies" => "optional",
        "peerDependencies" => "peer",
        other => other,
    };
    format!("{} ({})", owner.name, section)
}

fn push_unique(items: &mut Vec<String>, item: String) {
    if !items.contains(&item) {
        items.push(item);
    }
}

fn audit_row(finding: &AuditFinding) -> AuditRow {
    let malicious = finding
        .vulnerabilities
        .iter()
        .any(|vulnerability| vulnerability.malicious);
    let mut owners = Vec::new();
    let mut fixes = Vec::new();
    let mut statuses = Vec::new();
    for chain in finding.lockfiles.iter().flat_map(|report| &report.chains) {
        if let Some(owner) = &chain.owner {
            push_unique(&mut owners, owner_label(owner));
        }
        if let Some(action) = &chain.remediation.primary_action {
            push_unique(
                &mut fixes,
                format!(
                    "{} {} >= {}",
                    action.kind.label(),
                    action.package,
                    action.target_version
                ),
            );
            push_unique(&mut statuses, action.verification.label().to_string());
        }
    }

    // Malware is removed, not upgraded, so it overrides whatever the chains suggest.
    let fix = match fixes.as_slice() {
        _ if malicious => "remove package".to_string(),
        [] => EMPTY_CELL.to_string(),
        [fix] => fix.clone(),
        fixes => format!("{} options (see --details)", fixes.len()),
    };
    let status = match statuses.as_slice() {
        _ if malicious => "malware".to_string(),
        [] => RemediationStatus::Unavailable.label().to_string(),
        [status] => status.clone(),
        _ => "mixed".to_string(),
    };
    let advisories: Vec<String> = finding
        .vulnerabilities
        .iter()
        .map(|vulnerability| vulnerability.id.clone())
        .collect();

    AuditRow {
        severity: if malicious {
            "CRITICAL".to_string()
        } else {
            highest_severity(&finding.vulnerabilities)
        },
        package: format!("{}@{}", finding.package.name, finding.package.version),
        advisories: shortened_list(&advisories),
        owner: shortened_list(&owners),
        fix,
        status,
    }
}

/// Builds one row per finding, sorted by highest severity and then package.
pub(crate) fn audit_rows(findings: &[AuditFinding]) -> Vec<AuditRow> {
    let mut rows: Vec<AuditRow> = findings.iter().map(audit_row).collect();
    rows.sort_by(|a, b| {
        (severity_rank(&a.severity), &a.package).cmp(&(severity_rank(&b.severity), &b.package))
    });
    rows
}

fn paint_severity(padded: &str) -> String {
    match padded.trim_end() {
        "CRITICAL" => padded.red().bold().to_string(),
        "HIGH" => padded.red().to_string(),
        "MODERATE" => padded.yellow().to_string(),
        "LOW" => padded.to_string(),
        _ => padded.dimmed().to_string(),
    }
}

/// Pads every cell but the last to its column width. Widths count characters, not
/// bytes, so the `—` placeholder stays aligned. Colour is applied after padding
/// because escape codes would otherwise count towards the width.
fn render_line(cells: [&str; 6], widths: &[usize; 6], paint_first: bool) -> String {
    let last = cells.len() - 1;
    cells
        .iter()
        .enumerate()
        .map(|(index, cell)| {
            let padded = if index == last {
                cell.to_string()
            } else {
                format!("{:<width$}", cell, width = widths[index])
            };
            if index == 0 && paint_first {
                paint_severity(&padded)
            } else {
                padded
            }
        })
        .collect::<Vec<_>>()
        .join(COLUMN_GAP)
}

fn count(number: usize, singular: &str, plural: &str) -> String {
    format!("{} {}", number, if number == 1 { singular } else { plural })
}

/// Renders the `pharos audit` summary: one row per vulnerable package version,
/// followed by totals and a pointer to the detailed views.
pub(crate) fn render_audit_table(findings: &[AuditFinding]) -> String {
    let rows = audit_rows(findings);
    let mut widths = HEADERS.map(|header| header.chars().count());
    for row in &rows {
        for (width, cell) in widths.iter_mut().zip(row.cells()) {
            *width = (*width).max(cell.chars().count());
        }
    }

    let mut lines = vec![render_line(HEADERS, &widths, false)];
    lines.extend(
        rows.iter()
            .map(|row| render_line(row.cells(), &widths, true)),
    );

    let advisories: usize = findings
        .iter()
        .map(|finding| finding.vulnerabilities.len())
        .sum();
    let mut lockfiles: Vec<&str> = findings
        .iter()
        .flat_map(|finding| &finding.lockfiles)
        .map(|report| report.path.as_str())
        .collect();
    lockfiles.sort_unstable();
    lockfiles.dedup();

    lines.push(String::new());
    lines.push(format!(
        "{} · {} · {}",
        count(findings.len(), "vulnerable package", "vulnerable packages"),
        count(advisories, "advisory", "advisories"),
        count(lockfiles.len(), "lockfile", "lockfiles"),
    ));
    lines.push(
        "Run `pharos-cli trace <pkg>@<version>` for chains, or re-run with --details.".to_string(),
    );
    lines.join("\n")
}

#[cfg(test)]
#[path = "audit_table_tests.rs"]
mod tests;
