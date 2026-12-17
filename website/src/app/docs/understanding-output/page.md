---
title: Understanding output
---

An audit prints a summary table with one row per vulnerable package. A trace prints the chains behind a row. {% .lead %}

## Audit table

```text
┌──────────┬────────────────────┬─────────────────────┬──────────────────────────────────────────────┐
│ Severity │ Package            │ Advisories          │ Fix, per owner                               │
╞══════════╪════════════════════╪═════════════════════╪══════════════════════════════════════════════╡
│ HIGH     │ body-parser@1.20.3 │ GHSA-27r3-jxmh-p828 │ ↑ express (deps): update to >= 5.0.0 (major) │
│          │ safe: >=1.20.9     │ GHSA-v422-hmwv-36x6 │ ↻ karma (dev): refresh lockfile              │
├──────────┼────────────────────┼─────────────────────┼──────────────────────────────────────────────┤
│ MODERATE │ qs@6.13.0          │ GHSA-4mjr-xmp4-gh2g │ ✗ express (deps): override needed            │
│          │ safe: >=6.16.1     │ GHSA-6pq8-jhm2-2vcw │ ✗ karma (dev): override needed               │
│          │                    │ and 3 more          │                                              │
└──────────┴────────────────────┴─────────────────────┴──────────────────────────────────────────────┘
```

- **Severity** is the highest severity among the package's advisories. Rows are sorted by it.
- **Package** shows the installed version and the range that is safe. It reads `no fix published` when at least one advisory has no fixed version.
- **Advisories** lists the advisory IDs. In a terminal that supports links, each ID opens its OSV.dev page.
- **Fix, per owner** has one line for each `package.json` dependency that brings the package in, with the section it is declared in (`deps`, `dev`, `optional`, `peer`).

The symbol at the start of a fix line tells you what kind of change it is:

| Symbol | Meaning |
| --- | --- |
| `↑` | Updating that dependency pulls in a safe version. `(major)` marks a breaking version step. |
| `↻` | Its version range already allows a safe version, so refreshing the lockfile is enough. |
| `✗` | No release of that dependency fixes it, so an npm `overrides` or Yarn `resolutions` entry is needed. |
| `?` | Pharos could not work out a fix. |

When one owner reaches the package through several chains, the row shows the most invasive fix among them. A lockfile refresh is preferred over an override whenever both would work.

Lists longer than three lines end with `and N more`. Add `--details` to print the full chains under the table, or run `pharos trace <package>@<version>` for one package.

### Malicious packages

A package with a malware advisory (an ID starting with `MAL-`) is ranked `CRITICAL`, shows `malware` instead of a safe range, and its fix reads `✗ remove the package`. There is no version to upgrade to.

### Exit codes

`audit` exits with `3` when it finds a vulnerable package and `1` when it could not check anything. The full list is in the [CLI reference](/docs/cli#exit-codes).

## Chain view

`trace` and `audit --details` print one section per lockfile. Each section starts at the vulnerable package and walks upward toward the top-level dependency.

```text
./package-lock.json
  Found qs@6.13.0

Owner:
  express from dependencies, requested as ^4.18.0

Chain 1
  qs@6.13.0 (requested as 6.13.0)
    -> body-parser@1.20.3 (requested as 1.20.3)
    -> express@4.21.2

Verified remediation:
  body-parser >= 1.20.4
  express >= 5.0.0
  semver verified: express 4.21.2 → 5.0.0
  Change package.json dependencies.express from "^4.18.0" to "^5.0.0"
  Run npm install
```

### Chain entries

Each chain starts at the vulnerable package version and walks upward toward the top-level dependency.

`requested as` is the version or range requested by the parent package. This is often more useful than the resolved version alone, because it shows whether the parent pinned the vulnerable version or allowed a wider range.

### Owner

The owner is inferred from the `package.json` next to the lockfile.

For direct dependencies, the owner is the target package itself when it is declared in `package.json`.

For transitive dependencies, the owner is the top package in the chain when it is declared in `package.json`.

### Remediation

`trace` takes the safe range from OSV.dev, or from `--fixed` if you pass it. Pharos only labels a path `semver verified` when each proposed dependency range is wholly contained in that safe range. This proves the version constraints, but you must still install and test the result.

Without a safe range (`--no-osv`, or no advisory found), Pharos labels registry results as candidates. A candidate excludes the exact installed version but may still permit another affected version.

When no owner upgrade can be verified, Pharos prints an npm `overrides` or Yarn `resolutions` fallback. These instructions are advisory; Pharos never edits project files or runs package-manager commands.
