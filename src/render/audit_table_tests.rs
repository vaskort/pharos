use super::*;
use crate::remediation::{ActionKind, RemediationAction, RemediationPlan};
use crate::report::{ChainReport, LockfileReport, LockfileStatus, ReportPackage};

fn advisory(id: &str, severity: Option<&str>) -> VulnerabilityReport {
    VulnerabilityReport {
        id: id.to_string(),
        aliases: Vec::new(),
        summary: None,
        severity: severity.map(str::to_string),
        fixed: None,
        malicious: false,
    }
}

fn action(kind: ActionKind, package: &str, target: &str) -> RemediationAction {
    RemediationAction {
        kind,
        verification: RemediationStatus::SemverVerified,
        package: package.to_string(),
        current_version: None,
        target_version: target.to_string(),
        manifest_section: None,
        requested_as: None,
        instructions: Vec::new(),
    }
}

fn chain(owner: Option<(&str, &str)>, primary_action: Option<RemediationAction>) -> ChainReport {
    let status = match &primary_action {
        Some(action) => action.verification,
        None => RemediationStatus::Unavailable,
    };
    ChainReport {
        target_locator: "pkg@1.0.0".to_string(),
        links: Vec::new(),
        owner: owner.map(|(name, dependency_type)| DependencyOwner {
            name: name.to_string(),
            dependency_type: dependency_type.to_string(),
            requested_as: "^1.0.0".to_string(),
        }),
        fix_path: Vec::new(),
        recommended: None,
        remediation: RemediationPlan {
            status,
            primary_action,
            alternatives: Vec::new(),
            fix_path: Vec::new(),
            warnings: Vec::new(),
        },
        warnings: Vec::new(),
    }
}

fn finding(
    package: &str,
    vulnerabilities: Vec<VulnerabilityReport>,
    chains: Vec<ChainReport>,
) -> AuditFinding {
    let (name, version) = package.rsplit_once('@').unwrap();
    AuditFinding {
        package: ReportPackage {
            name: name.to_string(),
            version: version.to_string(),
            fixed_range: None,
        },
        vulnerabilities,
        lockfiles: vec![LockfileReport {
            path: "yarn.lock".to_string(),
            lockfile_type: "yarn".to_string(),
            status: LockfileStatus::Found,
            chains,
            error: None,
        }],
    }
}

fn render(findings: &[AuditFinding]) -> Vec<String> {
    colored::control::set_override(false);
    render_audit_table(findings)
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn renders_header_and_one_aligned_row() {
    let findings = [finding(
        "minimist@1.2.5",
        vec![advisory("GHSA-xvch-5gv4-984h", Some("CRITICAL"))],
        vec![chain(
            Some(("mkdirp", "dependencies")),
            Some(action(ActionKind::OwnerUpdate, "mkdirp", "0.5.6")),
        )],
    )];

    let lines = render(&findings);

    assert_eq!(
        lines[0],
        "Severity  Package         Advisories           Owner          Fix                           Status"
    );
    assert_eq!(
        lines[1],
        "CRITICAL  minimist@1.2.5  GHSA-xvch-5gv4-984h  mkdirp (deps)  owner update mkdirp >= 0.5.6  semver verified"
    );
    assert_eq!(lines[2], "");
    assert_eq!(lines[3], "1 vulnerable package · 1 advisory · 1 lockfile");
    assert!(lines[4].contains("pharos-cli trace <pkg>@<version>"));
    assert!(lines[4].contains("--details"));
}

#[test]
fn sorts_by_highest_severity_then_package_name() {
    let findings = [
        finding("zeta@1.0.0", vec![advisory("GHSA-1", Some("LOW"))], vec![]),
        finding("beta@1.0.0", vec![advisory("GHSA-2", None)], vec![]),
        finding(
            "gamma@1.0.0",
            vec![
                advisory("GHSA-3", Some("MODERATE")),
                advisory("GHSA-4", Some("CRITICAL")),
            ],
            vec![],
        ),
        finding(
            "alpha@1.0.0",
            vec![advisory("GHSA-5", Some("HIGH"))],
            vec![],
        ),
        finding("able@1.0.0", vec![advisory("GHSA-6", Some("HIGH"))], vec![]),
    ];

    let rows = audit_rows(&findings);

    let order: Vec<(&str, &str)> = rows
        .iter()
        .map(|row| (row.severity.as_str(), row.package.as_str()))
        .collect();
    assert_eq!(
        order,
        vec![
            ("CRITICAL", "gamma@1.0.0"),
            ("HIGH", "able@1.0.0"),
            ("HIGH", "alpha@1.0.0"),
            ("LOW", "zeta@1.0.0"),
            ("UNKNOWN", "beta@1.0.0"),
        ]
    );
}

#[test]
fn shows_a_dash_when_there_is_no_owner_or_fix() {
    let findings = [finding(
        "foo@1.0.0",
        vec![advisory("GHSA-1", Some("MODERATE"))],
        vec![chain(None, None)],
    )];

    let row = &audit_rows(&findings)[0];

    assert_eq!(row.owner, "—");
    assert_eq!(row.fix, "—");
    assert_eq!(row.status, "unavailable");
}

#[test]
fn counts_options_when_chains_need_different_fixes() {
    let findings = [finding(
        "qs@6.13.0",
        vec![advisory("GHSA-1", Some("HIGH"))],
        vec![
            chain(
                Some(("express", "dependencies")),
                Some(action(ActionKind::OwnerUpdate, "express", "4.22.0")),
            ),
            chain(
                Some(("body-parser", "devDependencies")),
                Some(action(ActionKind::OwnerUpdate, "body-parser", "1.20.3")),
            ),
            chain(
                Some(("express", "dependencies")),
                Some(action(ActionKind::OwnerUpdate, "express", "4.22.0")),
            ),
        ],
    )];

    let row = &audit_rows(&findings)[0];

    assert_eq!(row.owner, "express (deps), body-parser (dev)");
    assert_eq!(row.fix, "2 options (see --details)");
    assert_eq!(row.status, "semver verified");
}

#[test]
fn shortens_long_advisory_lists() {
    let findings = [finding(
        "foo@1.0.0",
        vec![
            advisory("GHSA-1", None),
            advisory("GHSA-2", None),
            advisory("GHSA-3", None),
            advisory("GHSA-4", None),
        ],
        vec![],
    )];

    assert_eq!(audit_rows(&findings)[0].advisories, "GHSA-1, GHSA-2 +2");
}

#[test]
fn tells_the_user_to_remove_a_malicious_package() {
    let malware = VulnerabilityReport {
        malicious: true,
        ..advisory("MAL-2026-1234", None)
    };
    let findings = [
        finding("zeta@1.0.0", vec![advisory("GHSA-1", Some("HIGH"))], vec![]),
        finding(
            "evil-pkg@1.0.0",
            vec![malware],
            vec![chain(
                Some(("some-parent", "dependencies")),
                Some(action(ActionKind::OwnerUpdate, "some-parent", "2.0.0")),
            )],
        ),
    ];

    let rows = audit_rows(&findings);

    assert_eq!(rows[0].package, "evil-pkg@1.0.0");
    assert_eq!(rows[0].severity, "CRITICAL");
    assert_eq!(rows[0].fix, "remove package");
    assert_eq!(rows[0].status, "malware");
}
