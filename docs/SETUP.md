# Build and verify

Install rustup, Bash and cargo-nextest. Rustup reads the pinned toolchain from `rust-toolchain.toml`. Windows needs Git Bash, the Visual Studio C++ tools and Windows SDK. On Ubuntu install `build-essential pkg-config libx11-dev libasound2-dev libudev-dev libxkbcommon-x11-0 libgomp1 libvulkan1`. Apple Silicon needs native ARM64 Rust and Xcode command line tools.

```sh
cargo xtask run
cargo xtask run -- --editor
cargo xtask build --no-default-features --target-dir target-headless --bin reverserally-game
cargo xtask verify --affected --dry-run
cargo xtask verify --suite game --filter 'test(pre_race_tests)'
```

Use `--suite lib` for simulation, `game` for presentation, `native` for integration tests and `xtask` for tooling. `cargo xtask test --targets bins` includes support binaries. The affected plan compares against `origin/main` by default. Override with `--base REF`. On a new root, use explicit suites. CI also checks Android and both WebAssembly runtimes. See `.github/workflows/full-verification.yml` for platform dependencies and commands.

xtask compiles a local wrapper and locks warm build slots shared by checkouts. Workspace artifacts are distinct. `cargo clean` can invalidate other checkouts' caches. Use the separate headless target above to preserve the interactive executable.

## Working copies

Builds stage missing files alongside the executable, preserving edits. To see the exact shipped defaults, launch from a clean checkout with no external asset root. Set `REVERSERALLY_EXTERNAL_ASSETS` for one launch to select another collection. With no override, `cargo xtask run` can use `DEFAULT_REVERSERALLY_EXTERNAL_ASSETS` from an ignored `.env`. Benchmarks use clean tracked presets unless given `--asset-root`.

For an interactive smoke test use a new data folder and report path.

```sh
cargo xtask run -- --data-dir output/play --ui-script resources/ui-scripts/smoke.json --ui-report output/play.json
```

For deterministic checks use `--mode headless` with explicit track, car, palette, seed and scenario. `--out DIRECTORY` saves complete diagnostic logs. Use `--record FILE.rrr` separately for ordinary playback. See [race inspection](REPLAY.md#inspect-a-race).

## Tools

Use `cargo xtask run --bin NAME -- --help` for flags.

- `native-lan-test` runs a local host and guest. `native-four-car-test` exercises a multiplayer grid. `tools/mp-e2e.sh` drives one end of a two-machine lobby test. Treat invitations and logs as private.
- `native-eos-probe` diagnoses online configuration and transport. `offline` works without a live account. Keep `EOS_SDK_DIR` unset for dynamic loading. For source runs use a local `.eos/config.json` based on [the example](eos-config.example.json).
- `native-terrain` prepares GR1 terrain. See [models and cache identity](../assets/terrain-tools/README.md).
- `native-director` and `tools/trailer.py` turn replays into camera shots. `native-default-benchmark` measures rendering using the versioned Aragon workload. Keep the executable, settings and baseline together. Compare only matching hardware, resolution, scenario, preset and workload versions.
- `native-package` assembles the distribution. `reverserally-server` serves [local add-ons](ADDONS.md). `wasm-spike` is the browser entry point.

## Release versions

Between releases the root package version is `X-dev`. Use plain `X` in code for a contract changed during that cycle. Change a stamp at most once per release. Physics moves only when identical input changes motion. Race rules move for a procedure no launch option captures. Ordinary [replays](REPLAY.md#playback-compatibility) and player data have independent versions.

[`release::BASELINE`](../crates/engine/src/release.rs) defines the oldest supported player data. Settings, car setups, profiles, seasons, templates and SQLite each have their own migration steps. Change only the open step. Test upgrades with an older player folder from [the fixtures](../tests/fixtures/) and leave unsupported files untouched.

On a clean `X-dev` tree run `cargo xtask release X` with the numeric version. It prepares the Cargo files and any needed player-data fixture. Review and commit the result. It does not publish.

## Make a portable directory

The online distribution needs a locally installed Epic Online Services runtime and a player configuration explicitly cleared for distribution. Anyone with the binary can recover the embedded client credentials. Keep developer auth and trusted-server credentials out of builds.

```sh
cargo metadata --format-version 1 --locked --filter-platform "$(rustc -vV | sed -n 's/^host: //p')" |
  python tools/rust-notices.py output/rust.txt
cargo xtask dist --rust-notices output/rust.txt --eos-config .eos/player.json --update-feed https://reverserally.dev/updates/ --out output/dist
```

Omitting `--update-feed` disables online updates. Test the extracted ZIP with its adjacent assets and a disposable data folder. The installed version performs the update. Preserve the existing feed URL, Ed25519 public key, envelope schema, package manifest and swap journal. `tools/update-rehearsal.sh` builds two versions of the current code with local test keys. Also test a real previous installation before announcing an upgrade.

## Publish a stable release

1. Protect `main` and prevent changes or deletion of published `v*` tags. Allow the release workflow to create tags, write release assets and obtain an OIDC token. Wait for **Full verification** on the exact commit before dispatching. Fork checks do not use release credentials.
2. Update the existing `rr-site` stack in `us-east-1` with [site.yml](../.github/aws/site.yml). Set `GitHubSubjectPrefix` to this repository’s exact [GitHub OIDC subject prefix](https://docs.github.com/en/actions/reference/security/oidc) without `:ref:refs/heads/main`. For the immutable format, include both numeric IDs. Set repository variables `UPDATE_AWS_ROLE_ARN` and `UPDATE_BUCKET` from the `UpdatePublisherArn` and `BucketName` outputs. The separate `SITE_AWS_ROLE_ARN` enables site publishing. Its role cannot write the feed.
3. Set three Actions secrets. `UPDATE_FEED_SIGNING_KEY` is the existing Ed25519 PKCS#8 PEM matching `resources/update-feed.pub`. `EOS_CONFIG_JSON` contains the approved player JSON. `EOS_SDK_URL` is a private HTTPS download of the original [Epic SDK](https://onlineservices.epicgames.com/sdk) ZIP matching [the pin](../third_party/eos/manifest.json). Confirm permission for storage and runtime redistribution. A short-lived URL must stay valid through both builds. For local packaging use Python 3.11+ and `python .github/scripts/install-eos.py windows-x64 original.zip` or substitute `linux-x64`.
4. After the stable Cargo version lands, dispatch **Publish stable release** from `main` with `vX.Y.Z` and player-facing notes. Let the workflow create the tag. It compares both ZIPs, checksums and signed JSON files with the draft before publishing. Only after both anonymous downloads verify does it write `updates/windows-x64.json` and `updates/linux-x64.json` in the site bucket.
5. Check both HTTPS feeds and an installed previous build. For an interrupted upload, rerun with the same tag and commit. A published release is never overwritten. Recovery uses its signed public assets and refuses rollback to an older release. Keep main at the release commit until the feeds are confirmed.

To withdraw an offer, have the bucket operator restore the previous public release’s signed JSON for both platforms. If there is no earlier public release, remove the two feed objects. Check the HTTPS responses after cache expiry. This stops further offers. Players already on the affected version need a newer release.

## Site statistics

The [site stack](../.github/aws/site.yml) sends the HTTP method, path and response status for all site requests to CloudWatch Logs with one-day retention. It omits IP addresses, query strings, cookies and user agents.

CloudWatch keeps aggregate counts of successful update checks by platform and HTML page requests, including browser cache revalidations. Repeat visits and automated requests count, so these totals cannot tell us how many individual players launched the game.
