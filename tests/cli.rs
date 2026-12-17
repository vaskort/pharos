use serde_json::json;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output};
use tempfile::tempdir;

/// Closed local port, so runs that do not opt into a fake OSV server never reach the real API.
const UNREACHABLE_OSV_URL: &str = "http://127.0.0.1:1";

fn run_pharos(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pharos"))
        .args(args)
        .env("PHAROS_OSV_URL", UNREACHABLE_OSV_URL)
        .output()
        .expect("failed to run pharos binary")
}

fn run_pharos_with_registry(args: &[&str], response_body: &'static str) -> Output {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut request = [0; 4096];
            let _ = stream.read(&mut request);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response_body.len(),
                response_body
            );
            let _ = stream.write_all(response.as_bytes());
        }
    });

    Command::new(env!("CARGO_BIN_EXE_pharos"))
        .args(args)
        .env("PHAROS_REGISTRY_URL", format!("http://{}", address))
        .env("PHAROS_OSV_URL", UNREACHABLE_OSV_URL)
        .output()
        .expect("failed to run pharos binary")
}

fn copy_fixture_as_yarn_lock(dir: &Path, fixture_name: &str) {
    let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("testdata")
        .join(fixture_name);
    fs::copy(fixture_path, dir.join("yarn.lock")).expect("failed to copy yarn.lock fixture");
}

fn write_package_lock(dir: &Path, content: &str) {
    fs::write(dir.join("package-lock.json"), content).expect("failed to write package-lock.json");
}

fn write_package_json(dir: &Path, content: &str) {
    fs::write(dir.join("package.json"), content).expect("failed to write package.json");
}

fn write_yarn_lock(dir: &Path, content: &str) {
    fs::write(dir.join("yarn.lock"), content).expect("failed to write yarn.lock");
}

#[test]
fn help_uses_user_facing_command_name() {
    let output = run_pharos(&["--help"]);

    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Usage: pharos-cli trace <PACKAGE@VERSION> [OPTIONS]"));
    assert!(stdout.contains("Examples:"));
    assert!(stdout.contains("pharos-cli trace qs@6.13.0 --path ."));
}

#[test]
fn missing_package_error_uses_user_facing_command_name() {
    let output = run_pharos(&[]);

    assert!(!output.status.success());

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("error: missing package to analyze"));
    assert!(stderr.contains("Usage: pharos-cli trace <PACKAGE@VERSION> [OPTIONS]"));
    assert!(stderr.contains("Example:"));
    assert!(stderr.contains("pharos-cli trace qs@6.13.0 --path ."));
    assert!(stderr.contains("For more information, try 'pharos-cli --help'."));
}

#[test]
fn exits_with_error_when_package_version_is_missing() {
    let output = run_pharos(&["trace", "pkg-a"]);

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Missing version. Use: pharos-cli trace pkg@1.2.3"));
}

#[test]
fn exits_with_error_when_no_lockfiles_are_found() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();

    let output = run_pharos(&["trace", "pkg-a@1.0.0", "--path", path]);

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(2));

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("No lockfiles found"));
}

#[test]
fn says_when_only_an_unsupported_lockfile_is_found() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    fs::write(
        dir.path().join("pnpm-lock.yaml"),
        "lockfileVersion: '9.0'\n",
    )
    .unwrap();

    let output = run_pharos(&["audit", "--path", path]);

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("pnpm-lock.yaml is not supported yet"));
}

#[test]
fn reports_missing_package_in_yarn_lockfile() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "single_package.lock");

    let output = run_pharos(&["trace", "pkg-z@1.0.0", "--path", path]);

    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Package pkg-z@1.0.0 not found"));
}

#[test]
fn reports_direct_dependency_found_in_yarn_lockfile() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "single_package.lock");

    let output = run_pharos(&["trace", "pkg-a@1.0.0", "--path", path]);

    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Found pkg-a@1.0.0"));
    assert!(stdout.contains("pkg-a@1.0.0 (is a direct dependency)"));
}

