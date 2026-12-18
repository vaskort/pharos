---
title: Supported lockfiles
---

Lockfile formats Pharos can parse today. {% .lead %}

Pharos currently supports:

- `yarn.lock`
- `package-lock.json` v2
- `package-lock.json` v3

When a directory contains more than one supported lockfile, Pharos checks each one and prints a separate result section.

## Unsupported lockfiles

`pnpm-lock.yaml`, `bun.lock`, `bun.lockb` and `package-lock.json` v1 are not supported yet. When one of the pnpm or bun files is all a scan finds, Pharos says so instead of reporting that there are no lockfiles:

```text
No supported lockfiles found in .: pnpm-lock.yaml is not supported yet (supported: yarn.lock, package-lock.json)
```

`pharos audit` never reports a project as clean when it checked nothing. If no lockfile contains a registry package to check, audit prints a warning and exits with `1`. If a lockfile cannot be parsed and no vulnerabilities were found in the others, audit also exits with `1`. When vulnerabilities were found the exit code is still `3`, so check the output (or `lockfile_errors` in the JSON report) for lockfiles that were not examined.

## Recursive scans

By default, Pharos only checks the target directory.

Use `--recursive` to discover lockfiles in nested projects:

```bash
pharos trace request@2.88.2 --path ~/projects --recursive
```

Lockfile discovery respects `.gitignore`.

## Package ownership

Ownership is inferred from the `package.json` next to each lockfile. Workspace ownership is not resolved yet.
