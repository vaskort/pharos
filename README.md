# Pharos 🏛️

**Deterministic dependency remediation for developers and AI coding agents.**

[![CI](https://github.com/vaskort/pharos/actions/workflows/ci.yml/badge.svg)](https://github.com/vaskort/pharos/actions/workflows/ci.yml)
[![npm](https://img.shields.io/npm/v/pharos-cli.svg)](https://www.npmjs.com/package/pharos-cli)
[![Docs](https://img.shields.io/badge/docs-pharos-00846a.svg)](https://pharos-cli.io/)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

![Pharos tracing a vulnerable qs version back to the packages that own the fix](https://raw.githubusercontent.com/vaskort/pharos/main/.github/pharos-demo.gif)

Pharos explains why a known vulnerable JavaScript package version is present in your lockfile.

Give Pharos an exact `package@version` from `yarn audit`, `npm audit`, Dependabot, Snyk, a CVE report, or the vulnerability scanner you already use. It scans your `yarn.lock` or `package-lock.json`, traces the dependency chain that introduced that version, and suggests candidate parent package upgrades.

Pharos is not a vulnerability scanner. It is a lockfile explanation tool for the moment after you already know which package version you need to investigate.

Documentation: https://pharos-cli.io/

## What It Does

- Finds an exact package version in supported JavaScript lockfiles
- Shows the chain of packages that brought that version into the project
- Prints both resolved versions and the parent-requested version ranges
- Suggests candidate parent upgrades using public npm registry metadata
- Verifies remediation paths against an exact fixed version or safe semver range
- Prints exact manifest or override instructions without modifying project files
- Scans one project or multiple nested projects with `--recursive`

## When To Use It

Use Pharos when a security tool tells you a specific package version is vulnerable and you need to understand who owns the fix.

```bash
# Dependabot, yarn audit, or npm audit reports request@2.88.2
npx pharos-cli@latest trace request@2.88.2 --path ./my-app
```

The output answers:

- Is this exact version in the lockfile?
- Which parent package requested it?
- Was it requested exactly, or did a wider range resolve to it?
- Which top-level dependency chain owns the vulnerable package?
- Is there a candidate parent upgrade that requests a newer version?

## Why Not yarn audit / npm audit?

Use `yarn audit` or `npm audit` to find vulnerabilities. Use Pharos to explain one known vulnerable `package@version`.

| Tool | Primary job |
| --- | --- |
| `yarn audit` / `npm audit` | Find known vulnerabilities, advisories, severities, and CI audit status |
| Pharos | Explain why a specific vulnerable version is in a lockfile and which parent package may need to change |

Pharos does not maintain a vulnerability database, assign severities, or replace audit tooling. It starts from the vulnerable version those tools report and focuses on dependency ownership and remediation paths.

## Install

Run without installing:

```bash
npx pharos-cli@latest trace <package>@<version>
```

Or install globally:

```bash
npm install -g pharos-cli
pharos trace <package>@<version>
```

## Usage

Pharos has two commands:

- `pharos trace <package>@<version>` explains one vulnerable package: where it comes from, who owns it and what to change.
- `pharos audit` scans every lockfile for known vulnerabilities and summarises them in a table.

### Trace

```bash
# Check current directory for yarn.lock or package-lock.json
pharos trace minimist@1.2.5

# Check a specific project
pharos trace qs@6.13.0 --path ./my-app

# Search nested projects recursively
pharos trace semver@7.0.0 --path ~/projects --recursive

# Print machine-readable output for CI or downstream tooling
pharos trace qs@6.13.0 --path ./my-app --json

# Verify against a fixed version you already know, without asking OSV.dev
pharos trace qs@6.13.0 --fixed ">=6.14.0 <7"

# Trace chains without contacting the npm registry
pharos trace qs@6.13.0 --no-registry
```

`trace` asks [OSV.dev](https://osv.dev) for the advisories affecting the package version and uses the version that fixes all of them to verify which parent upgrade pulls in a safe release. If OSV.dev is unreachable or lists no advisory, Pharos still prints the chains and labels its advice as a candidate.

Options:

- `-p, --path <PATH>` - Directory to search (default: current directory)
- `-r, --recursive` - Search subdirectories for additional lockfiles
- `--json` - Print machine-readable JSON instead of human-readable text
- `--fixed <VERSION_OR_RANGE>` - Verify remediation against a minimum fixed version or complete safe range (skips the OSV.dev lookup)
- `--no-osv` - Do not ask OSV.dev for the package's advisories and fixed version
- `--no-registry` - Skip registry lookups and print dependency chains only

The older form without `trace` (`pharos qs@6.13.0`) still works but is deprecated and prints a note on stderr.

### Audit

`pharos audit` needs no package argument. It reads every lockfile, asks [OSV.dev](https://osv.dev) (which includes the GitHub Advisory Database used by `npm audit` and Dependabot) which installed versions are vulnerable, then traces each hit and recommends the smallest upgrade that pulls in a fixed release. When a package has several advisories, the safe range covers all of them.

```bash
pharos audit --path ./my-app
pharos audit --details                    # add advisories, chains and steps per finding
pharos audit --json                       # machine-readable findings
pharos audit --exclude-scope @mycompany   # keep private package names private
```

The default output is one row per vulnerable package version, most severe first:

```text
┌──────────┬──────────────────┬─────────────────────┬──────────────────────────────────────────────┐
│ Severity │ Package          │ Advisories          │ Fix, per owner                               │
╞══════════╪══════════════════╪═════════════════════╪══════════════════════════════════════════════╡
│ CRITICAL │ minimist@1.2.5   │ GHSA-xvch-5gv4-984h │ ↑ mkdirp (deps): update to >= 0.5.6          │
│          │ safe: >=1.2.6    │                     │                                              │
├──────────┼──────────────────┼─────────────────────┼──────────────────────────────────────────────┤
│ HIGH     │ qs@6.13.0        │ GHSA-aaaa-bbbb-cccc │ ↑ express (deps): update to >= 5.0.1 (major) │
│          │ safe: >=6.14.1   │ GHSA-dddd-eeee-ffff │ ↻ karma (dev): refresh lockfile              │
│          │                  │                     │ ✗ supertest (dev): override needed           │
├──────────┼──────────────────┼─────────────────────┼──────────────────────────────────────────────┤
│ MODERATE │ foo@1.0.0        │ GHSA-gggg-hhhh-iiii │ ? not in package.json: no fix found          │
│          │ no fix published │                     │                                              │
└──────────┴──────────────────┴─────────────────────┴──────────────────────────────────────────────┘

↑ an owner update pulls in the fix · ↻ a lockfile refresh is enough · ✗ needs an override
3 vulnerable packages · 4 advisories · 2 lockfiles
Run `pharos-cli trace <pkg>@<version>` for chains, or re-run with --details.
```

- **Package** shows the installed version and the range that is safe (`no fix published` if there is none).
- **Advisories** lists up to three IDs. In a terminal that supports links, each ID opens its OSV.dev page.
- **Fix, per owner** has one line for each `package.json` dependency that brings the package in:
  - `↑` updating that dependency pulls in a safe version; `(major)` marks a breaking version step
  - `↻` its version range already allows a safe version, so refreshing the lockfile is enough
  - `✗` no release of that dependency fixes it, so an override or resolution is needed
  - `?` Pharos could not work out a fix

Long lists end with `and N more`; use `--details` or `pharos trace` for the full picture. The table fits itself to the terminal width.

It accepts `--path`, `--recursive`, `--json` and `--no-registry`, plus:

- `--details` - Also print every finding's advisories, dependency chains and remediation steps
- `--exclude-scope <SCOPE>` - Do not send packages from this npm scope to OSV.dev (repeatable)

#### What is sent

`audit` and `trace` send package names and versions to `api.osv.dev`, and nothing else: never file paths, repository names or file contents.

`audit` leaves out:

- packages from `file:`, `link:`, `workspace:`, git and tarball sources
- scopes passed with `--exclude-scope`

Every other package is sent, whichever registry the lockfile resolves it from. A company feed that proxies npm serves public packages under their usual names, so Pharos cannot tell them apart from private ones by URL. If your private packages live in a scope, pass `--exclude-scope @yourscope` to keep their names off OSV.dev. For `trace`, pass `--no-osv` or `--fixed` to send nothing.

If nothing is left to check, `audit` prints a warning and exits with `1`; it does not report a clean result.

#### Coverage

- Advisories come from [OSV.dev](https://osv.dev), which includes the GitHub Advisory Database, the same source `npm audit` and Dependabot use. Results should broadly match those tools.
- Advisories that exist only in a commercial database (for example Snyk-only entries) or in a private feed are not covered.
- A new CVE can take hours to days to appear in OSV.dev.
- Withdrawn advisories are ignored.
- Malicious-package records (`MAL-`) are reported as "remove the package", since upgrading malware is not a fix.
- Requests are retried on timeouts and server errors, and paged results are followed, so a slow or busy OSV.dev does not silently drop advisories.

### Exit codes

| Code | Meaning |
|------|---------|
| `0` | Success; for `audit`, no known vulnerabilities |
| `1` | Invalid input, OSV.dev unreachable, or (for `audit`) a lockfile could not be parsed or no package was left to check |
| `2` | Usage error or no lockfiles found |
| `3` | `audit` found at least one vulnerable package |

## Agent Skill

Pharos ships an [Agent Skill](https://agentskills.io) that teaches AI coding agents the full remediation workflow around the CLI — package manager detection, chain tracing, choosing between a parent upgrade and a forced `resolutions`/`overrides` entry, and verifying the fix.

```bash
npx skills add vaskort/pharos
```

Works with Claude Code, GitHub Copilot, Cursor, Gemini CLI, OpenCode, and other agents supporting the open Agent Skills format.

The skill is scanner agnostic — bring findings from Dependabot, Snyk, `npm audit`, `yarn audit`, or any CVE advisory. Source lives in [`skills/fixing-vulnerable-dependencies/`](skills/fixing-vulnerable-dependencies/SKILL.md).

## Supported Lockfiles

- `yarn.lock`
- `package-lock.json` v2/v3

When a directory contains more than one supported lockfile, Pharos checks each one and prints a separate result section per file.

## Example Output

```text
════════════════════════════════════════════════════════════
📁 ./package-lock.json
════════════════════════════════════════════════════════════
  ✓ Found qs@6.13.0

 Owner:
  express from dependencies, requested as ^4.18.0

  ── Chain 1 ──
  qs@6.13.0 (requested as 6.13.0)
    -> body-parser@1.20.3 (requested as 1.20.3)
    -> express@4.21.2

 Verified remediation:
  body-parser >= 1.20.4
  express >= 5.0.0
  → semver verified: express 4.21.2 → 5.0.0
    Change package.json dependencies.express from "^4.18.0" to "^5.0.0"
    Run npm install
```

In each chain:

- `package@version` is the resolved package version in the lockfile
- `requested as` is the version range requested by the parent package
- `Owner` is the top-level package declaration from the sibling `package.json`, when available
- `semver verified` means every dependency range in the proposed path is contained in the supplied safe range
- Without `--fixed`, registry suggestions are labeled as unverified candidates

## JSON Output

Use `--json` when another tool needs to consume Pharos output.

```json
{
  "schema_version": 1,
  "package": {
    "name": "pkg-a",
    "version": "1.0.0",
    "fixed_range": ">=1.0.1"
  },
  "lockfiles": [
    {
      "path": "./yarn.lock",
      "lockfile_type": "yarn",
      "status": "found",
      "chains": [
        {
          "target_locator": "pkg-a@1.0.0",
          "links": [],
          "owner": {
            "name": "pkg-a",
            "dependency_type": "dependencies",
            "requested_as": "1.0.0"
          },
          "fix_path": [{
            "package": "pkg-a",
            "minimum_version": "1.0.1"
          }],
          "recommended": {
            "package": "pkg-a",
            "minimum_version": "1.0.1"
          },
          "remediation": {
            "status": "semver_verified",
            "primary_action": {
              "kind": "direct_update",
              "verification": "semver_verified",
              "package": "pkg-a",
              "current_version": "1.0.0",
              "target_version": "1.0.1",
              "manifest_section": "dependencies",
              "requested_as": "1.0.1",
              "instructions": [
                "Change package.json dependencies.pkg-a from \"1.0.0\" to \"1.0.1\"",
                "Run yarn install",
                "Rerun pharos trace pkg-a@1.0.0 --fixed '1.0.1'"
              ]
            },
            "alternatives": []
          },
          "warnings": []
        }
      ]
    }
  ]
}
```

`status` is one of `found`, `not_found`, or `error`. Parse errors include an `error` string on the lockfile object.
When a sibling `package.json` exists, `owner` identifies the top-level declaration that owns the chain. If the chain root is not declared there, `owner` is `null`.

## Limitations

- npm `package-lock.json` v1 parsing is not supported yet
- Package ownership is inferred from a `package.json` in the same directory as the lockfile; workspace ownership is not resolved yet
- Fix suggestions rely on the public npm registry; private packages in the chain may not have upgrade recommendations
- `audit` relies on OSV.dev being reachable and only reports publicly known advisories
- Candidate upgrades are suggestions based on package metadata; review and test the resulting dependency changes in your project
- `semver_verified` proves range containment, not application compatibility or a successful install

## License

MIT
