//! Pinned Windows shader compiler, independent of DLL search paths and launch directory.
use anyhow::Result;
#[cfg(any(windows, test))]
use anyhow::{Context, ensure};
#[cfg(any(windows, test))]
use serde::Deserialize;
use serde::Serialize;

pub const MANIFEST: &str = include_str!("../../../third_party/dxc/manifest.json");

#[cfg(any(windows, test))]
#[derive(Deserialize)]
struct Manifest {
    release: String,
    version: String,
    commit: String,
    archive_sha256: String,
    files: std::collections::BTreeMap<String, File>,
}

#[cfg(any(windows, test))]
#[derive(Deserialize)]
struct File {
    bytes: usize,
    sha256: String,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Identity {
    pub kind: String,
    pub requested: Option<String>,
    pub version: Option<String>,
    pub release: Option<String>,
    pub source_commit: Option<String>,
    pub archive_sha256: Option<String>,
    pub compiler_sha256: Option<String>,
    pub validator_sha256: Option<String>,
}

#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Dxc,
    Fxc,
}

#[cfg(any(windows, test))]
fn choice(requested: Option<&str>) -> Result<Choice> {
    match requested.unwrap_or_default().to_ascii_lowercase().as_str() {
        "" | "dxc" | "dynamicdxc" | "auto" => Ok(Choice::Dxc),
        "fxc" => Ok(Choice::Fxc),
        value => anyhow::bail!(
            "Unsupported WGPU_DX12_COMPILER={value:?}. Use dxc (bundled), auto (bundled), or fxc (system diagnostic override); static DXC is not linked."
        ),
    }
}

#[cfg(any(windows, test))]
fn architecture(arch: &str) -> Result<&'static str> {
    match arch {
        "x86_64" => Ok("x64"),
        "aarch64" => Ok("arm64"),
        "x86" => Ok("x86"),
        _ => anyhow::bail!(
            "Bundled DXC is unavailable on Windows/{arch}; select Vulkan or use WGPU_DX12_COMPILER=fxc"
        ),
    }
}

#[cfg(any(windows, test))]
fn identity(requested: Option<&str>, arch: &str) -> Result<Identity> {
    let bundled = choice(requested)? == Choice::Dxc;
    let manifest: Manifest = serde_json::from_str(MANIFEST)?;
    let arch = if bundled { architecture(arch)? } else { "" };
    let file_hash =
        |name| bundled.then(|| manifest.files[&format!("{arch}/{name}")].sha256.clone());
    Ok(Identity {
        kind: if bundled { "dxc" } else { "fxc" }.into(),
        requested: requested.filter(|s| !s.is_empty()).map(str::to_owned),
        compiler_sha256: file_hash("dxcompiler.dll"),
        validator_sha256: file_hash("dxil.dll"),
        version: bundled.then_some(manifest.version),
        release: bundled.then_some(manifest.release),
        source_commit: bundled.then_some(manifest.commit),
        archive_sha256: bundled.then_some(manifest.archive_sha256),
    })
}

#[cfg(any(windows, test))]
fn verify(bytes: &[u8], file: &File, label: &str) -> Result<()> {
    ensure!(
        bytes.len() == file.bytes && crate::assets::sha256(bytes) == file.sha256,
        "DXC integrity check failed for {label}; expected SHA-256 {}. Restore this file from the pinned distribution; rejected bytes were left unchanged.",
        file.sha256
    );
    Ok(())
}

