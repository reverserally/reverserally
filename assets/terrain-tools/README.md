# Offline terrain preparation tools

These files are used by the one-time preparation when a GR1 track loads with
GR1 reconstruction on and no prepared coverage, by editor GR1 import and by the
`native-terrain` CLI. There is no model execution during driving, preview
rendering or a cache hit. Native preparation packages cover Windows
x64, macOS Apple Silicon/Intel and Linux x64. Windows/Linux require a working
Vulkan driver. macOS embeds MoltenVK and uses Metal. Linux additionally needs
glibc 2.29 or newer, libgomp and the Vulkan loader. Other architectures can use
portable prepared `.rrmat` assets or Textured terrain.

The Windows runner is built from pinned
[Real-ESRGAN ncnn Vulkan v0.2.0](https://github.com/xinntao/Real-ESRGAN-ncnn-vulkan/releases/tag/v0.2.0)
sources with Clang 21.1.8 and **LLVM OpenMP `libomp.dll`**. CPU threading uses
OpenMP and GPU inference uses Vulkan. The shared
[source recipe](../../tools/terrain-runner/README.md) documents the maintainer
build. `windows/llvm21/build.json` records the exact shipped source/compiler/SDK
and executable/runtime hashes.
macOS and Linux use the unmodified official `20220424` executables from the
[Real-ESRGAN v0.2.5.0 release](https://github.com/xinntao/Real-ESRGAN/releases/tag/v0.2.5.0).
Their versioned platform directories include archive/executable checksums and
dependency provenance in `build.json`. The macOS executable is universal
ARM64/x86-64 and embeds OpenMP/MoltenVK; the Linux ELF executable uses system
libgomp. All packages use `realesrgan-x4plus-anime.bin/.param` from the official
[Real-ESRGAN v0.2.5.0 portable bundle](https://github.com/xinntao/Real-ESRGAN/releases/tag/v0.2.5.0)
(`realesrgan-ncnn-vulkan-20220424-windows.zip`). No other models are required.

Preparation validates SHA-256 for the runner, any bundled runtime, weights and parameters
before launching anything. See `crates/engine/src/terrain_model.rs` for pins and
`resources/terrain/anime-coverage-v1.json` for calibration. Restore this directory
from the package if validation fails; arbitrary executables are never discovered
on PATH or downloaded by the game. `RealESRGAN-ncnn-LICENSE.txt`,
`RealESRGAN-LICENSE.txt`, `ncnn-LICENSE.txt` and `stb-LICENSE.txt` retain upstream
notices. `libwebp-LICENSE.txt`, `glslang-LICENSE.txt` and
`LLVM-OpenMP-LICENSE.txt` cover the source-built dependencies and LLVM runtime.
`MoltenVK-LICENSE.txt` covers macOS's embedded Vulkan implementation.
`GPL-3.0.txt` and `GCC-Runtime-Exception.txt` retain the GNU runtime notices.

Each package has its own recipe/cache identity. All platforms can read every
supported recipe, including the unchanged Windows coverage shipped in
`assets/terrain`. Cache hits need no preparation tools. Linux's system libraries,
graphics drivers and macOS system frameworks are not pinned by these checksums.
The shared asset copier sets executable permissions on newly staged Unix runners
even when the source checkout/export has lost them; it preserves existing files.
Direct CLI use of a Unix runner from such a checkout/export may first need
`chmod u+x` on that runner. Normal `cargo xtask` staging handles this automatically.
Missing/invalid tools, or failure to start or finish inference, load the track
without reconstruction and show a notice in the session; the full error goes to
the log. The selected GR1 terrain filter remains available.
