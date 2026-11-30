//! Runs git through the kit's `cw-git`; imports error, fs, locations.
//! The one way nebula runs git.
//!
//! Every git child goes through [`at`] and a [`cw_git::Call`], because each
//! one can stall on something nebula does not control — a `pre-commit` hook,
//! a credential helper, a filter — and a stalled git used to take the corpus
//! lock with it and, when `neb` was killed, outlive it and commit the next
//! writer's work under its own message. `cw-git` runs each one over
//! `cw-supervise`, so a git child here:
//!
//! - leads its own process group, so it and everything it starts are
//!   signalled as one (STD-03 §R11);
//! - has a named deadline ([`GIT_DEADLINE`], [`GIT_COMMIT_DEADLINE`]), after
//!   which the group gets SIGTERM and SIGCONT, up to [`GIT_TERMINATION_GRACE`]
//!   (ending early once git itself has exited), and SIGKILL (§R12, §R22);
//! - is followed by a SIGKILL sweep of its group on every way out, a clean
//!   exit included, before it is reaped (§R13, §R14);
//! - has its stdout captured up to the call's cap, [`GIT_OUTPUT_CAP`], past
//!   which git is stopped and nothing it said is parsed, and its stderr kept
//!   to the first 64 KiB, a cut ending in `[stderr truncated]` (§R15);
//! - runs with the operator's environment the surface captured
//!   ([`crate::Locations`]), less every variable that would point git at
//!   another repository, so it acts on the root it was given (STD-05 §R7),
//!   and with one `GIT_CEILING_DIRECTORIES` entry: the one that stops
//!   [`repository_expected`]'s walk, so git's repository discovery and
//!   nebula's are one walk.
//!
//! A timed-out git is [`Error::GitTimedOut`], never a plain failure or a
//! success. While any git child is live, SIGINT, SIGTERM and SIGHUP left at
//! their default are held: one that arrives stops the group the same way,
//! and once the last git is gone it is delivered again, so nebula ends with
//! that signal's conventional status.
//!
//! The rest of the environment is passed through: git is operator-trusted,
//! so the user's identity, signing and hooks still apply (STD-05 §R10 does
//! not bind a trusted child).

use crate::error::Error;
use crate::locations::Environment;
use cw_git::{Call, Git, Rev};
use std::ffi::OsStr;
use std::path::Path;
use std::time::Duration;

mod discovery;

pub(crate) use discovery::repository_expected;
#[cfg(test)]
pub(crate) use discovery::{ceiling_directories, discovers, effective_ceiling, names_a_repository};

/// How long any git command but `commit` may run.
pub const GIT_DEADLINE: Duration = Duration::from_secs(30);

/// How long `git commit` may run. Longer, because it runs the repository's
/// hooks, and a hook that lints or tests is slow on purpose.
pub const GIT_COMMIT_DEADLINE: Duration = Duration::from_secs(120);

/// How long a git group has between SIGTERM and SIGKILL.
pub const GIT_TERMINATION_GRACE: Duration = Duration::from_secs(5);

/// The most standard output a git call may write, in bytes. A call that
/// writes more is stopped, and nothing it wrote is used: a cut listing
/// parsed as if it were whole would be a confident wrong answer.
pub const GIT_OUTPUT_CAP: usize = 1024 * 1024;

/// Where a git command runs: the corpus root it is pointed at, the
/// `GIT_CEILING_DIRECTORIES` value the surface resolved, which
/// [`repository_expected`] reads and from which the child's one ceiling is
/// chosen, so the two walks stop at the same place, and the operator's
/// environment the child runs with.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GitAt<'a> {
    /// The corpus root, as given. Errors name it so.
    pub(crate) root: &'a Path,
    /// `GIT_CEILING_DIRECTORIES`, as given. `None` is no ceiling of the
    /// operator's.
    pub(crate) ceilings: Option<&'a OsStr>,
    /// The operator's environment, as the surface captured it.
    pub(crate) environment: &'a Environment,
}

/// The repository at `at`, as `cw-git` runs git there: on the operator's
/// behalf, at the root resolved as git resolves it, with the one ceiling
/// that stops discovery where [`repository_expected`] stops, nebula's
/// deadline and its grace.
pub(crate) fn at(at: GitAt<'_>) -> Git {
    let (root, ceiling) = discovery::resolved(at);
    Git::operator(root, at.environment.vars())
        .ceiling(ceiling)
        .deadline(deadline_for(""))
        .grace(GIT_TERMINATION_GRACE)
}

/// One `git <subcommand>` call with nebula's deadline for it and its stdout
/// cap, [`GIT_OUTPUT_CAP`].
pub(crate) fn call(subcommand: &'static str) -> Call {
    Call::new(subcommand)
        .deadline(deadline_for(subcommand))
        .stdout_cap(GIT_OUTPUT_CAP)
}

