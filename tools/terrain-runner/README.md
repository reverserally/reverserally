# LLVM terrain runner build

This maintainer source recipe builds the preparation runner and ncnn with
Clang 21.1.8 and LLVM OpenMP (`libomp`). It produces the shipped Windows package.
The shipped macOS/Linux packages instead use pinned upstream executables; see
[package provenance and dependencies](../../assets/terrain-tools/README.md).
The Rust game keeps its existing toolchain. OpenMP CPU threading and Vulkan GPU
inference remain enabled. End users only need the packaged preparation tools;
these build prerequisites are for maintainers.

Use CMake 3.31.x (tested 3.31.8), Ninja (tested 1.13.1), LLVM 21.1.8 **including
its OpenMP headers/library/runtime**, and a Vulkan SDK with glslangValidator
(tested 1.3.296.0). On Windows, use an x64 Visual Studio developer shell for
the Windows SDK and C++ headers/libraries. `LLVM_ROOT` selects upstream LLVM's
GNU-style `clang`/`clang++` drivers on every platform. Apple Clang is not the
pinned upstream Clang version. macOS also needs the SDK's MoltenVK support.

The same commands configure, build and stage native tools on each platform:

```sh
cmake -S tools/terrain-runner -B output/terrain-runner -G Ninja -DLLVM_ROOT="/path/to/llvm-21.1.8"
cmake --build output/terrain-runner --parallel
cmake --install output/terrain-runner --prefix output/terrain-tools --component runner
```

Set `VULKAN_SDK` to the SDK directory before configuring. The first configure
downloads four source archives with pinned revisions and SHA-256 checksums:

| Project | Revision |
| --- | --- |
| Real-ESRGAN ncnn Vulkan v0.2.0 | `37026f49824c5cf84062e7c6a5dd71445dcf610f` |
| ncnn | `6125c9f47cd14b589de0521350668cf9d3d37e3c` |
| libwebp | `8ea81561d2fdd382da60f57958741a7c23a18eb6` |
| glslang | `4afd69177258d0636f78d2c4efb823ab6382a187` |

These dependency revisions match the runner's upstream submodules. The source
recipe applies two small compatibility fixes: avoid conflicting CPUID headers
under Clang's Windows target, and correct the Windows video-model filename's
variadic arguments. Neither changes our anime model or GPU kernels. Standard
upstream build warnings from the older sources are retained in build logs.

Staging writes a platform directory containing the native runner, LLVM runtime
and `build.json` with source/compiler/SDK provenance and output hashes, under
`windows/llvm21`, `macos/llvm21` or `linux/llvm21`. Versioned tool directories
let development builds copy the new tools without overwriting existing runtime
assets. Bump the tool directory identity when replacing the pinned runner. The
`runner` install component excludes upstream SDK/development files. The shared
recipe is not a claim that every OS/architecture has been tested. Source-built
macOS/Linux LLVM runners remain unvalidated and are not admitted by the game.
The game selects the separate, pinned upstream native packages on those systems.
Replacing them with LLVM builds requires updating the package pins and recipe
identity after native validation; copying an arbitrary build into assets is
rejected. A source recipe is not cross-platform execution or appearance validation.

For a tool update, preserve the old executable and prepared assets for comparison.
Inspect dependencies, compare preparation output and, only after measurement confirmation, timing, then replace the
Windows files under `assets/terrain-tools/windows/llvm21` and update the runner/runtime
pins in `crates/engine/src/terrain_model.rs`. Regenerate bundled `.rrmat` assets into a fresh
directory before replacing the bundled derived files. Run full verification and
check the packaged game. User caches from the previous recipe become obsolete;
source tracks, model files and game preferences do not need changing.
