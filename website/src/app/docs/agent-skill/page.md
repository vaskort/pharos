---
title: Agent skill
---

Pharos ships an [Agent Skill](https://agentskills.io) that teaches AI coding agents the remediation workflow around the CLI. {% .lead %}

## Install

```bash
npx skills add vaskort/pharos
```

This works with Claude Code, Cursor, Codex, and other agents that support skills.

## What the agent does with it

The skill is called `fixing-vulnerable-dependencies`. With it installed, an agent asked to fix a vulnerable package will:

1. Detect the package manager and project layout, and confirm them with you.
2. Find the vulnerable packages with `pharos audit`, or start from findings you already have from Dependabot, Snyk, `npm audit`, `yarn audit`, or a CVE advisory.
3. Trace each package with `pharos trace` to see which of your dependencies owns the fix.
4. Show you a plan and wait for approval before changing anything.
5. Apply the least disruptive fix first: a lockfile refresh, then an update of the owning dependency, and an `overrides` / `resolutions` entry only when nothing else works.
6. Verify that no vulnerable version is left in the lockfile and that a clean install still works.

It asks before any breaking change, such as a major version jump, and before sending the package names of a private project to OSV.dev.

## Scope

The skill covers Yarn Classic (v1) and npm projects, the same lockfiles Pharos [supports](/docs/lockfiles). It pins the `pharos-cli` version it runs rather than using `@latest`, so the code an agent executes does not change between runs.

The source is in [`skills/fixing-vulnerable-dependencies`](https://github.com/vaskort/pharos/blob/main/skills/fixing-vulnerable-dependencies/SKILL.md).
