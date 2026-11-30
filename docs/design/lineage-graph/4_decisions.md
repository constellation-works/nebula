---
title: Lineage Graph — Decisions
owner: claude
created_date: 2026-09-06
updated_date: 2026-11-29
last_validated: 2026-09-25
status: Accepted
feature: lineage-graph
doc_role: decisions
type: design
summary: The choices that shaped nebula, each with the reasoning and the condition that would reverse it.
tags: [lineage-graph, v0.2]
paths: ["crates/**"]
related_features: [lineage-graph, v0.2]
related_artifacts: []
---

# Lineage Graph — Decisions

## Check isolates unreadable files; graph answers require a complete corpus

**Alternative:** Allow partial results on graph and search surfaces.

**Cost:** One unreadable node prevents those surfaces from answering until repaired.

Under STD-02@2 §R32, `neb check` scans every node file, reports each one it
cannot read or parse with its path and cause, and checks the remaining nodes.
It also reports a broken Observatory setting as a finding so node rules still
run. `list`, `show`, `trace`, `graph`, `impact`, `near`, and `review` are
all-or-nothing: each refuses and names every unreadable node file. Tag listing
and desktop graph/search use the same strict load. No lineage or search answer
may be computed over a partial corpus and presented as complete. This decision
would change only if those surfaces acquired an explicit incomplete-result
contract that a caller could not mistake for a full answer.

## A DAG, not a tree

**Alternative:** Store a tree with a single parent per node.

**Cost:** Genealogy must support multiple parents and reject cycles.

A rooted tree is the special case of a DAG where every node has exactly one
parent. Ideas do not behave that way: two observations converge, and a synthesis
descends from both. That is a diamond, which has no directed cycle and is
therefore legal. Git's commit history is the canonical example, since every merge
commit creates one.

Storing a tree would tempt nested directories or a single `parent` field, and the
first merge would become a migration.

## Acyclicity constrains genealogy only

**Alternative:** Apply cycle checks to every relation.

**Cost:** Contradictions are outside genealogy traversal and cycle checks.

