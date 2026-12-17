---
title: JSON reports
---

Use `--json` when another tool needs to consume Pharos output. {% .lead %}

```bash
pharos trace qs@6.13.0 --path ./my-app --json
```

The top-level report includes the target package and a list of lockfile results:

```json
{
  "schema_version": 1,
  "package": {
    "name": "qs",
    "version": "6.13.0",
    "fixed_range": ">=6.14.0"
  },
  "lockfiles": [
    {
      "path": "./package-lock.json",
      "lockfile_type": "npm",
      "status": "found",
      "chains": []
    }
  ]
}
```

When `trace` finds advisories on OSV.dev, the report also has a top-level `vulnerabilities` array (`id`, `aliases`, `summary`, `severity`, `fixed`) and `package.fixed_range` is filled from them. The array is omitted when the lookup is skipped with `--fixed` or `--no-osv`, or when nothing is found.

## Audit reports

```bash
pharos audit --path ./my-app --json
```

The audit report has `schema_version`, `source` (`osv.dev`) and a `findings` array. Each finding has the `package`, its `vulnerabilities` and the same `lockfiles` list as a trace report. Lockfiles that could not be parsed are listed in `lockfile_errors`, which is omitted when empty.

A vulnerability carries `"malicious": true` when OSV.dev records the package itself as malware (a `MAL-` advisory). The field is omitted otherwise. Treat it as "remove the package", not "upgrade".

`--details` does not change JSON output. The process exits with `3` when there are findings, so a CI step can fail on the exit code and still keep the report.

## Status values

`status` is one of:

- `found` when the exact package version exists in the lockfile.
- `not_found` when the lockfile was parsed but does not contain that version.
- `error` when the lockfile could not be parsed or analyzed.

Parse errors include an `error` string on the lockfile object.

Each found chain includes a stable target `locator` and a `remediation` object. Remediation `status` is `semver_verified`, `candidate`, or `unavailable`; `primary_action` and `alternatives` contain printable instructions. Existing `fix_path` and `recommended` fields remain available for compatibility.

## CI usage

Pharos is most useful in CI when another step has already identified a vulnerable version. Pass that exact version to Pharos and attach the JSON report to the security finding, pull request, or incident note.
