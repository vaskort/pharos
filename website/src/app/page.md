---
title: Getting started
---

Pharos finds the vulnerable packages in your JavaScript lockfile, explains why each one is there, and shows which of your own dependencies owns the fix. {% .lead %}

{% quick-links %}

{% quick-link title="Understanding output" icon="presets" href="/docs/understanding-output" description="Read chains, owners, fix paths, and recommendations." /%}

{% quick-link title="JSON reports" icon="plugins" href="/docs/ci-json" description="Wire Pharos into CI with the structured `--json` output." /%}

{% quick-link title="CLI reference" icon="theming" href="/docs/cli" description="Every flag and example in one place." /%}

{% quick-link title="Supported lockfiles" icon="installation" href="/docs/lockfiles" description="What Pharos can parse today." /%}

{% /quick-links %}

Run `pharos audit` to find the vulnerable packages in a project, or hand `pharos trace` an exact `package@version` reported by Dependabot, Snyk, `npm audit`, `yarn audit`, or a CVE. Either way, Pharos walks the lockfile, traces every chain, and tells you which top-level dependency owns the fix.

---

## Run without installing

```bash
npx pharos-cli@latest audit --path ./my-app
```

## Install globally

```bash
npm install -g pharos-cli
pharos audit --path ./my-app
```

## Audit a project

`audit` checks every package in the lockfile against [OSV.dev](https://osv.dev) and prints one row per vulnerable package version, most severe first:

```text
┌──────────┬────────────────────┬─────────────────────┬──────────────────────────────────────────────┐
│ Severity │ Package            │ Advisories          │ Fix, per owner                               │
╞══════════╪════════════════════╪═════════════════════╪══════════════════════════════════════════════╡
│ HIGH     │ body-parser@1.20.3 │ GHSA-27r3-jxmh-p828 │ ↑ express (deps): update to >= 5.0.0 (major) │
│          │ safe: >=1.20.9     │ GHSA-v422-hmwv-36x6 │ ↻ karma (dev): refresh lockfile              │
├──────────┼────────────────────┼─────────────────────┼──────────────────────────────────────────────┤
│ MODERATE │ qs@6.13.0          │ GHSA-4mjr-xmp4-gh2g │ ✗ express (deps): override needed            │
│          │ safe: >=6.16.1     │ GHSA-6pq8-jhm2-2vcw │ ✗ karma (dev): override needed               │
└──────────┴────────────────────┴─────────────────────┴──────────────────────────────────────────────┘
```

The last column is the point: for each of your own dependencies that brings the package in, it says whether to update it (`↑`), refresh the lockfile (`↻`), or add an override (`✗`). See [Understanding output](/docs/understanding-output) for the details.

`audit` exits with `3` when it finds a vulnerable package, so a CI step can fail on it. Package names and versions are sent to OSV.dev; use `--exclude-scope @mycompany` to keep a private scope out of the request. Private packages without a scope are still sent.

## Trace one package

Use `trace` when you already know the vulnerable version, from `audit` or from another scanner. The package argument must include an exact version:

```bash
pharos trace qs@6.13.0 --path ./my-app
```

Trace prints every chain that pulls the package in, and looks up the fixed version on OSV.dev so the suggested upgrade is checked against it.

## Choose a project

By default, Pharos scans the current directory. Pass `--path` to scan another project:

```bash
pharos audit --path ./apps/web
```

Use `--recursive` to scan every lockfile under a folder:

```bash
pharos audit --path ~/projects --recursive
```

## What to do next

After Pharos finds a chain, read the owner and fix path in the output. The owner is the top-level dependency declaration in the sibling `package.json` that likely needs to change.

{% callout title="Where the advisories come from" %}
Pharos doesn't maintain its own advisory database. `pharos audit` asks [OSV.dev](https://osv.dev), which includes the GitHub Advisory Database used by `npm audit` and Dependabot. You can also take a `package@version` from any scanner and hand it to `pharos trace`.
{% /callout %}
