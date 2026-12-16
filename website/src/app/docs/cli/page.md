---
title: CLI reference
---

Command syntax and options for the Pharos CLI. {% .lead %}

## Commands

```bash
pharos trace <package>@<version> [options]
pharos audit [options]
```

`trace` explains one vulnerable package version: where it comes from, who owns it and what to change. The package spec must include an exact version.

`audit` reads every lockfile, asks [OSV.dev](https://osv.dev) which installed versions are vulnerable, and prints one table row per vulnerable package version.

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

Each line under **Fix, per owner** is one `package.json` dependency that brings the package in: `↑` updating it pulls in a safe version (`(major)` marks a breaking version step), `↻` a lockfile refresh is enough, `✗` no release of it fixes the problem so an override is needed, and `?` no fix was found. Advisory IDs are clickable in terminals that support links. Long lists end with `and N more`.

The older form without `trace` (`pharos qs@6.13.0`) still works but is deprecated.

## Shared options

| Option | Description |
| --- | --- |
| `-p, --path <PATH>` | Directory to search. Defaults to the current directory. |
| `-r, --recursive` | Search subdirectories for additional lockfiles. |
| `--json` | Print a machine-readable JSON report instead of human-readable text. |
| `--no-registry` | Skip npm registry requests and print dependency chains only. |

## Trace options

| Option | Description |
| --- | --- |
| `--fixed <VERSION_OR_RANGE>` | Verify remediation against a minimum fixed version or complete safe range. Skips the OSV.dev lookup. |
| `--no-osv` | Do not ask OSV.dev for the package's advisories and fixed version. |

Without `--fixed` or `--no-osv`, `trace` sends the package name and version to `api.osv.dev` to find the version that fixes every known advisory, then uses it to verify parent upgrades. If the lookup fails or finds nothing, the chains are still printed and the advice is labelled as a candidate.

## Audit options

| Option | Description |
| --- | --- |
| `--details` | Also print every finding's advisories, dependency chains and remediation steps below the table. |
| `--exclude-scope <SCOPE>` | Do not send packages from this npm scope to OSV.dev. Repeatable. |

## What is sent to OSV.dev

`audit` and `trace` send package names and versions to `api.osv.dev`, and nothing else: never file paths, repository names or file contents.

`audit` leaves out:

- packages from `file:`, `link:`, `workspace:`, git and tarball sources
- scopes passed with `--exclude-scope`

Every other package is sent, whichever registry the lockfile resolves it from. A company feed that proxies npm serves public packages under their usual names, so Pharos cannot tell them apart from private ones by URL. If your private packages live in a scope, pass `--exclude-scope @yourscope` to keep their names off OSV.dev. For `trace`, pass `--no-osv` or `--fixed` to send nothing.

## Audit coverage

- Advisories come from [OSV.dev](https://osv.dev), which includes the GitHub Advisory Database, the same source `npm audit` and Dependabot use. Results should broadly match those tools.
- Advisories that exist only in a commercial database or a private feed are not covered.
- A new CVE can take hours to days to appear in OSV.dev.
- Withdrawn advisories are ignored.
- Malicious-package records (`MAL-`) are shown as `remove the package` and ranked as critical, since upgrading malware is not a fix.
- Requests are retried on timeouts and server errors, and paged results are followed, so a slow or busy OSV.dev does not silently drop advisories.

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Success; for `audit`, no known vulnerabilities. |
| `1` | Invalid input, OSV.dev unreachable, or for `audit` a lockfile could not be parsed or no package was left to check. |
| `2` | Usage error or no supported lockfile found. If only a `pnpm-lock.yaml` or bun lockfile is there, the message says so. |
| `3` | `audit` found at least one vulnerable package. |

## Examples

Check the current directory:

```bash
pharos trace minimist@1.2.5
```

Check a specific project:

```bash
pharos trace qs@6.13.0 --path ./my-app
```

Search nested projects:

```bash
pharos trace semver@7.0.0 --path ~/projects --recursive
```

Emit JSON:

```bash
pharos trace qs@6.13.0 --path ./my-app --json
```

Verify every proposed dependency range excludes the vulnerable release:

```bash
pharos trace qs@6.13.0 --fixed ">=6.14.0 <7"
```

An exact value such as `--fixed 6.14.0` is normalized to `>=6.14.0`.

Trace chains without registry remediation:

```bash
pharos trace qs@6.13.0 --no-registry
```

Summarise every known vulnerability in a project:

```bash
pharos audit --path ./my-app
```

Add the chains and remediation steps for each finding:

```bash
pharos audit --path ./my-app --details
```
