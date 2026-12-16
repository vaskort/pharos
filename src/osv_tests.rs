use super::*;

#[test]
fn parses_batch_response_with_empty_results() {
    let json = r#"{"results":[{"vulns":[{"id":"GHSA-xvch-5gv4-984h","modified":"2026-03-13T22:11:59Z"}]},{}]}"#;

    let ids = parse_batch_response(json).unwrap();

    assert_eq!(
        ids,
        vec![
            vec!["GHSA-xvch-5gv4-984h".to_string()],
            Vec::<String>::new()
        ]
    );
}

const MINIMIST_VULN: &str = r#"{
  "id": "GHSA-xvch-5gv4-984h",
  "summary": "Prototype Pollution in minimist",
  "aliases": ["CVE-2021-44906"],
  "database_specific": { "severity": "CRITICAL", "cwe_ids": ["CWE-1321"] },
  "affected": [
    {
      "package": { "ecosystem": "npm", "name": "minimist" },
      "ranges": [{ "type": "SEMVER", "events": [{ "introduced": "0" }, { "fixed": "0.2.4" }] }]
    },
    {
      "package": { "ecosystem": "npm", "name": "minimist" },
      "ranges": [{ "type": "SEMVER", "events": [{ "introduced": "1.0.0" }, { "fixed": "1.2.6" }] }]
    }
  ]
}"#;

#[test]
fn parses_vulnerability_record() {
    let vuln = parse_vulnerability(MINIMIST_VULN).unwrap();

    assert_eq!(vuln.id, "GHSA-xvch-5gv4-984h");
    assert_eq!(
        vuln.summary.as_deref(),
        Some("Prototype Pollution in minimist")
    );
    assert_eq!(vuln.aliases, vec!["CVE-2021-44906".to_string()]);
    assert_eq!(vuln.severity(), Some("CRITICAL"));
}

#[test]
fn picks_fixed_version_from_range_containing_installed_version() {
    let vuln = parse_vulnerability(MINIMIST_VULN).unwrap();

    assert_eq!(
        vuln.fixed_version_for("minimist", "1.2.5").as_deref(),
        Some("1.2.6")
    );
    assert_eq!(
        vuln.fixed_version_for("minimist", "0.1.0").as_deref(),
        Some("0.2.4")
    );
}

#[test]
fn returns_no_fixed_version_for_other_packages_or_unaffected_versions() {
    let vuln = parse_vulnerability(MINIMIST_VULN).unwrap();

    assert_eq!(vuln.fixed_version_for("other", "1.2.5"), None);
    assert_eq!(vuln.fixed_version_for("minimist", "1.2.6"), None);
}

#[test]
fn returns_no_fixed_version_when_only_last_affected_is_known() {
    let json = r#"{
      "id": "GHSA-test",
      "affected": [{
        "package": { "ecosystem": "npm", "name": "pkg" },
        "ranges": [{ "type": "SEMVER", "events": [{ "introduced": "0" }, { "last_affected": "2.0.0" }] }]
      }]
    }"#;
    let vuln = parse_vulnerability(json).unwrap();

    assert_eq!(vuln.summary, None);
    assert!(vuln.aliases.is_empty());
    assert_eq!(vuln.fixed_version_for("pkg", "1.0.0"), None);
}

struct FakeOsv {
    record: &'static str,
    batch_calls: std::sync::Mutex<Vec<Vec<PackageVersion>>>,
    vuln_calls: std::sync::Mutex<Vec<String>>,
}

impl FakeOsv {
    fn new() -> Self {
        Self {
            record: MINIMIST_VULN,
            batch_calls: std::sync::Mutex::new(Vec::new()),
            vuln_calls: std::sync::Mutex::new(Vec::new()),
        }
    }
}

impl OsvFetcher for FakeOsv {
    fn query_batch(&self, packages: &[PackageVersion]) -> Result<Vec<Vec<String>>, String> {
        self.batch_calls.lock().unwrap().push(packages.to_vec());
        Ok(packages
            .iter()
            .map(
                |package| match (package.name.as_str(), package.version.as_str()) {
                    ("minimist", "1.2.5") | ("minimist", "0.1.0") => {
                        vec!["GHSA-xvch-5gv4-984h".to_string()]
                    }
                    _ => Vec::new(),
                },
            )
            .collect())
    }

    fn fetch_vulnerability(&self, id: &str) -> Result<Vulnerability, String> {
        self.vuln_calls.lock().unwrap().push(id.to_string());
        parse_vulnerability(self.record)
    }
}

fn package(name: &str, version: &str) -> PackageVersion {
    PackageVersion {
        name: name.to_string(),
        version: version.to_string(),
    }
}

#[test]
fn finds_vulnerabilities_with_fixed_versions_and_deduplicates_requests() {
    let fake = FakeOsv::new();
    let packages = vec![
        package("minimist", "1.2.5"),
        package("left-pad", "1.3.0"),
        package("minimist", "1.2.5"),
        package("minimist", "0.1.0"),
    ];

    let findings = find_vulnerabilities_with(&fake, &packages).unwrap();

    assert_eq!(fake.batch_calls.lock().unwrap()[0].len(), 3);
    assert_eq!(
        *fake.vuln_calls.lock().unwrap(),
        vec!["GHSA-xvch-5gv4-984h"]
    );
    let summary: Vec<_> = findings
        .iter()
        .map(|finding| {
            (
                finding.package.name.as_str(),
                finding.package.version.as_str(),
                finding.vulnerability.id.as_str(),
                finding.fixed.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            ("minimist", "0.1.0", "GHSA-xvch-5gv4-984h", Some("0.2.4")),
            ("minimist", "1.2.5", "GHSA-xvch-5gv4-984h", Some("1.2.6")),
        ]
    );
}

#[test]
fn returns_no_findings_without_calling_osv_for_empty_input() {
    let fake = FakeOsv::new();

    let findings = find_vulnerabilities_with(&fake, &[]).unwrap();

    assert!(findings.is_empty());
    assert!(fake.batch_calls.lock().unwrap().is_empty());
}

const WITHDRAWN_VULN: &str = r#"{
  "id": "GHSA-xvch-5gv4-984h",
  "withdrawn": "2026-02-01T00:00:00Z",
  "affected": [{
    "package": { "ecosystem": "npm", "name": "minimist" },
    "ranges": [{ "type": "SEMVER", "events": [{ "introduced": "0" }, { "fixed": "1.2.6" }] }]
  }]
}"#;

#[test]
fn drops_withdrawn_advisories() {
    let fake = FakeOsv {
        record: WITHDRAWN_VULN,
        ..FakeOsv::new()
    };

    let findings = find_vulnerabilities_with(&fake, &[package("minimist", "1.2.5")]).unwrap();

    assert!(findings.is_empty());
}

#[test]
fn recognises_malicious_package_advisories_by_id_or_alias() {
    let by_id = parse_vulnerability(r#"{ "id": "MAL-2026-1234" }"#).unwrap();
    let by_alias =
        parse_vulnerability(r#"{ "id": "GHSA-aaaa-bbbb-cccc", "aliases": ["MAL-2026-1"] }"#)
            .unwrap();
    let ordinary = parse_vulnerability(MINIMIST_VULN).unwrap();

    assert!(by_id.is_malicious());
    assert!(by_alias.is_malicious());
    assert!(!ordinary.is_malicious());
}