#[test]
fn reports_direct_dependency_owner_from_package_json() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "single_package.lock");
    write_package_json(
        dir.path(),
        r#"{
            "dependencies": {
                "pkg-a": "^1.0.0"
            }
        }"#,
    );

    let output = run_pharos(&["trace", "pkg-a@1.0.0", "--path", path]);

    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Owner:"));
    assert!(stdout.contains("pkg-a from dependencies, requested as ^1.0.0"));
}

#[test]
fn reports_direct_dependency_as_json() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "single_package.lock");

    let output = run_pharos(&["trace", "pkg-a@1.0.0", "--path", path, "--json", "--no-osv"]);

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    let stdout = String::from_utf8_lossy(&output.stdout);
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();

    assert_eq!(report["schema_version"], json!(1));
    assert_eq!(report["package"]["name"], json!("pkg-a"));
    assert_eq!(report["lockfiles"][0]["status"], json!("found"));
    assert_eq!(report["lockfiles"][0]["chains"][0]["links"], json!([]));
    assert_eq!(
        report["lockfiles"][0]["chains"][0]["remediation"]["status"],
        json!("unavailable")
    );
}

#[test]
fn reports_direct_dependency_owner_as_json() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "single_package.lock");
    write_package_json(
        dir.path(),
        r#"{
            "dependencies": {
                "pkg-a": "^1.0.0"
            }
        }"#,
    );

    let output = run_pharos(&["trace", "pkg-a@1.0.0", "--path", path, "--json", "--no-osv"]);

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    let stdout = String::from_utf8_lossy(&output.stdout);
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();

    assert_eq!(
        report["lockfiles"][0]["chains"][0]["owner"],
        json!({
            "name": "pkg-a",
            "dependency_type": "dependencies",
            "requested_as": "^1.0.0"
        })
    );
}

#[test]
fn reports_invalid_package_json_warning_as_json() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "single_package.lock");
    write_package_json(dir.path(), "not json");

    let output = run_pharos(&["trace", "pkg-a@1.0.0", "--path", path, "--json", "--no-osv"]);

    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let warnings = report["lockfiles"][0]["chains"][0]["warnings"]
        .as_array()
        .unwrap();

    assert_eq!(report["lockfiles"][0]["chains"][0]["owner"], json!(null));
    assert!(warnings.iter().any(|warning| {
        warning
            .as_str()
            .unwrap()
            .contains("Failed to parse package.json")
    }));
}

#[test]
fn reports_missing_package_as_json() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "single_package.lock");

    let output = run_pharos(&["trace", "pkg-z@1.0.0", "--path", path, "--json", "--no-osv"]);

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    let stdout = String::from_utf8_lossy(&output.stdout);
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();

    assert_eq!(report["schema_version"], json!(1));
    assert_eq!(report["package"]["name"], json!("pkg-z"));
    assert_eq!(report["lockfiles"][0]["status"], json!("not_found"));
    assert_eq!(report["lockfiles"][0]["chains"], json!([]));
}

#[test]
fn rejects_invalid_or_contradictory_fixed_ranges() {
    let dir = tempdir().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "single_package.lock");
    let path = dir.path().to_str().unwrap();

    let invalid = run_pharos(&[
        "trace",
        "pkg-a@1.0.0",
        "--path",
        path,
        "--fixed",
        "not-semver",
    ]);
    assert_eq!(invalid.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("Invalid --fixed value"));

    let contradictory = run_pharos(&["trace", "pkg-a@1.0.0", "--path", path, "--fixed", ">=1"]);
    assert_eq!(contradictory.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&contradictory.stderr).contains("contains vulnerable version"));
}

