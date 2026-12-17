//! Runtime paths never depend on the machine that compiled the executable.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DataMode {
    Local,
    #[default]
    Global,
    Custom,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataLocation {
    pub mode: DataMode,
    pub custom_path: Option<PathBuf>,
}

impl DataLocation {
    pub fn directory(&self, executable: &Path, global: &Path) -> Result<PathBuf> {
        Ok(match self.mode {
            DataMode::Local => executable.to_path_buf(),
            DataMode::Global => global.to_path_buf(),
            DataMode::Custom => {
                let path = self
                    .custom_path
                    .as_ref()
                    .context("Enter a custom data folder")?;
                ensure!(!path.as_os_str().is_empty(), "Enter a custom data folder");
                crate::settings::relative(path, executable)
            }
        })
    }
}

/// Independent of the selected data folder, scoped to this executable directory.
pub fn location_file() -> Result<PathBuf> {
    let executable = executable_directory()?;
    let id = crate::assets::sha256(executable.to_string_lossy().as_bytes());
    Ok(global_directory()?
        .join("locations")
        .join(id)
        .join("data-location.json"))
}

pub fn read_location(path: &Path) -> Result<DataLocation> {
    if !path.try_exists()? {
        return Ok(DataLocation::default());
    }
    serde_json::from_slice(&crate::assets::records::read_bounded(path, 65536)?)
        .with_context(|| format!("Read data location {}", path.display()))
}

/// A folder carrying its own settings remains portable without a per-user selector.
pub fn default_location(executable: &Path) -> DataLocation {
    if executable.join("settings/settings.json").is_file() {
        DataLocation {
            mode: DataMode::Local,
            custom_path: None,
        }
    } else {
        DataLocation::default()
    }
}

pub fn selected_location(path: &Path, executable: &Path) -> Result<DataLocation> {
    if path.try_exists()? {
        read_location(path)
    } else {
        Ok(default_location(executable))
    }
}

pub fn save_location(path: &Path, location: &DataLocation) -> Result<()> {
    location.directory(&executable_directory()?, &global_directory()?)?;
    crate::settings::publish_json(path, location)?;
    ensure!(
        read_location(path)? == *location,
        "Data location changed during save; retry"
    );
    Ok(())
}

pub fn global_directory() -> Result<PathBuf> {
    user_directory(std::env::consts::OS, |name| {
        std::env::var_os(name).map(PathBuf::from)
    })
}

fn user_directory(os: &str, env: impl Fn(&str) -> Option<PathBuf>) -> Result<PathBuf> {
    let nonempty = |name| env(name).filter(|p| !p.as_os_str().is_empty());
    let home = || nonempty("HOME").context("HOME is required for the global data folder");
    let base = match os {
        "windows" => nonempty("LOCALAPPDATA")
            .context("LOCALAPPDATA is required for the global data folder")?,
        "macos" => home()?.join("Library/Application Support"),
        _ => match nonempty("XDG_DATA_HOME") {
            Some(path) if path.is_absolute() => path,
            _ => home()?.join(".local/share"),
        },
    };
    ensure!(base.is_absolute(), "Global data folder must be absolute");
    Ok(base.join("ReverseRally"))
}

pub fn data_directory(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = explicit {
        return Ok(std::path::absolute(path)?);
    }
    if let Some(path) = std::env::var_os("REVERSERALLY_DATA_DIR").filter(|p| !p.is_empty()) {
        return Ok(std::path::absolute(path)?);
    }
    let executable = executable_directory()?;
    let global = match global_directory() {
        Ok(path) => path,
        Err(_) if default_location(&executable).mode == DataMode::Local => return Ok(executable),
        Err(error) => return Err(error),
    };
    selected_location(&location_file()?, &executable)?.directory(&executable, &global)
}

pub fn executable_directory() -> Result<PathBuf> {
    let executable = std::env::current_exe().context("Locate the game executable")?;
    Ok(executable
        .parent()
        .context("Locate the game executable directory")?
        .to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_user_locations_and_relative_xdg_fallback() {
        let home = std::env::temp_dir().join("home");
        let appdata = std::env::temp_dir().join("appdata");
        let xdg = std::env::temp_dir().join("xdg");
        let env = |key: &str| match key {
            "HOME" => Some(home.clone()),
            "LOCALAPPDATA" => Some(appdata.clone()),
            "XDG_DATA_HOME" => Some(xdg.clone()),
            _ => None,
        };
        assert_eq!(
            user_directory("windows", env).unwrap(),
            appdata.join("ReverseRally")
        );
        assert_eq!(
            user_directory("macos", env).unwrap(),
            home.join("Library/Application Support/ReverseRally")
        );
        assert_eq!(
            user_directory("linux", env).unwrap(),
            xdg.join("ReverseRally")
        );
        assert_eq!(
            user_directory("linux", |key| match key {
                "HOME" => Some(home.clone()),
                "XDG_DATA_HOME" => Some("relative".into()),
                _ => None,
            })
            .unwrap(),
            home.join(".local/share/ReverseRally")
        );
        assert!(user_directory("windows", |_| None).is_err());
    }

    #[test]
    fn missing_selector_prefers_portable_settings_then_global_defaults() {
        let root = std::env::temp_dir().join(crate::profiles::new_id());
        let exe = root.join("portable");
        let selector = root.join("user/data-location.json");
        std::fs::create_dir_all(&exe).unwrap();
        assert_eq!(
            selected_location(&selector, &exe).unwrap().mode,
            DataMode::Global
        );
        assert!(!selector.exists());
        std::fs::create_dir_all(exe.join("settings")).unwrap();
        crate::settings::load(&exe.join("settings/settings.json"), true).unwrap();
        assert_eq!(
            selected_location(&selector, &exe).unwrap().mode,
            DataMode::Local
        );
        std::fs::create_dir_all(selector.parent().unwrap()).unwrap();
        std::fs::write(&selector, br#"{"mode":"global","custom_path":null}"#).unwrap();
        assert_eq!(
            selected_location(&selector, &exe).unwrap().mode,
            DataMode::Global
        );
        std::fs::write(&selector, br#"{"mode":"custom","custom_path":"saved"}"#).unwrap();
        assert_eq!(
            selected_location(&selector, &exe).unwrap().custom_path,
            Some("saved".into())
        );
        std::fs::remove_file(&selector).unwrap();
        assert_eq!(
            selected_location(&selector, &exe).unwrap().mode,
            DataMode::Local
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn location_modes_and_custom_validation() {
        let exe = std::env::temp_dir().join("portable");
        let global = std::env::temp_dir().join("global");
        let mut location = DataLocation::default();
        assert_eq!(location.directory(&exe, &global).unwrap(), global);
        location.mode = DataMode::Local;
        assert_eq!(location.directory(&exe, &global).unwrap(), exe);
        location.mode = DataMode::Custom;
        assert!(location.directory(&exe, &global).is_err());
        location.custom_path = Some("saves".into());
        assert_eq!(
            location.directory(&exe, &global).unwrap(),
            exe.join("saves")
        );
        location.custom_path = Some(global.clone());
        assert_eq!(location.directory(&exe, &global).unwrap(), global);
        assert!(
            serde_json::from_str::<DataLocation>(r#"{"mode":"legacy","custom_path":null}"#)
                .is_err()
        );
    }
}
