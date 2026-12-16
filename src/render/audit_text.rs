use crate::render::trace_text::print_lockfile_report;
use crate::report::AuditFinding;
use colored::Colorize;

pub(crate) fn print_audit_finding(finding: &AuditFinding) {
    let package = &finding.package;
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
            finding.vulnerabilities.len(),
            if finding.vulnerabilities.len() == 1 {
                "vulnerability"
            } else {
                "vulnerabilities"
            },
            fix
        )
        .red()
        .bold()
    );
    for vulnerability in &finding.vulnerabilities {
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

    for report in &finding.lockfiles {
        print_lockfile_report(report, &package.name, &package.version);
    }
}
