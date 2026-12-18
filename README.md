# ReverseRally

ReverseRally is a fan-made, top-down racing game inspired by GeneRally. It keeps the original’s handling and puts up to 24 cars on the grid.

Other key features include:

- Local multiplayer for up to six players on one PC and experimental online racing with friends
- Custom seasons with your own calendar, rules and points system
- Dynamic weather, rain forecasts and a choice of wet or dry tyres
- AI opponents that adapt to your lap times
- Built-in editors for designing your own cars and tracks

Join the [ReverseRally Discord](https://discord.gg/8QF97FZmk3) to find other racers, share cars and tracks, or ask for help.

## Play

1. Download the ZIP file for your platform from the [latest release](https://github.com/reverserally/reverserally/releases/latest).
2. Extract the ZIP and run the `reverserally` executable.
3. Open **Race**, pick a track, choose **Add human**, then select a car. Use **Add AI** to invite opponents. Choose a race length and press **Start**.
4. Drive with the arrow keys and press **Esc** to pause. Change your controls in **Settings → Keybinds**. Open **Help** in the main menu for the default menu shortcuts.

For analog driving, choose **Assign controller** in the driver editor. Steer with the left stick, accelerate with the right trigger and brake or reverse with the left. If a stick drifts, increase **Settings → Keybinds → Driving → Stick deadzone** until the car runs straight. This setting defaults to 0% and applies to both sticks on all local controllers, including in multiplayer. It leaves triggers unchanged.

## Bring your own cars and tracks

Copy `.car` packs to `assets/cars` and `.trk` or `.track` courses to `assets/tracks`, then choose **Refresh assets**.

To use an existing collection, such as your GeneRally folder, go to **Settings → Files → Extra assets folder**. Select the folder containing `cars` and `tracks`, save and restart the game.

You can find community-made [cars](https://forum.generally-racers.com/viewforum.php?f=7) and [tracks](https://forum.generally-racers.com/viewforum.php?f=6) on the GeneRally International Forum.

## Updating

ReverseRally automatically checks for updates and offers new versions in the main menu. You can turn off **Check for updates** in **Settings → Files**.

## System requirements

You need a graphics card and driver that support Vulkan or, on Windows, DirectX 12 with Shader Model 6.0. Based on pre-release testing, an NVIDIA GeForce GTX 960M or equivalent is recommended as a minimum.

## Having trouble?

Update your graphics driver if the game cannot find a GPU. For a missing `VCRUNTIME140.dll`, install the [Microsoft x64 runtime](https://aka.ms/vc14/vc_redist.x64.exe).

## Feedback

[Bug reports and feature requests](https://github.com/reverserally/reverserally/issues/new/choose) are welcome. External pull requests are not currently accepted.

If you suspect a security vulnerability, follow the [security policy](https://github.com/reverserally/reverserally/security/policy) to report it privately.

For public bug reports, attach `rr.log` from your data folder before starting the game again. You can open the folder from **Settings → Files**. Remove personal details, credentials and multiplayer invitations before uploading the log.

## Build and share

With Rust installed through rustup and the [build dependencies](https://github.com/reverserally/reverserally/blob/main/docs/SETUP.md), run `cargo xtask run` from the repository. No external game files or online credentials are needed to play offline.

The Rust engine includes routines translated from GeneRally 1.2d. Read the [source license](LICENSE) and [credits and asset terms](CREDITS.md) before sharing a build.
