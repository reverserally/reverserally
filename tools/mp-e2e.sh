#!/usr/bin/env bash
# One end of the two-machine lobby test.
# The host writes OUTPUT/invitation.txt; carry it to the guest machine as a
# file. Anyone holding it can join until the host closes the lobby, and the
# host's OUTPUT/console.log prints it too.
set -euo pipefail

usage() {
    printf '%s\n' \
        'Usage: bash tools/mp-e2e.sh host NEW_OUTPUT_DIRECTORY [GAME_OPTION...]' \
        '       bash tools/mp-e2e.sh guest NEW_OUTPUT_DIRECTORY INVITATION_FILE [GAME_OPTION...]' >&2
    exit 2
}

[ "$#" -ge 2 ] || usage
role=$1
output=$2
shift 2
case $role in
host) ;;
guest)
    [ "$#" -ge 1 ] || usage
    invitation=$(tr -d '\r\n' < "$1")
    shift
    case $invitation in
    rreos*://*) ;;
    *)
        printf 'The invitation file holds no EOS invitation\n' >&2
        exit 1
        ;;
    esac
    ;;
*) usage ;;
esac
if [ -e "$output" ]; then
    printf 'Output already exists: %s\n' "$output" >&2
    exit 1
fi
mkdir -p -- "$output"
output=$(CDPATH= cd -- "$output" && pwd)
repository=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$repository"
git rev-parse HEAD > "$output/source-head.txt"

game=(--data-dir "$output/data" --ui-script "resources/ui-scripts/multiplayer-e2e-$role.json"
    --ui-report "$output/ui" --mp-report "$output/mp" --mp-profile --lan-bot)
if [ "$role" = host ]; then
    game+=(--eos-invite-out "$output/invitation.txt")
else
    game+=(--menu --eos-join "$invitation")
fi
# Both machines race the tracked tracks and cars the scripts pick. The console
# keeps load, lobby and admission messages that the reports lack.
status=0
REVERSERALLY_EXTERNAL_ASSETS="$repository/assets" \
    cargo xtask run --release -- "${game[@]}" "$@" 2>&1 | tee "$output/console.log" ||
    status=$?
exit "$status"
