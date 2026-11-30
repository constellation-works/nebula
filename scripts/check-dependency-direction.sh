#!/usr/bin/env bash
# scripts/check-dependency-direction.sh — STD-02 §R1–R7, §R16, §R17 for this
# workspace.
#
# From source files alone (no build, no network, no jq), so it runs in
# `make ci-fast` as well as CI:
#
#   1. Crate edges. Every member listed in the root Cargo.toml's
#      `[workspace] members` needs a policy below. A crate may depend only on
#      the workspace crates in its allowlist, only on the kit crates (`cw-*`,
#      from constellation-works/satellites) in its kit allowlist, and never on
#      the external crates in its banlist. Dev-dependencies are exempt. A
#      member without a policy fails the check, so a new member forces a
#      decision.
#   2. Kit pins. Every kit crate in the root Cargo.toml's
#      `[workspace.dependencies]` is a git dependency on satellites pinned to
#      a `rev`, and all of them to the same one.
#   3. Grep bans over non-test Rust sources.
#
# The layering is written down in docs/design/_archived/v0.2/2_architecture.md
# ("Layering, enforced"); change it and this script in the same commit
# (STD-02 §R6).
set -euo pipefail
script_path=${BASH_SOURCE[0]}
script_dir=${script_path%/*}
[[ "$script_dir" != "$script_path" ]] || script_dir=.
cd "$script_dir/.."

fail=0
err() { echo "dependency-direction: $*" >&2; fail=1; }

for tool in awk grep; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    err "required inspection tool $tool is unavailable"
  fi
done
if [[ "$fail" -ne 0 ]]; then
  exit "$fail"
fi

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
      err "grep failed while $context (exit $status)"
      return 2
    fi
  fi
  printf -v "$destination" '%s' "$captured"
}

# --- 1. crate policies -------------------------------------------------------
# policy <crate> sets ALLOWED (workspace crates), KIT (cw-kit crates) and
# BANNED (external crates, shell patterns allowed); it fails for a crate with
# no policy.
policy() {
  case "$1" in
    nebula-core)
      ALLOWED=""
      # Every git child runs through cw-git (crate::git); it brings
      # cw-supervise and cw-base, which core does not name itself.
      KIT="cw-git"
      # Core is pure with respect to presentation: it never parses arguments,
      # draws on a terminal, installs a log subscriber, or knows about the
      # desktop shell or its file watcher. Those belong to the surfaces.
      BANNED="clap clap_complete shlex tauri* notify tracing-subscriber anstream anstyle crossterm termcolor"
      ;;
    neb)
      ALLOWED="nebula-core"
      KIT=""
      BANNED=""
      ;;
    nebula-desktop)
      ALLOWED="nebula-core"
      KIT=""
      BANNED=""
      ;;
    *) return 1 ;;
  esac
}

# The member paths in the root Cargo.toml's `[workspace] members` array.
workspace_members() {
  awk '
    /^\[/ { in_ws = ($0 ~ /^\[workspace\][[:space:]]*$/); in_members = 0 }
    in_ws && /^[[:space:]]*members[[:space:]]*=/ { in_members = 1 }
    in_members {
      line = $0
      sub(/#.*/, "", line)
      while (match(line, /"[^"]*"/)) {
        print substr(line, RSTART + 1, RLENGTH - 2)
        line = substr(line, RSTART + RLENGTH)
      }
      if ($0 ~ /\]/) in_members = 0
    }
  ' Cargo.toml
}

