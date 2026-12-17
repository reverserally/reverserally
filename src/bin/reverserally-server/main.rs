//! Optional native companion for locally installed browser add-ons.
mod data;
mod game;
mod http;
mod launcher;
mod storage;

use anyhow::{Context, Result, ensure};
use clap::Parser;
use game::Game;
use http::{Request, Response};
use reverserally_game::assets::files::read_bounded;
use std::{
    collections::BTreeMap,
    fs,
    net::{Ipv4Addr, TcpListener},
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Parser)]
#[command(version, about = "Serve installed ReverseRally add-ons on 127.0.0.1")]
struct Options {
    /// Print the launch links without opening the default browser.
    #[arg(long)]
    no_browser: bool,
    /// Local TCP port. Use 0 for an available port.
    #[arg(long, default_value_t = 17626)]
    port: u16,
    /// Serve one development folder containing index.html (overrides REVERSERALLY_ADDON_DIR).
    #[arg(long)]
    addon_dir: Option<PathBuf>,
    /// Override the game's data folder.
    #[arg(long)]
    data_dir: Option<PathBuf>,
    /// Path to a trusted ReverseRally game executable.
    #[arg(long)]
    game: Option<PathBuf>,
}

struct Server {
    game: Game,
    addons: BTreeMap<String, String>,
    launcher_token: String,
    sample_token: String,
    development: Option<launcher::Development>,
}

fn main() -> Result<()> {
    let args = Options::parse();
    let development = args
        .addon_dir
        .or_else(|| {
            std::env::var_os("REVERSERALLY_ADDON_DIR")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        })
        .map(launcher::Development::open)
        .transpose()?;
    let here = std::env::current_exe()?;
    let folder = here.parent().context("Missing server directory")?;
    let binary = args.game.unwrap_or_else(|| {
        let suffix = std::env::consts::EXE_SUFFIX;
        if folder.file_name().is_some_and(|s| s == "tools") {
            folder.with_file_name(format!("reverserally{suffix}"))
        } else {
            folder.join(format!("reverserally-game{suffix}"))
        }
    });
    let binary = binary
        .canonicalize()
        .with_context(|| format!("Locate game {}", binary.display()))?;
    let data = if let Some(path) = args.data_dir {
        std::path::absolute(path)?
    } else {
        let result = Command::new(&binary).arg("--print-data-dir").output()?;
        ensure!(
            result.status.success(),
            "Locate game data: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        PathBuf::from(std::str::from_utf8(&result.stdout)?.trim_end_matches(['\r', '\n']))
    };
    ensure!(
        data.is_absolute(),
        "Game did not report an absolute data path"
    );
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, args.port))?;
    let address = listener.local_addr()?;
    let cache = data.join("cache/addon-bridge");
    fs::create_dir_all(&cache)?;
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(cache.join("server.lock"))?;
    lock.try_lock()
        .context("Another bridge is using this data folder")?;
    let root = data.join("addons");
    fs::create_dir_all(&root)?;
    let addons = launcher::scan(&root, &BTreeMap::new())?;
    let game = Game::open(binary, data, cache)?;
    let server = Server {
        game,
        addons,
        launcher_token: launcher::token()?,
        sample_token: launcher::token()?,
        development,
    };
    let url = format!("http://{address}/#{}", server.launcher_token);
    for (name, token) in server.sessions() {
        println!("http://{address}/addons/{name}/#{token}");
    }
    println!("Open ReverseRally add-ons in your browser\n{url}");
    println!("Keep this window open while you play. Press Ctrl+C to stop the server.");
    #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
    if !args.no_browser && reverserally_core::browser::open(&url).is_err() {
        eprintln!("Could not open the browser. Copy the add-ons link above into your browser.");
    }
    http::serve(listener, server)
}

impl Server {
    fn route(&mut self, req: Request) -> Result<Response> {
        if req.method == "GET" {
            if let Some(path) = req.path.strip_prefix("/addons/") {
                return Ok(self
                    .static_file(path)
                    .unwrap_or_else(|| Response::error(404, "Unknown add-on file")));
            }
            if !req.path.starts_with("/api/v1/") {
                return self.launcher(&req);
            }
        }
        let Some(route) = req.path.strip_prefix("/api/v1/") else {
            return Ok(Response::error(404, "Unknown endpoint"));
        };
        let Some(addon) = self
            .sessions()
            .find(|(_, token)| Some(*token) == req.token.as_deref())
            .map(|(id, _)| id.to_owned())
        else {
            return Ok(Response::error(401, "Open the current launch link"));
        };
        match (req.method.as_str(), route) {
            ("GET", "catalog") => Ok(Response::json(200, self.game.catalog.clone())),
            ("GET", "profiles") => Ok(Response::json(200, data::drivers(&self.game.data)?)),
            ("GET", path) if path.starts_with("results") || path.starts_with("events") => {
                data::results(&self.game.data, path)
            }
            ("GET", path) if let Some(file) = path.strip_prefix("previews/") => {
                let (file, view) = file.split_once('?').unwrap_or((file, ""));
                let Some(id) = file.strip_suffix(".png") else {
                    return Ok(Response::error(404, "Unknown preview"));
                };
                self.game.preview(id, view)
            }
            ("POST", "race") => self.game.start(&addon, &req.body),
            ("GET", "race") => self.game.status(&addon),
            (_, path) if path == "storage" || path.starts_with("storage/") => {
                storage::handle(&self.game.data, &addon, path, &req)
            }
            _ => Ok(Response::error(404, "Unknown endpoint")),
        }
    }

    fn static_file(&self, path: &str) -> Option<Response> {
        let (name, file) = path.split_once('/')?;
        let file = if file.is_empty() { "index.html" } else { file };
        if name == launcher::SAMPLE {
            return (file == "index.html").then(|| {
                Response::file(
                    "text/html; charset=utf-8",
                    include_bytes!("../../../resources/quick-race/index.html").to_vec(),
                )
            });
        }
        let mime = match Path::new(file).extension()?.to_str()? {
            "html" => "text/html; charset=utf-8",
            "css" => "text/css; charset=utf-8",
            "js" | "mjs" => "text/javascript; charset=utf-8",
            "json" => "application/json",
            "png" => "image/png",
            "svg" => "image/svg+xml",
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "woff2" => "font/woff2",
            _ => return None,
        };
        let root = if let Some(dev) = self.development.as_ref().filter(|dev| dev.id == name) {
            dev.root.clone()
        } else {
            self.addons.get(name)?;
            let folder = self.game.data.join("addons");
            if !folder.symlink_metadata().ok()?.is_dir() {
                return None;
            }
            folder.join(name)
        };
        if !root.symlink_metadata().ok()?.is_dir() {
            return None;
        }
        let mut path = root.clone();
        for part in file.split('/') {
            if part.is_empty()
                || part.starts_with('.')
                || part.ends_with('.')
                || !part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
            {
                return None;
            }
            path.push(part);
            if path.symlink_metadata().ok()?.is_symlink() {
                return None;
            }
        }
        let path = path.canonicalize().ok()?;
        if !path.starts_with(root.canonicalize().ok()?) || !path.is_file() {
            return None;
        }
        Some(Response::file(
            mime,
            read_bounded(&path, 16 * 1024 * 1024).ok()?,
        ))
    }
}