/// A revision nebula wrote or validated, as a call operand. One `cw-git`
/// refuses — empty, or starting with `-`, or holding a NUL or a newline — is
/// [`Error::Git`] about `context`: git was never asked.
pub(crate) fn rev(root: &Path, context: &str, rev: &str) -> Result<Rev, Error> {
    Rev::new(rev).map_err(|error| failed(root, context, error.to_string()))
}

/// The deadline for one command: [`GIT_COMMIT_DEADLINE`] for `commit`,
/// [`GIT_DEADLINE`] for anything else (the kit's object reads included, which
/// take the repository's), unless a debug-build test shortened it.
pub(crate) fn deadline_for(subcommand: &str) -> Duration {
    #[cfg(debug_assertions)]
    if let Some(shortened) = test_deadline() {
        return shortened;
    }
    if subcommand == "commit" {
        GIT_COMMIT_DEADLINE
    } else {
        GIT_DEADLINE
    }
}

/// The library error for a git call about `context` in `root` that gave no
/// answer: git did not start, exited with a code the call does not take as
/// one, ran out of time, said more than its cap, or was stopped by a signal
/// to nebula. By then nothing of git's process group is left.
pub(crate) fn error(root: &Path, context: &str, error: cw_git::Error) -> Error {
    match error {
        cw_git::Error::Failed { stderr, .. } => failed(root, context, stderr),
        cw_git::Error::TimedOut { deadline, .. } => Error::GitTimedOut {
            root: root.to_path_buf(),
            context: context.to_string(),
            after: deadline,
        },
        cw_git::Error::Interrupted { signal, .. } => failed(
            root,
            context,
            format!("stopped because nebula received {}", signal.name()),
        ),
        // The context has always been `start` here: git never ran.
        cw_git::Error::Unavailable(cause) => failed(root, "start", start_failure(&cause)),
        cw_git::Error::OutputLimit { .. }
        | cw_git::Error::Unreadable { .. }
        | cw_git::Error::TooLarge { .. } => failed(
            root,
            context,
            format!(
                "its output passed the {GIT_OUTPUT_CAP}-byte capture limit, so none of it was used"
            ),
        ),
        // An object read's refusal, where a caller has no answer of its own
        // for it: what cw-git says it is.
        other @ (cw_git::Error::RevInvalid { .. }
        | cw_git::Error::RevUnknown { .. }
        | cw_git::Error::NotDirectory { .. }
        | cw_git::Error::NotFile { .. }
        | cw_git::Error::ObjectMissing { .. }) => failed(root, context, other.to_string()),
    }
}

/// Why git could not be started, as the operating system put it.
fn start_failure(error: &(dyn std::error::Error + 'static)) -> String {
    error
        .source()
        .map_or_else(|| error.to_string(), ToString::to_string)
}

/// [`Error::Git`] about `context`, with what git said, trimmed.
pub(crate) fn failed(root: &Path, context: &str, stderr: impl AsRef<str>) -> Error {
    Error::Git {
        root: root.to_path_buf(),
        context: context.to_string(),
        stderr: stderr.as_ref().trim().to_string(),
    }
}

#[cfg(debug_assertions)]
thread_local! {
    static DEADLINE_OVERRIDE: std::cell::Cell<Option<Duration>> =
        const { std::cell::Cell::new(None) };
}

/// A deadline a debug-build test set on this thread. A surface that offers
/// the knob end to end (`neb`, for its timeout tests) reads it and installs a
/// [`GitDeadlineOverride`] for the thread that runs the verb.
#[cfg(debug_assertions)]
fn test_deadline() -> Option<Duration> {
    DEADLINE_OVERRIDE.with(std::cell::Cell::get)
}

/// Test seam, debug builds only: while this guard lives, every git command
/// the current thread runs gets `deadline` in place of [`GIT_DEADLINE`] and
/// [`GIT_COMMIT_DEADLINE`], so a test of a hung hook finishes in seconds.
/// Per thread, so tests running in parallel do not shorten each other's git.
/// It does not exist in a release build, so it can never be a user's knob.
#[cfg(debug_assertions)]
#[doc(hidden)]
#[must_use = "the deadline is back to normal as soon as the guard drops"]
#[derive(Debug)]
pub struct GitDeadlineOverride {
    previous: Option<Duration>,
    not_send: std::marker::PhantomData<*const ()>,
}

#[cfg(debug_assertions)]
impl GitDeadlineOverride {
    /// Shorten every git deadline on this thread to `deadline`.
    pub fn new(deadline: Duration) -> Self {
        Self {
            previous: DEADLINE_OVERRIDE.with(|cell| cell.replace(Some(deadline))),
            not_send: std::marker::PhantomData,
        }
    }
}

#[cfg(debug_assertions)]
impl Drop for GitDeadlineOverride {
    fn drop(&mut self) {
        DEADLINE_OVERRIDE.with(|cell| cell.set(self.previous));
    }
}
