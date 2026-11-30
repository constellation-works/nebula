//! Provides the shared corpus and lineage library; imports check, config, error, fs, git, graph, locations, lock, `lock_holder`, migrate, model, ops, reference, settlement, store, triage, verb.
#![deny(clippy::print_stderr, clippy::print_stdout)]
#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

//! nebula's corpus, as a library.
//!
//! Three consumers sit on one corpus: a CLI a human types at, an agent that
//! runs the CLI, and a desktop app that draws the graph. This crate is what
//! they agree on. See `docs/design/_archived/v0.2/2_architecture.md`.
//!
//! The rule: **core is pure with respect to the outside world's presentation.**
//! It reads and writes corpus files and nothing else. No terminal, no colour,
//! no clap, no `println!`, no process exit codes, and no `anyhow` — every
//! public function returns [`Result<T, Error>`](Error) and every value it
//! returns is `serde::Serialize`, so the CLI's `--json` output and the
//! desktop's IPC payload are the same value and there is no second schema to
//! drift. (The CLI serialises it with every absent field stated as `null`,
//! where these types leave out what the corpus files store by omission.)
//!
//! One thing reaches past the files: git. Every git child goes through one
//! runner (`git`, over the kit's `cw-git`), and while one is live the runner
//! holds SIGINT, SIGTERM and SIGHUP so that stopping nebula stops git first;
//! the signal is delivered again, with its old disposition, once git is gone.
//!
//! Module map:
//!
//! - `reference` the reference kind vocabulary and Observatory resolution, a leaf every layer shares
//! - [`model`]  the file format: [`Node`], [`Status`], [`Edge`], [`Reference`], [`Note`]
//! - `locations` [`Locations`]: the resolved environment every surface builds once and hands down
//! - [`store`]  [`Corpus`]: where it lives, loading, saving, the inbox
//! - [`fs`]     the one durable write path: fsync, rename, owner-only modes
//! - `lock`    [`CorpusLock`]: the advisory `.lock` every write holds, and reads never do
//! - `pending` the `.pending` record that lets the next writer finish an interrupted promotion
//! - `git`     the one way git is run: own process group, deadline, bounded output
//! - `id`      node ids from a title or a capture, and the rules an id is held to
//! - `stamp`   today's date and inbox stamps, written and read back
//! - [`graph`]  [`Graph`] and the pure queries over it, `near` included
//! - [`ops`]    the mutations, each enforcing its point-of-action invariants
//! - [`check`]  the invariant checker, consuming the `reference` vocabulary
//! - [`triage`] [`Triage`]: the inbox one entry at a time, through the ops above
//! - [`verb`]   one call per command: the lock, the write, the commit, then the advice
//! - [`migrate`] v1 → v2, with its own lenient v1 model kept private
//!
//! The public API is exactly what this file names. A consumer that needs more
//! is a signal to add an API, not to reach in.
//!
//! ```no_run
//! use nebula_core::{Corpus, Locations, graph};
//!
//! // A surface builds this once, from its own environment and working
//! // directory; core never reads either.
//! let locations = Locations::default();
//! let corpus = Corpus::open(&locations, None)?;
//! for node in corpus.query(graph::export)?.nodes {
//!     println!("{} {}", node.id, node.title);
//! }
//! # Ok::<(), nebula_core::Error>(())
//! ```

mod config;
mod error;
mod git;
mod id;
mod locations;
mod lock;
mod lock_holder;
mod pending;
mod reference;
mod settlement;
mod stamp;

#[path = "check/mod.rs"]
mod check_impl;
#[path = "fs.rs"]
mod fs_impl;
#[path = "graph/mod.rs"]
mod graph_impl;
#[path = "migrate/mod.rs"]
mod migrate_impl;
mod model;
#[path = "ops/mod.rs"]
mod ops_impl;
mod store;
#[path = "triage.rs"]
mod triage_impl;
#[path = "verb.rs"]
mod verb_impl;

/// The invariant checker. Only the items this module re-exports are public.
pub mod check {
    pub use crate::check_impl::*;
}

/// Durable, owner-only writes. Only the items this module re-exports are public.
pub mod fs {
    pub use crate::fs_impl::*;
}

/// Pure queries over a [`Graph`](crate::Graph).
pub mod graph {
    pub use crate::graph_impl::*;
}

/// v1 → v2 migration.
pub mod migrate {
    pub use crate::migrate_impl::*;
}

/// Mutations. Each one holds the corpus lock across its write.
pub mod ops {
    pub use crate::ops_impl::capture_locked as capture;
    pub use crate::ops_impl::*;
}

/// The inbox, one entry at a time.
pub mod triage {
    pub use crate::triage_impl::*;
}

/// One call per command: the lock, the write, the commit, then the advice.
pub mod verb {
    pub use crate::check_impl::run_corpus as check;
    pub use crate::verb_impl::capture_locked as capture;
    pub use crate::verb_impl::*;
}

#[cfg(test)]
mod tests;

pub use check::{Finding, Report, Severity};
pub use config::{
    CommitSetting, OBSERVATORY_ROOT_ENV, ObservatoryRoot, ObservatorySource, SCHEMA_VERSION,
};
pub use error::{Error, ErrorClass, Result};
#[cfg(debug_assertions)]
#[doc(hidden)]
pub use git::GitDeadlineOverride;
pub use git::{GIT_COMMIT_DEADLINE, GIT_DEADLINE, GIT_OUTPUT_CAP, GIT_TERMINATION_GRACE};
pub use graph::{
    Band, Direction, EdgeRecord, Graph, GraphExport, HYPOTHESIS_DAYS, INBOX_DAYS, Impact, Listing,
    NEAR_DEFAULT, Near, Neighbour, NodeSummary, NodeView, ObservatoryLink, OpenItem, OpenReport,
    ReviewItem, ReviewReport, ReviewRule, SEED_DAYS, TagCount, TagCounts, Touched, Trace, TraceHop,
    TraceNode, Via,
};
pub use locations::{
    ENV_VARS as CORE_ENV_VARS, EnvVar, Environment, GIT_CEILING_DIRECTORIES_ENV, HOME_ENV,
    Locations, NEBULA_READ_ONLY_ENV, NEBULA_ROOT_ENV, ORBIT_RUN_ID_ENV, ORBIT_TASK_ID_ENV, PWD_ENV,
    WriteIntent, XDG_STATE_HOME_ENV,
};
pub use lock::{CorpusLock, LOCK_FILE, LOCK_WAIT};
pub use lock_holder::LockHolder;
pub use migrate::{MigrationReport, NodeMigration};
pub use model::{Closed, Doc, Edge, EdgeType, HUMAN, Node, Note, Origin, Reference, Status};
pub use ops::{
    Captured, Citation, Cited, CloseTag, Created, DroppedLegacy, HandedOff, Handoff, Initialized,
    NewNode, Promotion, Retagged, StatusChange,
};
pub use reference::OBSERVATORY;
pub use settlement::Settlement;
pub use store::{CommitOutcome, Committed, Corpus, HistoryEntry, Inbox, InboxEntry};
pub use triage::Triage;
