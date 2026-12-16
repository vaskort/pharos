use super::*;
use crate::osv::parse_vulnerability;
use crate::search::{DependencyGraph, DependencyNode};

fn node(name: &str, version: &str, locator: &str) -> DependencyNode {
    DependencyNode {
        name: name.to_string(),
        version: version.to_string(),
        locator: locator.to_string(),
        resolved: None,
        dependencies: Vec::new(),
    }
}

fn resolved_node(name: &str, resolved: &str) -> DependencyNode {
    DependencyNode {
        resolved: Some(resolved.to_string()),
        ..node(name, "1.0.0", &format!("node_modules/{}", name))
    }
}

fn package(name: &str, version: &str) -> PackageVersion {
    PackageVersion {
        name: name.to_string(),
        version: version.to_string(),
    }
}

#[test]
fn collects_registry_packages_and_skips_excluded_scopes_and_local_sources() {
    let graph = DependencyGraph {
        nodes: vec![
            node("qs", "6.13.0", "qs@^6.13.0"),
            node("@internal/ui", "1.0.0", "@internal/ui@^1.0.0"),
            node("@types/node", "20.0.0", "node_modules/@types/node"),
            node("local-lib", "1.0.0", "local-lib@file:../local-lib"),
            node(
                "forked",
                "2.0.0",
                "forked@git+https://example.com/forked.git",
            ),
            node("ws-pkg", "0.0.0", "ws-pkg@workspace:packages/ws-pkg"),
            node("weird", "not-a-version", "weird@latest"),
        ],
    };

    let packages = collect_audit_packages(&graph, &["@internal".to_string()]).packages;

    assert_eq!(
        packages,
        vec![package("qs", "6.13.0"), package("@types/node", "20.0.0")]
    );
}

#[test]
fn excluded_scope_accepts_name_without_at_sign() {
    let graph = DependencyGraph {
        nodes: vec![node("@internal/ui", "1.0.0", "node_modules/@internal/ui")],
    };

    assert!(
        collect_audit_packages(&graph, &["internal".to_string()])
            .packages
            .is_empty()
    );
}

fn vuln(id: &str, fixed: &str) -> crate::osv::Vulnerability {
    parse_vulnerability(&format!(
        r#"{{"id":"{id}","affected":[{{"package":{{"ecosystem":"npm","name":"qs"}},
            "ranges":[{{"type":"SEMVER","events":[{{"introduced":"0"}},{{"fixed":"{fixed}"}}]}}]}}]}}"#
    ))
    .unwrap()
}

#[test]
fn groups_findings_by_package_and_uses_highest_fixed_version() {
    let findings = vec![
        Finding {
            package: package("qs", "6.13.0"),
            vulnerability: vuln("GHSA-a", "6.13.1"),
            fixed: Some("6.13.1".to_string()),
        },
        Finding {
            package: package("qs", "6.13.0"),
            vulnerability: vuln("GHSA-b", "6.14.0"),
            fixed: Some("6.14.0".to_string()),
        },
        Finding {
            package: package("ws", "7.0.0"),
            vulnerability: vuln("GHSA-c", "7.5.10"),
            fixed: None,
        },
    ];

    let groups = group_findings(findings);

    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].package, package("qs", "6.13.0"));
    assert_eq!(
        groups[0]
            .vulnerabilities
            .iter()
            .map(|finding| finding.vulnerability.id.as_str())
            .collect::<Vec<_>>(),
        vec!["GHSA-a", "GHSA-b"]
    );
    assert_eq!(groups[0].fixed.as_deref(), Some("6.14.0"));
    assert_eq!(groups[1].package, package("ws", "7.0.0"));
    assert_eq!(groups[1].fixed, None);
}

#[test]
fn skips_packages_resolved_from_a_non_public_registry() {
    let graph = DependencyGraph {
        nodes: vec![
            resolved_node(
                "from-npm",
                "https://registry.npmjs.org/from-npm/-/from-npm-1.0.0.tgz",
            ),
            resolved_node(
                "from-yarn",
                "https://registry.yarnpkg.com/from-yarn/-/from-yarn-1.0.0.tgz#abc",
            ),
            resolved_node(
                "secret-lib",
                "https://npm.internal.example.com/secret-lib/-/secret-lib-1.0.0.tgz",
            ),
            resolved_node(
                "lookalike",
                "https://registry.npmjs.org.evil.example/lookalike/-/lookalike-1.0.0.tgz",
            ),
            node("no-resolved", "1.0.0", "node_modules/no-resolved"),
        ],
    };

    let collected = collect_audit_packages(&graph, &[]);

    assert_eq!(
        collected.packages,
        vec![
            package("from-npm", "1.0.0"),
            package("from-yarn", "1.0.0"),
            package("no-resolved", "1.0.0"),
        ]
    );
    assert_eq!(collected.skipped_non_public, 2);
}
