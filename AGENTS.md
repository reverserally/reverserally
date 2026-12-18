# Working on ReverseRally

Start with [setup and checks](docs/SETUP.md). Inspect the branch and status. Preserve unrelated work and other checkouts. Commit or push only when asked. Use Bash, including on Windows, and portable tools. Keep generated logs, captures and reports under ignored `output/`. Required test data goes under `fixtures/` or `tests/fixtures/`.

## Build and verify

- Use `cargo xtask`. It owns the checkout-local Rust wrapper and coordinates shared build slots. Fix setup if it fails. Never bypass it, change build directories to jump a queue or clear shared caches. Finish unrelated Cargo work before testing.
- Run `cargo xtask verify --affected --dry-run` before committing code. If it selects full verification, choose affected suites and filters from the changed code and callers. Broaden for failures. Run local `verify --full` only on request. Check changed doctests separately. Run affected checks before each commit, push or PR update. Review links and whitespace for documentation. Never push a known failure. Wait for hosted **Full verification** before merging.
- Drive the actual menus with `--ui-script`. Startup changes need native menu interaction. For visual changes show final screenshots and compare matched headless state. Never tune physics to fix a screenshot.
- Ask for explicit confirmation before each load-dependent run or rerun, including FPS, latency and throughput. Finish other work first. Keep unchanged and changed samples, report resolution, settings, p95, p99, missed frames and interruptions. Target 144 FPS (6.94 ms) on a Ryzen 7 5800X3D and Radeon RX 6800. Fixed-tick correctness runs need no confirmation and provide no performance evidence.

## Protect player data and simulation

- The Rust session owns the world at 100 Hz. Rendering, input presentation and audio cannot change car motion or consume world RNG. Preserve update order, contacts, pits, signed zeros, RNG, temporary controllers and pending restoration across rollback. Compare complete state with at most 1e-12 integration error. Capture AI assignments explicitly. The world seed does not allocate them.
- Headless and scripted sessions consume every tick. Bound live catch-up and report discarded time. Clear input on pause and focus changes. Keep short taps. Stop wait skips before human countdowns.
- Keep ordinary replays and player data readable from [`release::BASELINE`](crates/engine/src/release.rs) onward. See [compatibility](docs/REPLAY.md) and [release versions](docs/SETUP.md#release-versions). Never rewrite released migrations or fixtures. Preserve profile and season IDs, statistics epochs, captured rules and idempotent result recovery.
- Network peers require matching sources and compiler across platforms. Checkpoints, pending statistics, rewind and full traces depend on the build. Reject incompatible files untouched and disclose when recreation is needed. Preserve request IDs, generation and tick checks. A failed batch rolls back as a unit.
- GR2 planning uses the world before the tick moves a car. Reuse forecasts only for identical state, join before the driver moves and keep them out of saves. Aggression 5 is neutral. Hidden forecasts still govern tyre fitting. Auto AI learns from the player's clean grip-corrected laps, separately from gap-based catch-up. An AI above skill 100 at any tick of a lap earns no record, including after rewind.
- Keep previews and imports off the UI thread. Previews never run physics. Wait for render readiness, apply ordered terrain deltas before coalescing uploads and test partial bindless support. On Windows Vulkan acquire the swapchain after encoding. Only the last camera writes to the window. Keep renderer-free builds working.

## Files and delivery

- Before every push, check that the branch name is suitable for the repository and accurately describes the implemented changes.
- Read [asset contracts](docs/FORMATS.md) before changing codecs. Bound decoding, retain opaque bytes, verify source identity and publish atomically. Asset-writing tests use disposable copies. Never silently substitute another asset. Keep the RR source files, generated pack and [credits](CREDITS.md) in sync.
- Add-on consumers rely on [the server guide](docs/ADDONS.md) and [result contracts](docs/RESULTS.md). Keep them in sync with schemas. Installed games update using their existing reader, trusted key, swap journal and package manifest.
- Keep secrets, private collections and machine paths out of Git. Read local `.env` as literal assignments, never source it. Look in the primary checkout only when this one has no file. Commented roots are discovery hints. Never combine collections or change persistent settings to pick one.
- Use GitHub Issues for deferred work. Search duplicates before filing. Read associated issues. Use `Closes #N` only when merging completes the issue. Follow the PR template, include material verification limits and attach essential visual evidence. Keep reports and task lists out of topic docs.
