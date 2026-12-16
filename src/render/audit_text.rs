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
    let fix = match &package.fixed_range {
        Some(range) => format!("safe: {}", range),
        None => "no fix covering every advisory".to_string(),
    };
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
        let fixed = match &vulnerability.fixed {
            Some(fixed) => format!("fixed in {}", fixed),
            None => "no fix published".to_string(),
        };
        println!("  • {}{} — {}", ids.join(" / "), severity, fixed);
        if let Some(summary) = &vulnerability.summary {
            println!("    {}", summary);
        }
    }
}