#[test]
fn reports_verified_direct_remediation_as_additive_json() {
    let dir = tempdir().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "single_package.lock");
    write_package_json(dir.path(), r#"{"dependencies":{"pkg-a":"^1.0.0"}}"#);
    let path = dir.path().to_str().unwrap();

    let output = run_pharos_with_registry(
        &[
            "trace",
            "pkg-a@1.0.0",
            "--path",
            path,
            "--fixed",
            "2.0.0",
            "--json",
        ],
        r#"{"versions":{"2.0.0":{}}}"#,
    );

    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let chain = &report["lockfiles"][0]["chains"][0];
    assert_eq!(report["schema_version"], json!(1));
    assert_eq!(report["package"]["fixed_range"], json!(">=2.0.0"));
    assert_eq!(chain["remediation"]["status"], json!("semver_verified"));
    assert_eq!(
        chain["remediation"]["primary_action"]["kind"],
        json!("direct_update")
    );
    assert_eq!(
        chain["remediation"]["primary_action"]["requested_as"],
        json!("^2.0.0")
    );
}

#[test]
fn no_registry_returns_chains_without_network_diagnostics() {
    let dir = tempdir().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "single_package.lock");
    let path = dir.path().to_str().unwrap();

    let output = run_pharos(&[
        "trace",
        "pkg-a@1.0.0",
        "--path",
        path,
        "--fixed",
        "2.0.0",
        "--no-registry",
        "--json",
    ]);

    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["lockfiles"][0]["chains"][0]["remediation"]["status"],
        json!("unavailable")
    );
    assert!(
        report["lockfiles"][0]["chains"][0]["warnings"][0]
            .as_str()
            .unwrap()
            .contains("--no-registry")
    );
}

#[test]
fn text_labels_unfixed_registry_advice_as_a_candidate() {
    let dir = tempdir().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");
    write_package_json(dir.path(), r#"{"dependencies":{"pkg-a":"^1.0.0"}}"#);
    let path = dir.path().to_str().unwrap();

    let output = run_pharos_with_registry(
        &["trace", "pkg-b@2.0.0", "--path", path],
        r#"{"versions":{"1.0.0":{"dependencies":{"pkg-b":"^2.0.0"}},"2.0.0":{"dependencies":{"pkg-b":"^3.0.0"}}}}"#,
    );

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Candidate path (not verified; pass --fixed to verify)"));
    assert!(!stdout.contains("Verified remediation"));
}

#[test]
fn reports_lockfile_parse_error_as_json() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    write_yarn_lock(dir.path(), "not valid yarn lock content");

    let output = run_pharos(&["trace", "pkg-a@1.0.0", "--path", path, "--json", "--no-osv"]);

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    let stdout = String::from_utf8_lossy(&output.stdout);
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();

    assert_eq!(report["lockfiles"][0]["status"], json!("error"));
    assert_eq!(report["lockfiles"][0]["chains"], json!([]));
    assert!(
        report["lockfiles"][0]["error"]
            .as_str()
            .unwrap()
            .contains("Failed to parse yarn.lock")
    );
}

#[test]
fn reports_direct_dependency_found_in_package_lockfile() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    write_package_lock(
        dir.path(),
        r#"{
            "name": "test-project",
            "version": "1.0.0",
            "lockfileVersion": 3,
            "packages": {
                "": {
                    "name": "test-project",
                    "version": "1.0.0",
                    "dependencies": {
                        "pkg-a": "^1.0.0"
                    }
                },
                "node_modules/pkg-a": {
                    "version": "1.0.0"
                }
            }
        }"#,
    );

    let output = run_pharos(&["trace", "pkg-a@1.0.0", "--path", path]);

    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Found pkg-a@1.0.0"));
    assert!(stdout.contains("pkg-a@1.0.0 (is a direct dependency)"));
}

const PKG_B_VULN: &str = r#"{
  "id": "GHSA-test-pkgb",
  "summary": "Prototype pollution in pkg-b",
  "aliases": ["CVE-2026-0001"],
  "database_specific": { "severity": "HIGH" },
  "affected": [{
    "package": { "ecosystem": "npm", "name": "pkg-b" },
    "ranges": [{ "type": "SEMVER", "events": [{ "introduced": "0" }, { "fixed": "2.1.0" }] }]
  }]
}"#;

