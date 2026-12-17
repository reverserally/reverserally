#!/usr/bin/env bash
# Publish the landing page only. Signed feeds and the game have separate releases.
set -euo pipefail

if [[ $# != 0 ]]; then
    echo 'Usage: AWS_PROFILE=... bash tools/publish-site.sh' >&2
    exit 2
fi
cd -- "$(dirname -- "$0")/.."
changes=$(git status --porcelain --ignored --untracked-files=all -- site)
if [[ ! -f site/index.html || -n "$changes" ]]; then
    echo 'Publish from a clean site/ directory without local files.' >&2
    exit 1
fi

output() {
    aws cloudformation describe-stacks --stack-name rr-site --region us-east-1 \
        --query "Stacks[0].Outputs[?OutputKey=='$1'].OutputValue | [0]" --output text | tr -d '\r'
}
bucket=$(output BucketName)
distribution=$(output DistributionId)
[[ "$bucket" == rr-site-bucket-* && "$distribution" =~ ^[A-Z0-9]+$ ]]

upload() {
    aws s3 cp --region us-east-1 --only-show-errors --no-follow-symlinks \
        --cache-control 'public, max-age=300' "$@"
}
upload site/ "s3://$bucket/" --recursive --exclude index.html --exclude 'updates/*' --exclude 'play/*'
upload site/index.html "s3://$bucket/index.html" --content-type 'text/html; charset=utf-8'
# Git Bash must leave the CloudFront wildcard path alone.
MSYS2_ARG_CONV_EXCL='/*' aws cloudfront create-invalidation \
    --distribution-id "$distribution" --paths '/*' --query Invalidation.Id --output text