An idea cannot be its own ancestor, so genealogy is enforced acyclic and `neb
link` refuses the edge that would close a loop. `contradicts` is left
unconstrained by comparison: it is symmetric and just states that two ideas
cannot both be true, not a claim that could itself cycle. v0.1 additionally ran
a second, cycle-tolerant relation beside genealogy that could legitimately loop
back on itself; it warned rather than failed, on the theory that the loop was
itself a finding. v0.2 cut that second relation entirely (see "References over
evidence" below), which makes this decision narrower than it once was: today
only genealogy is required to be acyclic; `contradicts` remains a symmetric
relation outside the cycle check and `trace`.

## Stage four is an edge, not a stage

**Alternative:** Rewrite or delete nodes as ideas develop.

**Cost:** The corpus retains dead branches and their history.

Refinement creates a new node with a `refines` edge back. Killing flips a status.
Nodes are never rewritten into something else and never deleted. Dead branches
are the highest-value content in a corpus like this, because they stop you
re-treading ground. principia already had this instinct in its refuted wall,
which forbids claim ids from vanishing; nebula applies it to everything.

## Refuted and abandoned are separate

**Alternative:** Collapse both outcomes into one status.

**Cost:** Readers and writers must distinguish two closing outcomes.

One is wrong, the other is untouched. Collapsing them loses the distinction
between an idea that failed and an idea you stopped caring about, which are
completely different signals when you return years later.

## Domains inside a corpus

**Alternative:** Use optional open tags rather than a required closed category.

**Cost:** Each node needs a domain decision and the closed list needs maintenance.

**Superseded by:** [Tags over domains](#tags-over-domains).

**Reversed 2026-09-12:** one more decision per node; tags do the job and keep
everything in one place (the exact reasoning is in
[docs/design/_archived/v0.2/1_spec.md](../_archived/v0.2/1_spec.md), "What is removed"). See "Tags
over domains" below for what replaced it.

Tags were the only thing distinguishing physics from ranking signals, and tags
are open and optional, so a year of typing produces `principia`, `Principia`
and `physics` for one thing and nodes with nothing at all. A required
categorical field validated against a closed set declared centrally cannot
drift or be forgotten. It was assigned at the point a title and parents were
already being decided, and never at capture, which had to stay decision-free.

## One corpus per trust boundary

**Alternative:** Split each subject into its own corpus.

**Cost:** A lineage crossing an ownership boundary must be represented by a reference, not an edge.

Splitting the corpus itself by subject area was rejected and remains rejected
in v0.2. Edges cannot cross corpora, the checker would flag any that tried as
dangling, and `trace` would stop dead at the boundary. The graph is the
product, and cross-field edges are the ones worth finding later. The split
that does justify a second corpus is ownership: work ideas and personal ideas
have different owners, backups and legal standing, so they are separate
corpora with separate configs, and a lineage that genuinely crosses that line
is recorded as a reference on the receiving node rather than an edge.

## References cannot carry a verdict, as it applied to evidence

**Alternative:** Permit verdicts on references with only a warning.

**Cost:** References with verdict keys fail to parse and require migration.

**Superseded by:** [References over evidence](#references-over-evidence).

**Reversed 2026-09-12:** the verdict/strength ladder was precision the corpus
never earned; a reference with a good note carries the same information (see
[docs/design/_archived/v0.2/1_spec.md](../_archived/v0.2/1_spec.md), "What is removed"). See
"References over evidence" below.

The separation was enforced by `deny_unknown_fields`, so a reference carrying a
verdict failed to parse rather than merely warning. Had it merely warned,
findings would have been routed through references to dodge the discipline the
verdict/strength ladder demanded — which was the entire reason the ladder
existed. The mechanical guard (a reference's schema has no room for a verdict
key) survives into v2 unchanged; what is reversed is the reason it needs to,
since there is no longer a stricter sibling field for a reference to be
smuggled past.

## Capture has a five-second budget

**Alternative:** Ask for a parent or refuse multiline text at capture.

**Cost:** Promotion and its decisions are deferred; many captures remain unpromoted.

Capture takes one line, requires no decisions, and works before a corpus exists.
Text that arrives over several lines is joined onto one rather than refused, since
a refusal loses the thought at the moment it arrived (see the
[capture path](specs/capture-path.md#text-over-several-lines)).
If capture ever asks which parent an idea belongs to, it will be skipped at the
exact moment an idea arrives, and the corpus dies. Promotion is a separate act,
and most captures should never be promoted.

## Rust, not Python

**Alternative:** Ship a Python CLI with an interpreter and virtualenv.

**Cost:** The tool must be built as a binary for each supported platform.

The capture path must never fail. A Python CLI depends on an interpreter and a
virtualenv that break eventually, and the failure mode is that the command used
ten times a day stops working. The machine this runs on already has a Python
ahead of its own package ecosystem. A single binary has no such failure. Serde
also makes schema churn cheaper, since changing a struct makes the compiler
enumerate every site to fix — which is exactly what made the 2026-09-12
reduction a bounded, checkable diff rather than a rewrite.

## One file per node

**Alternative:** Split references into separate files.

**Cost:** Concurrent appends to one node cannot be conflict-free.

Reverses cleanly if the workload changes. Splitting references into separate
files would buy conflict-free concurrent appends; writes here are infrequent,
the corpus is small, and even in session mode there is effectively one writer
at a time. Reading one file shows the whole node with no join and no tooling,
and one `git log` gives its full history. Revisit if frontmatter routinely
outgrows prose, or a second writer appears.

## Full scan instead of an index

**Alternative:** Maintain a separate index.

**Cost:** Queries scan the corpus and become slower as it grows.

An index would be a second source of truth able to drift, bought with time that
is not currently scarce. Revisit when a scan is measurably slow.

## Graduating requires a falsifier

**Alternative:** Permit graduation without a kill condition.

**Cost:** The graduation transition refused nodes without a falsifier.

**Reversed 2026-09-12:** downstream hand-off happens by the downstream artifact
referencing the node, not by a status here (see
[docs/design/_archived/v0.2/1_spec.md](../_archived/v0.2/1_spec.md), "What is removed"). The
`handoff` verb (ORB-13077) records the nebula side for an Observatory record
as an existing reference plus `abandoned`, not a status of its own, and asks
for no falsifier (same document, "Hand-off").

principia and orbit-research both demand a kill condition, so nebula refused to
move a node to a graduated status without one rather than exporting the gap
downstream. That protection is no longer needed once graduating is not a
status at all: a downstream artifact that cites a node either names what it is
relying on or it does not, and that is a property of the downstream artifact,
not something nebula can enforce by refusing a transition.

## A module tree, not a flat `src/`

**Alternative:** Keep a flat source directory.

**Cost:** The layout requires directories and boundaries even for a small tool.

The tool was small enough in v0.1 that a flat directory would have worked. It
was laid out as a tree anyway, because the layering is the part worth keeping
honest over years: the data layer must never learn about the terminal, and the
verbs must never learn about clap. A directory per layer makes a violation
visible in an import path. The layering also fixed the seam for a future
library crate without deciding at the time whether one was needed — see "A
core-library workspace" below for the point it got cashed in, and
[2_design.md](2_design.md) "Crates" for the layout that resulted.

## Tags over domains

**Alternative:** Require a centrally declared domain on every node.

**Cost:** Tags are open and optional rather than an exhaustive partition.

A tag costs nothing to add and nothing to be wrong about; a required
categorical field validated against a config-file list costs a decision on
every node and a migration every time the list needs to change. Five days and
eight nodes into v0.1, the list had exactly the drift problem it was meant to
prevent — one node's field differed from another's only by case — while
contributing no query nobody could get from a tag. Tags, normalised on write
and checked for near-duplicates, do the same job with less machinery and one
fewer place to disagree with yourself. Reverses if a corpus grows enough
distinct large areas that cross-cutting queries need a required, exhaustive
partition rather than an open, best-effort one — nothing today is close to
that scale.

## References over evidence

**Alternative:** Retain the verdict and strength ladder.

**Cost:** The schema no longer records a structured verdict or strength.

Evidence's verdict/strength ladder existed to keep rigor honest, but rigor is
downstream's job, and three coarse strength levels bought false precision
without buying real calibration: nothing here runs an actual weighing
procedure, so a strength label was an opinion wearing a schema. A reference
with a note that says why it matters and which way it cuts carries the same
information without pretending to be more than that. This also collapses two
near-identical attachment shapes (evidence and reference) that mostly differed
by which one theoretically got to move a status, into the one that is left.
Reverses if the corpus starts running an actual quantitative weighing
procedure over its attachments, which nothing in the current design does or is
meant to do.

## Agent-managed machinery, with a session/routine split

**Alternative:** Leave the agent mode implicit.

**Cost:** Agents must establish which mode applies before acting.

v0.1 already had the instinct that curation is work nobody does, so a
maintenance loop was specified as an Orbit routine that proposes into a review
file and never mutates a node. v0.2 keeps the hard rule and generalizes the
loop into two named modes: **session mode**, where a human is present and
directing and the agent runs verbs directly (running `neb check` after every
write), and **routine mode**, unattended, where the agent only reads and
writes proposals to `review.md`. Naming both modes explicitly, rather than
leaving "an agent runs this sometimes" implicit, is what lets a skill
([docs/design/_archived/v0.2/2_architecture.md](../_archived/v0.2/2_architecture.md),
"skills/nebula") state which one it is in before it acts, instead of every
verb having to guess whether a human is watching.

## A core-library workspace

**Alternative:** Have the desktop shell out to `neb --json`.

**Cost:** A crate boundary and typed interfaces must be maintained for all consumers.

The v0.1 module tree already kept `corpus`, `check` and `render` ignorant of
the layers above them, on the stated theory that a second consumer would
appear eventually. It appeared: a desktop app now draws the graph and captures
from a shortcut, on top of the same corpus the CLI and an agent skill also
read and write. Cashing in that promise means an actual crate boundary —
`nebula-core` as a pure library with typed errors and `Serialize` return
values, `neb` as a thin CLI wrapping it — rather than three consumers each
re-parsing `--json` output or shelling out to the binary. The alternative,
letting the desktop app shell out to `neb --json` the way an agent does, was
rejected because a webview-and-shortcut app polling a subprocess for a
file-watch-driven graph view is slower and more fragile than linking the
library it would otherwise be reimplementing.

## Ids stay strings, checked where they become paths

**Code anchors:** `crates/nebula-core/src/store/nodes.rs::Corpus::node_path`

**Alternative:** Use validated newtypes for ids.

**Cost:** A new path-building function can compile without calling the validation boundary.

This departs from STD-02@2 §R14, a SHOULD: node ids and Observatory record ids
are `String`, not validated newtypes. The rule's worry is validate-then-use,
where every caller has to remember the check. Here the check sits where an id
gains authority:

- **Node ids, read from disk.** `model::parse` refuses a node whose `id` is not
  `is_path_safe_id` as it parses the file, and `Corpus::load_all` and
  `Corpus::load` refuse a file whose name and stored id disagree. No `Doc`
  with an unsafe id exists for a verb to act on.
- **Node ids, from a caller.** `Corpus::node_path` is where an id becomes a
  file path, and it refuses an unsafe id before joining it. `history` and
  `load_at` also build a git pathspec from the id, and each asks `node_path`
  first. Those two are the validate-then-use shape the rule warns about; both
  are in `store/nodes.rs` and `store/history.rs`, so the check stays beside the use.
- **Observatory record ids.** `is_observatory_id` is checked when `cite` or
  `handoff` stores the id, and again by `resolve_observatory` before it is
  joined under the root.

A newtype would change every signature that carries an id: the ops, the graph
queries, the store, the CLI, the desktop commands and the generated TypeScript
types. It would change no refusal. What is given up is a compiler proof: a new
function that turns an `&str` into a path without `node_path` would compile.
Scope: node ids and Observatory record ids. Reference ids are node-local
counters that never become paths. Reverses if an id starts to reach anything
else with authority (a URL, a git ref, a shell argument) outside `store/`, or
if `nebula-core` gains consumers outside this workspace. At that point the
check belongs in the type.

## Reference allocation checks a fixed counter bound

**Alternative:** Reject out-of-range suffixes when loading nodes.

**Cost:** Load and check do not warn that allocation is exhausted.

Reference IDs remain strings, including operator-authored IDs outside the
allocator's range. New suffixes use `u64`, not pointer-sized `usize`, so a
synced corpus has the same allocation limit on every machine. Allocation
checks every numeric `r<n>` suffix and its successor. A suffix at or beyond
`u64::MAX` returns `ReferenceIdsExhausted` before cite or handoff changes the
node; migration uses the same allocator. Neither overflow nor a failed
numeric parse may turn a high suffix into a gap to fill. Leading zeros and
the previously accepted leading `+` still count numerically; nonnumeric
legacy IDs do not occupy the numeric sequence.

This deliberately departs from STD-02@3 §R28's load-time bounds refusal.
An out-of-range reference stays readable and is never rewritten merely
because this allocator cannot advance it (STD-03@2 §R24). `check` continues
to judge the reference's content, not whether another reference can be
allocated. The bound is enforced at the shared allocation point, before
mutation, including for in-memory nodes that did not pass deserialization.
What is given up is an early load/check warning; what is preserved is access
to the node and all its context. Reverses if reference suffixes gain meaning
beyond allocation or a larger numeric range is needed in real use.

## The integration suites are split per area, one binary per crate

**Alternative:** Keep each integration suite in one large file.

**Cost:** The suite needs module declarations and a guard for undeclared files.

STD-02@3 §R18 treats about 800 lines as a signal to check for multiple
responsibilities and split along them. The two integration suites follow it:
`crates/neb/tests/cli/` and `crates/nebula-core/tests/core/`. Each is one test
target, auto-discovered from its `main.rs`, so each crate still links one test
binary and the test count is unchanged. `main.rs` declares the shared
containment module `support` (`crates/nebula-core/tests/support/mod.rs`, by
path), a `harness` module and one module per area. `harness` holds the fixture
every area shares: the `Corpus` harness and its run helpers in `cli`, and
`corpus()`, `seed()` and their neighbours in `core`. The areas are the verb
families (`capture`, `promote`, `review`, `migrate`, `commit`, `lock` and so
on). A helper used by one area stays beside its tests; one another area uses
is `pub(super)` and imported there.

The fixture module is `harness`, not `support`: `support` already names the
containment module both suites, and the desktop shell's, declare by path.

This replaces an earlier deviation that kept the two suites as single files
of 13,000 and 6,000 lines until the tree was quiet enough for one mechanical
move. ORB-13261 made that move. A new test goes in its area's module, and a
new area gets a module of its own. `scripts/check-test-modules.sh` fails
on a file under `tests/<suite>/` that nothing declares, because it would
never run. `scripts/check-file-size.sh` fails on any `.rs` file over 800
lines without a `// size: <reason>` line in its first five. Both run in
`make ci-fast` and CI.

## Unknown fields are refused, never dropped

**Alternative:** Warn and ignore unknown fields.

**Cost:** An unknown key makes the node unreadable until removed or migrated.

STD-02@2 §R16 asks that a removed field be "warned about and ignored (or
migrated) rather than silently rejected", and that round trips be lossless.
Nebula takes the migrate branch for retired keys and refuses everything else
loudly; it never warns and ignores. This restates "References cannot carry a
verdict, as it applied to evidence" above against that rule.

Every stored shape carries `deny_unknown_fields`: `Node`, `Edge`, `Reference`,
`Origin`, `Closed` and `Config`. A key this build does not know fails the read
with the file named, so no value is fabricated or discarded. Ignoring the key
would not be lossless: every verb rewrites the whole node file, so a key
ignored on read would be deleted on the next save. The other cases are:

- **Keys that v0.2 retired** (`domain`, `evidence` with its verdict and
  strength, `tasks`, `graduated_to`, and the removed edge kinds) are migrated.
  `neb migrate` reads v1 through a lenient model and turns each of them into a
  reference, a tag or a closing reason.
- **A corpus from a newer build** is refused by its `schema_version` before any
  node is parsed (`Error::SchemaMismatch`).
- **`migrate` over a corpus that already declares this schema** reads every
  node with the strict model first (`Error::CurrentSchemaUnreadable`), so its
  lenient v1 model cannot drop what it does not know.

One key is kept and warned about instead: the legacy `observatory_root` in
`config.yaml`, which `check` reports until it is dropped. What is given up: a
hand-added key breaks every verb that reads that node until it is removed, and
the refusal's path says where. One residual gap remains. The v1 model
tolerates keys that v1 never defined, so migrating a v1 node drops such a key.
The clean-tree refusal keeps the pre-migration file in git history when the
corpus is under git. Reverses if nebula ever has to read a sibling tool's
extra keys, which would call for a separate `*Document` type that carries them.

## The invariant-table guard stays a Rust test

**Code anchors:** `crates/nebula-core/src/check/tests/mod.rs::published_invariant_tables_match_checker_rules`

**Alternative:** Move the comparison to a shell or docs-lint gate.

**Cost:** A table label edit fails a core test until the published rule matches.

`check/tests/`'s `published_invariant_tables_match_checker_rules` departs from
STD-02@2 §R21. It reads three documents with `include_str!`: the v0.2 spec,
the skill's `invariants-rules.md`, and the lineage-graph invariants spec. For each
`| # |` table, it compares the number and label columns with the `Rule` enum's
discriminants and with the label list kept beside them. The rule bans tests
that read text rather than run code. STD-04@1 §R5 allows a narrow structural
guard that names what it protects. This test protects the meaning of `[N]`:
the number `neb check` prints has to mean the same rule in all three
documents.

The numbers exist only in the `Rule` enum. A shell or docs-lint gate would
have to restate them or grep the Rust source for them. Either option copies
the rule table into a second place, or does the text-matching the rule
forbids in a worse form. What is given up: rewording a table label fails a
core test, which is the point, because the labels are the published meaning.
Scope: this test only. No other test reads repository docs or source.
Reverses if the tables are generated from the `Rule` enum. The guard then has
nothing left to compare.

## Migration commits by writing `config.yaml` last

**Code anchors:** `crates/nebula-core/src/migrate/mod.rs::run_then`

**Alternative:** Apply the migration and ledger update in one transaction.

**Cost:** An interrupted migration recovers forward; it cannot roll back atomically.

A file corpus has no transactions, so this departs from the clause of
STD-03@2 §R23 that applies each migration in one transaction with its ledger
record. The ledger is `config.yaml`'s `schema_version`, and the equivalent is:

- Convert every node in memory before writing any, so a node that cannot be
  converted refuses the run with nothing written.
- Write each node through the corpus's one atomic-write helper.
- Write `config.yaml` last. Until it is rewritten, every verb except `migrate`
  refuses the corpus, with `Error::SchemaMismatch` or, for a corpus from
  before the file existed, `Error::MissingConfig`, so no reader treats a
  half-converted corpus as current. No read ever writes the file.
- Re-running is safe and idempotent. A node already in v2 form renders back to
  the bytes on disk and is left alone, so a second run finishes an interrupted
  one without bumping `updated`.

The steps come from `migrate::MIGRATIONS`, an ordered, append-only registry
of `(from, to, step)` entries applied from the declared version up, and a unit
test holds the fresh-versus-migrated config parity that the rest of the rule
asks for. Because a rerun re-applies every step from the old ledger version,
including to nodes the interrupted run already wrote, each step must leave a
node already at or past its target unchanged. What is given up is
rollback: a crash mid-write leaves some nodes converted under an old ledger,
and recovery runs forward rather than back. Under git, the clean-tree refusal
means the pre-migration state is also one `git checkout` away. Reverses if the
corpus moves into a store with transactions.

## No durable copy of git's output

**Code anchors:** `crates/nebula-core/src/git.rs::run_git`

**Alternative:** Keep a durable log of child output.

**Cost:** Output from a non-reproducible failure can be available only in truncated form.

This departs from the last clause of STD-03@2 §R15: nebula keeps no durable log
of a child's output. The only children whose output it captures are `git`
and the hooks git runs.
Bounding their captured output and marking the cut is the git runner's job
(`crates/nebula-core/src/git.rs`, over the kit's `cw-git`): standard output
is capped at `GIT_OUTPUT_CAP` (1 MiB), past which git is stopped and none of
its output is parsed, and standard error is kept to its first 64 KiB, a cut
marked `[stderr truncated]`; the rest is discarded rather than kept. (Before
ORB-30813 nebula's own runner kept 1 MiB of each stream and ended a cut in
`… [truncated N bytes]`; 0-chief settled on the kit's cap and marker.) That is enough here because every git call nebula makes can be repeated by hand to
see the full text. A refused commit leaves the write on disk and staged, so
`git -C <root> commit` runs the same hooks over the same index. The other
calls are reads and queries, repeatable as they are.

What is given up: output from a failure that does not reproduce, such as a
flaky hook, is seen only in its truncated form. Scope: git and its hooks.
The interactive `$EDITOR` child's output goes to the terminal and is never
captured. Reverses if nebula starts a child whose run cannot be repeated,
such as one that talks to a network service or a model.

## The cycle check runs under the write lock

**Code anchors:** `crates/nebula-core/src/ops/node.rs::refuse_cycle`

**Alternative:** Scan outside the lock and compare against a corpus-wide version.

**Cost:** Other writers wait for the scan and may time out.

This departs from STD-03@2 §R1, which forbids holding a lock across a scan of a
large directory. `link` and `new` read every node (`Corpus::load_all`) to prove
that a genealogy edge closes no loop, and they do it while holding the corpus
write lock. The scan is the read half of the write's read-modify-write. Doing
it outside the lock needs a compare-and-set against the corpus as it was read,
and nebula has no corpus-wide version to compare: node files are also edited
by hand. Building one costs more than the wait it saves.

Only writers wait. Reads never take the lock, so `list`, `trace` and the
desktop's file watcher are unaffected. A waiting writer gives up after
`LOCK_WAIT` (5 s) with `Error::Locked`, before anything is written, and can
retry. Measured with a release build on dk-server-1 (2026-09-26), a warm-cache
`link` of a genealogy edge took about 0.1 s at 3,000 nodes, 0.2 s at 10,000
and 1.1 s at 30,000. Corpora today hold hundreds. Scope: the cycle checks in
`ops::link` and `ops::new_node` (`refuse_cycle`). Revisit at 10,000 nodes, or
sooner if a writer reports `Error::Locked` behind a `link` or `new`. That is
also when "Full scan instead of an index" above comes due.

## `review`'s cut notice is part of the document

**Alternative:** Send the cut notice only to stderr.

**Cost:** The full report includes a non-finding line in its markdown.

STD-01@2 §R12 sends pagination hints to stderr. The full `review` report keeps
its `- _… and K more; raise --limit for more_` line inside the markdown, one
line per cut section, because that report is a document rather than a list.
It is the markdown that goes into a review file, `--out` writes it to a file
that has no stderr, and it is read later by someone who never saw the command
run. A section that lost findings without saying so would read as complete,
the failure STD-01's §R34 exists to prevent. The line appears only when
`--limit` cut something, and never without `--limit`.

Scope: the full `review` markdown only. `review --short` is a list, and
ORB-13190 moves its cut notice to stderr as §R12 asks. ORB-13190 also repeats
the full report's notice on stderr. The machine signal belongs to `--json`, not
to this line: ORB-13191 gives `review --limit --json` the `{total, truncated}`
envelope. Reverses if the review stops being written to a file for later
reading.

## Reports are not tables

**Alternative:** Render these reports as uniform tables.

**Cost:** Their human-readable output cannot be cut by a consistent column.

STD-01@2 §R14's table layout applies to list-shaped human output: one header
row, two-space gutters, one line per record (ORB-13193). These verbs are
reports, not lists, and keep their own layouts:

- **`show`** is one record's detail view, key by key. STD-01's §R16 already
  permits this layout for `show`.
- **`trace`** is a tree on a terminal. The shape of the lineage is the content,
  and a table would flatten it. ORB-13190 gives its piped form one
  tab-separated line per node.
- **`impact`** groups what it reaches under a heading per relation
  (`descends from`, `contradicts`).
- **`check`** is a verdict. It gives one finding per line with its severity,
  rule number and node, then a tally, and the exit code carries the result.
  Of the five, it is closest to a list. It is kept as a report because each
  finding's message is free prose that no column width suits.
- **`review`** is the markdown document of the decision above.

What is given up: these views cannot be cut or awk'd by column. Each one has a
`--json` form carrying the same payload, and that is the form for a program.
Reverses for any of them that turns out to be read as a list, which becomes a
table.

## The `--json` contract: every field, one author shape, capped lists say so

**Alternative:** Serialize core types directly with omitted empty fields.

**Cost:** The CLI maintains separate views and capped-list envelopes.

Core's types serialise for two readers that want absence left out: the YAML
frontmatter, which stores the human's authorship and every empty field by
omission, and the desktop's generated TypeScript. A script reading
`neb … --json` wants the opposite, so the CLI serialises through a view,
`crates/neb/src/render/json.rs`, rather than changing core's serde
attributes. Every documented field is present, an absent value `null` and an
empty collection `[]` (`STD-01@2 §R11`), and every author label is stated
through `Node::with_authorship_stated`, so a write verb's node has the key set
and the labels `show` gives it (`STD-01@2 §R10`). Each view destructures its
core type in full, so a field added to core does not compile until the view
names it. The node files and `apps/desktop/src/types` are unchanged.

A list a limit cut says so in its payload, as
`{"items": [...], "total": N, "truncated": bool}` (`STD-01@2 §R34`), with
`total` the number that matched before the cut:

- **`near` always**, because it always has a limit (`-k`, default 3). A cut
  also says `K of N shown; raise -k for more` on stderr in every mode. Core
  returns the count beside `Near` (`graph::near_counted`), so the type the
  desktop reads keeps its bare shape.
- **`list`, `inbox`, `review` (full and `--short`) and `trace` only with the
  flag.** Given `--limit` or `--depth`, the answer is the envelope whether or
  not anything was cut, so its shape follows the flag and never the data;
  without the flag it is the bare array `§R34` allows for an unbounded list,
  which keeps `neb list --json | jq '.[]'` in the routine working. For
  `review`, `total` counts every rule's findings before each kept its first N;
  for `trace --depth`, it is the size of the unbounded walk.

0.2.0 is unreleased, so these shape changes are made now, while they cost
nothing; after the release each would be a breaking change (`STD-01@2 §R10`).
Reverses only by the same route: a recorded breaking change to the machine
contract.

## An offset-less inbox stamp is local time

**Code anchors:** `crates/nebula-core/src/stamp.rs::rfc3339_stamp`

**Alternative:** Return the legacy text in `at` with a separate normalized field.

**Cost:** A legacy UTC-fallback stamp can be interpreted as local time.

STD-01@2 §R11 requires machine timestamps to be RFC 3339 with an explicit
offset, and the inbox stamp was not: `2026-09-26T08:11`, to the minute, with
no offset, and silently in UTC when the local offset could not be read. From
0.2.0 capture stamps RFC 3339 to the second with the offset it used,
`2026-09-26T08:11:05+02:00`, or `…Z` when it fell back to UTC, so a fallback
never passes for local time; `+00:00` is a local offset of zero that was
actually read.

The inbox files are a persisted format, so the change is compatible
(STD-02@2 §R16). A legacy line still loads and is never rewritten: settling
it strikes the line through with the stamp as written, and ids stay what the
line says, since nothing re-derives an id from its stamp. Its `at`, in
`neb inbox --json`, `drop --json` and the desktop, is interpreted rather than
passed through: local time with the offset this machine has for that
instant (`UtcOffset::local_offset_at`), or `Z` when there is none. That is
what the old writer meant whenever it could read the offset, and it keeps
`at` one type for every consumer. The alternative, the legacy text in `at`
beside a separate normalized field, was rejected because it leaves `at`
failing §R11 for exactly the entries that need interpreting, and makes every
consumer handle two forms. The cost is the ambiguity §R16 warns about: a
legacy stamp written under the silent UTC fallback reads as local time, off
by the machine's offset, and nothing in the line can tell the two apart.
`triage` orders by instant, and an entry's age counts from the date its stamp
was taken on in its own offset, which for a legacy stamp is the date it
shows. Reverses if a legacy stamp is found that was not written in the
machine's local time often enough to mislead, in which case legacy `at`
should pass through as written with a separate field for the reading.

## A date in `show --at` is the day `log` prints

**Alternative:** Use the end of the day in the reader's timezone.

**Cost:** A commit may be dated on a day that has not yet begun for a distant reader.

`neb show <id> --at <YYYY-MM-DD>` resolves to the last commit that touched
the node whose own date, the calendar day in the offset the commit was
recorded with, is on or before the date. That is the date `neb log` prints,
so a date copied from `log` names the commit beside it. It was
`git rev-list --before="<date> 23:59:59"`, which git reads in the reader's
timezone: at UTC+14 the end of a day falls before noon UTC on it, and at
UTC-11 after the early hours of the next UTC day, so the same corpus
answered the same date with different revisions by where it was read, and
disagreed with `log` (ORB-13209). The end of the day in the reader's local
time was considered and rejected: it cannot be timezone-independent, and a
note someone wrote late at night abroad would move to a different day for
every reader. The cost is that a commit recorded far ahead of UTC is on a
day that has not started yet for a reader far behind it. Reverses if `log`
comes to print dates in the reader's zone, in which case both move together.

## Owner-only modes are set on Unix only

**Code anchors:** `crates/nebula-core/src/fs.rs::private_open_options`

**Alternative:** Apply owner-only ACLs on Windows.

**Cost:** Windows builds would lack the owner-only protection until ACL support is added.

This departs from STD-05@1 §R8, a MUST, on platforms without Unix modes.
`nebula_core::fs` creates files `0600` and directories `0700` on Unix and sets
nothing elsewhere: the standard's Deviations section says Windows meets the
rule with owner-only ACLs, and none are applied. The rename is still atomic
there. nebula builds, tests and ships on Linux and macOS only, so no supported
platform is affected. Reverses if a Windows build is ever supported; the
helper is the one place an ACL would be set.

## The editor stays in the terminal's process group, with no deadline

**Code anchors:** `crates/neb/src/cli/editor.rs::edit_body`

**Alternative:** Give the editor a separate process group and a deadline.

**Cost:** A hung editor holds `neb edit` until someone ends it.

This departs from STD-03@2 §R11, which puts every child in a process group of
its own, and from STD-03@2 §R12 and §R22, which give every wait on a child a
deadline ended by SIGTERM, a grace period and SIGKILL of the group. Every git
child goes through the runner in `crates/nebula-core/src/git.rs`, over `cw-git`,
which meets them. The one other child is the `$VISUAL`/`$EDITOR` that
`neb edit` opens on a node's body (`edit_body` in `crates/neb/src/cli/editor.rs`), and
it stays in `neb`'s own process group, the terminal's foreground group.

An editor is a terminal program. In a group of its own it would be a
background job, stopped by SIGTTIN the first time it read a key, and Ctrl-C,
Ctrl-Z and window resizes would stop reaching it. It has no deadline because
a person drives it, for as long as they like. `neb` does nothing else while it
waits, and no git child is live meanwhile, so the runner's signal handling
never involves it; a Ctrl-C reaches the editor and `neb` together, which is
what a person pressing it means.

What is given up: an editor that hangs holds `neb edit` until someone ends
it — but only `neb edit`: no corpus lock is held while the editor runs, so
every other writer carries on (STD-03@2 §R1). Scope: the editor child of `neb edit`. Reverses if nebula ever opens an
editor with no person at the terminal, such as for an agent or a routine,
which would then need a group and a deadline like git.

## Verb-first grammar with domain verbs

**Alternative:** Use the shared noun-verb grammar and generic verbs.

**Cost:** Users of other constellation CLIs must learn nebula’s domain verbs.

This departs from STD-01@2 §R1 and STD-01@2 §R2. nebula has one resource, the
node, so it takes §R1's single-resource form, `neb <verb>`, and its verbs are
the domain's own rather than a shared `add`/`list`/`show`/`update` set:
`capture`, `promote`, `sharpen`, `trace` and `handoff` name what happens to an
idea, and a user reads them as the workflow. `new`, `show` and `list` keep the
shared meanings §R2 gives them.

Three places read as a noun-verb order, and are the named exceptions:

- **`config <setting>`** takes the setting as a subcommand, `config commit` or
  `config observatory-root`, each reading its value with no argument and
  setting it with one.
- **`inbox`** is the inbox's `list`: the inbox is the one second collection,
  and it is only ever listed, never shown one entry at a time.
- **`tag list`** is a positional sentinel. `neb tag <id>` edits a node's tags
  and `neb tag list` lists every tag, so the word is ambiguous: `neb new List`
  writes `nodes/list.md`, and `neb tag list` cannot address that node's tags
  except with `--add` or `--remove`, which make it the node again.

What is given up: a user of another constellation CLI cannot guess the verbs,
and has to read `neb --help`, whose sections are ordered by lifecycle stage for
that reason. Reverses if nebula gains a second resource that needs its own
verbs, when the tree becomes `neb <noun> <verb>` throughout and `tag list`
becomes `tag`'s own noun.

## `init --set-root --force` keeps its name, and two gates are not `--confirm`

**Alternative:** Rename the setup flag to `--confirm`.

**Cost:** There is a second confirmation spelling for replacing the machine default.

This departs from STD-01@2 §R5, which makes `--confirm` the one confirmation
spelling. `init --set-root --force` replaces a machine default that names a
different corpus (`RootConfigConflict`, "pass --force to replace it"), and is
a second spelling of confirmation. It keeps its name because it is a setup
flag in the one command that creates things, it is not a destructive
operation on data (the replaced setting is a path, and the corpus it named is
untouched), and `init`'s warning that a new corpus is shadowed names the whole
command, `neb init <DIR> --set-root --force`. 0.2.0 is unreleased, so renaming
it would cost only the courtesy alias; the rename was weighed and declined.

Two gates that §R5 might be read to cover are recorded as not confirmations:

- **`status <id> refuted`** is irreversible, since a refuted node reopens only
  as a new node, and it is gated by the required `--why` rather than by
  `--confirm`. Writing how the kill condition fired is the act, and a flag
  that only said "yes" would add a keystroke and no record.
- **`sharpen --confirm`** means "adopt the kill condition already on the node
  as mine", which is an authorship claim, not consent to a destructive step.
  It writes one label and nothing else.

Reverses if a destructive verb is ever added, which takes `--confirm`, at
which point `--force` is renamed to match, with a hidden alias for one release.

## The help sections are a hand-written template

**Code anchors:** `crates/neb/src/cli/help.rs::HELP_TEMPLATE`

**Alternative:** Derive the section rows from a single command definition.

**Cost:** Adding a verb requires edits in two places.

This departs from STD-01@2 §R25, which declares each help string in one
place. `neb --help` groups the verbs by lifecycle stage, and clap's derive has
no per-subcommand heading, so `HELP_TEMPLATE` in `crates/neb/src/cli/help.rs`
writes each row out by hand, copying the subcommand's one-liner. The copy is
guarded rather than derived: `help_rows_match_the_variants` fails when a row
and the variant's doc comment disagree or a visible subcommand has no row, and
`variant_order_matches_the_template` keeps the declaration order in step.

What is given up: adding a verb means editing two places, with a test failing
until both are done. Reverses if clap gains subcommand headings, or if the
rows are built at startup from a table of section and command names plus each
subcommand's `about`.

## `triage` stops at end of input

**Code anchors:** `crates/neb/src/cli/triage.rs::triage`

**Alternative:** Treat every end of input as an error.

**Cost:** A closed input stream can stop triage after partial progress without an error.

This departs from STD-01@2 §R27, a SHOULD, which treats end of input at a
prompt as an error. `triage` reads end of input as `q`: every decision already
made stays applied, and the rest of the inbox stays waiting. A script that
pipes a fixed list of keys (`printf 'd\ns\n' | neb triage`) and a person who
presses Ctrl-D both mean "stop here", and nothing is lost by stopping, since
an undecided entry is simply still in the inbox. There is no timeout on a
non-terminal stdin either: a pipe that stays open is a writer still deciding.

The one case where stopping would lose something is an error, as §R27 asks:
end of input while a title is waiting to be used, after `t <title>` or after
`t` alone, is refused (`triage_title_lost`, exit 1), naming the entry, the
title, and the `neb promote <entry> --title …` that would use it.

Reverses if `triage` ever gains a prompt whose answer cannot be left for
later, which would then fail at end of input.

## Machine settings are read and written under `--root`

**Alternative:** Forbid access to machine settings when `--root` is set.

**Cost:** A root-scoped invocation can read or write state outside the corpus.

This departs from clause (d) of STD-01@2 §R28, which keeps an invocation
scoped by `--root` from reading or writing state outside that root. Two
machine settings are used under `--root` by design:

- **`~/.config/nebula/observatory-root`** is read by `show`, `cite`,
  `handoff` and `config observatory-root` whatever `--root` says, since where
  the Observatory checkout is belongs to the machine, not to any corpus, and
  the corpus is synced between machines.
- **`~/.config/nebula/root`** is written by `init --set-root` under `--root`,
  since making a corpus the machine default is the point of that flag.

`--root` selects a corpus, and neither setting belongs to one. Clause (c), a
flag accepted and then ignored, is met: `--no-commit` written before a verb
that never commits is refused rather than ignored. Reverses if a corpus ever
carries its own Observatory checkout, or if `--root` is ever used to sandbox a
run, in which case both settings would need an override of their own.

## Which refusals are usage errors

**Code anchors:** `crates/neb/src/render/error.rs::exit`

**Alternative:** Treat every refusal as a failure or classify solely by its code.

**Cost:** A refusal needs context to distinguish command-line usage from corpus or input state.

STD-01@2 §R20 gives a usage error exit 2 and a failure exit 1. `neb` decides
which in one place, `exit` in `crates/neb/src/render/error.rs`, from the class
core gives each variant (see the next decision), and the CLI's own refusals
are made as one or the other. A usage error is an argument no corpus could accept whatever it holds:
a value of the wrong shape (`InvalidId`, `UnusableTitle`, `EmptyKill`,
`AbsoluteUri`, `UnknownReferenceKind`, `InvalidObservatoryId`, an empty
`--root`, a relative path given to `config observatory-root`), flags that rule
each other out (`ParentAndReopens`, `SelfLoop`, `refuted` without `--why`), a
verb asked for a form it has none of (`triage --json`), and the CLI's `usage`
refusals. Everything that turns on the corpus, the machine or git is a failure.

Two boundaries are drawn on purpose. `UnsafeId` stays a failure because the id
may have come out of a node file somebody edited rather than off the command
line. A refusal of a line `triage` read from piped input exits 1 whatever its
code, because the command line was fine; `UnusableTitle` from `t !!!` there is
a failure, and from `new "!!!"` a usage error. Reverses for any variant found
to be raised by both an argument and the corpus's contents, which would then
split into two.

## Exit classes live in core beside the codes

**Alternative:** Classify each error in the CLI with a wildcard for new variants.

**Cost:** Core carries a classification that surfaces act on.

Which refusals exit 2 is decided per core variant, and that decision has to
fail the build when a variant is added without one (STD-02@2 §R27, STD-01@2
§R20). `nebula_core::Error` is `#[non_exhaustive]` (STD-02@2 §R11), and that
makes any match on it outside `nebula-core` need a wildcard, so a per-variant
`match` in `neb` would quietly send a new variant to whatever the wildcard
says. The classification therefore lives where the enum is defined: each
`codes!` line in `crates/nebula-core/src/error/class.rs` names a variant's code and
its `ErrorClass`, `Argument` (an argument no corpus could accept, whatever it
holds) or `State` (anything that turns on what the corpus, the machine or git
holds), and `Error::class()` is generated as an exhaustive match with no
wildcard. `RelativeObservatoryRoot` has two lines, split on whether its path
came off the command line (`setting: None`, `Argument`) or out of the setting
file (`State`). `neb`'s `exit` maps `Argument` to exit 2 and `State` to exit
1, with nothing per variant, and the desktop can branch on the same class.

What is given up: core now states a fact that only surfaces act on, though
it is a fact about the refusal's cause rather than about any surface.
Reverses if `Error` stops being `#[non_exhaustive]`, or a surface needs a
split the two classes cannot express.

## An interrupted promotion is finished from a pending-write record

**Alternative:** Report a check finding and ask a person to repair the promotion.

**Cost:** Writes and inbox reads open another file; an unreadable record stops them.

STD-03@2 §R9 asks that recovery of an interrupted multi-step write finish
before any state is exposed, and decide from recorded facts rather than age.
`promote` writes a node and then strikes its inbox line, and a crash between
the two left a live line whose node exists. Two repairs were weighed: a
`check` finding with a repair command, and a durable record the next writer
acts on. The finding cannot work alone. From the files, a promotion stranded
before its strike is indistinguishable from a second capture of the same text
whose promotion must keep refusing as `NodeExists`, so no command could be
named safely, and every lock-free read would go on offering a settled entry
as waiting.

So `promote` writes `<root>/.pending` (`{"op": "promote", "entry", "stamp",
"node"}`) through the durable helper before its first write and removes it
after its last. The take of the corpus lock that enters the critical section
settles any record before the writer's own op: the node exists, so the line is
struck; it does not, so the record goes and the entry stays waiting. The node
is the commit point, because it is written after the record and under the lock
that checked it did not exist. A record this build cannot read, including one
naming an operation it does not know, refuses every writer and the inbox read
until a person removes it (§R9's "refuses and keeps the store closed"). The
record is a guard in the §R4 sense: an error return settles it at once, and an
unwind leaves it for the next writer, as a dead process would.

A one-sided `contradicts` edge takes the lighter repair. Unlike the inbox
line, it is unambiguous, since both halves are one claim, so re-running the
same `link` writes the missing half, and rule 4 names that command. It needs
no record.

What is given up: every write, and every inbox read, opens one more file, and
a garbled record stops writes until someone deals with it. Reverses if a verb
ever writes more than two files, or a second verb needs a record; the record
then becomes a journal of steps rather than one fact per op.

## The root as spelled, every entry below it judged physically

**Code anchors:** `crates/nebula-core/src/fs.rs::open_regular`

**Alternative:** Canonicalize the root and compare resolved paths against it.

**Cost:** Containment depends on checking each permitted entry and must be revisited for multi-component user paths.

STD-05@1 §R6 asks that path containment be decided on the physical path,
canonicalized and checked against an allowlist of roots, and never on the
spelled path alone. nebula reads it this way. The allowlisted root is the
corpus root exactly as `--root`, `$NEBULA_ROOT`, discovery or the machine
setting spelled it, and it is never canonicalized. Containment below it is
decided physically, one entry at a time, by `lstat` rather than by resolving
a whole path:

- ids are single path components (`is_path_safe_id`), so a node path is
  `<root>/nodes/<one name>.md` and nothing else;
- `nodes/` and `inbox/` must be real directories (`refuse_nodes_symlink`,
  `refuse_inbox_symlink`);
- the one path a caller hands back, an `InboxEntry`'s `file`, which
  `settle_inbox` rewrites, is taken only when it is exactly
  `<root>/inbox/<YYYY-MM>.md`. The earlier check was a prefix match on the
  spelled path, which also took `inbox/../<anything>` and a month file under
  a symlinked subdirectory of the inbox, and wrote there (ORB-13152);
- every node file, `config.yaml`, `.lock`, `.pending`, an inbox month file
  and `.gitignore` must be a regular file. The entry is judged with `lstat`
  before it is opened, opened `O_NOFOLLOW | O_NONBLOCK`, and judged again on
  the descriptor (`fs::open_regular`, §R7). A symlink, dangling or not, a
  FIFO, a device, a socket or a directory is `NotRegularFile`, naming the
  entry, and nothing is read from it, written through it or created at its
  far end. A symlink in `nodes/` that opens another node's file there is
  named as that node's alias (`IdMismatch`) instead.

The one symlink followed is `.gitignore`'s, which `init` replaces with a
regular copy of its target because git does not follow it; a target that is
not a regular file is refused rather than read.

Canonicalizing the root is what §R6 would have, and it is ruled out twice.
`AGENTS.md` says to use paths as given, and a corpus reached through a
symlinked root is the normal case rather than an exotic one: every macOS
temporary directory sits under `/var -> /private/var`, so a resolved root
would pass on one platform and fail on the other, change the spelling
discovery reports, and key the lock gate and the root setting by a path the
user never typed. Nothing else is gained by it: nebula opens only the fixed
layout above, and refuses a caller-supplied inbox file that is not in it, so
there is no spelled path whose resolution could leave the tree once each
entry in that layout is judged by `lstat`. What an escape would cost is
bounded too: the corpus belongs to the user running `neb`, the desktop app or
the agent skill, and so does every file an escape could reach; the rule keeps
a link planted in the corpus, or pulled into it with its git history, or a
malformed entry from striking or replacing a file that is not the corpus's,
not one user from another.

Reverses if nebula gains a feature that opens user-supplied paths under the
root (a local reference it reads, an attachment directory, a path argument to
a verb). Such a path can hold several components, any of which can be a
symlink, and has to be canonicalized, or its nearest existing ancestor with
the missing names appended, and checked against the root, as §R6 says.

## Internal module cycles with no declared in-layer order

**Alternative:** Break the cycles and declare an in-layer order.

**Cost:** No gate enforces an in-layer order, so a new module can extend a cycle.

This departs from STD-02@5 §R39, which requires the import graph between
units to be acyclic at every level — including between the top-level modules
of a crate — and requires a layer with more than about ten units to declare
an order inside itself. Measured at `dab0c4b`, `crates/nebula-core/src/` has
20 top-level modules (`config`, `error`, `git`, `id`, `locations`, `lock`,
`lock_holder`, `pending`, `reference`, `settlement`, `stamp`, `check`, `fs`,
`graph`, `migrate`, `model`, `ops`, `store`, `triage`, `verb`) with no
declared in-layer order: [2_design.md](2_design.md)'s "Crates" table names
only seven of them. Import cycles exist between units at that level, for
example `error` ↔ `model` (`error/mod.rs` uses `model::{EdgeType, …}` and
`model.rs` uses `error::{Error, Result}`), `error` ↔ `fs` (`error/mod.rs`
uses `fs_impl::EntryKind` and `fs.rs` uses `error::{Error, Result}`),
`store` ↔ `locations` (`store/mod.rs` uses `locations::Locations` and
`locations.rs` uses `store::Corpus`), and `store` ↔ `pending` (`pending.rs`
uses `store::{Corpus, InboxEntry}` and `store/commit.rs` uses
`pending::PENDING_FILE`). `crates/neb/src/` cycles between `cli`, `output`
and `render` (`cli/mod.rs` uses both, `output.rs` uses `render::Refusal`,
and `render/error.rs` uses `cli::shell_word` beside `render/table.rs` and
`render/report.rs` using `output`), and `apps/desktop/src-tauri/src/` cycles
between `error`, `shortcut` and `state` (`error.rs` uses
`shortcut::ShortcutError` and `shortcut.rs` uses `state::AppState`, which
uses `error::DesktopError`), with `commands` reaching `session` both
directly and through `state`.

The cycles are kept because each edge above is the cheapest true place for
the item: the shared `Error` is named wherever a fallible function returns
it, and the store is named wherever corpus state is opened. What is given up
is machine checking below the crate edge: `scripts/check-dependency-direction.sh`
enforces the `neb` → `nebula-core` direction and never the reverse, but no
gate enforces an order inside `nebula-core` until one is declared, so a new
module can extend a cycle without failing a check. Scope: the three areas
above only. Reverses when `nebula-core` is restructured (the point
"Adopting v5" binds an existing repo): the restructure declares the in-layer
order R39 asks for and breaks the cycles toward it, and this decision is
replaced by that order.

## `nebula-core` keeps twenty top-level modules in one directory

**Alternative:** Group the modules into subdirectories now.

**Cost:** The top-level directory is harder to scan.

This departs from the directory clause of STD-02@5 §R18, which treats more
than about twelve sibling modules with no grouping as a signal to check for
several responsibilities sharing one name. Measured at `dab0c4b`,
`crates/nebula-core/src/` holds the same 20 top-level modules named above in
one directory. The check the rule asks for was done the other way round from
the usual: the modules do not share one responsibility, they are twenty
small ones (`lock` is the lock file, `stamp` is the inbox stamp, `id` is id
validation), and grouping them now would only scatter one layer across
folders before the R39 in-layer order above is decided. What is given up is
scanability of the directory listing, which is what the heuristic protects.
Reverses with the same restructure that settles the R39 order: if the order
groups these modules (for example the persistence cluster `store`, `lock`,
`pending`, `git`, `fs` under one unit), the directories follow the order,
and this decision goes with it.

## The CLI crate reads the environment and spawns the editor

**Alternative:** Move composition and process spawning out of the CLI crate.

**Cost:** A second surface needing the same resolution would have to copy it until a composition unit is split out.

This departs from the v6 form of STD-02@6 §R7, which keeps composition,
adapters, process spawning and every read of the environment out of the CLI
crate. Measured at `dab0c4b`, three files in `neb` do exactly that:
`crates/neb/src/cli/mod.rs` reads `std::env::args_os`, resolves `Locations`
from `std::env::var_os` and `std::env::current_dir`, and (debug builds only)
reads `NEBULA_TEST_GIT_DEADLINE_MS`; `crates/neb/src/cli/editor.rs` reads
`$VISUAL`/`$EDITOR`, creates its temporary file under `std::env::temp_dir`,
and spawns the editor as a child process; and
`crates/neb/src/output/terminal.rs` reads `NO_COLOR` and `TERM` through
`std::env::var_os`. The desktop shell follows the same pattern at its own
surface: `AppState::new` reads the environment once and resolves the root
the way the CLI does.

The line is drawn one edge lower instead: `nebula-core` never reads the
environment or the working directory. Every value above is resolved in `neb`
and passed down as `Locations` (`Locations::from_reader` takes the reader,
so core takes values, not access), which is the posture [AGENTS.md](../../../AGENTS.md)
states — "Core never reads the environment or working directory". The
process-group and deadline mechanics of the editor child are recorded
separately above ("The editor stays in the terminal's process group, with no
deadline", against STD-03@2). What is given up is a composition unit that a
second surface could share: today the CLI crate is that unit, and a second
surface needing the same resolution would copy the three reads rather than
import them. Scope: the three `neb` files and `AppState::new` only. Reverses
if a composition unit is ever split out of `neb`, or a second surface needs
the same resolution: the reads move down with it, and core keeps taking
values.

## Verb-first CLI keeps shared rendering and section handlers

**Alternative:** Split output by command and handlers by noun and verb.

**Cost:** Tracing a command crosses shared renderers and separate argument, dispatch and handler files.

This departs from STD-02@11 §R48 and §R49. At base `027aa273`,
`Command` has 28 top-level variants and no per-command files under
`src/output/`: output is shared between `src/output.rs`, its `terminal`
module, and seven files in `src/render/` (including `mod.rs`). Payloads,
reports, tables and notices are shared across commands; for example node
views and suggestions appear in both creation and promotion. Splitting those
into 28 command files would duplicate or scatter the shared formatting and
its stream/error handling. The cost is that a reader tracing one command's
output must follow its handler into the shared renderer. Scope: the existing
28 top-level commands and their shared output. Revisit when a command gains
a distinct output contract that can be isolated without duplicating shared
rendering, or when the CLI's output layer is redesigned.

The command grammar is verb-first as decided above. `config` is the only
clap noun with subcommands, with two variants, both declared in `cli/args.rs`
instead of `command/config.rs`; no noun has four or more clap verbs. The
28 top-level variants' arguments remain together in `args.rs`, while their
handlers live in six files grouped by the help sections under
`cli/commands/`. This keeps the clap tree and the lifecycle-oriented help
sections easy to inspect together and preserves the existing public grammar.
The cost is that command arguments, dispatch and handlers are in separate
places, and section files can grow. Scope: those 28 commands and the
two-variant `config` noun. Revisit if a noun reaches four clap verbs or a
section becomes hard to navigate; split by noun and verb at that point.

STD-02@11 §R51 is enforced by the workspace Clippy gate with its default
seven-parameter threshold and `-D warnings`. The three formerly exempt
handlers (`new`, `promote`, `cite`) now take named argument structs. The
workspace Clippy pass reports zero remaining offenders; no count deviation
is needed.

## Task References

- ORB-13077 — records the nebula side of an Observatory hand-off.
- ORB-13152 — exposed an inbox path containment escape.
- ORB-13190 — moves the short review cut notice and repeats the full notice on stderr; gives piped trace a line per node.
- ORB-13191 — gives limited JSON review its count and truncation envelope.
- ORB-13193 — establishes the list table layout.
- ORB-13209 — identified the `show --at` and `log` date disagreement.
- ORB-13261 — split the integration suites into area modules.
