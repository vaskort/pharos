use crate::remediation::{ActionKind, DependencyOwner, RemediationAction};
use crate::report::{AuditFinding, ChainReport, VulnerabilityReport};
use comfy_table::presets::UTF8_FULL;
use comfy_table::{Attribute, Cell, Color, ContentArrangement, Table};
use node_semver::Version;
use std::collections::BTreeMap;

const HEADERS: [&str; 4] = ["Severity", "Package", "Advisories", "Fix, per owner"];
const LEGEND: &str =
    "↑ an owner update pulls in the fix · ↻ a lockfile refresh is enough · ✗ needs an override";
/// Advisory IDs and owners listed per row. A longer list shows one fewer and a summary line.
const MAX_LISTED: usize = 3;

/// One row of the audit summary: the cell lines for a single vulnerable package version.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct AuditRow {
    pub(crate) severity: String,
    /// `name@version`, then the safe range.
    pub(crate) package: Vec<String>,
    pub(crate) advisories: Vec<String>,
    /// What each `package.json` owner has to do, least invasive first.
    pub(crate) fixes: Vec<String>,
}

/// How an owner can get rid of the vulnerable version, ordered from least to most invasive.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum OwnerFix {
    /// The owner's range already allows the safe version.
    Refresh,
    /// Updating the owner (or the package itself, when declared directly) pulls in the fix.
    Update { target: Version, major: bool },
    /// No owner release fixes it.
    Override,
    /// Pharos found nothing to suggest.
    Unknown,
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

/// Keeps a list to `MAX_LISTED` lines, replacing the tail with a count of what is hidden.
fn capped(mut items: Vec<String>, hidden_label: &str) -> Vec<String> {
    if items.len() > MAX_LISTED {
        let hidden = items.len() - (MAX_LISTED - 1);
        items.truncate(MAX_LISTED - 1);
        items.push(format!("and {} more{}", hidden, hidden_label));
    }
    items
}

fn owner_label(owner: Option<&DependencyOwner>) -> String {
    let Some(owner) = owner else {
        return "not in package.json".to_string();
    };
    let section = match owner.dependency_type.as_str() {
        "dependencies" => "deps",
        "devDependencies" => "dev",
        "optionalDependencies" => "optional",
        "peerDependencies" => "peer",
        other => other,
    };
    format!("{} ({})", owner.name, section)
}

/// Whether going from `current` to `target` is a breaking step under semver:
/// a new major version, or a new minor version while still on `0.x`.
fn crosses_major(current: Option<&str>, target: &Version) -> bool {
    let Some(current) = current.and_then(|version| Version::parse(version).ok()) else {
        return false;
    };
    current.major != target.major || (current.major == 0 && current.minor != target.minor)
}

fn update_fix(action: &RemediationAction) -> OwnerFix {
    match Version::parse(&action.target_version) {
        Ok(target) => OwnerFix::Update {
            major: crosses_major(action.current_version.as_deref(), &target),
            target,
        },
        Err(_) => OwnerFix::Unknown,
    }
}

/// The fix one chain needs. An override is only reported when a lockfile refresh
/// would not do, because the refresh changes nothing in `package.json`.
fn chain_fix(chain: &ChainReport) -> OwnerFix {
    let remediation = &chain.remediation;
    match &remediation.primary_action {
        Some(action) => match action.kind {
            ActionKind::DirectUpdate | ActionKind::OwnerUpdate => update_fix(action),
            ActionKind::LockfileRefresh => OwnerFix::Refresh,
            ActionKind::Override => {
                let refreshable = remediation
                    .alternatives
                    .iter()
                    .any(|alternative| alternative.kind == ActionKind::LockfileRefresh);
                if refreshable {
                    OwnerFix::Refresh
                } else {
                    OwnerFix::Override
                }
            }
        },
        None => OwnerFix::Unknown,
    }
}

fn fix_line(owner: &str, fix: &OwnerFix) -> String {
    match fix {
        OwnerFix::Refresh => format!("↻ {}: refresh lockfile", owner),
        OwnerFix::Update { target, major } => format!(
            "↑ {}: update to >= {}{}",
            owner,
            target,
            if *major { " (major)" } else { "" }
        ),
        OwnerFix::Override => format!("✗ {}: override needed", owner),
        OwnerFix::Unknown => format!("? {}: no fix found", owner),
    }
}