#[cfg(any(windows, test))]
fn publish(
    directory: &std::path::Path,
    name: &str,
    payload: &[u8],
    file: &File,
) -> Result<std::path::PathBuf> {
    use std::{fs, io::Write};
    verify(payload, file, "embedded compiler payload")?;
    fs::create_dir_all(directory)
        .with_context(|| format!("Create DXC cache {}", directory.display()))?;
    let path = directory.join(name);
    if !path.try_exists()? {
        let stage = directory.join(format!(".{name}-{}.tmp", crate::profiles::new_id()));
        let result = (|| -> Result<()> {
            let mut output = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&stage)?;
            output.write_all(payload)?;
            output.sync_all()?;
            drop(output);
            match crate::file_publish::create(&stage, &path) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
                Err(error) => Err(error.into()),
            }
        })();
        // Hard-link publication leaves the stage behind; the publication result is returned.
        let _ = fs::remove_file(&stage);
        result.with_context(|| format!("Publish bundled compiler {}", path.display()))?;
    }
    ensure!(
        fs::symlink_metadata(&path)?.file_type().is_file(),
        "DXC cache must be a regular file: {}",
        path.display()
    );
    let bytes = crate::assets::records::read_bounded(&path, file.bytes)?;
    verify(&bytes, file, &path.display().to_string())?;
    Ok(path)
}

#[cfg(windows)]
mod windows {
    use super::*;
    use bevy::render::settings::Dx12Compiler;
    use std::{path::PathBuf, sync::OnceLock};

    struct Prepared {
        identity: Identity,
        path: Option<PathBuf>,
        // Retain the exact validator and compiler for every renderer in this process.
        _libraries: Vec<libloading::Library>,
    }

    static PREPARED: OnceLock<std::result::Result<Prepared, String>> = OnceLock::new();

    fn fxc() -> Result<(PathBuf, libloading::Library, String)> {
        use std::os::windows::ffi::OsStringExt;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
        }
        let mut buffer = vec![0u16; 32768];
        // SAFETY: the buffer is writable for its declared length. The Windows
        // API selects the system directory for this process architecture.
        let length =
            unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
        ensure!(
            length > 0 && length < buffer.len(),
            "Cannot locate the Windows system FXC compiler: {}",
            std::io::Error::last_os_error()
        );
        let path = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..length]))
            .join("d3dcompiler_47.dll");
        let bytes = crate::assets::records::read_bounded(&path, 64 * 1024 * 1024)?;
        // SAFETY: this is the absolute system library path. Retaining the handle
        // makes wgpu's subsequent name-based FXC lookup reuse this exact module.
        let library = unsafe { libloading::Library::new(&path) }
            .with_context(|| format!("Cannot load system FXC {}", path.display()))?;
        Ok((path, library, crate::assets::sha256(&bytes)))
    }

    fn payloads() -> [&'static [u8]; 2] {
        #[cfg(target_arch = "x86_64")]
        return [
            include_bytes!("../../../third_party/dxc/x64/dxcompiler.dll"),
            include_bytes!("../../../third_party/dxc/x64/dxil.dll"),
        ];
        #[cfg(target_arch = "aarch64")]
        return [
            include_bytes!("../../../third_party/dxc/arm64/dxcompiler.dll"),
            include_bytes!("../../../third_party/dxc/arm64/dxil.dll"),
        ];
        #[cfg(target_arch = "x86")]
        return [
            include_bytes!("../../../third_party/dxc/x86/dxcompiler.dll"),
            include_bytes!("../../../third_party/dxc/x86/dxil.dll"),
        ];
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "x86")))]
        return [&[], &[]];
    }

    fn initialize() -> Result<Prepared> {
        let requested = match std::env::var("WGPU_DX12_COMPILER") {
            Ok(value) => Some(value),
            Err(std::env::VarError::NotPresent) => None,
            Err(error) => return Err(error).context("WGPU_DX12_COMPILER must be valid text"),
        };
        let mut identity = identity(requested.as_deref(), std::env::consts::ARCH)?;
        if identity.kind == "fxc" {
            let (path, library, hash) = fxc()?;
            identity.compiler_sha256 = Some(hash);
            eprintln!(
                "DX12 shader compiler: {}; path: {}",
                serde_json::to_string(&identity)?,
                path.display()
            );
            return Ok(Prepared {
                identity,
                path: None,
                _libraries: vec![library],
            });
        }
        let manifest: Manifest = serde_json::from_str(MANIFEST)?;
        let arch = architecture(std::env::consts::ARCH)?;
        let directory = crate::paths::global_directory()?
            .join("cache/shader-compilers")
            .join(&manifest.release)
            .join(arch)
            .join(identity.compiler_sha256.as_ref().unwrap());
        let [compiler, validator] = payloads();
        let mut paths = Vec::new();
        for (name, bytes) in [("dxcompiler.dll", compiler), ("dxil.dll", validator)] {
            let path = publish(
                &directory,
                name,
                bytes,
                &manifest.files[&format!("{arch}/{name}")],
            )?;
            // Windows DLL loading needs normalized extended-length paths when
            // a redirected user cache exceeds the ordinary MAX_PATH limit.
            paths.push(
                path.canonicalize().with_context(|| {
                    format!("Resolve verified DXC cache path {}", path.display())
                })?,
            );
        }
        let mut libraries = Vec::new();
        // SAFETY: absolute paths contain only the hash-verified upstream DLLs for
        // this architecture. The handles outlive all renderers using their exports.
        for path in [&paths[1], &paths[0]] {
            let library = unsafe { libloading::Library::new(path) }
                .with_context(|| format!("Cannot load pinned DXC {}. Check Windows runtime dependencies or select Vulkan.", path.display()))?;
            unsafe { library.get::<unsafe extern "system" fn()>(b"DxcCreateInstance\0") }
                .with_context(|| format!("Unsupported DXC library {}", path.display()))?;
            libraries.push(library);
        }
        eprintln!(
            "DX12 shader compiler: {}; path: {}",
            serde_json::to_string(&identity)?,
            paths[0].display()
        );
        Ok(Prepared {
            identity,
            path: Some(paths.remove(0)),
            _libraries: libraries,
        })
    }

    fn prepared() -> Result<&'static Prepared> {
        PREPARED
            .get_or_init(|| initialize().map_err(|e| format!("{e:#}")))
            .as_ref()
            .map_err(|e| anyhow::anyhow!(e.clone()))
    }

    pub(super) fn compiler() -> Result<Dx12Compiler> {
        Ok(match &prepared()?.path {
            Some(path) => Dx12Compiler::DynamicDxc {
                dxc_path: path
                    .to_str()
                    .context("DXC cache path must be UTF-8")?
                    .into(),
            },
            None => Dx12Compiler::Fxc,
        })
    }

    pub(super) fn selected() -> Option<Identity> {
        PREPARED.get()?.as_ref().ok().map(|p| p.identity.clone())
    }
}

