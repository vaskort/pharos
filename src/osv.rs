use node_semver::Version;
use reqwest::blocking::Client;
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

/// OSV documents a batch limit of roughly 1000 queries per request.
const MAX_BATCH_SIZE: usize = 1000;
/// Upper bound on follow-up pages per audit, so a misbehaving server cannot loop forever.
const MAX_PAGE_ROUNDS: usize = 50;

#[derive(Deserialize)]
struct BatchResponse {
    results: Vec<BatchResult>,
}

#[derive(Deserialize)]
struct BatchResult {
    #[serde(default)]
    vulns: Vec<VulnRef>,
    #[serde(default)]
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct VulnRef {
    id: String,
}

/// Attempts per OSV request, the first try included.
const MAX_ATTEMPTS: usize = 3;
/// Pause before the first retry; it doubles for each retry after that.
const RETRY_DELAY: Duration = Duration::from_millis(500);

/// Why a request failed, split by whether trying again could help.
#[derive(Debug, PartialEq, Eq)]
enum SendError {
    /// Timeouts and 5xx responses: the same request may succeed shortly.
    Transient(String),
    /// Everything else, such as a 4xx response or a refused connection.
    Permanent(String),
}

/// Runs `attempt` until it succeeds, fails permanently, or `MAX_ATTEMPTS` is
/// reached, sleeping `first_delay`, then twice that, and so on between tries.
fn with_retries<T>(
    first_delay: Duration,
    mut attempt: impl FnMut() -> Result<T, SendError>,
) -> Result<T, String> {
    let mut delay = first_delay;
    let mut attempts = 0;
    loop {
        attempts += 1;
        match attempt() {
            Ok(value) => return Ok(value),
            Err(SendError::Permanent(message)) => return Err(message),
            Err(SendError::Transient(message)) if attempts >= MAX_ATTEMPTS => return Err(message),
            Err(SendError::Transient(_)) => {
                std::thread::sleep(delay);
                delay *= 2;
            }
        }
    }
}

/// One query in a `querybatch` request. `page_token` asks for the page after the
/// one that returned it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchQuery {
    pub package: PackageVersion,
    pub page_token: Option<String>,
}

/// One query's answer: the vulnerability IDs on this page and, when OSV has more
/// for the same query, the token that fetches the next page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatchPage {
    pub ids: Vec<String>,
    pub next_page_token: Option<String>,
}

/// Parses an OSV `querybatch` response into one page per query, in the same order
/// as the queries were sent.
pub fn parse_batch_response(json: &str) -> Result<Vec<BatchPage>, String> {
    let response: BatchResponse =
        serde_json::from_str(json).map_err(|err| format!("invalid OSV batch response: {}", err))?;
    Ok(response
        .results
        .into_iter()
        .map(|result| BatchPage {
            ids: result.vulns.into_iter().map(|vuln| vuln.id).collect(),
            next_page_token: result.next_page_token.filter(|token| !token.is_empty()),
        })
        .collect())
}

#[derive(Clone, Debug, Deserialize)]
pub struct Vulnerability {
    pub id: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Timestamp set by OSV when the advisory was retracted.
    #[serde(default)]
    withdrawn: Option<String>,
    #[serde(default)]
    database_specific: Option<DatabaseSpecific>,
    #[serde(default)]
    affected: Vec<Affected>,
}

#[derive(Clone, Debug, Deserialize)]
struct DatabaseSpecific {
    #[serde(default)]
    severity: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct Affected {
    package: AffectedPackage,
    #[serde(default)]
    ranges: Vec<AffectedRange>,
}

#[derive(Clone, Debug, Deserialize)]
struct AffectedPackage {
    ecosystem: String,
    name: String,
}

#[derive(Clone, Debug, Deserialize)]
struct AffectedRange {
    #[serde(rename = "type")]
    range_type: String,
    #[serde(default)]
    events: Vec<RangeEvent>,
}

#[derive(Clone, Debug, Deserialize)]
struct RangeEvent {
    introduced: Option<String>,
    fixed: Option<String>,
}

impl Vulnerability {
    /// A withdrawn advisory was retracted by its source and no longer applies.
    pub fn is_withdrawn(&self) -> bool {
        self.withdrawn.is_some()
    }

