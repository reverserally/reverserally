#!/usr/bin/env bash
# Rehearse a tester update on this machine without publishing anything.
#
#   bash tools/update-rehearsal.sh prepare NEW_DIRECTORY [--port N] [--from VERSION] [--to VERSION]
#   bash tools/update-rehearsal.sh serve DIRECTORY
#
# prepare builds two tester packages of the committed HEAD in a temporary
# worktree, versions FROM and TO (default X-rc.1 and X-rc.2 for a Cargo
# version X-dev). Both trust a throwaway signing key besides the real one and
# check a feed on http://127.0.0.1:PORT. It signs a feed offering TO and
# installs FROM under DIRECTORY/install. serve hosts that feed until Ctrl-C;
# start FROM's game meanwhile and update it. See docs/SETUP.md#make-a-portable-directory.
set -euo pipefail

usage() {
    sed -n '4,5p' "$0" | sed 's/^#   /Usage: /' >&2
    exit 2
}
fail() {
    printf '%s\n' "$*" >&2
    exit 1
}

repository=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
# Native tools need native paths.
native() {
    if command -v cygpath > /dev/null; then cygpath -m "$1"; else printf '%s\n' "$1"; fi
}
[ "$#" -ge 2 ] || usage
command=$1
output=$2
shift 2

if [ "$command" = serve ]; then
    [ "$#" -eq 0 ] || usage
    [ -f "$output/port" ] && [ -d "$output/www" ] || fail "Not a prepared rehearsal: $output"
    exec node -e '
const fs = require("node:fs"), http = require("node:http"), path = require("node:path");
const root = fs.realpathSync(process.argv[1]), port = Number(process.argv[2]);
http.createServer((request, response) => {
  const file = path.join(root, decodeURIComponent(new URL(request.url, "http://local").pathname));
  const found = file.startsWith(root + path.sep) && fs.existsSync(file) && fs.statSync(file).isFile();
  console.log(found ? 200 : 404, request.method, request.url);
  if (!found) return response.writeHead(404).end();
  response.writeHead(200, {
    "content-length": fs.statSync(file).size,
    "content-type": file.endsWith(".json") ? "application/json" : "application/zip",
  });
  fs.createReadStream(file).pipe(response);
}).listen(port, "127.0.0.1", () => console.log(`Serving ${root} on http://127.0.0.1:${port}/; Ctrl-C stops`));
' "$(native "$output/www")" "$(cat "$output/port")"
fi
[ "$command" = prepare ] || usage

port=8765
from=
to=
while [ "$#" -gt 0 ]; do
    [ "$#" -ge 2 ] || usage
    case "$1" in
        --port) port=$2 ;;
        --from) from=$2 ;;
        --to) to=$2 ;;
        *) usage ;;
    esac
    shift 2
done
case "$port" in '' | *[!0-9]*) fail "--port needs a number" ;; esac

case "$(uname -s)/$(uname -m)" in
    MINGW*/x86_64 | MSYS*/x86_64 | CYGWIN*/x86_64) platform=windows-x64 ;;
    Linux/x86_64) platform=linux-x64 ;;
    *) fail "The release builder publishes no update for $(uname -s)/$(uname -m)" ;;
esac
for tool in git node openssl; do
    command -v "$tool" > /dev/null || fail "Missing $tool"
done
# The builder archives with 7z; bsdtar (Windows' own tar.exe) writes the same layout.
archiver=
if command -v 7z > /dev/null; then
    archiver=7z
else
    candidates=(bsdtar)
    if [ -n "${SYSTEMROOT:-}" ] && command -v cygpath > /dev/null; then
        candidates+=("$(cygpath -u "$SYSTEMROOT")/System32/tar.exe")
    fi
    for candidate in "${candidates[@]}"; do
        if "$candidate" --version 2> /dev/null | grep -q bsdtar; then
            archiver=$candidate
            break
        fi
    done
fi
[ -n "$archiver" ] || fail "Missing 7z or bsdtar to write ZIPs"

current=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$repository/Cargo.toml" | head -n 1)
release=${current%-dev}
if [ "$release" = "$current" ] && { [ -z "$from" ] || [ -z "$to" ]; }; then
    fail "Cargo version $current is not X-dev; pass --from and --to"
fi
from=${from:-$release-rc.1}
to=${to:-$release-rc.2}
[ "$from" != "$to" ] || fail "--from and --to must differ"

[ ! -e "$output" ] || fail "Rehearsal output must be new: $output"
if [ -n "$(git -C "$repository" status --porcelain --untracked-files=no)" ]; then
    printf 'Note: uncommitted changes are not rehearsed; prepare builds HEAD.\n' >&2
