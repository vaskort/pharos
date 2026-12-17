use super::*;
use crate::remediation::{ActionKind, RemediationAction, RemediationPlan, RemediationStatus};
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
    action_from(kind, package, None, target)
}

fn action_from(
    kind: ActionKind,
    package: &str,
    current: Option<&str>,
    target: &str,
) -> RemediationAction {
    RemediationAction {
        kind,
        verification: RemediationStatus::SemverVerified,
        package: package.to_string(),
        current_version: current.map(str::to_string),
        target_version: target.to_string(),
        manifest_section: None,
        requested_as: None,
        instructions: Vec::new(),
    }
}

fn chain(owner: Option<(&str, &str)>, primary_action: Option<RemediationAction>) -> ChainReport {
    chain_with(owner, primary_action, Vec::new())
}

fn chain_with(
    owner: Option<(&str, &str)>,
    primary_action: Option<RemediationAction>,
    alternatives: Vec<RemediationAction>,
) -> ChainReport {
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
            alternatives,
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
    finding_fixed(package, None, vulnerabilities, chains)
}

fn finding_fixed(
    package: &str,
    fixed_range: Option<&str>,
    vulnerabilities: Vec<VulnerabilityReport>,
    chains: Vec<ChainReport>,
) -> AuditFinding {
    let (name, version) = package.rsplit_once('@').unwrap();
    AuditFinding {
        package: ReportPackage {
            name: name.to_string(),
            version: version.to_string(),
            fixed_range: fixed_range.map(str::to_string),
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
    render_audit_table(findings)
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn renders_a_bordered_table_with_one_row() {
    let findings = [finding_fixed(
        "minimist@1.2.5",
        Some(">=1.2.6"),
        vec![advisory("GHSA-xvch-5gv4-984h", Some("CRITICAL"))],
        vec![chain(
            Some(("mkdirp", "dependencies")),
            Some(action(ActionKind::OwnerUpdate, "mkdirp", "0.5.6")),
        )],
    )];

    let lines = render(&findings);

    assert_eq!(
        lines,
        vec![
            "┌──────────┬────────────────┬─────────────────────┬─────────────────────────────────────┐",
            "│ Severity │ Package        │ Advisories          │ Fix, per owner                      │",
            "╞══════════╪════════════════╪═════════════════════╪═════════════════════════════════════╡",
            "│ CRITICAL │ minimist@1.2.5 │ GHSA-xvch-5gv4-984h │ ↑ mkdirp (deps): update to >= 0.5.6 │",
            "│          │ safe: >=1.2.6  │                     │                                     │",
            "└──────────┴────────────────┴─────────────────────┴─────────────────────────────────────┘",
            "",
            "↑ an owner update pulls in the fix · ↻ a lockfile refresh is enough · ✗ needs an override",
            "1 vulnerable package · 1 advisory · 1 lockfile",
            "Run `pharos-cli trace <pkg>@<version>` for chains, or re-run with --details.",
        ]
    );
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
        .map(|row| (row.severity.as_str(), row.package[0].as_str()))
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
fn says_when_no_fix_is_published_or_found() {
    let findings = [finding(
        "foo@1.0.0",
        vec![advisory("GHSA-1", Some("MODERATE"))],
        vec![chain(None, None)],
    )];

    let row = &audit_rows(&findings)[0];

    assert_eq!(row.package, vec!["foo@1.0.0", "no fix published"]);
    assert_eq!(row.fixes, vec!["? not in package.json: no fix found"]);
}

#[test]
fn lists_one_fix_line_per_owner_with_owner_updates_first() {
    let findings = [finding(
        "qs@6.13.0",
        vec![advisory("GHSA-1", Some("HIGH"))],
        vec![
            chain(
                Some(("zed", "dependencies")),
                Some(action(ActionKind::Override, "qs", "6.14.0")),
            ),
            chain(
                Some(("express", "dependencies")),
                Some(action(ActionKind::OwnerUpdate, "express", "4.22.0")),
            ),
            chain_with(
                Some(("karma", "devDependencies")),
                Some(action(ActionKind::Override, "qs", "6.14.0")),
                vec![action(ActionKind::LockfileRefresh, "qs", "6.14.0")],
            ),
            chain(
                Some(("express", "dependencies")),
                Some(action(ActionKind::OwnerUpdate, "express", "4.21.0")),
            ),
        ],
    )];

    let row = &audit_rows(&findings)[0];

    assert_eq!(
        row.fixes,
        vec![
            "↑ express (deps): update to >= 4.22.0",
            "↻ karma (dev): refresh lockfile",
            "✗ zed (deps): override needed",
        ]
    );
}

#[test]
fn an_owner_needs_an_override_if_any_of_its_chains_does() {
    let findings = [finding(
        "qs@6.13.0",
        vec![advisory("GHSA-1", Some("HIGH"))],
        vec![
            chain(
                Some(("express", "dependencies")),
                Some(action(ActionKind::OwnerUpdate, "express", "4.22.0")),
            ),
            chain(
                Some(("express", "dependencies")),
                Some(action(ActionKind::Override, "qs", "6.14.0")),
            ),
        ],
    )];

    assert_eq!(
        audit_rows(&findings)[0].fixes,
        vec!["✗ express (deps): override needed"]
    );
}

#[test]
fn marks_an_owner_update_that_crosses_a_major_version() {
    let findings = [finding(
        "qs@6.13.0",
        vec![advisory("GHSA-1", Some("HIGH"))],
        vec![
            chain(
                Some(("express", "dependencies")),
                Some(action_from(
                    ActionKind::OwnerUpdate,
                    "express",
                    Some("4.18.0"),
                    "5.0.1",
                )),
            ),
            chain(
                Some(("body-parser", "dependencies")),
                Some(action_from(
                    ActionKind::OwnerUpdate,
                    "body-parser",
                    Some("1.19.0"),
                    "1.20.3",
                )),
            ),
            chain(
                Some(("qs", "dependencies")),
                Some(action_from(
                    ActionKind::DirectUpdate,
                    "qs",
                    Some("6.13.0"),
                    "6.14.0",
                )),
            ),
        ],
    )];

    assert_eq!(
        audit_rows(&findings)[0].fixes,
        vec![
            "↑ body-parser (deps): update to >= 1.20.3",
            "↑ express (deps): update to >= 5.0.1 (major)",
            "↑ qs (deps): update to >= 6.14.0",
        ]
    );
}

#[test]
fn summarises_long_advisory_and_owner_lists() {
    let owners = ["a", "b", "c", "d", "e"];
    let findings = [finding(
        "foo@1.0.0",
        vec![
            advisory("GHSA-1", None),
            advisory("GHSA-2", None),
            advisory("GHSA-3", None),
            advisory("GHSA-4", None),
        ],
        owners
            .iter()
            .map(|owner| {
                chain(
                    Some((owner, "dependencies")),
                    Some(action(ActionKind::Override, "foo", "1.0.1")),
                )
            })
            .collect(),
    )];

    let row = &audit_rows(&findings)[0];

    assert_eq!(row.advisories, vec!["GHSA-1", "GHSA-2", "and 2 more"]);
    assert_eq!(
        row.fixes,
        vec![
            "✗ a (deps): override needed",
            "✗ b (deps): override needed",
            "and 3 more owners",
        ]
    );
}

#[test]
fn keeps_three_items_without_a_summary_line() {
    let findings = [finding(
        "foo@1.0.0",
        vec![
            advisory("GHSA-1", None),
            advisory("GHSA-2", None),
            advisory("GHSA-3", None),
        ],
        vec![],
    )];

    assert_eq!(
        audit_rows(&findings)[0].advisories,
        vec!["GHSA-1", "GHSA-2", "GHSA-3"]
    );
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

    assert_eq!(rows[0].package, vec!["evil-pkg@1.0.0", "malware"]);
    assert_eq!(rows[0].severity, "CRITICAL");
    assert_eq!(rows[0].fixes, vec!["✗ remove the package"]);
}

#[test]
fn links_each_advisory_id_to_osv() {
    let findings = [finding(
        "foo@1.0.0",
        vec![advisory("GHSA-aaaa-bbbb-cccc", None)],
        vec![],
    )];

    let linked = link_advisories("│ GHSA-aaaa-bbbb-cccc │", &findings);

    assert_eq!(
        linked,
        "│ \u{1b}]8;;https://osv.dev/vulnerability/GHSA-aaaa-bbbb-cccc\u{1b}\\GHSA-aaaa-bbbb-cccc\u{1b}]8;;\u{1b}\\ │"
    );
}
