# Pharos - Dependency Vulnerability Analyzer

A Rust CLI that traces vulnerable JavaScript dependencies and suggests upgrade paths.

## Architecture

### Modules

- `src/main.rs` - CLI definitions (`clap`) and dispatch to a command; no analysis or printing
- `src/commands/trace.rs` - `pharos trace`: package spec parsing, optional OSV lookup, then analysis and output for one package
- `src/commands/audit.rs` - `pharos audit`: collect packages, query OSV, analyze each finding, then render and pick the exit code
- `src/analyze.rs` - Shared analysis core (`analyze_lockfile()`, chain ownership, `audit_package()`, `safe_range_for()`) used by both commands
- `src/report.rs` - Report structs shared by analysis, renderers and JSON output
- `src/render/trace_text.rs` - Per-lockfile chain view (trace, and `audit --details`)
- `src/render/audit_text.rs` - Advisory headline and list (`print_advisories()`) plus the per-finding detail view
- `src/render/audit_table.rs` - Audit summary table: `audit_rows()` builds rows, `render_audit_table()` draws them with `comfy-table`, `link_advisories()` adds terminal hyperlinks
- `src/remediation.rs` - Remediation planning (verified vs candidate actions)
- `src/lockfile.rs` - Lockfile discovery and file loading
- `src/manifest.rs` - `package.json` dependency ownership parsing
- `src/search.rs` - Dependency existence checks and chain traversal
- `src/registry.rs` - npm registry fetching and parent package version cache
- `src/osv.rs` - OSV.dev client (`querybatch` + `vulns/{id}`), vulnerability parsing and fixed-version selection behind the `OsvFetcher` trait
- `src/audit.rs` - Chooses which lockfile packages to send to OSV and groups findings per package version
- `src/utils.rs` - Shared helper utilities (e.g. semver range cleaning)
- `src/progress.rs` - `spinner()`: stderr spinner while waiting on OSV.dev and the npm registry; hidden when stderr is not a terminal, clears itself on drop
- `src/*_tests.rs`, `src/*/*_tests.rs` - Module-focused unit tests
- `tests/cli.rs` - CLI integration tests that run the compiled `pharos` binary

### Key Dependencies

- `clap` - CLI argument parsing with derive macros
- `ignore` - Directory walking with `.gitignore` support
- `yarn-lock-parser` - Parsing `yarn.lock` files
- `reqwest` (blocking + json) - npm registry HTTP calls
- `serde` / `serde_json` - Registry response deserialization and JSON parsing support
- `semver` - Version comparison for upgrade recommendations
- `colored` - CLI output styling
- `comfy-table` - Bordered, width-aware audit table
- `indicatif` - Progress spinner

## Implementation Details

### `LockFileType` enum

Represents lockfile types currently detected:
- `Yarn` -> `yarn.lock`
- `Npm` -> `package-lock.json`

Methods:
- `file_name()` - returns canonical filename
- `from_filename()` - maps filename to enum variant

### `find_lockfiles()`

Uses `ignore::WalkBuilder` to walk project paths:
- Respects `.gitignore`
- Controlled by `recursive` flag:
  - `false` -> `max_depth(1)`
  - `true` -> full recursive walk
- Returns `Vec<(LockFileType, PathBuf)>`

### Parsing lockfiles

- `parse_lockfile()` loads lockfile text from disk
- `yarn.lock` is parsed via `yarn_lock_parser::parse_str()`
- `package-lock.json` v2/v3 is parsed via `serde_json`
- `parse_dependency_entries()` converts supported lockfiles into shared `DependencyEntry` values
- npm v1 `package-lock.json` parsing is not supported yet

### Dependency chain search

- `package_exists()` validates that the target package/version exists
- `find_dependency_chains()` walks upward from the vulnerable package to all roots
- Chain entries are represented by `ChainLink { name, version, requested_as }`
- Search operates on shared `DependencyEntry` values rather than parser-specific lockfile structs

### Remediation suggestions

- `find_parent_versions()` fetches/caches npm registry metadata for parent packages in chains
- `show_parent_updates()` computes the smallest non-prerelease parent version that pulls a higher target dependency version
- `package.json` ownership is parsed from the manifest next to each lockfile
- Direct chains are owned by the target package if it is declared in `package.json`
- Transitive chains are owned by the root/top package in the chain if it is declared in `package.json`
- Analysis builds shared report structs that are rendered as either human-readable text or JSON
- Human-readable output prints each lockfile report as soon as it is analyzed and groups chains by `package.json` owner; JSON output collects all lockfiles into one document before printing
- CLI text output prints:
  - all discovered chains
  - a per-chain "Fix path"
  - a "Recommended" parent upgrade
- `--json` prints machine-readable output for CI usage and downstream tooling
- Workspace ownership is not resolved yet; ownership is currently limited to the sibling `package.json`

### Audit

