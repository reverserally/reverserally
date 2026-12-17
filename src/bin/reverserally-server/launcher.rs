//! The picker has its own capability. Serving its HTML never grants access
//! to the player's folder or to any of the individual add-on links.
use super::{Request, Response, Server};
use anyhow::{Context, Result, ensure};
use reverserally_game::assets::{hex, sha256};
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

// Installed names cannot contain dots. These IDs keep race state and saves
// separate even when someone develops a copy of an installed add-on.
pub const SAMPLE: &str = "sample.quick-race";

pub struct Development {
    pub root: PathBuf,
    pub id: String,
    token: String,
}

impl Development {
    pub fn open(path: PathBuf) -> Result<Self> {
        // A trailing separator can make symlink_metadata follow a directory link.
        let path: PathBuf = path.components().collect();
        ensure!(
            path.symlink_metadata().is_ok_and(|m| m.is_dir())
                && path
                    .join("index.html")
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file()),
            "Expected an add-on directory containing index.html at {} (no symlinks)",
            path.display()
        );
        let root = path
            .canonicalize()
            .with_context(|| format!("Open add-on {}", path.display()))?;
        Ok(Self {
            id: format!("dev.{}", sha256(root.as_os_str().as_encoded_bytes())),
            root,
            token: token()?,
        })
    }
}

pub fn token() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("Cannot create session token: {e}"))?;
    Ok(hex(&bytes))
}

pub fn scan(root: &Path, current: &BTreeMap<String, String>) -> Result<BTreeMap<String, String>> {
    ensure!(
        root.symlink_metadata()?.is_dir(),
        "Expected an add-on directory at {}",
        root.display()
    );
    let mut addons = BTreeMap::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !entry.file_type()?.is_dir()
            || !(1..=64).contains(&name.len())
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            || !entry
                .path()
                .join("index.html")
                .symlink_metadata()
                .is_ok_and(|m| m.is_file())
        {
            continue;
        }
        ensure!(addons.len() < 4096, "Too many add-ons");
        let key = match current.get(&name) {
            Some(key) => key.clone(),
            None => token()?,
        };
        addons.insert(name, key);
    }
    Ok(addons)
}

impl Server {
    pub fn sessions(&self) -> impl Iterator<Item = (&str, &str)> {
        self.addons
            .iter()
            .map(|(id, key)| (id.as_str(), key.as_str()))
            .chain([(SAMPLE, self.sample_token.as_str())])
            .chain(
                self.development
                    .iter()
                    .map(|dev| (dev.id.as_str(), dev.token.as_str())),
            )
    }

    pub fn launcher(&mut self, req: &Request) -> Result<Response> {
        match req.path.as_str() {
            "/" => Ok(Response::file(
                "text/html; charset=utf-8",
                include_bytes!("launcher.html").to_vec(),
            )),
            "/add-ons.html" => Ok(Response::file(
                "text/html; charset=utf-8",
                include_bytes!(concat!(env!("OUT_DIR"), "/add-ons.html")).to_vec(),
            )),
            "/add-ons.css" => Ok(Response::file(
                "text/css; charset=utf-8",
                include_bytes!("add-ons.css").to_vec(),
            )),
            "/fonts/FiraMono-Medium.ttf" => Ok(Response::file(
                "font/ttf",
                include_bytes!("../../../resources/fonts/FiraMono-Medium.ttf").to_vec(),
            )),
            "/favicon.ico" => Ok(Response::file(
                "image/x-icon",
                include_bytes!("../../../resources/app-icon.ico").to_vec(),
            )),
            "/launcher.json" => {
                if req.token.as_ref() != Some(&self.launcher_token) {
                    return Ok(Response::error(401, "Open the current server link"));
                }
                let folder = self.game.data.join("addons");
                self.addons = scan(&folder, &self.addons)?;
                let development = self.development.as_ref().map(|dev| {
                    json!({
                        "id": dev.id, "token": dev.token,
                        "name": dev.root.file_name().unwrap_or_default().to_string_lossy(),
                    })
                });
                Ok(Response::json(
                    200,
                    json!({
                        "folder": folder.display().to_string(),
                        "addons": self.addons,
                        "sample": {"id": SAMPLE, "token": self.sample_token},
                        "development": development,
                    }),
                ))
            }
            _ => Ok(Response::error(404, "Unknown endpoint")),
        }
    }
}