/// Fake OSV API: reports `pkg-b@2.0.0` as vulnerable when `vulnerable` is true and
/// records every request body it receives.
fn spawn_fake_osv(vulnerable: bool) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let requests = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let recorded = requests.clone();

    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let request = read_http_request(&mut stream);
            recorded.lock().unwrap().push(request.clone());
            let (request_line, body) = request.split_once("\r\n\r\n").unwrap_or((&request, ""));

            let response_body = if request_line.starts_with("POST /v1/querybatch") {
                let parsed: serde_json::Value = serde_json::from_str(body).unwrap();
                let results: Vec<_> = parsed["queries"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|query| {
                        if vulnerable
                            && query["package"]["name"] == "pkg-b"
                            && query["version"] == "2.0.0"
                        {
                            json!({ "vulns": [{ "id": "GHSA-test-pkgb", "modified": "2026-01-01T00:00:00Z" }] })
                        } else {
                            json!({})
                        }
                    })
                    .collect();
                json!({ "results": results }).to_string()
            } else {
                PKG_B_VULN.to_string()
            };
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response_body.len(),
                response_body
            );
            let _ = stream.write_all(response.as_bytes());
        }
    });

    (address, requests)
}

fn read_http_request(stream: &mut std::net::TcpStream) -> String {
    let mut buffer = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        let read = stream.read(&mut chunk).unwrap_or(0);
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
        let text = String::from_utf8_lossy(&buffer);
        if let Some(header_end) = text.find("\r\n\r\n") {
            let content_length = text[..header_end]
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().ok())?
                })
                .unwrap_or(0);
            if buffer.len() >= header_end + 4 + content_length {
                break;
            }
        }
    }
    String::from_utf8_lossy(&buffer).to_string()
}

fn run_pharos_with_osv(args: &[&str], osv_url: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pharos"))
        .args(args)
        .env("PHAROS_OSV_URL", osv_url)
        .output()
        .expect("failed to run pharos binary")
}

#[test]
fn audit_reports_vulnerable_transitive_dependency_and_exits_with_found_code() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");
    write_package_json(dir.path(), r#"{ "dependencies": { "pkg-a": "^1.0.0" } }"#);
    let (osv_url, _) = spawn_fake_osv(true);

    let output = run_pharos_with_osv(
        &["audit", "--path", path, "--no-registry", "--details"],
        &osv_url,
    );

    assert_eq!(output.status.code(), Some(3));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let table = stdout.find("Severity").expect("table is printed");
    let chain = stdout.find("── Chain 1 ──").expect("chains are printed");
    assert!(table < chain);
    assert!(stdout.contains("pkg-b@2.0.0"));
    assert!(stdout.contains("GHSA-test-pkgb"));
    assert!(stdout.contains("CVE-2026-0001"));
    assert!(stdout.contains("Prototype pollution in pkg-b"));
    assert!(stdout.contains("fixed in 2.1.0"));
    assert!(stdout.contains("pkg-a from dependencies, requested as ^1.0.0"));
}

#[test]
fn audit_reports_findings_as_json() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");
    let (osv_url, _) = spawn_fake_osv(true);

    let output = run_pharos_with_osv(
        &["audit", "--path", path, "--no-registry", "--json"],
        &osv_url,
    );

    assert_eq!(output.status.code(), Some(3));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["schema_version"], 1);
    let finding = &report["findings"][0];
    assert_eq!(finding["package"]["name"], "pkg-b");
    assert_eq!(finding["package"]["version"], "2.0.0");
    assert_eq!(finding["package"]["fixed_range"], ">=2.1.0");
    assert_eq!(finding["vulnerabilities"][0]["id"], "GHSA-test-pkgb");
    assert_eq!(finding["vulnerabilities"][0]["aliases"][0], "CVE-2026-0001");
    assert_eq!(finding["vulnerabilities"][0]["severity"], "HIGH");
    assert_eq!(finding["vulnerabilities"][0]["fixed"], "2.1.0");
    assert_eq!(finding["lockfiles"][0]["status"], "found");
    assert_eq!(
        finding["lockfiles"][0]["chains"][0]["links"][0]["name"],
        "pkg-a"
    );
}