fi
mkdir -p -- "$output"/keys "$output"/packages "$output"/www/updates "$output"/install
output=$(cd -- "$output" && pwd -P)
printf '%s\n' "$port" > "$output/port"

source="$output/source"
git -C "$repository" worktree add --quiet --detach "$source" HEAD
cleanup() {
    git -C "$repository" worktree remove --force "$source" || true
}
trap cleanup EXIT

# Runtime files are ignored, so the temporary checkout cannot inherit them.
for folder in SDK/Bin ThirdPartyNotices; do
    from_sdk="$repository/third_party/eos/$folder"
    [ -d "$from_sdk" ] || fail "Install the local EOS runtime first (docs/SETUP.md)"
    mkdir -p "$source/third_party/eos/$folder"
    cp -R -- "$from_sdk/." "$source/third_party/eos/$folder/"
done

# A throwaway key that only these two packages trust, and placeholder EOS
# credentials: online play fails in them, which the rehearsal does not need.
openssl genpkey -algorithm ed25519 -out "$output/keys/signing.pem" 2> /dev/null
printf '\n' >> "$source/resources/update-feed.pub"
openssl pkey -in "$output/keys/signing.pem" -pubout >> "$source/resources/update-feed.pub"
cp -- "$repository/docs/eos-config.example.json" "$output/keys/eos-placeholder.json"

zip_package() {
    local name=$1
    if [ "$archiver" = 7z ]; then
        (cd -- "$output/packages" && 7z a -tzip -mx=5 -bso0 "$name.zip" "./$name")
    else
        (cd -- "$output/packages" && "$archiver" -a -cf "$name.zip" "$name")
    fi
}

for version in "$from" "$to"; do
    # Set the version in Cargo.toml's [package] and the game's Cargo.lock entry.
    node -e '
const fs = require("node:fs");
const [root, version] = process.argv.slice(1);
const edit = (file, pattern) => {
  const text = fs.readFileSync(`${root}/${file}`, "utf8");
  if (!pattern.test(text)) throw new Error(`No game version in ${file}`);
  fs.writeFileSync(`${root}/${file}`, text.replace(pattern, (_, head) => `${head}"${version}"`));
};
edit("Cargo.toml", /^(\[package\][^\[]*?\nversion = )"[^"]*"/);
edit("Cargo.lock", /(\nname = "reverserally-game"\nversion = )"[^"]*"/);
' "$(native "$source")" "$version"
    git -C "$source" -c user.name=Rehearsal -c user.email=rehearsal@localhost \
        commit --quiet --no-verify -am "Rehearse update to $version"
    name="reverserally-v$version-$platform"
    printf '\n== Building %s ==\n' "$name"
    (cd -- "$source" && cargo xtask dist \
        --eos-config "$(native "$output/keys/eos-placeholder.json")" \
        --update-feed "http://127.0.0.1:$port/updates/" \
        --out "$(native "$output/packages/$name")")
    built=$("$output/packages/$name/reverserally$([ "$platform" = windows-x64 ] && echo .exe)" --version)
    expected="reverserally-game $version+$(git -C "$source" rev-parse --short=7 HEAD)"
    [ "$built" = "$expected" ] || fail "Built $built, expected $expected"
    zip_package "$name"
    git -C "$source" rev-parse HEAD > "$output/packages/$name.commit"
done

old="reverserally-v$from-$platform"
new="reverserally-v$to-$platform"
mkdir -p -- "$output/www/v$to"
mv -- "$output/packages/$new.zip" "$output/www/v$to/"
printf 'Local update rehearsal from %s to %s.\n\nThis text comes from the signed feed.\n' \
    "$from" "$to" > "$output/keys/notes.txt"
(cd -- "$output" && UPDATE_FEED_SIGNING_KEY=$(cat keys/signing.pem) node \
    "$(native "$repository/.github/scripts/update-feed.cjs")" \
    --tag "v$to" --sha "$(cat "packages/$new.commit")" --platform "$platform" \
    --url "http://127.0.0.1:$port/v$to/$new.zip" --archive "www/v$to/$new.zip" \
    --notes keys/notes.txt --public-key "$(native "$source/resources/update-feed.pub")" \
    --out "www/updates/$platform.json")

if [ "$archiver" = 7z ]; then
    (cd -- "$output/install" && 7z x -bso0 "../packages/$old.zip")
else
    (cd -- "$output/install" && "$archiver" -xf "../packages/$old.zip")
fi

cat << EOF

Prepared. In one terminal:
  bash tools/update-rehearsal.sh serve $output
Then start the installed $from game:
  $output/install/$old/
Home should offer $to. The key in $output/keys trusts only these packages.
EOF