/// One line per owner. An owner with several chains gets the most invasive fix any
/// of them needs, since the lighter one would leave the vulnerable version installed.
fn owner_fixes(finding: &AuditFinding) -> Vec<String> {
    let mut by_owner: BTreeMap<String, OwnerFix> = BTreeMap::new();
    for chain in finding.lockfiles.iter().flat_map(|report| &report.chains) {
        let fix = chain_fix(chain);
        by_owner
            .entry(owner_label(chain.owner.as_ref()))
            .and_modify(|current| {
                if fix > *current {
                    *current = fix.clone();
                }
            })
            .or_insert(fix);
    }

    let mut fixes: Vec<(String, OwnerFix)> = by_owner.into_iter().collect();
    fixes.sort_by_key(|(owner, fix)| (fix_rank(fix), owner.clone()));
    fixes
        .iter()
        .map(|(owner, fix)| fix_line(owner, fix))
        .collect()
}

/// Display order: fixes that avoid an override come first.
fn fix_rank(fix: &OwnerFix) -> u8 {
    match fix {
        OwnerFix::Update { .. } => 0,
        OwnerFix::Refresh => 1,
        OwnerFix::Override => 2,
        OwnerFix::Unknown => 3,
    }
}

fn audit_row(finding: &AuditFinding) -> AuditRow {
    let malicious = finding
        .vulnerabilities
        .iter()
        .any(|vulnerability| vulnerability.malicious);
    let safe = match &finding.package.fixed_range {
        _ if malicious => "malware".to_string(),
        Some(range) => format!("safe: {}", range),
        None => "no fix published".to_string(),
    };
    let advisories = finding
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
        package: vec![
            format!("{}@{}", finding.package.name, finding.package.version),
            safe,
        ],
        advisories: capped(advisories, ""),
        // Malware is removed, not upgraded, so it overrides whatever the chains suggest.
        fixes: if malicious {
            vec!["✗ remove the package".to_string()]
        } else {
            capped(owner_fixes(finding), " owners")
        },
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

fn severity_cell(severity: &str) -> Cell {
    let cell = Cell::new(severity);
    match severity {
        "CRITICAL" => cell.fg(Color::Red).add_attribute(Attribute::Bold),
        "HIGH" => cell.fg(Color::Red),
        "MODERATE" => cell.fg(Color::Yellow),
        "LOW" => cell,
        _ => cell.add_attribute(Attribute::Dim),
    }
}

/// Wraps each advisory ID in `table` in a terminal hyperlink (OSC 8) to its OSV.dev
/// page. Done on the rendered text so the escape codes cannot upset column widths.
pub(crate) fn link_advisories(table: &str, findings: &[AuditFinding]) -> String {
    let mut ids: Vec<&str> = findings
        .iter()
        .flat_map(|finding| &finding.vulnerabilities)
        .map(|vulnerability| vulnerability.id.as_str())
        .collect();
    ids.sort_unstable();
    ids.dedup();

    ids.iter().fold(table.to_string(), |linked, id| {
        linked.replace(
            id,
            &format!("\u{1b}]8;;https://osv.dev/vulnerability/{id}\u{1b}\\{id}\u{1b}]8;;\u{1b}\\"),
        )
    })
}

fn count(number: usize, singular: &str, plural: &str) -> String {
    format!("{} {}", number, if number == 1 { singular } else { plural })
}

/// Renders the `pharos audit` summary: one row per vulnerable package version,
/// followed by totals and a pointer to the detailed views.
pub(crate) fn render_audit_table(findings: &[AuditFinding]) -> String {
    let mut table = Table::new();
    table
        .load_style(UTF8_FULL.with_solid_inner_borders())
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(HEADERS);
    for row in audit_rows(findings) {
        table.add_row(vec![
            severity_cell(&row.severity),
            Cell::new(row.package.join("\n")),
            Cell::new(row.advisories.join("\n")),
            Cell::new(row.fixes.join("\n")),
        ]);
    }
    let mut lines = vec![table.to_string()];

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
    lines.push(LEGEND.to_string());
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
