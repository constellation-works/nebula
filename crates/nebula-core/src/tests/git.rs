//! Unit tests for `git`.

#![expect(
    clippy::disallowed_methods,
    reason = "Git discovery fixtures create .git entries and use their physical paths"
)]

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::git::{self, *};

#[test]
fn commit_gets_the_longer_deadline_and_the_override_is_per_thread() {
    // A fresh thread, so no other test's override is in force on it.
    let clean = std::thread::spawn(|| {
        assert_eq!(deadline_for("commit"), GIT_COMMIT_DEADLINE);
        assert_eq!(deadline_for("log"), GIT_DEADLINE);
        {
            let _short = GitDeadlineOverride::new(Duration::from_millis(5));
            assert_eq!(deadline_for("commit"), Duration::from_millis(5));
            let other = std::thread::spawn(|| deadline_for("commit"));
            assert_eq!(other.join().unwrap(), GIT_COMMIT_DEADLINE);
        }
        assert_eq!(deadline_for("commit"), GIT_COMMIT_DEADLINE);
    });
    clean.join().unwrap();
}

/// Every variable this git says selects a repository is dropped from the
/// environment git runs with: set to nonsense in the operator's environment,
/// none of them moves git off the root it was given. A newer git that adds
/// one cw-git does not drop fails here, which is the prompt to fix the kit.
#[cfg(unix)]
#[test]
fn every_repository_variable_git_names_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let plain = crate::locations::Environment::default();
    let at = GitAt {
        root: &root,
        ceilings: Some(root.as_os_str()),
        environment: &plain,
    };
    let reply = git::at(at)
        .run(&call("rev-parse").flag("--local-env-vars"))
        .expect("git runs");
    let named = String::from_utf8(reply.stdout).unwrap();
    let named: Vec<&str> = named.lines().collect();
    assert!(named.contains(&"GIT_DIR"), "{named:?}");

    let repo = root.join("repo");
    crate::fs_impl::create_private_dir_all(&repo).unwrap();
    git::at(GitAt { root: &repo, ..at })
        .run(&call("init").flag("-q"))
        .expect("git init");
    let elsewhere = root.join("elsewhere");
    let hostile = crate::locations::Environment::new(named.iter().map(|name| {
        (
            std::ffi::OsString::from(name),
            elsewhere.clone().into_os_string(),
        )
    }));
    let reply = git::at(GitAt {
        root: &repo,
        environment: &hostile,
        ..at
    })
    .run(&call("rev-parse").flag("--show-toplevel"))
    .unwrap_or_else(|e| panic!("git followed an inherited variable: {e}"));
    assert_eq!(
        String::from_utf8(reply.stdout).unwrap().trim(),
        repo.to_str().unwrap()
    );
}

/// git's one ceiling is the nearest of the operator's above the root, so its
/// walk ends where [`discovers`] ends; with none above it, `/`.
#[test]
fn the_ceiling_git_gets_is_the_nearest_above_the_root() {
    let (_dir, outer, root) = nested_repository();
    let a = outer.join("a");
    assert_eq!(effective_ceiling(&root, &[]), Path::new("/"));
    assert_eq!(
        effective_ceiling(&root, &[outer.clone(), a.clone(), root.join("below")]),
        a
    );
    assert_eq!(
        effective_ceiling(&root, std::slice::from_ref(&outer)),
        outer
    );
    // The root itself is never a ceiling for its own walk.
    assert_eq!(
        effective_ceiling(&root, std::slice::from_ref(&root)),
        Path::new("/")
    );
}

/// git, run through the runner, finds the repository [`repository_expected`]
/// finds, and stops where it stops.
#[cfg(unix)]
#[test]
fn git_discovers_what_repository_expected_discovers() {
    let (_dir, outer, root) = nested_repository();
    std::fs::remove_dir(outer.join(".git")).unwrap();
    let plain = crate::locations::Environment::default();
    let at = GitAt {
        root: &outer,
        ceilings: None,
        environment: &plain,
    };
    git::at(at).run(&call("init").flag("-q")).expect("git init");
    let inside = |ceilings: Option<&OsStr>| {
        let at = GitAt {
            root: &root,
            ceilings,
            environment: &plain,
        };
        let found = git::at(at)
            .run(&call("rev-parse").flag("--is-inside-work-tree"))
            .is_ok();
        assert_eq!(found, repository_expected(at), "{ceilings:?}");
        found
    };
    assert!(inside(None));
    assert!(!inside(Some(outer.join("a").as_os_str())));
    assert!(inside(Some(root.as_os_str())));
}

/// `outer/.git` and a corpus two levels below it, resolved, so the walk
/// and the ceilings compare the same spelling on every platform.
fn nested_repository() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let outer = std::fs::canonicalize(dir.path()).unwrap().join("outer");
    let root = outer.join("a").join("corpus");
    crate::fs_impl::create_private_dir_all(&root).unwrap();
    std::fs::create_dir(outer.join(".git")).unwrap();
    (dir, outer, root)
}

#[test]
fn a_repository_is_found_at_or_above_the_root() {
    let (_dir, outer, root) = nested_repository();
    assert!(discovers(&root, &[]));
    assert!(discovers(&outer, &[]));
    // What is in `.git` is not read: a repository git cannot use is
    // still one, which is the point.
    assert!(discovers(&root, &[root.join("elsewhere")]));
}

#[test]
fn a_ceiling_stops_the_walk_before_it_but_never_at_the_root() {
    let (_dir, outer, root) = nested_repository();
    let a = outer.join("a");
    assert!(!discovers(&root, std::slice::from_ref(&a)));
    assert!(!discovers(&root, std::slice::from_ref(&outer)));
    // The root itself is always looked in, as git looks in its own
    // working directory whatever the ceilings say.
    assert!(discovers(&outer, std::slice::from_ref(&outer)));
}

#[test]
fn a_gitdir_file_names_a_repository_and_any_other_file_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let dot_git = root.join(".git");
    crate::fs_impl::write_private_atomic(&dot_git, b"not a pointer\n").unwrap();
    assert!(!names_a_repository(&dot_git));
    crate::fs_impl::write_private_atomic(&dot_git, b"gitdir: ../elsewhere/.git\n").unwrap();
    assert!(names_a_repository(&dot_git));
    assert!(discovers(&root, &[]));
}

#[test]
fn ceilings_are_read_as_git_reads_them() {
    let (_dir, outer, _root) = nested_repository();
    let missing = outer.join("missing");
    let joined = |parts: &[&Path]| {
        let mut value = std::ffi::OsString::new();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                value.push(":");
            }
            value.push(part);
        }
        value
    };
    // Relative and unresolvable entries are dropped; the rest resolve.
    assert_eq!(
        ceiling_directories(Some(
            joined(&[Path::new("relative"), &missing, &outer.join("a").join("..")]).as_os_str()
        )),
        std::slice::from_ref(&outer)
    );
    // After an empty entry, entries are taken as written.
    assert_eq!(
        ceiling_directories(Some(joined(&[Path::new(""), &missing]).as_os_str())),
        [missing]
    );
    assert!(ceiling_directories(None).is_empty());
}