    /// `MAL-` records mark the package itself as malware rather than as having a
    /// bug, so the remedy is removal, not an upgrade.
    pub fn is_malicious(&self) -> bool {
        std::iter::once(&self.id)
            .chain(&self.aliases)
            .any(|id| id.starts_with("MAL-"))
    }

    /// Severity label from the source database (e.g. GHSA's `CRITICAL`), if any.
    pub fn severity(&self) -> Option<&str> {
        self.database_specific
            .as_ref()
            .and_then(|specific| specific.severity.as_deref())
    }

    /// Returns the first fixed version of the range that contains `installed`,
    /// or `None` when the version is not affected or no fix is published.
    pub fn fixed_version_for(&self, package: &str, installed: &str) -> Option<String> {
        let installed = Version::parse(installed).ok()?;

        self.affected
            .iter()
            .filter(|affected| {
                affected.package.ecosystem == "npm" && affected.package.name == package
            })
            .flat_map(|affected| &affected.ranges)
            .filter(|range| matches!(range.range_type.as_str(), "SEMVER" | "ECOSYSTEM"))
            .find_map(|range| fixed_in_range(&range.events, &installed))
    }
}

/// Walks `introduced`/`fixed` event pairs and returns the fix for the interval
/// containing `installed`.
fn fixed_in_range(events: &[RangeEvent], installed: &Version) -> Option<String> {
    let mut introduced: Option<Version> = None;

    for event in events {
        if let Some(version) = &event.introduced {
            introduced = match version.as_str() {
                "0" => Version::parse("0.0.0").ok(),
                version => Version::parse(version).ok(),
            };
        }
        if let (Some(start), Some(fixed)) = (&introduced, &event.fixed) {
            let fixed_version = Version::parse(fixed).ok()?;
            if installed >= start && installed < &fixed_version {
                return Some(fixed.clone());
            }
            introduced = None;
        }
    }

    None
}

pub fn parse_vulnerability(json: &str) -> Result<Vulnerability, String> {
    serde_json::from_str(json).map_err(|err| format!("invalid OSV vulnerability: {}", err))
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PackageVersion {
    pub name: String,
    pub version: String,
}

#[derive(Clone, Debug)]
pub struct Finding {
    pub package: PackageVersion,
    pub vulnerability: Vulnerability,
    pub fixed: Option<String>,
}

pub trait OsvFetcher {
    fn query_batch(&self, queries: &[BatchQuery]) -> Result<Vec<BatchPage>, String>;
    fn fetch_vulnerability(&self, id: &str) -> Result<Vulnerability, String>;
}

/// Looks up every unique package version and returns one finding per
/// (package version, vulnerability) pair, sorted by package then vulnerability ID.
pub fn find_vulnerabilities_with<F: OsvFetcher>(
    fetcher: &F,
    packages: &[PackageVersion],
) -> Result<Vec<Finding>, String> {
    let mut pending: Vec<BatchQuery> = packages
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|package| BatchQuery {
            package,
            page_token: None,
        })
        .collect();

    // A set, because OSV may repeat an ID across the pages of one query.
    let mut matches: BTreeSet<(PackageVersion, String)> = BTreeSet::new();
    let mut rounds = 0;
    while !pending.is_empty() {
        rounds += 1;
        if rounds > MAX_PAGE_ROUNDS {
            return Err(format!(
                "OSV kept returning more pages after {} rounds",
                MAX_PAGE_ROUNDS
            ));
        }

        // Only queries that came back with a token are asked again.
        let mut next_round = Vec::new();
        for chunk in pending.chunks(MAX_BATCH_SIZE) {
            let pages = fetcher.query_batch(chunk)?;
            if pages.len() != chunk.len() {
                return Err(format!(
                    "OSV returned {} results for {} queries",
                    pages.len(),
                    chunk.len()
                ));
            }
            for (query, page) in chunk.iter().zip(pages) {
                matches.extend(page.ids.into_iter().map(|id| (query.package.clone(), id)));
                if let Some(token) = page.next_page_token {
                    next_round.push(BatchQuery {
                        package: query.package.clone(),
                        page_token: Some(token),
                    });
                }
            }
        }
        pending = next_round;
    }

    let mut vulnerabilities: HashMap<String, Vulnerability> = HashMap::new();
    let mut findings = Vec::new();
    for (package, id) in matches {
        let vulnerability = match vulnerabilities.get(&id) {
            Some(vulnerability) => vulnerability.clone(),
            None => {
                let vulnerability = fetcher.fetch_vulnerability(&id)?;
                vulnerabilities.insert(id, vulnerability.clone());
                vulnerability
            }
        };
        if vulnerability.is_withdrawn() {
            continue;
        }
        let fixed = vulnerability.fixed_version_for(&package.name, &package.version);
        findings.push(Finding {
            package,
            vulnerability,
            fixed,
        });
    }

    findings
        .sort_by(|a, b| (&a.package, &a.vulnerability.id).cmp(&(&b.package, &b.vulnerability.id)));
    Ok(findings)
}

pub struct OsvClient {
    client: Client,
    base_url: String,
}

impl OsvClient {
    pub fn new() -> Result<Self, String> {
        let client = Client::builder()
            .user_agent(format!("pharos-cli/{}", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|err| format!("failed to create OSV client: {}", err))?;
        let base_url = std::env::var("PHAROS_OSV_URL")
            .unwrap_or_else(|_| "https://api.osv.dev".to_string())
            .trim_end_matches('/')
            .to_string();
        Ok(Self { client, base_url })
    }

    fn send(&self, request: reqwest::blocking::RequestBuilder) -> Result<String, String> {
        with_retries(RETRY_DELAY, || {
            // A builder is consumed by `send`, so each attempt needs its own copy.
            let request = request.try_clone().ok_or_else(|| {
                SendError::Permanent("OSV request could not be repeated".to_string())
            })?;
            Self::send_once(request)
        })
    }

    fn send_once(request: reqwest::blocking::RequestBuilder) -> Result<String, SendError> {
        let response = request.send().map_err(|err| {
            let message = format!("OSV request failed: {}", err);
            if err.is_timeout() {
                SendError::Transient(message)
            } else {
                SendError::Permanent(message)
            }
        })?;
        let response = response.error_for_status().map_err(|err| {
            let message = format!("OSV returned an error: {}", err);
            if err.status().is_some_and(|status| status.is_server_error()) {
                SendError::Transient(message)
            } else {
                SendError::Permanent(message)
            }
        })?;
        response
            .text()
            .map_err(|err| SendError::Permanent(format!("failed to read OSV response: {}", err)))
    }
}

impl OsvFetcher for OsvClient {
    fn query_batch(&self, queries: &[BatchQuery]) -> Result<Vec<BatchPage>, String> {
        let queries: Vec<_> = queries
            .iter()
            .map(|query| {
                let mut body = json!({
                    "package": { "name": query.package.name, "ecosystem": "npm" },
                    "version": query.package.version,
                });
                if let Some(token) = &query.page_token {
                    body["page_token"] = json!(token);
                }
                body
            })
            .collect();
        let url = format!("{}/v1/querybatch", self.base_url);
        let body = self.send(self.client.post(url).json(&json!({ "queries": queries })))?;
        parse_batch_response(&body)
    }

    fn fetch_vulnerability(&self, id: &str) -> Result<Vulnerability, String> {
        let url = format!("{}/v1/vulns/{}", self.base_url, id);
        let body = self.send(self.client.get(url))?;
        parse_vulnerability(&body)
    }
}

#[cfg(test)]
#[path = "osv_tests.rs"]
mod tests;
