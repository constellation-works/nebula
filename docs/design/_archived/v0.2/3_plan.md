---
title: v0.2 — Delivery plan
owner: claude
created_date: 2026-09-12
updated_date: 2026-11-29
last_validated: 2026-11-08
status: Deprecated
feature: v0.2
doc_role: plan
type: design
summary: The ordered tasks that deliver v0.2, their dependencies, and what each must leave behind.
tags: [v0.2]
paths: []
related_features: [v0.2]
related_artifacts: []
---

# v0.2 — Delivery plan

> Archived: v0.2 shipped (DANI-10345..10350); the maintained design is [lineage-graph](../../lineage-graph/1_overview.md).

Serial where files collide, parallel where they do not. Each task is an Orbit
task in `ws_nebula` tagged `v0.2`; ids are recorded here once filed.

| # | task | depends on | crew | id |
|---|---|---|---|---|
| A | Schema cut + `neb migrate` ([1_spec.md](1_spec.md) "What is removed", "Migration") | — | opus | DANI-10345 |
| B | Cargo workspace: `crates/nebula-core` + `crates/neb`, typed errors, `graph` module, `neb graph --json` ([2_architecture.md](2_architecture.md)) | A | opus | DANI-10346 |
| C | Docs rewrite: `docs/spec.md`, `docs/design/lineage-graph/*`, runbooks, README, CHANGELOG to v0.2 | A | sonnet | DANI-10347 |
| D | `skills/nebula/SKILL.md` + references | A | sonnet | DANI-10348 |
| E | Desktop scaffold: Tauri 2 + React, `src-tauri` on core, tray, global-shortcut capture, inbox view, CI for the frontend | B | opus | DANI-10349 |
| F | Desktop graph view: elkjs layout, node panel, tag filter, file watcher | E | opus | DANI-10350 |

Corpus migration of the private corpus (`observatory/knowledgebase/lineage`) is
run by the orchestrator after A merges; it is not a task in this repository.

Definition of done for the milestone: `cargo test --workspace` and clippy clean
on both CI platforms; `neb check` clean on the migrated corpus; the desktop app
captures to that corpus and draws it; the skill runs a session-mode triage
end to end.

## Task References

- DANI-10345 — delivered the schema cut and migration.
- DANI-10346 — delivered the workspace, core library and graph export.
- DANI-10347 — rewrote the v0.2 documentation.
- DANI-10348 — delivered the nebula skill and references.
- DANI-10349 — delivered the desktop scaffold.
- DANI-10350 — delivered the desktop graph view.
