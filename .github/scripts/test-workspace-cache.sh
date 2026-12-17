#!/usr/bin/env bash
# Only for disposable Linux checkouts. Cargo's test profile lives in debug.
set -euo pipefail
export LC_ALL=C
if [[ ${CARGO_BUILD_BUILD_DIR:-} != "$PWD/target/ci-build" ]]; then
  echo "This script requires the verification checkout's target/ci-build." >&2
  exit 1
fi
build=$CARGO_BUILD_BUILD_DIR/debug
cache=target/test-workspace
inputs=target/test-workspace-inputs

case "$1" in
  prepare)
    # Keep even a partial cache extraction outside Cargo's build directory.
    mkdir -p target
    if [[ -d "$cache" ]]; then
      mv "$cache" "$cache-restored"
    fi
    cache=$cache-restored

    # Include files read by include_bytes!, include_str! and build scripts
    # outside crates/. Hash checkout bytes, independent of Git history and mtimes.
    git ls-files -z | xargs -0 -r sha256sum --zero -- | sort -z > "$inputs"
    if [[ -z "${WORKSPACE_CACHE_KEY:-}" || ! -s "$cache/inputs" || ! -d "$cache/debug" ]]; then
      echo "No workspace snapshot to reuse."
      exit 0
    fi
    if [[ -n $(find "$cache/debug" -type f -newer "$inputs" -print -quit) ]]; then
      echo "Workspace snapshot is ahead of the runner clock. Building from source."
      exit 0
    fi

    # Only identical (checksum, path) pairs may predate Cargo's dep-info.
    # Explicitly refresh changes even when the branch predates the cached build.
    # In sha256sum --zero output, everything after the two spaces is the path.
    comm -z -12 "$inputs" "$cache/inputs" | cut -z -d' ' -f3- |
      xargs -0 -r touch -h -d @1 --
    comm -z -23 "$inputs" "$cache/inputs" | cut -z -d' ' -f3- |
      xargs -0 -r touch -h --
    # A new module path can change resolution without appearing in the old
    # dep-info (e.g. foo.rs alongside foo/mod.rs). Recheck that crate's root
    # when the set of paths changes, including removals and renames.
    cut -z -d' ' -f3- "$inputs" "$cache/inputs" | sort -z | uniq -zu |
      while IFS= read -r -d '' path; do
        if [[ $path =~ ^(crates/[a-z0-9-]+)/src/ ]]; then
          touch -ch -- "${BASH_REMATCH[1]}/src/lib.rs"
        fi
      done
    mkdir -p "$build"
    cp -a "$cache/debug/." "$build/"
    ;;
  collect)
    # Leave dependencies to rust-cache. The game embeds the current revision
    # and source identity, so none of its units belong in this snapshot.
    mkdir -p "$cache/debug"/{.fingerprint,build,deps}
    shopt -s nullglob
    for path in "$build"/{.fingerprint,build}/reverserally-* "$build"/deps/{lib,}reverserally_*; do
      case "${path##*/}" in
        reverserally-game-*|reverserally_game-*|libreverserally_game-*) continue ;;
      esac
      mv "$path" "$cache/debug/${path#"$build"/}"
    done
    mv "$inputs" "$cache/inputs"
    ;;
  *) echo "Expected prepare or collect" >&2; exit 1 ;;
esac
