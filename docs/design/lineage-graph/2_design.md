---
title: Lineage Graph — Design
owner: claude
created_date: 2026-09-06
updated_date: 2026-09-12
last_validated: 2026-09-25
status: Accepted
feature: lineage-graph
doc_role: design
type: design
summary: Storage layout, module boundaries, traversal, and how the corpus stays separate from the tool.
tags: [lineage-graph]
paths: ["crates/**"]
related_features: [lineage-graph, v0.2]
related_artifacts: []
---

# Lineage Graph — Design

## Repository boundary

This repository holds the tool. It never holds the corpus.

The corpus spans work and personal thinking across unrelated fields, so it is
found at runtime through `--root`, else `$NEBULA_ROOT`, else the nearest corpus
at or above the working directory, else `~/.config/nebula/root`, else
`~/.nebula`. Keeping them apart means the code
can be public while the notes stay private, and the notes can be backed up
without dragging a build tree along.

## Storage

One markdown file per node, in a flat `nodes/` directory, named `<id>.md`.
Everything about a node lives in that file: edges, references, provenance and
the prose argument. Captures append to `inbox/YYYY-MM.md`.

Flat is deliberate. Nesting nodes would encode a single parent into the
filesystem, and a node can have several.

References are a frontmatter array rather than a separate file. Splitting them
out would buy cleaner concurrent appends, which is not worth paying for here:
writes are infrequent, the corpus is small, and an agent proposes rather than
writes in routine mode, so there is effectively one writer at a time. Revisit
if a node's frontmatter routinely outgrows its prose, or if a second concurrent
writer appears.

Every node write is rendered to a sibling temporary file, flushed, and
renamed, and the directory is flushed after the rename, so an interrupted
write cannot leave half a node behind and a finished one survives a crash.
Every other file nebula keeps (`config.yaml`, `.gitignore`, the inbox, the
machine settings in `~/.config/nebula`, the desktop's `settings.json`) is
written the same way, through the one helper in `nebula_core::fs`; an inbox
capture is one appended write, then flushed. Files are created `0600` and the
directories nebula creates `0700`, whatever the umask.

`config.yaml` at the corpus root holds `schema_version`, an opaque `corpus_id`,
and the optional `commit` setting that enables a git commit after mutating
verbs when the corpus is in a git work tree. Where the Observatory checkout is,
so an `observatory` reference's bare record id can resolve to a file, is a
machine setting (`$OBSERVATORY_ROOT`, else `~/.config/nebula/observatory-root`)
rather than a corpus one; an `observatory_root` key an earlier build wrote
into `config.yaml` is still read as a last fallback. Nothing about the ideas is
configured — tags on the nodes themselves are how the corpus is partitioned
for a view. `neb init` writes the file,
`neb config` rewrites it whole, and `neb migrate` bumps `schema_version` in
place; it is never hand edited.

Every git command nebula runs — the commit and the history queries alike —
goes through one runner (`crates/nebula-core/src/git.rs`), which runs it as a
`cw_git::Call` through the kit's `cw-git` and `cw-supervise`. git leads its own
process group; `commit`, which runs the repository's hooks, has 120 seconds and
anything else 30; a command past its deadline is stopped with SIGTERM, a
five-second grace (ended early once git itself has exited) and SIGKILL of the
whole group, and reported as `GitTimedOut` rather than as a failure; standard
output is capped at 1 MiB, past which git is stopped and nothing it wrote is
used, and standard error is kept to its first 64 KiB, a cut ending in
`[stderr truncated]`. The variables that point git at another repository —
those `git rev-parse --local-env-vars` lists, `GIT_DIR` and `GIT_INDEX_FILE`
among them — are removed first, so a `neb` run from inside another
repository's hook still commits to, and reads history from, the repository
around the corpus. The rest of the environment, which each surface captures
whole into `Locations`, passes through, so the user's identity, signing and
hooks still apply. Whether the corpus has a repository at all is decided
from the file system — a `.git` at or above the root, below
`GIT_CEILING_DIRECTORIES` — never from git's answer, and git is given the one
of those ceilings that ends the same walk (with none above the root, `/`, so
git alone does not find a repository at `/` itself), so a repository git
cannot read is a `git` refusal rather than "not a work tree" and a commit
silently skipped. The commit names the corpus paths as its pathspec, so work
staged elsewhere in the repository stays staged and out of it.

## Tags, not a declared list

Every node carries free-form tags, normalised to lowercase kebab-case on write.
There is no closed list declared anywhere, unlike v0.1's required categorical
field: a tag is exactly as much structure as a node needs, most nodes need
very little, and a required field validated against a config-file list turned
out to be one more decision standing between a person and capturing the idea. `list` and
`review --short` narrow with `--tag` (repeatable, every one required); `trace` and
`impact` always walk the whole corpus regardless of tags, because an
observation in one field feeding a hypothesis in another is precisely the link
the graph exists to surface. `neb tag list`, the note a write prints when it
introduces a near variant of a tag in use, and `check`'s drift warning (two
tags differing only by case or a trailing `s`) are what keep free-form tags
from rotting the way a closed list was meant to prevent. See
[docs/design/_archived/v0.2/1_spec.md](../_archived/v0.2/1_spec.md) ("What is removed") for why the
declared list was cut rather than kept alongside tags.