package_name() {
  awk -F'"' '
    /^\[/ { in_pkg = ($0 ~ /^\[package\][[:space:]]*$/); next }
    in_pkg && /^name[[:space:]]*=/ { print $2; exit }
  ' "$1"
}

# The dependency names declared in a Cargo.toml's non-dev tables:
# [dependencies], [build-dependencies] and their target-specific forms, plus
# the [dependencies.<name>] table form. Resolve package renames, including
# inherited workspace dependencies, before checking the crate policy.
declared_deps() {
  awk '
    function without_comment(value, i, char, quoted, escaped) {
      for (i = 1; i <= length(value); i++) {
        char = substr(value, i, 1)
        if (escaped) { escaped = 0; continue }
        if (char == "\\" && quoted) { escaped = 1; continue }
        if (char == "\"") quoted = !quoted
        if (char == "#" && !quoted) return substr(value, 1, i - 1)
      }
      return value
    }
    function package_from(value, name) {
      if (!match(value, /(^|[,{[:space:]])package[[:space:]]*=[[:space:]]*"[^"]+"/)) return ""
      name = substr(value, RSTART, RLENGTH)
      sub(/^[^"]*"/, "", name)
      sub(/"$/, "", name)
      return name
    }
    function inherited(value) {
      return value ~ /(^|[,{[:space:]])workspace[[:space:]]*=[[:space:]]*true/
    }
    function add_entry(alias, value, name) {
      name = package_from(value)
      if (source == "workspace") {
        workspace_package[alias] = name == "" ? alias : name
      } else {
        deps[++dep_count] = alias
        dep_package[dep_count] = name
        dep_inherited[dep_count] = inherited(value)
      }
    }
    function finish_table() {
      if (table_alias != "") add_entry(table_alias, table_value)
      table_alias = ""
      table_value = ""
    }
    FNR == 1 {
      finish_table()
      source = FILENAME == ARGV[1] ? "workspace" : "crate"
      section = ""
    }
    /^\[/ {
      finish_table()
      header = $0
      sub(/[[:space:]]*#.*/, "", header)
      section = ""
      if (source == "workspace") {
        if (header ~ /^\[workspace\.dependencies\][[:space:]]*$/) section = "deps"
        if (header ~ /^\[workspace\.dependencies\.[A-Za-z0-9_-]+\][[:space:]]*$/) {
          table_alias = header
          sub(/.*\./, "", table_alias)
          sub(/\].*/, "", table_alias)
        }
      } else {
        if (header ~ /^\[(target\..*\.)?(build-)?dependencies\][[:space:]]*$/) section = "deps"
        if (header ~ /^\[(target\..*\.)?(build-)?dependencies\.[A-Za-z0-9_-]+\][[:space:]]*$/) {
          table_alias = header
          sub(/.*\./, "", table_alias)
          sub(/\].*/, "", table_alias)
        }
      }
      next
    }
    table_alias != "" { table_value = table_value " " without_comment($0); next }
    inline_alias != "" {
      inline_value = inline_value " " without_comment($0)
      if ($0 ~ /}/) {
        add_entry(inline_alias, inline_value)
        inline_alias = ""
        inline_value = ""
      }
      next
    }
    section == "deps" && /^[[:space:]]*[A-Za-z0-9_-]+(\.workspace)?[[:space:]]*=/ {
      alias = $0
      sub(/^[[:space:]]*/, "", alias)
      sub(/[[:space:]]*=.*/, "", alias)
      value = without_comment($0)
      sub(/^[^=]*=/, "", value)
      if (alias ~ /\.workspace$/) {
        sub(/\.workspace$/, "", alias)
        value = "workspace = true " value
      }
      if (value ~ /\{/ && value !~ /}/) {
        inline_alias = alias
        inline_value = value
      } else {
        add_entry(alias, value)
      }
    }
    END {
      finish_table()
      for (i = 1; i <= dep_count; i++) {
        alias = deps[i]
        if (dep_inherited[i]) {
          if (alias in workspace_package) print workspace_package[alias]
          else print "!unresolved-workspace-dependency:" alias
        } else if (dep_package[i] != "") {
          print dep_package[i]
        } else {
          print alias
        }
      }
    }
  ' Cargo.toml "$1"
}

# matches <word> <space-separated patterns>
matches() {
  local word="$1" pattern
  for pattern in $2; do
    # shellcheck disable=SC2053 # the pattern is a glob on purpose
    [[ "$word" == $pattern ]] && return 0
  done
  return 1
}

members=""
internal=""
if workspace_list=$(workspace_members); then
  :
else
  err "failed to enumerate workspace members from Cargo.toml with awk"
  exit "$fail"
fi
while IFS= read -r member; do
  [[ -n "$member" ]] || continue
  manifest="$member/Cargo.toml"
  if [[ ! -f "$manifest" ]]; then
    err "workspace member '$member' has no $manifest"
    continue
  fi
  members="$members $manifest"
  if crate_name=$(package_name "$manifest"); then
    internal="$internal $crate_name"
  else
    err "failed to read the package name from $manifest with awk"
  fi
done <<<"$workspace_list"

if [[ -z "$members" ]]; then
  err "found no workspace members in Cargo.toml"
fi

for manifest in $members; do
  if crate=$(package_name "$manifest"); then
    :
  else
    err "failed to read the package name from $manifest with awk"
    continue
  fi
  if ! policy "$crate"; then
    err "crate '$crate' ($manifest) has no policy; add one to scripts/check-dependency-direction.sh and to the layering in docs/design/_archived/v0.2/2_architecture.md"
    continue
  fi
  if dependency_list=$(declared_deps "$manifest"); then
    :
  else
    err "failed to inspect dependencies in $manifest with awk"
    continue
  fi
  while IFS= read -r dep; do
    [[ -n "$dep" ]] || continue
    if [[ "$dep" == !unresolved-workspace-dependency:* ]]; then
      err "$crate inherits an undeclared workspace dependency ${dep#*:} ($manifest)"
    elif matches "$dep" "$internal"; then
      matches "$dep" "$ALLOWED" || err "$crate must not depend on workspace crate $dep ($manifest)"
    elif [[ "$dep" == cw-* ]]; then
      matches "$dep" "$KIT" || err "$crate must not depend on kit crate $dep ($manifest)"
    elif matches "$dep" "$BANNED"; then
      err "$crate must not depend on $dep ($manifest): a surface crate in the core"
    fi
  done <<<"$dependency_list"
done

# --- 2. kit pins -------------------------------------------------------------
# Each `cw-* = { ... }` line of the root `[workspace.dependencies]`, one per
# line, as `<name> <git url> <rev>`; a field it lacks is printed as `-`.
kit_pins() {
  awk '
    /^\[/ { in_deps = ($0 ~ /^\[workspace\.dependencies\][[:space:]]*$/); next }
    in_deps && /^[[:space:]]*cw-[A-Za-z0-9_-]+[[:space:]]*=/ {
      line = $0
      name = line; sub(/^[[:space:]]*/, "", name); sub(/[[:space:]]*=.*/, "", name)
      git = "-"; rev = "-"
      if (match(line, /git[[:space:]]*=[[:space:]]*"[^"]*"/)) {
        git = substr(line, RSTART, RLENGTH); sub(/^[^"]*"/, "", git); sub(/"$/, "", git)
      }
      if (match(line, /rev[[:space:]]*=[[:space:]]*"[^"]*"/)) {
        rev = substr(line, RSTART, RLENGTH); sub(/^[^"]*"/, "", rev); sub(/"$/, "", rev)
      }
      print name, git, rev
    }
  ' Cargo.toml
}

if pins=$(kit_pins); then
  kit_rev=""
  while read -r name url rev; do
    [[ -n "$name" ]] || continue
    if [[ "$url" != "https://github.com/constellation-works/satellites" ]]; then
      err "kit crate $name is not a git dependency on constellation-works/satellites (Cargo.toml)"
    fi
    if [[ ! "$rev" =~ ^[0-9a-f]{40}$ ]]; then
      err "kit crate $name is not pinned to a full satellites commit (Cargo.toml)"
    elif [[ -z "$kit_rev" ]]; then
      kit_rev="$rev"
    elif [[ "$rev" != "$kit_rev" ]]; then
      err "kit crate $name is pinned to $rev, not $kit_rev like the others (Cargo.toml)"
    fi
  done <<<"$pins"
else
  err "failed to read the kit pins from Cargo.toml with awk"
fi

# --- 3. grep bans ------------------------------------------------------------
# ban <path…> -- <extended-regex> <message>: fail if the pattern appears
# in a non-test, non-comment line of the Rust sources under the paths.
ban() {
  local paths=() hits
  while [[ "$1" != "--" ]]; do
    # A missing path would make grep find nothing and the ban pass silently.
    [[ -e "$1" ]] || err "ban path $1 does not exist"
    paths+=("$1")
    shift
  done
  shift
  if ! grep_capture hits "scanning ${paths[*]}" -rnHE --include='*.rs' --exclude-dir=tests "$1" "${paths[@]}"; then
    return
  fi
  if [[ -n "$hits" ]]; then
    if ! grep_capture hits "filtering comments in ${paths[*]}" -vE '^[^:]+:[0-9]+:[[:space:]]*//' <<<"$hits"; then
      return
    fi
  fi
  if [[ -n "$hits" ]]; then
    echo "$hits" >&2
    err "$2"
  fi
}

# Persisted shapes never fabricate a timestamp on read (STD-02 §R16).
ban crates apps/desktop/src-tauri/src -- 'serde\(default *= *"[A-Za-z_:]*(now|now_utc)"' \
  "a persisted timestamp must not default to the current time"

# Retired paths stay retired (STD-02 §R17). List a path here when you delete a
# module, a script or a crate.
for retired in \
  crates/nebula-core/src/git/supervise.rs \
  crates/nebula-core/src/git/forward.rs \
  crates/nebula-core/src/tests/git_forward.rs; do
  [[ -e "$retired" ]] && err "retired path exists again: $retired"
done

if [[ "$fail" -eq 0 ]]; then
  echo "dependency-direction: ok"
fi
exit "$fail"
