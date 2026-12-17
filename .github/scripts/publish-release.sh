#!/usr/bin/env bash
set -euo pipefail

: "${UPDATE_BUCKET:?Set UPDATE_BUCKET to the site bucket}"
: "${RELEASE_NOTES:?Supply release notes}"
: "${UPDATE_FEED_SIGNING_KEY:?Set the existing Ed25519 key}"
platforms=(windows-x64 linux-x64)
state=$(node .github/scripts/release.cjs check)
url="https://github.com/$GH_REPO/releases/download/$RELEASE_TAG"
if [[ $state != published ]]; then
    printf '%s\n' "$RELEASE_NOTES" > notes.txt
    files=()
    for platform in "${platforms[@]}"; do
        zip="reverserally-$RELEASE_TAG-$platform.zip"
        (cd release-assets && sha256sum --strict -c "$zip.sha256")
        node .github/scripts/update-feed.cjs --tag "$RELEASE_TAG" --sha "$GITHUB_SHA" \
            --platform "$platform" --url "$url/$zip" --archive "release-assets/$zip" \
            --notes notes.txt --public-key resources/update-feed.pub --out "release-assets/$platform.json"
        files+=("release-assets/$zip" "release-assets/$zip.sha256" "release-assets/$platform.json")
    done
    unset UPDATE_FEED_SIGNING_KEY
    if [[ $state == new ]]; then
        gh release create "$RELEASE_TAG" --draft --target "$GITHUB_SHA" \
            --title "ReverseRally $RELEASE_TAG" --notes-file notes.txt
    fi
    test "$(node .github/scripts/release.cjs check)" = draft
    gh release upload "$RELEASE_TAG" "${files[@]}" --clobber
    mkdir staged
    gh release download "$RELEASE_TAG" --dir staged
    test "$(find staged -type f | wc -l)" -eq "${#files[@]}"
    for file in "${files[@]}"; do cmp -- "$file" "staged/${file##*/}"; done
    test "$(node .github/scripts/release.cjs check)" = draft
    gh release edit "$RELEASE_TAG" --target "$GITHUB_SHA" --notes-file notes.txt --draft=false --latest
fi

# On retry use the immutable public bytes, even if a rebuild differs.
unset UPDATE_FEED_SIGNING_KEY
mkdir public
for platform in "${platforms[@]}"; do
    zip="reverserally-$RELEASE_TAG-$platform.zip"
    for file in "$zip" "$zip.sha256" "$platform.json"; do
        curl --proto '=https' -fsSL --retry 5 --retry-all-errors --max-time 300 \
            "$url/$file" -o "public/$file"
    done
    node .github/scripts/release.cjs verify "$platform"
    (cd public && sha256sum "$zip" | cmp - "$zip.sha256")
done
test "$(node .github/scripts/release.cjs check)" = published
for platform in "${platforms[@]}"; do
    aws s3api put-object --bucket "$UPDATE_BUCKET" --key "updates/$platform.json" \
        --body "public/$platform.json" --content-type application/json \
        --cache-control 'public, max-age=60' --checksum-algorithm SHA256
done
