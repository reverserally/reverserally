#!/usr/bin/env bash
# Exercise the real publisher and signer with disposable keys and offline services.
set -euo pipefail

root=$(mktemp -d)
trap 'rm -rf -- "$root"' EXIT
mkdir -p "$root/.github/scripts" "$root/resources" "$root/packages"
cp .github/scripts/{publish-release.sh,release.cjs,update-feed.cjs} "$root/.github/scripts/"
cd "$root"
export RELEASE_TAG=v1.2.3 GITHUB_REF=refs/heads/main GH_REPO=test/game
export GITHUB_SHA=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
export UPDATE_BUCKET=test-bucket RELEASE_NOTES="Test release"
echo 'version = "1.2.3"' > Cargo.toml
UPDATE_FEED_SIGNING_KEY=$(openssl genpkey -algorithm Ed25519)
export UPDATE_FEED_SIGNING_KEY
openssl pkey -pubout -out resources/update-feed.pub <<< "$UPDATE_FEED_SIGNING_KEY"

for platform in windows-x64 linux-x64; do
    zip="reverserally-$RELEASE_TAG-$platform.zip"
    echo "$platform" > "packages/$zip"
    hash=$(sha256sum "packages/$zip")
    marker=' '
    if [[ $platform == windows-x64 ]]; then marker='*'; fi
    printf '%s %s%s\n' "${hash%% *}" "$marker" "$zip" > "packages/$zip.sha256"
done

# release.cjs runs git and gh directly through Node, outside Bash's functions.
cat > mock-api.cjs <<'JS'
const fs = require('node:fs');
const { GITHUB_SHA: sha, RELEASE_TAG: tag, GH_REPO: repo, scenario } = process.env;
const created = fs.existsSync('draft');
const published = fs.existsSync('published');
const conflict = 'b'.repeat(40);
require('node:child_process').execFileSync = (command, args) => {
  if (command === 'git' && args.join(' ') === 'rev-parse HEAD') return sha;
  if (command !== 'gh' || args[0] !== 'api') throw Error(command);
  switch (args[1].slice(('repos/' + repo + '/').length)) {
    case 'commits/main': return JSON.stringify({ sha });
    case 'git/matching-refs/tags/' + tag:
      return published || (created && scenario === 'wrong-tag')
        ? JSON.stringify([{ ref: 'refs/tags/' + tag }]) : '[]';
    case 'commits/' + encodeURIComponent('refs/tags/' + tag):
      return JSON.stringify({ sha: published ? sha : conflict });
    case 'releases?per_page=100':
      if (!published && (!created || scenario === 'timeout' ||
          (scenario === 'delayed' && !fs.existsSync('slept')))) return '[[]]';
      return JSON.stringify([[{ tag_name: tag, draft: !published,
        target_commitish: scenario === 'wrong-draft' ? conflict : sha }]]);
    default: throw Error(args[1]);
  }
};
JS

node() { command node --require ./mock-api.cjs "$@"; }
# Unsetting Bash's special SECONDS variable lets the mock clock advance only on sleep.
unset SECONDS
SECONDS=0
sleep() {
    SECONDS=$((SECONDS + $1))
    (( $1 > 0 && SECONDS <= 60 ))
    echo "sleep $1" >> calls
    touch slept
}
gh() {
    echo "$2" >> calls
    [[ $1 == release && $3 == "$RELEASE_TAG" && ! -e published ]]
    case "$2" in
        create) mkdir draft ;;
        upload) shift 3; [[ ${!#} == --clobber ]]; cp "${@:1:$#-1}" draft/ ;;
        download) cp draft/* staged/ ;;
        edit) [[ " $* " == *' --draft=false '* ]]; mv draft published ;;
        *) exit 1 ;;
    esac
}
curl() {
    local url=${@: -3:1} output=${!#}
    [[ $url == "https://github.com/$GH_REPO/releases/download/$RELEASE_TAG/${output##*/}" ]]
    cp "published/${output##*/}" "$output"
}
aws() {
    [[ $1 == s3api && $2 == put-object && $4 == "$UPDATE_BUCKET" ]]
    echo "$6" >> calls
    cp "$8" "$6"
}

publish() (
    set -e
    export scenario=$1
    echo "Testing release scenario $scenario"
    mkdir "$scenario"
    cd "$scenario"
    cp -r ../{.github,resources,Cargo.toml,mock-api.cjs} .
    mkdir updates
    : > calls
    if [[ $scenario == recovery || $scenario == corrupt ]]; then
        cp -r ../delayed/published .
        if [[ $scenario == corrupt ]]; then
            echo extra >> published/*linux-x64.zip.sha256
        fi
    else
        cp -r ../packages release-assets
        if [[ $scenario == resume ]]; then mkdir draft; fi
        if [[ $scenario == bad-package ]]; then
            echo extra >> release-assets/*windows-x64.zip.sha256
        fi
    fi
    source .github/scripts/publish-release.sh
)

feeds=(updates/windows-x64.json updates/linux-x64.json)
publish delayed
printf '%s\n' create 'sleep 3' upload download edit "${feeds[@]}" | diff -u - delayed/calls
publish resume
printf '%s\n' upload download edit "${feeds[@]}" | diff -u - resume/calls
publish recovery
printf '%s\n' "${feeds[@]}" | diff -u - recovery/calls
for scenario in delayed resume recovery; do
    for platform in windows-x64 linux-x64; do
        cmp "delayed/published/$platform.json" "$scenario/updates/$platform.json"
    done
done

# Run failures in a separate shell so Bash keeps errexit active in the publisher.
expect_failure() {
    local status
    set +e
    publish "$1" > "$1.log" 2>&1
    status=$?
    set -e
    if (( status == 0 )) || ! grep -Fq "$2" "$1.log"; then
        echo "Expected $1 to fail with $2" >&2
        cat "$1.log" >&2
        exit 1
    fi
}

expect_failure timeout "Timed out waiting for draft $RELEASE_TAG"
{ echo create; for i in {1..20}; do echo 'sleep 3'; done; } | diff -u - timeout/calls
expect_failure wrong-tag 'Existing tag points at another commit'
expect_failure wrong-draft 'Wrong draft target'
diff -u - wrong-tag/calls <<< create
diff -u - wrong-draft/calls <<< create
expect_failure corrupt 'single matching SHA-256'
test ! -s corrupt/calls
expect_failure bad-package 'single matching SHA-256'
test ! -s bad-package/calls
test ! -e bad-package/release-assets/windows-x64.json
