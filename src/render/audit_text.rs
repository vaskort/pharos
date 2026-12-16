use crate::render::trace_text::print_lockfile_report;
use crate::report::{AuditFinding, ReportPackage, VulnerabilityReport};
use colored::Colorize;

pub(crate) fn print_audit_finding(finding: &AuditFinding) {
    print_advisories(&finding.package, &finding.vulnerabilities);

    for report in &finding.lockfiles {
        print_lockfile_report(report, &finding.package.name, &finding.package.version);
    }
}

/// Prints the package headline and one entry per advisory. Shared by `audit --details`
/// and `trace`.
pub(crate) fn print_advisories(package: &ReportPackage, vulnerabilities: &[VulnerabilityReport]) {
    let fix = headline_outcome(package, vulnerabilities);
    println!(
        "\n{}",
        format!(
            "🛡  {}@{} — {} known {} ({})",
            package.name,
            package.version,
            vulnerabilities.len(),
            if vulnerabilities.len() == 1 {
                "vulnerability"
            } else {
                "vulnerabilities"
            },
            fix
        )
        .red()
        .bold()
    );
    for vulnerability in vulnerabilities {
        let mut ids = vec![vulnerability.id.as_str()];
        ids.extend(vulnerability.aliases.iter().map(String::as_str));
        let severity = vulnerability
            .severity
            .as_deref()
            .map(|severity| format!(" [{}]", severity))
            .unwrap_or_default();
        let fixed = advisory_outcome(vulnerability);
        println!("  • {}{} — {}", ids.join(" / "), severity, fixed);
        if let Some(summary) = &vulnerability.summary {
            println!("    {}", summary);
        }
    }
}

const REMOVE_MALICIOUS: &str = "malicious package, remove it";

/// What the user can do about one advisory.
fn advisory_outcome(vulnerability: &VulnerabilityReport) -> String {
    match &vulnerability.fixed {
        _ if vulnerability.malicious => REMOVE_MALICIOUS.to_string(),
        Some(fixed) => format!("fixed in {}", fixed),
        None => "no fix published".to_string(),
    }
}

/// What the user can do about the package as a whole. Malware wins over any safe
/// range, because upgrading a malicious package is not a fix.
fn headline_outcome(package: &ReportPackage, vulnerabilities: &[VulnerabilityReport]) -> String {
    let malicious = vulnerabilities
        .iter()
        .any(|vulnerability| vulnerability.malicious);
    match &package.fixed_range {
        _ if malicious => REMOVE_MALICIOUS.to_string(),
        Some(range) => format!("safe: {}", range),
        None => "no fix covering every advisory".to_string(),
    }
}

#[cfg(test)]
#[path = "audit_text_tests.rs"]
mod tests;
