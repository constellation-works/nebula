# Architecture

Core owns corpus behavior; the CLI and desktop are surfaces that may depend on core. External library dependencies follow the manifests. The sibling imports below state the current permitted module edges; change them alongside the implementation and dependency-direction policy.

## `neb`

```text
lib.rs  Provides the command-line interface over the core corpus; imports cli.
main.rs  Starts the command-line application; imports no sibling modules.
cli/  Parses command-line arguments and dispatches operations; imports env, output, render.
env.rs  Resolves surface environment inputs and describes them; imports output.
output.rs  Owns terminal output and stream behavior; imports render.
render/  Renders core results for the terminal; imports cli, output.
```

## `nebula-core`

```text
lib.rs  Provides the shared corpus and lineage library; imports check, config, error, fs, git, graph, locations, lock, `lock_holder`, migrate, model, ops, reference, settlement, store, triage, verb.
check/  Checks corpus invariants without changing data; imports config, error, fs, graph, model, pending, reference, store.
config.rs  Defines and reads corpus configuration; imports error, fs, locations, reference.
error/  Defines typed core errors; imports fs, `lock_holder`, model, reference, settlement.
fs.rs  Provides durable private filesystem operations; imports error.
git.rs  Runs git through the kit's `cw-git`; imports error, fs, locations.
graph/  Builds and queries the lineage graph; imports error, id, model, reference, stamp, store.
id.rs  Creates and validates corpus and node identifiers; imports error, stamp.
locations.rs  Resolves paths from surface-supplied inputs; imports error, fs, git, store.
lock.rs  Coordinates corpus and machine settings locks; imports error, fs, `lock_holder`.
lock_holder.rs  Describes the holder of a lock; imports no sibling modules.
migrate/  Migrates corpus schemas; imports config, error, fs, git, id, locations, lock, model, store.
model.rs  Defines and serializes the node schema; imports config, error, fs, id, reference.
ops/  Implements corpus mutations and commits; imports config, error, fs, graph, id, locations, lock, model, pending, reference, stamp, store.
pending.rs  Records and recovers interrupted multi-file writes; imports error, fs, store.
reference.rs  Defines and resolves reference vocabulary; imports error, fs.
settlement.rs  Describes settled inbox entries; imports no sibling modules.
stamp.rs  Formats and parses dates and inbox stamps; imports no sibling modules.
store/  Reads and writes corpus data; imports config, error, fs, git, id, locations, lock, model, pending, settlement, stamp.
triage.rs  Coordinates interactive inbox triage; imports error, graph, ops, stamp, store, verb.
verb.rs  Provides locked corpus write and read entry points; imports config, error, graph, locations, lock, migrate, model, ops, reference, store.
```

## `nebula-desktop`

```text
lib.rs  Composes the desktop application; imports commands, error, settings, shortcut, state, tray.
main.rs  Starts the desktop application; imports no sibling modules.
commands.rs  Exposes desktop commands to the webview; imports error, session, shortcut, state, tray, watcher.
error.rs  Translates desktop errors for the webview; imports shortcut.
session.rs  Connects desktop operations to the core corpus; imports error.
settings.rs  Persists desktop settings; imports no sibling modules.
shortcut.rs  Manages the capture shortcut and window; imports settings, state.
state.rs  Holds desktop application state; imports error, session, settings.
tray.rs  Manages the menu bar and its actions; imports error, session, shortcut, state.
watcher.rs  Notifies windows of corpus changes; imports tray.
```