#[test]
fn audit_exits_successfully_when_no_vulnerabilities_are_found() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");
    let (osv_url, _) = spawn_fake_osv(false);

    let output = run_pharos_with_osv(&["audit", "--path", path, "--no-registry"], &osv_url);

    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("No known vulnerabilities found"));
}

#[test]
fn audit_does_not_send_excluded_scopes_to_osv() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    write_yarn_lock(
        dir.path(),
        r#"# THIS IS AN AUTOGENERATED FILE. DO NOT EDIT THIS FILE DIRECTLY.
# yarn lockfile v1


"@internal/ui@^1.0.0":
  version "1.0.0"
  resolved "https://registry.yarnpkg.com/@internal/ui/-/ui-1.0.0.tgz"
  integrity sha512-test

pkg-b@^2.0.0:
  version "2.0.0"
  resolved "https://registry.yarnpkg.com/pkg-b/-/pkg-b-2.0.0.tgz"
  integrity sha512-test
"#,
    );
    let (osv_url, requests) = spawn_fake_osv(false);

    let output = run_pharos_with_osv(
        &["audit", "--path", path, "--exclude-scope", "@internal"],
        &osv_url,
    );

    assert_eq!(output.status.code(), Some(0));
    let requests = requests.lock().unwrap();
    assert!(!requests.is_empty());
    assert!(
        requests
            .iter()
            .all(|request| !request.contains("@internal"))
    );
    assert!(requests.iter().any(|request| request.contains("pkg-b")));
}

#[test]
fn audit_fails_clearly_when_osv_is_unreachable() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");
    let unused_port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();

    let output = run_pharos_with_osv(
        &["audit", "--path", path],
        &format!("http://{}", unused_port),
    );

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("OSV"));
}

#[test]
fn audit_does_not_report_all_clear_when_a_lockfile_cannot_be_parsed() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    write_yarn_lock(dir.path(), "this is not a lockfile");
    let (osv_url, _) = spawn_fake_osv(false);

    let output = run_pharos_with_osv(&["audit", "--path", path], &osv_url);

    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Failed to parse yarn.lock"));
    assert!(!stdout.contains("No known vulnerabilities"));
}

#[test]
fn trace_subcommand_matches_bare_form_without_deprecation_note() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");

    let bare = run_pharos(&["pkg-b@2.0.0", "--path", path, "--no-registry"]);
    let trace = run_pharos(&["trace", "pkg-b@2.0.0", "--path", path, "--no-registry"]);

    assert!(trace.status.success());
    assert_eq!(
        String::from_utf8_lossy(&trace.stdout),
        String::from_utf8_lossy(&bare.stdout)
    );
    assert!(String::from_utf8_lossy(&trace.stdout).contains("Found pkg-b@2.0.0"));
    assert!(!String::from_utf8_lossy(&trace.stderr).contains("deprecated"));
}

#[test]
fn bare_form_prints_deprecation_note_on_stderr_only() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");

    let output = run_pharos(&["pkg-b@2.0.0", "--path", path, "--no-registry", "--json"]);

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("deprecated"));
    assert!(stderr.contains("pharos-cli trace pkg-b@2.0.0"));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["package"]["name"], "pkg-b");
}

#[test]
fn trace_looks_up_the_fixed_version_in_osv() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");
    let (osv_url, _) = spawn_fake_osv(true);

    let output = run_pharos_with_osv(
        &[
            "trace",
            "pkg-b@2.0.0",
            "--path",
            path,
            "--no-registry",
            "--json",
        ],
        &osv_url,
    );

    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["package"]["fixed_range"], ">=2.1.0");
    assert_eq!(report["vulnerabilities"][0]["id"], "GHSA-test-pkgb");
    assert_eq!(report["vulnerabilities"][0]["fixed"], "2.1.0");
}

