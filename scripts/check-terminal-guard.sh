#!/usr/bin/env bash
# scripts/check-terminal-guard.sh — the part of STD-02 §R15 and STD-01 §R17 that
# Clippy cannot state.
#
# Stream access is Clippy's, as STD-02 §R6 orders: `clippy.toml` bans
# `std::io::stdout`, `std::io::stderr` and `IsTerminal::is_terminal`, the
# workspace lints deny `print!`, `eprint!` and `dbg!`, and the few places that
# may name a stream carry a reasoned `#![expect(clippy::disallowed_methods)]`
# (the output layer, the desktop's one log subscriber, a test child's stdout).
#
# What remains is a spelling Clippy cannot see: the output module is the one
# colour and terminal gate (STD-01 §R17), so reading `NO_COLOR`,
# `CLICOLOR[_FORCE]`, `TERM` or `COLUMNS`, or the `terminal_size` crate, is
# banned everywhere else. They are string literals and an external crate, not
# paths a `disallowed-*` entry can name.
#
# `crates/` only. Integration tests (`tests/`) are exempt, as is a `//` comment
# line.
set -euo pipefail
script_path=${BASH_SOURCE[0]}
script_dir=${script_path%/*}
[[ "$script_dir" != "$script_path" ]] || script_dir=.
cd "$script_dir/.."

if ! command -v grep >/dev/null 2>&1; then
  echo "terminal-guard: required inspection tool grep is unavailable" >&2
  exit 1
fi

# The module, as `output.rs` or split into `output/`.
OUTPUT=crates/neb/src/output
PATTERN='NO_COLOR|CLICOLOR|"TERM"|COLUMNS|terminal_size'

grep_capture() {
  local destination="$1" context="$2" captured status
  shift 2
  if captured=$(grep "$@"); then
    :
  else
    status=$?
    if ((status == 1)); then
      captured=""
    else
      echo "terminal-guard: grep failed while $context (exit $status)" >&2
      return 2
    fi
  fi
  printf -v "$destination" '%s' "$captured"
}

if ! grep_capture hits "scanning Rust sources under crates" -rnE --include='*.rs' --exclude-dir=tests "$PATTERN" crates; then
  exit 1
fi
if [[ -n "$hits" ]]; then
  if ! grep_capture hits "filtering the output module" -vE "^$OUTPUT(\.rs:|/)" <<<"$hits"; then
    exit 1
  fi
fi
if [[ -n "$hits" ]]; then
  if ! grep_capture hits "filtering comment lines" -vE '^[^:]+:[0-9]+:[[:space:]]*//' <<<"$hits"; then
    exit 1
  fi
fi

if [[ -n "$hits" ]]; then
  echo "$hits" >&2
  echo "terminal-guard: colour and terminal environment names belong to $OUTPUT.rs only; ask it about colour and terminals (stream access is banned by clippy.toml)" >&2
  exit 1
fi
echo "terminal-guard: ok"
