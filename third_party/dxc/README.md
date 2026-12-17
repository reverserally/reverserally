# Microsoft DirectX Shader Compiler

The Windows game and track editor embed the compiler and validator DLLs from
[Microsoft's v1.8.2502 release](https://github.com/microsoft/DirectXShaderCompiler/releases/tag/v1.8.2502),
commit `b4711839eb9a87da7c3436d9b212e0492359fbbd`. The DLL file version is
`1.8.2502.8`. This is wgpu 29's minimum supported dynamic DXC release.

[manifest.json](manifest.json) pins the original ZIP and every retained DLL and
notice by SHA-256 and byte length. Original upstream bytes and notices are
preserved, without application relicensing. `dxc.exe`, `dxv.exe`, import
libraries and headers are omitted. The x64, ARM64 and x86 DLLs are retained;
each Windows graphics build embeds only its target architecture. Non-Windows
and renderer-free binaries do not embed DLLs.

To reproduce the vendored payload, download the manifest's `url`, verify its
`archive_sha256`, and extract `bin/{x64,arm64,x86}/{dxcompiler.dll,dxil.dll}`
plus the three root `LICENSE-*.txt` notices. Drop only the `bin/` prefix from DLL
paths. Verify every extracted file against the manifest before replacing any
tracked file. The `shader_compiler::tests::every_vendored_payload_and_notice_matches_its_pinned_digest`
library check validates the retained files on every development platform.

At runtime the application verifies and atomically publishes the embedded DLLs
under its per-user, versioned compiler cache. It validates existing cached bytes
before loading absolute paths, preloads the exact validator and retains both DLL
handles. Canonical Windows paths support redirected caches beyond `MAX_PATH`.
Corrupt cache files are reported with their paths and left untouched.
There is no working-directory/PATH discovery or automatic FXC fallback.

Windows packages include these notices and the manifest under `licenses/dxc/`.