#[test]
fn trace_prints_osv_advisories_above_the_chains() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");
    let (osv_url, _) = spawn_fake_osv(true);

    let output = run_pharos_with_osv(
        &["trace", "pkg-b@2.0.0", "--path", path, "--no-registry"],
        &osv_url,
    );

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let advisory = stdout.find("GHSA-test-pkgb").expect("advisory is printed");
    let chain = stdout.find("── Chain 1 ──").expect("chain is printed");
    assert!(advisory < chain);
    assert!(stdout.contains("fixed in 2.1.0"));
    assert!(stdout.contains("safe: >=2.1.0"));
}

#[test]
fn progress_spinner_stays_off_when_output_is_not_a_terminal() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");
    let (osv_url, _) = spawn_fake_osv(true);

    let trace = run_pharos_with_osv(
        &["trace", "pkg-b@2.0.0", "--path", path, "--no-registry"],
        &osv_url,
    );
    let audit = run_pharos_with_osv(&["audit", "--path", path, "--no-registry"], &osv_url);

    for output in [trace, audit] {
        assert!(
            output.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn trace_fixed_flag_takes_precedence_over_osv() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");
    let (osv_url, requests) = spawn_fake_osv(true);

    let output = run_pharos_with_osv(
        &[
            "trace",
            "pkg-b@2.0.0",
            "--path",
            path,
            "--no-registry",
            "--json",
            "--fixed",
            "2.5.0",
        ],
        &osv_url,
    );

    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["package"]["fixed_range"], ">=2.5.0");
    assert!(requests.lock().unwrap().is_empty());
}

#[test]
fn trace_no_osv_flag_sends_nothing_to_osv() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");
    let (osv_url, requests) = spawn_fake_osv(true);

    let output = run_pharos_with_osv(
        &[
            "trace",
            "pkg-b@2.0.0",
            "--path",
            path,
            "--no-registry",
            "--json",
            "--no-osv",
        ],
        &osv_url,
    );

    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["package"].get("fixed_range").is_none());
    assert!(report.get("vulnerabilities").is_none());
    assert!(requests.lock().unwrap().is_empty());
}

#[test]
fn trace_still_reports_chains_when_osv_is_unreachable() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");

    let output = run_pharos(&["trace", "pkg-b@2.0.0", "--path", path, "--no-registry"]);

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Found pkg-b@2.0.0"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("OSV lookup failed"));
    assert!(stderr.contains("--fixed"));
}

#[test]
fn trace_notes_when_osv_has_no_advisories() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");
    let (osv_url, _) = spawn_fake_osv(false);

    let output = run_pharos_with_osv(
        &["trace", "pkg-b@2.0.0", "--path", path, "--no-registry"],
        &osv_url,
    );

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Found pkg-b@2.0.0"));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("no known advisories for pkg-b@2.0.0")
    );
}

#[test]
fn audit_prints_a_summary_table_without_chains_by_default() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");
    write_package_json(dir.path(), r#"{ "dependencies": { "pkg-a": "^1.0.0" } }"#);
    let (osv_url, _) = spawn_fake_osv(true);

    let output = run_pharos_with_osv(&["audit", "--path", path, "--no-registry"], &osv_url);

    assert_eq!(output.status.code(), Some(3));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let header = stdout
        .lines()
        .find(|line| line.starts_with("│ Severity"))
        .expect("table header is printed");
    for column in ["Package", "Advisories", "Fix, per owner"] {
        assert!(header.contains(column));
    }
    let row = stdout
        .lines()
        .find(|line| line.contains("pkg-b@2.0.0"))
        .expect("table row is printed");
    assert!(row.contains("HIGH"));
    assert!(row.contains("GHSA-test-pkgb"));
    assert!(row.contains("pkg-a (deps)"));
    assert!(stdout.starts_with("\n┌"));
    assert!(!stdout.contains('\u{1b}'), "no escape codes when piped");
    assert!(stdout.contains("1 vulnerable package · 1 advisory · 1 lockfile"));
    assert!(stdout.contains("--details"));
    assert!(!stdout.contains("── Chain 1 ──"));
    assert!(!stdout.contains("Prototype pollution in pkg-b"));
}

