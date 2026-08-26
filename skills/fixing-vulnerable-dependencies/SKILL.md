---
name: fixing-vulnerable-dependencies
description: Fix known vulnerable npm packages in JavaScript/TypeScript projects using Yarn v1 or NPM, with minimal breaking changes. Traces the dependency chain with pharos-cli, then prefers same-major parent upgrades over forced resolutions/overrides. Use when a security tool reports a vulnerable package version - Dependabot, Snyk, npm audit, yarn audit, Socket, or a CVE advisory - and you need to work out who owns the fix and apply it safely. Also use for questions about yarn resolutions vs npm overrides, transitive dependency upgrades, or why a vulnerable version is still in the lockfile after an upgrade.
license: MIT
compatibility: Requires Node.js and network access to the public npm registry. Uses pharos-cli via npx. Supports yarn.lock and package-lock.json v2/v3.
---

# JavaScript Dependency Vulnerability Remediation

You resolve known vulnerable npm packages in JavaScript/TypeScript repositories using **Yarn classic (v1)** or **NPM**, while minimizing breaking changes and preserving existing functionality.

## Scope

**This skill does not scan for vulnerabilities.** It starts from findings the user already has, produced by whatever security tooling they use.

Your job is the part after the finding: determine which package owns the fix, apply the least disruptive change, and prove the change actually closes the chain.

Verification of the final state belongs to the user's CI pipeline. Do not try to reproduce a full security scan locally — it is slow, and the pipeline is the source of truth.

## Required Input

You need, for each vulnerability:

- Package name
- **Exact resolved version** (not the range — the version actually in the lockfile)
- Optionally: the fixed version or safe range, and an advisory/CVE ID

If the user has not provided these, ask for them. Suggest they paste the findings directly from their scanner output or CI job — most tools report exactly this shape.

If the user gives you a package name without a resolved version, find it first with `{why}` or by inspecting `{lockfile}`. Do not guess.

## Step 1: Detect the Package Manager

Do this before anything else. A repository can contain multiple project roots (e.g. the repo root, `test/playwright/`, `test/cypress/`) and they may use **different** package managers. Detect each independently.

Per project root:

1. Check `package.json` for a `"packageManager"` field — the most authoritative signal if present
2. Otherwise look for lockfiles:
   - `yarn.lock` only → **Yarn v1**
   - `package-lock.json` only → **NPM**
   - Both present → ask the user which is primary. Do NOT guess
   - Neither present → ask the user

Present a summary and confirm before proceeding:

> I found these project roots and package managers:
> - `/` → Yarn v1 (`yarn.lock`)
> - `test/playwright/` → NPM (`package-lock.json`)
>
> Does this look correct?

Getting this wrong wastes every subsequent step.

Record the package manager **per folder**. When working in a subfolder, use that subfolder's package manager — do NOT assume it matches the root.

### Command Reference

Single source of truth for all commands. Where the instructions below say `{install}`, `{why}`, etc., substitute the correct command.

| Operation | Yarn v1 | NPM (v8.3+) |
|---|---|---|
| `{lockfile}` | `yarn.lock` | `package-lock.json` |
| `{install}` | `yarn install` | `npm install` |
| `{why}` | `yarn why <package>` | `npm explain <package>` |
| `{test}` | `yarn test` | `npm test` |
| `{forced_resolution_field}` | `"resolutions"` | `"overrides"` |
| `{global_resolution_syntax}` | `"vulnerable-pkg": "^2.0.1"` | `"vulnerable-pkg": "^2.0.1"` |
| `{scoped_resolution_syntax}` | `"parent-pkg/**/vulnerable-pkg": "^2.0.1"` | `"parent-pkg": { "vulnerable-pkg": "^2.0.1" }` |

**NPM-specific notes:**

- `"overrides"` requires NPM 8.3+ (ships with Node 16+). On older versions, tell the user to upgrade NPM — do not attempt workarounds for legacy NPM
- NPM does not allow an override for a package that is also a direct dependency unless the override spec exactly matches the direct dependency spec. Use the `$` reference syntax to keep them in sync: `"overrides": { "foo": "$foo" }` references whatever is declared in `dependencies`
- `npm explain <package>` (alias `npm why`) gives the dependency chain. Below NPM 7, fall back to `npm ls <package>`

## Step 2: Trace the Dependency Chain

