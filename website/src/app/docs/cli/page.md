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

`audit` sends package names and versions to `api.osv.dev`, never file paths or contents. It exits with `3` when it finds a vulnerable package.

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