#[test]
fn audit_sends_packages_resolved_through_a_proxy_registry_to_osv() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    write_package_lock(
        dir.path(),
        r#"{
            "name": "test-project",
            "version": "1.0.0",
            "lockfileVersion": 3,
            "packages": {
                "": { "name": "test-project", "version": "1.0.0" },
                "node_modules/public-lib": {
                    "version": "1.0.0",
                    "resolved": "https://registry.npmjs.org/public-lib/-/public-lib-1.0.0.tgz"
                },
                "node_modules/mirrored-lib": {
                    "version": "1.0.0",
                    "resolved": "https://npm.proxy.example.com/mirrored-lib/-/mirrored-lib-1.0.0.tgz"
                }
            }
        }"#,
    );
    let (osv_url, requests) = spawn_fake_osv(false);

    let output = run_pharos_with_osv(&["audit", "--path", path], &osv_url);

    assert_eq!(output.status.code(), Some(0));
    let requests = requests.lock().unwrap();
    assert!(
        requests
            .iter()
            .any(|request| request.contains("public-lib"))
    );
    assert!(
        requests
            .iter()
            .any(|request| request.contains("mirrored-lib"))
    );
    assert!(output.stderr.is_empty());
    assert!(String::from_utf8_lossy(&output.stdout).contains("found in 2 packages"));
}

#[test]
fn audit_does_not_report_all_clear_when_no_packages_were_checked() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    write_package_lock(
        dir.path(),
        r#"{
            "name": "test-project",
            "version": "1.0.0",
            "lockfileVersion": 3,
            "packages": {
                "": { "name": "test-project", "version": "1.0.0" },
                "node_modules/@internal/lib": {
                    "version": "1.0.0",
                    "resolved": "https://registry.npmjs.org/@internal/lib/-/lib-1.0.0.tgz"
                }
            }
        }"#,
    );
    let (osv_url, requests) = spawn_fake_osv(false);

    let output = run_pharos_with_osv(
        &["audit", "--path", path, "--exclude-scope", "@internal"],
        &osv_url,
    );

    assert_eq!(output.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("No known vulnerabilities"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("no packages were checked"));
    assert!(requests.lock().unwrap().is_empty());
}

/// Fake OSV API that answers the first request with a 503 and later ones with an
/// empty result for a single query. Returns its URL and a request counter.
fn spawn_flaky_osv() -> (String, std::sync::Arc<std::sync::Mutex<usize>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let count = std::sync::Arc::new(std::sync::Mutex::new(0));
    let seen = count.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let _ = read_http_request(&mut stream);
            let request_number = {
                let mut seen = seen.lock().unwrap();
                *seen += 1;
                *seen
            };
            let (status, body) = if request_number == 1 {
                ("503 Service Unavailable", "{}")
            } else {
                ("200 OK", r#"{"results":[{}]}"#)
            };
            let response = format!(
                "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                status,
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
        }
    });
    (address, count)
}

#[test]
fn retries_osv_after_a_server_error() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();
    copy_fixture_as_yarn_lock(dir.path(), "simple_chain.lock");
    let (osv_url, count) = spawn_flaky_osv();

    let output = run_pharos_with_osv(
        &["trace", "pkg-b@2.0.0", "--path", path, "--no-registry"],
        &osv_url,
    );

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("no known advisories for pkg-b@2.0.0"));
    assert!(!stderr.contains("OSV lookup failed"));
    assert_eq!(*count.lock().unwrap(), 2);
}
