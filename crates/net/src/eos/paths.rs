//! Packaged EOS files are installation-local; writable caches follow game data.
use anyhow::Result;
use std::path::{Path, PathBuf};

pub fn library_filename() -> &'static str {
    if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        "EOSSDK-Win64-Shippingarm64.dll"
    } else if cfg!(target_os = "windows") {
        "EOSSDK-Win64-Shipping.dll"
    } else if cfg!(target_os = "macos") {
        "libEOSSDK-Mac-Shipping.dylib"
    } else if cfg!(target_arch = "aarch64") {
        "libEOSSDK-LinuxArm64-Shipping.so"
    } else {
        "libEOSSDK-Linux-Shipping.so"
    }
}

pub struct RuntimePaths {
    pub library: PathBuf,
    pub config: Option<PathBuf>,
    pub cache: PathBuf,
}

fn has_runtime_files(directory: &Path) -> Result<bool> {
    if !directory.try_exists()? {
        return Ok(false);
    }
    // Local game data lives beside the executable. Its EOS cache must not
    // turn a development binary into a packaged installation on the next join.
    // Every other directory layout retains fail-closed installation handling.
    let mut cache_only = false;
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_name() != "cache" || !entry.file_type()?.is_dir() {
            return Ok(true);
        }
        cache_only = true;
    }
    Ok(!cache_only)
}

impl RuntimePaths {
    pub fn discover(data: &Path) -> Result<Self> {
        Self::resolve(
            &crate::paths::executable_directory()?,
            &std::env::current_dir()?,
            data,
        )
    }

    fn resolve(executable: &Path, working: &Path, data: &Path) -> Result<Self> {
        let packaged = executable.join("package.json").try_exists()?
            || has_runtime_files(&executable.join("eos"))?;
        // An incomplete installation must report its missing files rather than
        // accidentally connecting with a nearby development configuration.
        Ok(Self {
            library: if packaged {
                executable.join("eos").join(library_filename())
            } else {
                working
                    .join("third_party/eos/SDK/Bin")
                    .join(library_filename())
            },
            config: (!packaged && !crate::eos_sdk::Config::has_embedded())
                .then(|| working.join(".eos/config.json")),
            cache: data.join("eos/cache"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packaged_runtime_ignores_working_directory_and_keeps_cache_in_selected_data() {
        let root = std::env::temp_dir().join(crate::profiles::new_id());
        let install = root.join("installation with spaces");
        let working = root.join("other checkout");
        let data = root.join("user data");
        let development = RuntimePaths::resolve(&install, &working, &data).unwrap();
        assert_eq!(
            development.library,
            working
                .join("third_party/eos/SDK/Bin")
                .join(library_filename())
        );
        assert_eq!(
            development.config,
            (!crate::eos_sdk::Config::has_embedded()).then(|| working.join(".eos/config.json"))
        );
        assert_eq!(development.cache, data.join("eos/cache"));

        std::fs::create_dir_all(&install).unwrap();
        std::fs::write(install.join("package.json"), b"{}").unwrap();
        let packaged = RuntimePaths::resolve(&install, &working, &data).unwrap();
        assert_eq!(
            packaged.library,
            install.join("eos").join(library_filename())
        );
        assert!(packaged.config.is_none());
        assert_eq!(packaged.cache, data.join("eos/cache"));
        assert!(!packaged.library.exists());
        assert!(!data.exists());
        std::fs::create_dir_all(install.join("eos")).unwrap();
        std::fs::write(install.join("eos/config.json"), b"obsolete loose config").unwrap();
        std::fs::remove_file(install.join("package.json")).unwrap();
        let support_folder = RuntimePaths::resolve(&install, &working, &data).unwrap();
        assert_eq!(support_folder.library, packaged.library);
        assert_eq!(support_folder.config, packaged.config);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn local_eos_cache_does_not_switch_a_source_build_to_packaged_configuration() {
        let root = std::env::temp_dir().join(crate::profiles::new_id());
        let executable = root.join("target/debug");
        let working = root.join("checkout");
        let before = RuntimePaths::resolve(&executable, &working, &executable).unwrap();
        std::fs::create_dir_all(&before.cache).unwrap();
        std::fs::write(
            before.cache.join("device.dat"),
            b"synthetic cached identity",
        )
        .unwrap();
        let after = RuntimePaths::resolve(&executable, &working, &executable).unwrap();
        assert_eq!(after.config, before.config);
        assert_eq!(after.library, before.library);
        assert_eq!(after.cache, before.cache);
        assert_eq!(
            std::fs::read(after.cache.join("device.dat")).unwrap(),
            b"synthetic cached identity"
        );

        // A real package marker still prevents development fallback, even when
        // its only remaining EOS file is a cache from an earlier launch.
        std::fs::write(executable.join("package.json"), b"{}").unwrap();
        let incomplete = RuntimePaths::resolve(&executable, &working, &executable).unwrap();
        assert!(incomplete.config.is_none());
        assert_eq!(
            incomplete.library,
            executable.join("eos").join(library_filename())
        );
        std::fs::remove_file(executable.join("package.json")).unwrap();
        std::fs::write(
            executable.join("eos").join(library_filename()),
            b"synthetic SDK marker",
        )
        .unwrap();
        let supported = RuntimePaths::resolve(&executable, &working, &executable).unwrap();
        assert!(supported.config.is_none());
        assert_eq!(supported.library, incomplete.library);
        std::fs::remove_dir_all(root).unwrap();
    }
}