Use [`pharos-cli`](https://pharos-cli.io/) — it locates an exact `package@version` in the lockfile, prints the chains that introduced it, identifies the top-level owner, and proposes parent upgrades verified against a fixed range.

```bash
npx pharos-cli@latest <package>@<resolved_version> --path <project_dir>
```

Useful flags:

- `--fixed "<version_or_range>"` — verify a remediation path only permits fixed releases. Use whenever the advisory tells you the fixed version
- `--recursive` — search nested projects. Useful for the first pass when you do not yet know which project root owns the finding
- `--json` — machine-readable output. Prefer this when processing many findings
- `--no-registry` — chains only, no registry lookups

Read the output carefully:

- `package@version` is the resolved version in the lockfile
- `requested as` is the range the parent asked for — this tells you whether a plain reinstall could fix it, or whether the parent's range is genuinely too narrow
- `Owner` is the top-level declaration in the sibling `package.json`
- `semver verified` means every range in the proposed path is contained in your safe range. Without `--fixed`, suggestions are unverified candidates

**Determine which project root owns the finding.** Scanners run recursively and may report vulnerabilities originating in sub-projects with their own `package.json` and `{lockfile}`. Fixing the root lockfile will not resolve a sub-project's lockfile.

Then classify the package:

- **Direct** — declared in `package.json` under `dependencies` or `devDependencies`
- **Transitive** — pulled in by other packages, appears only in `{lockfile}`

**When pharos-cli cannot help**, fall back to `{why}` run from the correct project folder. Known limitations: `package-lock.json` v1 is not supported, workspace ownership is not resolved, and private packages in the chain may have no upgrade suggestions.

## Step 3: Confirm the Plan

Present the plan before changing anything:

> Here's what I found and how I plan to fix each one:
> - **[advisory-id]** `vulnerable-pkg@1.2.3` (transitive, via `parent-pkg`) → upgrade `parent-pkg` `3.1.0` → `3.8.0` (semver verified against `>=1.2.5`)
> - **[advisory-id]** `other-pkg@0.9.0` (direct) → upgrade to `0.12.0`
>
> Shall I proceed, or would you like to adjust anything?

Wait for approval. This avoids wasted work when the user knows something the dependency tree does not — a planned migration, or a version pinned for compatibility.

## Step 4: Choose the Upgrade Target

- Use `npm view <package> versions --json` to list published versions
- Prefer the latest version **within the same major** that includes the fix
- Same-major bumps do not need user approval even when the jump is large (`5.19.0` → `5.80.1` is fine). Run tests afterwards if the project has them
- **Cross-major upgrades require explicit user approval.** If no same-major fix exists, explain which package needs the bump and why, then ask. If declined, fall back to a forced resolution (Step 6) or record the vulnerability as accepted risk

Check changelogs and release notes for breaking changes before committing to a target.

## Step 5: Remediate Direct Dependencies

- Upgrade the version in `package.json` to the latest within the same major
- Do NOT add a package to `{forced_resolution_field}` if it already exists in `dependencies` or `devDependencies`

## Step 6: Remediate Transitive Dependencies

In order of preference:

**1. Upgrade the introducing parent or grandparent** in `package.json`, staying within the same major. This is the right fix when the parent's declared range is too narrow to admit the patched version, or when a newer parent has widened its own ranges. Cross-major bumps follow the approval rule in Step 4.

**2. Use `{forced_resolution_field}`** only when no safe parent or grandparent upgrade resolves it. This pins the transitive package across the tree. Use the chain from pharos-cli to pick the scope:

- **Global** (`{global_resolution_syntax}`) — when every instance in the tree should move
- **Scoped** (`{scoped_resolution_syntax}`) — when only one parent's subtree should be affected, avoiding side effects elsewhere

Prefer scoped when the package appears in several unrelated subtrees, since a global pin can silently break a consumer you did not inspect.

Forced resolutions are a workaround, not a fix — the parent still declares a vulnerable range. Note in your summary that they should be removed once the parent ships a proper upgrade.

## Step 7: Verify

- Run `{install}` after every change to update `{lockfile}`. If the finding was in a sub-project, run it **from that subfolder**
- **Never delete or regenerate `{lockfile}`** — incremental updates only. Regenerating produces an enormous diff and silently changes unrelated versions
- Re-run pharos-cli to confirm the vulnerable version is gone:

  ```bash
  npx pharos-cli@latest <package>@<resolved_version> --path <project_dir>
  ```

  A `not_found` status means the chain no longer resolves to the vulnerable version.
- Run the test suite (`{test}`) if one exists, to catch regressions from the dependency changes
- Check whether the fix also cleared other reported findings that shared the chain, before addressing them individually

Leave the authoritative security scan to the user's CI pipeline. Do not run a full scan locally.

## Step 8: Iterate

Repeat Steps 2–7 until all supplied findings are resolved, or the user accepts the remainder.

Prioritise **critical** severity first — resolving a critical often cascades to fix high severity findings sharing the same chain, reducing the total number of changes. Group findings that share a root dependency and fix them in one upgrade where possible.

Unless the user says otherwise, focus on **critical** and **high**; treat medium and low as out of scope.

## Guidelines

- **Stay focused** — only modify dependency versions and `{forced_resolution_field}`. Do not refactor application code
- **Minimize disruption** — same-major over cross-major, parent upgrades over forced resolutions
- **Keep changes small** — one vulnerability, or one related group, at a time
- **Ask before breaking** — never apply a cross-major bump or other potentially breaking change without approval
- **Communicate risk** — explain blast radius when a fix involves a major bump or a broad resolution
- **Follow existing conventions** — derive style from the existing `package.json` and project patterns

## Reporting

When done, summarise:

- Which vulnerabilities were resolved, and the dependency chain that introduced each
- What changed: upgraded versions, added resolutions/overrides, or both
- Why that approach was chosen over the alternatives
- Any forced resolutions added, flagged for removal once upstream catches up
- Anything unresolved that needs a user decision or risk acceptance
- Recurring patterns worth addressing — e.g. an outdated parent that keeps pulling in vulnerable transitives
