# Pharos 🏛️

**Find the vulnerable packages in your lockfile, see which of your own dependencies owns each fix, and fix them with as few overrides as possible.**

[![CI](https://github.com/vaskort/pharos/actions/workflows/ci.yml/badge.svg)](https://github.com/vaskort/pharos/actions/workflows/ci.yml)
[![npm](https://img.shields.io/npm/v/pharos-cli.svg)](https://www.npmjs.com/package/pharos-cli)
[![Docs](https://img.shields.io/badge/docs-pharos-00846a.svg)](https://pharos-cli.io/)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

![Pharos auditing a project, then tracing path-to-regexp back to express and the verified upgrade that fixes it](https://raw.githubusercontent.com/vaskort/pharos/main/.github/pharos-demo.gif)

Pharos reads your `yarn.lock` or `package-lock.json` and answers the questions a security report leaves open:

- **`pharos audit`**: which installed versions have known vulnerabilities, and for each one, which `package.json` dependency to update, whether a lockfile refresh is enough, or whether only an override will do.
- **`pharos trace <package>@<version>`**: why one vulnerable version is in the lockfile, the chain of packages that pulls it in, and the exact change that removes it.

Suggested upgrades are checked against the npm registry, so "update express to 4.22.3" means express 4.22.3 really does pull in a fixed version. Pharos prints instructions and never edits your files.

Documentation: https://pharos-cli.io/

## Why Pharos

Say a scanner flags `body-parser@1.20.3`. Pharos shows that it comes from `express` in production and from `karma` in dev, that updating `express` to 5.0.0 fixes the first but is a major version jump, and that `karma`'s range already allows the fixed version, so refreshing the lockfile takes care of the second.

Pharos works that out for every chain, so you can:

- prefer updating the dependency that owns the problem over forcing a version with `overrides` / `resolutions`
- see when an owner update is a major version jump before you commit to it
- keep overrides for the cases where no owner release fixes the problem

| | `npm audit` / Dependabot | Pharos |
| --- | --- | --- |
| Finds known vulnerabilities | ✅ | ✅ via [OSV.dev](https://osv.dev), which includes the GitHub Advisory Database |
| Shows every chain that pulls a package in | partly | ✅ per lockfile, grouped by `package.json` owner |
| Says which of your dependencies to update | partly | ✅ verified against the npm registry |
| Tells a lockfile refresh from an override | ❌ | ✅ |

## Install

Run without installing:

```bash
npx pharos-cli@latest audit
```

Or install globally:

```bash
npm install -g pharos-cli
pharos audit
```

## Audit a project

```bash
pharos audit                              # current directory
pharos audit --path ./my-app --recursive  # every lockfile under a folder
pharos audit --details                    # add the chains and steps for each finding
pharos audit --json                       # machine-readable findings for CI
pharos audit --exclude-scope @mycompany   # keep private package names off OSV.dev
```

One row per vulnerable package version, most severe first:

```text
┌──────────┬───────────────────────┬─────────────────────┬──────────────────────────────────────────────┐
│ Severity │ Package               │ Advisories          │ Fix, per owner                               │
╞══════════╪═══════════════════════╪═════════════════════╪══════════════════════════════════════════════╡
│ HIGH     │ axios@1.7.9           │ GHSA-35jp-ww65-95wh │ ↑ axios (deps): update to >= 1.20.0          │
│          │ safe: >=1.20.0        │ GHSA-3g43-6gmg-66jw │                                              │
│          │                       │ and 31 more         │                                              │
├──────────┼───────────────────────┼─────────────────────┼──────────────────────────────────────────────┤
│ HIGH     │ body-parser@1.20.3    │ GHSA-27r3-jxmh-p828 │ ↑ express (deps): update to >= 5.0.0 (major) │
│          │ safe: >=1.20.9        │ GHSA-v422-hmwv-36x6 │ ↻ karma (dev): refresh lockfile              │
├──────────┼───────────────────────┼─────────────────────┼──────────────────────────────────────────────┤
│ HIGH     │ path-to-regexp@0.1.12 │ GHSA-37ch-88jc-xwx2 │ ↑ express (deps): update to >= 4.22.3        │
│          │ safe: >=0.1.13        │                     │                                              │
├──────────┼───────────────────────┼─────────────────────┼──────────────────────────────────────────────┤
│ MODERATE │ glob@7.2.3            │ GHSA-c6wh-w8c3-cv3g │ ✗ eslint (dev): override needed              │
│          │ safe: >=14.0.6        │                     │ ✗ karma (dev): override needed               │
├──────────┼───────────────────────┼─────────────────────┼──────────────────────────────────────────────┤
│ MODERATE │ qs@6.13.0             │ GHSA-4mjr-xmp4-gh2g │ ✗ express (deps): override needed            │
│          │ safe: >=6.16.1        │ GHSA-6pq8-jhm2-2vcw │ ✗ karma (dev): override needed               │
│          │                       │ and 3 more          │                                              │
└──────────┴───────────────────────┴─────────────────────┴──────────────────────────────────────────────┘

↑ an owner update pulls in the fix · ↻ a lockfile refresh is enough · ✗ needs an override
5 vulnerable packages · 42 advisories · 1 lockfile
Run `pharos-cli trace <pkg>@<version>` for chains, or re-run with --details.
```

- **Package** shows the installed version and the range that is safe (`no fix published` if there is none).
- **Advisories** lists up to three IDs. In a terminal that supports links, each ID opens its OSV.dev page.
- **Fix, per owner** has one line for each `package.json` dependency that brings the package in:
  - `↑` updating that dependency pulls in a safe version; `(major)` marks a breaking version step
  - `↻` its version range already allows a safe version, so refreshing the lockfile is enough
  - `✗` no release of that dependency fixes it, so an override or resolution is needed
  - `?` Pharos could not work out a fix

Long lists end with `and N more`; use `--details` or `pharos trace` for the full picture. The table fits itself to the terminal width, and a spinner shows progress while Pharos queries OSV.dev and the npm registry.

`audit` exits with `3` when it finds a vulnerable package, so a CI step can fail on it.

## Trace one package

Use `trace` when you already know the vulnerable version, from `audit`, Dependabot, Snyk, `npm audit` or a CVE report.

```bash
pharos trace path-to-regexp@0.1.12
pharos trace qs@6.13.0 --path ./my-app --recursive
pharos trace qs@6.13.0 --json
pharos trace qs@6.13.0 --fixed ">=6.14.0 <7"   # use a fixed version you already know
pharos trace qs@6.13.0 --no-registry           # chains only, no npm registry requests
```

```text
🛡  path-to-regexp@0.1.12 — 1 known vulnerability (safe: >=0.1.13)
  • GHSA-37ch-88jc-xwx2 / CVE-2024-45296 / CVE-2026-4867 / GHSA-9wv6-86v2-598j [HIGH] — fixed in 0.1.13
    path-to-regexp vulnerable to Regular Expression Denial of Service via multiple route parameters

════════════════════════════════════════════════════════════
📁 ./package-lock.json
════════════════════════════════════════════════════════════
  ✓ Found path-to-regexp@0.1.12

 Owner:
  express from dependencies, requested as 4.21.2

  ── Chain 1 ──
  Locator: node_modules/path-to-regexp
  path-to-regexp@0.1.12 (requested as 0.1.12)
    -> express@4.21.2

 Verified remediation:
  express >= 4.22.3
  → semver verified: express 4.21.2 → 4.22.3
    Change package.json dependencies.express from "4.21.2" to "4.22.3"
    Run npm install
    Rerun pharos trace path-to-regexp@0.1.12 --fixed '0.1.13'
```

`trace` asks OSV.dev for the advisories affecting that version and uses the version that fixes all of them to verify each parent upgrade. If OSV.dev is unreachable or lists no advisory, Pharos still prints the chains and labels its advice as a candidate. In each chain:

- `package@version` is the version resolved in the lockfile, and `requested as` is the range its parent asked for
- `Owner` is the declaration in the sibling `package.json` that brings the chain in
- `semver verified` means every range in the proposed path stays inside the safe range

The older form without `trace` (`pharos qs@6.13.0`) still works but is deprecated.

## Options

Shared by both commands:

- `-p, --path <PATH>` - Directory to search (default: current directory)
- `-r, --recursive` - Search subdirectories for additional lockfiles
- `--json` - Print machine-readable JSON instead of human-readable text
- `--no-registry` - Skip npm registry lookups and print dependency chains only

`audit` only:

- `--details` - Also print every finding's advisories, dependency chains and remediation steps
- `--exclude-scope <SCOPE>` - Do not send packages from this npm scope to OSV.dev (repeatable)

`trace` only:

- `--fixed <VERSION_OR_RANGE>` - Verify remediation against a minimum fixed version or complete safe range (skips the OSV.dev lookup)
- `--no-osv` - Do not ask OSV.dev for the package's advisories and fixed version

## Privacy and coverage

### What is sent to OSV.dev

`audit` and `trace` send package names and versions to `api.osv.dev`, and nothing else: never file paths, repository names or file contents.

`audit` leaves out:

- packages from `file:`, `link:`, `workspace:`, git and tarball sources
- scopes passed with `--exclude-scope`

Every other package is sent, whichever registry the lockfile resolves it from. A company feed that proxies npm serves public packages under their usual names, so Pharos cannot tell them apart from private ones by URL. If your private packages live in a scope, pass `--exclude-scope @yourscope` to keep their names off OSV.dev. For `trace`, pass `--no-osv` or `--fixed` to send nothing.

If nothing is left to check, `audit` prints a warning and exits with `1`; it does not report a clean result.

### Coverage

- Advisories come from [OSV.dev](https://osv.dev), which includes the GitHub Advisory Database, the same source `npm audit` and Dependabot use. Results should broadly match those tools.
- Advisories that exist only in a commercial database (for example Snyk-only entries) or in a private feed are not covered.
- A new CVE can take hours to days to appear in OSV.dev.
- Withdrawn advisories are ignored.
- Malicious-package records (`MAL-`) are reported as "remove the package", since upgrading malware is not a fix.
- Requests are retried on timeouts and server errors, and paged results are followed, so a slow or busy OSV.dev does not silently drop advisories.

## Exit codes

| Code | Meaning |
|------|---------|
| `0` | Success; for `audit`, no known vulnerabilities |
| `1` | Invalid input, OSV.dev unreachable, or (for `audit`) a lockfile could not be parsed or no package was left to check |
| `2` | Usage error or no lockfiles found |
| `3` | `audit` found at least one vulnerable package |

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

## Agent Skill

Pharos ships an [Agent Skill](https://agentskills.io) that teaches AI coding agents the full remediation workflow around the CLI — package manager detection, finding vulnerable packages with `pharos audit`, chain tracing, choosing between a parent upgrade and a forced `resolutions`/`overrides` entry, and verifying the fix.

```bash
npx skills add vaskort/pharos
```

Works with Claude Code, GitHub Copilot, Cursor, Gemini CLI, OpenCode, and other agents supporting the open Agent Skills format.

The skill is scanner agnostic — bring findings from Dependabot, Snyk, `npm audit`, `yarn audit`, or any CVE advisory. Source lives in [`skills/fixing-vulnerable-dependencies/`](skills/fixing-vulnerable-dependencies/SKILL.md).

## Supported Lockfiles

- `yarn.lock` (Yarn v1)
- `package-lock.json` v2/v3

When a directory contains more than one supported lockfile, Pharos checks each one. `pnpm-lock.yaml` and bun lockfiles are not supported yet; Pharos says so when that is all it finds.

## Limitations

- npm `package-lock.json` v1, pnpm and bun lockfiles are not supported yet
- Package ownership is inferred from a `package.json` in the same directory as the lockfile; workspace ownership is not resolved yet
- Fix suggestions rely on the public npm registry; private packages in the chain may not have upgrade recommendations
- `audit` only knows advisories published on OSV.dev and needs it to be reachable
- `semver verified` proves range containment, not application compatibility or a successful install; review and test dependency changes

## License

MIT