The boundary that still needs separate storage is trust, not topic. Work and
personal ideas belong to different owners, so they are separate corpora with
separate configs, and a lineage that genuinely crosses that line is recorded as
a reference rather than an edge.

## Crates

The repository is a Cargo workspace of two crates. Dependencies point one way:
`neb` depends on `nebula-core`; nothing depends on `neb`.

| crate | module | holds |
|---|---|---|
| `nebula-core` | `model` | the file format: `Node`, `Status`, `Edge`, `Reference`; parse and atomic write |
| | `store` | `Corpus`: location, load, save, create, the inbox |
| | `graph` | `Graph` (id index, parent/child/contradicts adjacency) and the pure queries: trace, impact, open, review, export, show, list, tags |
| | `ops` | the mutations, each enforcing its point-of-action invariants |
| | `check` | the invariant checker, returning `Finding`s |
| | `migrate` | v1 → v2, with its own lenient v1 model kept private |
| | `error` | one `Error` enum; every public function returns `Result<T, Error>` |
| `neb` | `cli` | the clap tree and dispatch; the only module anywhere that knows clap |
| | `render` | terminal output for the values core returns; `tree` draws ancestry |
| | `output` | the only writer to stdout and stderr; a closed stdout ends the verb silently, after its commit |

Core never prints, never colours, never exits, and does not depend on clap or
`anyhow`. Every value it returns is `Serialize`, so `neb --json` and the
desktop app's IPC are one schema (`neb` states absent fields as `null`, in
`render::json`); with the `ts` feature,
`apps/desktop/src/types/*.ts` is generated from those types (`make types`).
The reasoning is in
[docs/design/_archived/v0.2/2_architecture.md](../_archived/v0.2/2_architecture.md).

## Traversal

`load_all` reads and parses every node on each invocation. This is a full scan by
choice: the corpus is small and writes are rare, so an index would be a second
source of truth able to drift, in exchange for time that is not currently scarce.
Revisit when a scan is measurably slow, not before.

`trace` walks genealogy upward by default and downward with `--down`. `impact`
walks descendants and `contradicts` neighbours. The tree renderer prints a node
at every place it appears, so a diamond is visible as a diamond, but expands it
only once, so the output stays finite on a graph with many shared ancestors.
Each line names the edge kind(s) joining it to its tree parent. Two edges
between the same pair are parallel, not a diamond: one line naming both kinds.

## Enforcement placement

Some invariants are enforced by the type system rather than the checker. A
reference carrying an unknown key, or a node with an unknown field, fails to
deserialize, so the corpus refuses to load rather than reporting a finding.
That is deliberate: a rule that merely warned would be routed around the
moment it was inconvenient.

Others are enforced at the point of action. `neb link` refuses a genealogy edge
that would close a cycle, rather than accepting it and letting `check` find it
later, because the moment of linking is when you still remember what you meant.
`neb status` refuses to move a node to `refuted` without `--why`, and refuses
to move a `refuted` node anywhere at all, for the same reason.