/// Prepare the compiler before window startup, so callers can show actionable errors.
pub fn prepare() -> Result<()> {
    #[cfg(windows)]
    windows::compiler()?;
    Ok(())
}

pub fn compiler() -> Result<bevy::render::settings::Dx12Compiler> {
    #[cfg(windows)]
    return windows::compiler();
    #[cfg(not(windows))]
    Ok(bevy::render::settings::Dx12Compiler::default())
}

pub fn selected() -> Option<Identity> {
    #[cfg(windows)]
    return windows::selected();
    #[cfg(not(windows))]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_overrides_never_enable_directory_discovery_or_silent_fallback() {
        for requested in [
            None,
            Some(""),
            Some("auto"),
            Some("dxc"),
            Some("DXC"),
            Some("DynamicDxc"),
        ] {
            let selected = identity(requested, "x86_64").unwrap();
            assert_eq!(selected.kind, "dxc");
            assert_eq!(selected.version.as_deref(), Some("1.8.2502.8"));
            assert_eq!(
                selected.compiler_sha256.as_deref(),
                Some("f79943b02f73b621421b58a569fd6ee120d0023fb6bfa23844ecad6b00d6a295")
            );
        }
        assert_eq!(identity(Some("fxc"), "unknown").unwrap().kind, "fxc");
        for requested in ["staticdxc", "static-dxc", "unknown"] {
            assert!(identity(Some(requested), "x86_64").is_err());
        }
        for arch in ["x86_64", "aarch64", "x86"] {
            assert!(identity(None, arch).is_ok());
        }
        assert!(identity(None, "unknown").is_err());
    }

    #[test]
    fn every_vendored_payload_and_notice_matches_its_pinned_digest() {
        let manifest: Manifest = serde_json::from_str(MANIFEST).unwrap();
        for (path, file) in manifest.files {
            let bytes = std::fs::read(
                std::path::Path::new(env!("GAME_ROOT"))
                    .join("third_party/dxc")
                    .join(&path),
            )
            .unwrap();
            verify(&bytes, &file, &path).unwrap();
        }
    }

    #[test]
    #[cfg(windows)]
    fn embedded_compiler_is_independent_of_cwd_and_bad_cache_never_falls_back() {
        const CHILD: &str = "REVERSERALLY_DXC_TEST_CHILD";
        if let Ok(mode) = std::env::var(CHILD) {
            match mode.as_str() {
                "error" => {
                    assert!(compiler().is_err());
                }
                "fxc" => {
                    assert!(matches!(
                        compiler().unwrap(),
                        bevy::render::settings::Dx12Compiler::Fxc
                    ));
                }
                _ => {
                    let bevy::render::settings::Dx12Compiler::DynamicDxc { dxc_path } =
                        compiler().unwrap()
                    else {
                        panic!("Bundled DXC was not selected")
                    };
                    let path = std::path::Path::new(&dxc_path);
                    assert!(path.is_absolute());
                    assert_ne!(path.parent().unwrap(), std::env::current_dir().unwrap());
                    assert_eq!(selected().unwrap().version.as_deref(), Some("1.8.2502.8"));
                    std::fs::write("selected-path.txt", dxc_path).unwrap();
                }
            }
            return;
        }
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        std::fs::create_dir(&directory).unwrap();
        let appdata = directory
            .join("appdata")
            .join("compiler-cache-with-a-deliberately-long-directory-name".repeat(3));
        std::fs::write(
            directory.join("dxcompiler.dll"),
            b"unrelated working-directory DLL",
        )
        .unwrap();
        let run = |mode, requested: Option<&str>| {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap());
            child.args(["--exact", "shader_compiler::tests::embedded_compiler_is_independent_of_cwd_and_bad_cache_never_falls_back", "--nocapture"])
                .current_dir(&directory).env(CHILD, mode).env("LOCALAPPDATA", &appdata);
            if let Some(value) = requested {
                child.env("WGPU_DX12_COMPILER", value);
            } else {
                child.env_remove("WGPU_DX12_COMPILER");
            }
            let output = child.output().unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
        };
        run("dxc", None);
        let path = std::path::PathBuf::from(
            std::fs::read_to_string(directory.join("selected-path.txt")).unwrap(),
        );
        assert!(path.as_os_str().len() > 260);
        assert!(
            path.starts_with(
                appdata
                    .join("ReverseRally/cache/shader-compilers")
                    .canonicalize()
                    .unwrap()
            )
        );
        run("dxc", Some("DXC"));
        std::fs::write(&path, b"modified cached compiler").unwrap();
        run("error", None);
        assert_eq!(std::fs::read(&path).unwrap(), b"modified cached compiler");
        run("fxc", Some("fxc"));
        run("error", Some("staticdxc"));
        assert_eq!(
            std::fs::read(directory.join("dxcompiler.dll")).unwrap(),
            b"unrelated working-directory DLL"
        );
        assert!(
            directory
                .canonicalize()
                .unwrap()
                .starts_with(std::env::temp_dir().canonicalize().unwrap())
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn compiler_cache_is_atomic_reusable_and_rejects_modified_files_without_overwrite() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let payload = b"synthetic DLL payload";
        let file = File {
            bytes: payload.len(),
            sha256: crate::assets::sha256(payload),
        };
        let path = publish(&directory, "dxcompiler.dll", payload, &file).unwrap();
        publish(&directory, "dxcompiler.dll", payload, &file).unwrap();
        std::fs::write(&path, b"modified").unwrap();
        assert!(
            publish(&directory, "dxcompiler.dll", payload, &file)
                .unwrap_err()
                .to_string()
                .contains("integrity check failed")
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"modified");
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&directory).unwrap();
    }
}
