#!/usr/bin/env bash
set -euo pipefail

[[ $# == 1 ]] || { echo 'Usage: archive-release.sh DIST_DIRECTORY' >&2; exit 1; }
directory=$(cd -- "$1" && pwd -P)
archive="$directory.zip"
if [[ -e "$archive" || -L "$archive" || -e "$archive.sha256" || -L "$archive.sha256" ]]; then
    echo 'Archive output must be new' >&2
    exit 1
fi
name=$(basename -- "$directory")
cd -- "$directory/.."
7z a -tzip -mx=5 "$archive" "./$name"
7z t "$archive"
sha256sum -- "$name.zip" > "$name.zip.sha256"