- `pharos audit` collects registry packages from every lockfile graph (`collect_audit_packages()`), skipping `--exclude-scope` scopes, local/git/workspace sources and non-semver versions. The registry host is not checked (a proxy feed serves public packages), so `--exclude-scope` is the only privacy control
- If no package is left to check and no lockfile failed to parse, audit warns on stderr and exits `1` instead of reporting clean
- `no_lockfiles_message()` names an unsupported lockfile (`pnpm-lock.yaml`, `bun.lock`, `bun.lockb`) when that is all a scan found
- `find_vulnerabilities_with()` dedupes packages, batches OSV queries (≤1000), follows `next_page_token` for only the queries that returned one (`BatchQuery` / `BatchPage`, capped at `MAX_PAGE_ROUNDS`), fetches each advisory once and drops withdrawn ones
- `OsvClient::send()` retries timeouts and 5xx responses with doubling backoff (`with_retries()`, `MAX_ATTEMPTS`); 4xx and refused connections fail at once
- `MAL-` advisories (`Vulnerability::is_malicious()`) set `VulnerabilityReport::malicious`; the table shows `remove the package` / `malware` and ranks them as CRITICAL
- `fixed_version_for()` picks the `fixed` event of the range containing the installed version (not the first fix in the record)
- `group_findings()` merges advisories per package version; the safe range is the highest fix, or none if any advisory is unfixed
- Each group reuses `analyze_lockfile()`, so chains, ownership and remediation match `trace`
- Text output is a bordered summary table (`render_audit_table()`), one row per package version sorted by highest severity, sized to the terminal. The `Fix, per owner` cell has one line per `package.json` owner (`OwnerFix`): `↑` update, `↻` lockfile refresh (preferred over an override when available), `✗` override, `?` unknown; an owner with several chains gets the most invasive one. Lists are capped at `MAX_LISTED` lines. Advisory IDs become OSC 8 links to osv.dev only when stdout is a terminal; `--details` appends the per-finding chain view. `--json` is unaffected by `--details`
- `PHAROS_OSV_URL` overrides the OSV endpoint (used by CLI tests' fake server)
- Exit codes: `0` clean, `1` errors (incl. unparsed lockfile in audit), `2` usage/no lockfiles, `3` vulnerabilities found

### Trace

- `pharos trace <pkg>@<version>` is the single-package mode; the bare `pharos <pkg>@<version>` form is deprecated, hidden from `--help`, and prints a note on stderr
- Without `--fixed` or `--no-osv`, trace queries OSV for that one package (`lookup_advisories()`), prints the advisories above the chains and uses `safe_range_for()` as the safe range, so parent upgrades are semver verified
- OSV failures or an empty result print a note on stderr and fall back to candidate remediation; they never fail the command
- JSON adds a top-level `vulnerabilities` array only when advisories were found

### CLI Arguments

- `trace <PACKAGE@VERSION>` subcommand - exact version expected; adds `--fixed <VERSION_OR_RANGE>` and `--no-osv`
- `audit` subcommand - find vulnerabilities via OSV.dev instead of taking a package; adds repeatable `--exclude-scope <SCOPE>` and `--details`
- `--path` / `-p` (optional, default: `.`) - project path to scan
- `--recursive` / `-r` (optional, default: `false`) - recurse into subdirectories
- `--json` (optional, default: `false`) - print machine-readable JSON instead of human-readable text
- `--no-registry` (optional) - skip npm registry lookups and print chains only

### Testing

- Unit tests live in `src/*_tests.rs` and are included from their module with `#[path = "..."]`
- CLI integration tests live in `tests/cli.rs`
- Integration tests use `env!("CARGO_BIN_EXE_pharos")` to run the compiled binary
- Keep integration tests deterministic; prefer direct-dependency and missing-package cases that do not require npm registry access
- Test helpers point `PHAROS_OSV_URL` at a closed local port by default so no test reaches the real OSV API; use `run_pharos_with_osv()` with `spawn_fake_osv()` when a test needs OSV answers

## Current Implementation Status

✅ Find lockfiles with optional recursion  
✅ Parse `yarn.lock` files  
✅ Parse npm `package-lock.json` v2/v3 files  
✅ Validate and parse `name@version` CLI input  
✅ Search lockfiles for exact package/version  
✅ Build and print dependency chains  
✅ Query npm registry and suggest parent upgrade paths  
✅ Unit and CLI integration coverage for core flows  
✅ Internal lockfile entry model for multi-lockfile support  
✅ JSON output mode for CI usage and downstream tooling
✅ Determine direct vs transitive dependency ownership from `package.json` metadata
✅ `pharos audit`: discover vulnerable packages via OSV.dev and trace each one
✅ Separate `trace` and `audit` commands; audit summary table with `--details`
✅ `pharos trace` looks up the fixed version in OSV.dev to verify remediation
⏳ GitHub Action / PR comments built on `pharos audit`  
⏳ `pharos audit --html <FILE>`: self-contained HTML report with expandable rows (all owners and advisories per package), advisory links and severity filtering, built from `audit_rows()` data; planned for after v0.7.0  
⏳ Support npm `package-lock.json` v1 parsing  
⏳ Improve remediation output with proposed new requested ranges when recommending parent upgrades

## Development Notes

- User is learning Rust - provide hints and guidance, avoid full end-to-end solutions unless explicitly requested
- Prefer idiomatic pattern matching (`match`, `if let`)
- Keep modules focused and composable
- Add/adjust tests with behavior changes (`cargo test`)
- Follow a TDD loop for code changes: write the smallest relevant test first, run it and confirm it fails for the expected reason, write the minimal implementation, run the test and confirm it passes, then repeat for the next behavior
- Run `cargo fmt`, `cargo test`, and `cargo clippy --all-targets -- -D warnings` before considering implementation work complete
- For lockfile support work, adapt each lockfile format into shared internal data structures; avoid adding format-specific branching deep inside chain traversal
