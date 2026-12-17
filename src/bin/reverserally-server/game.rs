//! Translate opaque browser asset IDs to game-owned inputs. All command
//! options, output paths and temporary filenames are chosen here.
use super::http::{MAX_BODY, Response};
use anyhow::{Context, Result, ensure};
use reverserally_game::{
    assets::{self, files::read_bounded},
    file_publish, preview_inputs, profiles,
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

struct Scratch(PathBuf);
impl Scratch {
    fn new(cache: &Path) -> Result<Self> {
        let path = cache.join(profiles::new_id());
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Asset {
    path: PathBuf,
    index: Option<u32>,
}

pub struct Game {
    binary: PathBuf,
    pub data: PathBuf,
    cache: PathBuf,
    pub catalog: Value,
    assets: HashMap<String, Asset>,
    schemas: boon::Schemas,
    request: boon::SchemaIndex,
    result: boon::SchemaIndex,
    running: Option<Race>,
    finished: HashMap<String, Value>,
}
struct Race {
    process: Child,
    addon: String,
    id: String,
    dir: Scratch,
}

impl Game {
    pub fn open(binary: PathBuf, data: PathBuf, cache: PathBuf) -> Result<Self> {
        let dir = Scratch::new(&cache)?;
        let file = dir.0.join("catalog.json");
        let exit = Command::new(&binary)
            .arg("--data-dir")
            .arg(&data)
            .arg("--catalog")
            .arg(&file)
            .stdout(Stdio::null())
            .status()?;
        ensure!(exit.success(), "Game could not export the catalog");
        let mut catalog: Value = serde_json::from_slice(&read_bounded(&file, 64 * 1024 * 1024)?)?;
        ensure!(catalog["schema"] == 1, "Unsupported game catalog");
        let object = catalog.as_object_mut().context("Malformed catalog")?;
        object.remove("data_dir");
        object.remove("warnings");
        let mut assets = HashMap::new();
        for kind in ["cars", "tracks"] {
            let entries = catalog[kind]
                .as_array_mut()
                .context("Missing catalog entries")?;
            entries.retain(|v| v.get("error").is_none());
            for entry in entries {
                let raw = entry
                    .as_object_mut()
                    .context("Invalid catalog entry")?
                    .remove("path")
                    .context("Missing path")?;
                let path = PathBuf::from(raw.as_str().context("Invalid path")?);
                ensure!(path.is_absolute(), "Expected absolute catalog path");
                let index = if kind == "cars" {
                    Some(u32::try_from(
                        entry["index"].as_u64().context("Missing car index")?,
                    )?)
                } else {
                    None
                };
                let id = assets::sha256(&serde_json::to_vec(&(kind, &path, index))?);
                entry["id"] = json!(id);
                assets.insert(id, Asset { path, index });
            }
        }
        let schema_error = |error: boon::CompileError| anyhow::anyhow!("{error:#}");
        let mut compiler = boon::Compiler::new();
        for (name, bytes) in [
            (
                "race-request",
                include_str!("../../../schemas/race-request.v1.json"),
            ),
            (
                "race-result",
                include_str!("../../../schemas/race-result.v1.json"),
            ),
            (
                "result-snapshot",
                include_str!("../../../schemas/result-snapshot.v1.json"),
            ),
        ] {
            compiler
                .add_resource(
                    &format!("file:///rr/{name}.v1.json"),
                    serde_json::from_str(bytes)?,
                )
                .map_err(schema_error)?;
        }
        let mut schemas = boon::Schemas::new();
        let request = compiler
            .compile("file:///rr/race-request.v1.json", &mut schemas)
            .map_err(schema_error)?;
        let result = compiler
            .compile("file:///rr/race-result.v1.json", &mut schemas)
            .map_err(schema_error)?;
        Ok(Self {
            binary,
            data,
            cache,
            catalog,
            assets,
            schemas,
            request,
            result,
            running: None,
            finished: HashMap::new(),
        })
    }

    fn command(&self) -> Command {
        let mut game = Command::new(&self.binary);
        game.arg("--data-dir")
            .arg(&self.data)
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        game
    }

    pub fn preview(&self, id: &str, query: &str) -> Result<Response> {
        let Some(asset) = self.assets.get(id) else {
            return Ok(Response::error(404, "Unknown asset"));
        };
        let mut item = match (asset.index, query) {
            (Some(index), "") => json!({"kind":"car","index":index,"size":256}),
            (None, "" | "view=camera") => json!({"kind":"track","view":"camera","size":512}),
            (None, "view=map") => json!({"kind":"track","view":"map","size":512}),
            _ => return Ok(Response::error(400, "Invalid preview options")),
        };
        let palette = preview_inputs::palette(
            &self.data,
            None,
            None,
            self.binary.parent().context("Missing game directory")?,
        )?;
        let source = assets::sha256(&read_bounded(&asset.path, assets::track::MAX_SIZE)?);
        let key = assets::sha256(&serde_json::to_vec(&(
            id,
            &item,
            source,
            &palette.sha256,
            &self.catalog["game_version"],
            reverserally_game::release::IDENTITY,
        ))?);
        let file = self.cache.join(format!("{key}.png"));
        if !file.try_exists()? {
            let dir = Scratch::new(&self.cache)?;
            item["path"] = json!(asset.path);
            item["output"] = json!("preview.png");
            let manifest = dir.0.join("manifest.json");
            file_publish::write_new(
                &manifest,
                &serde_json::to_vec(&json!({"schema":1,"items":[item]}))?,
            )?;
            let status = self
                .command()
                .arg("--palette")
                .arg(&palette.source)
                .arg("--previews")
                .arg(manifest)
                .status()?;
            ensure!(
                status.success(),
                "Game could not render the requested preview"
            );
            file_publish::create(&dir.0.join("preview.png"), &file)?;
        }
        Ok(Response::file(
            "image/png",
            read_bounded(&file, 2 * 1024 * 1024)?,
        ))
    }

    fn translate(&self, bytes: &[u8]) -> Result<(String, Vec<u8>)> {
        let mut value: Value = serde_json::from_slice(bytes)?;
        self.schemas
            .validate(&value, self.request)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let track = self
            .assets
            .get(value["track"].as_str().context("No track")?)
            .filter(|a| a.index.is_none())
            .context("Unknown track ID")?;
        value["track"] = json!(track.path);
        let mut ids = HashSet::new();
        for driver in value["roster"].as_array_mut().context("No roster")? {
            let id = driver["profile_id"]
                .as_str()
                .context("Missing profile_id")?;
            ensure!(
                profiles::valid_id(id) && ids.insert(id.to_owned()),
                "Invalid or duplicate profile_id"
            );
            for field in ["car_name", "car_index", "statistics_epoch"] {
                ensure!(
                    driver.get(field).is_none(),
                    "Remove {field} from the HTTP request"
                );
            }
            if let Some(car) = driver.get("car") {
                let asset = self
                    .assets
                    .get(car.as_str().context("Invalid car ID")?)
                    .filter(|a| a.index.is_some())
                    .context("Unknown car ID")?;
                driver["car"] = json!(asset.path);
                driver["car_index"] = json!(asset.index);
            } else {
                ensure!(
                    profiles::read_one(
                        &self
                            .data
                            .join("settings/profiles")
                            .join(format!("{id}.json"))
                    )
                    .is_ok(),
                    "A driver without a saved profile needs a car ID"
                );
            }
        }
        let encoded = serde_json::to_vec(&value)?;
        ensure!(
            encoded.len() <= MAX_BODY,
            "Resolved race request exceeds 256 KiB"
        );
        Ok((
            value["request_id"]
                .as_str()
                .context("Missing request ID")?
                .to_owned(),
            encoded,
        ))
    }

    pub fn start(&mut self, addon: &str, bytes: &[u8]) -> Result<Response> {
        self.poll()?;
        if self.running.is_some() {
            return Ok(Response::error(409, "A race is running"));
        }
        let (id, encoded) = match self.translate(bytes) {
            Ok(valid) => valid,
            Err(error) => return Ok(Response::error(400, &error.to_string())),
        };
        let dir = Scratch::new(&self.cache)?;
        let request = dir.0.join("request.json");
        file_publish::write_new(&request, &encoded)?;
        let process = self
            .command()
            .arg("--race")
            .arg(request)
            .arg("--result")
            .arg(dir.0.join("result.json"))
            .spawn()?;
        self.running = Some(Race {
            process,
            addon: addon.to_owned(),
            id: id.clone(),
            dir,
        });
        Ok(Response::json(202, running(&id)))
    }

    fn outcome(&self, dir: &Path, id: &str, code: Option<i32>) -> Result<Value> {
        let value: Value =
            serde_json::from_slice(&read_bounded(&dir.join("result.json"), 16 * 1024 * 1024)?)?;
        ensure!(
            self.schemas.validate(&value, self.result).is_ok() && value["request_id"] == id,
            "Invalid game outcome"
        );
        ensure!(
            matches!(
                (code, value["status"].as_str()),
                (Some(0), Some("completed"))
                    | (Some(2), Some("abandoned"))
                    | (Some(1), Some("failed"))
            ),
            "Game exit and status disagree"
        );
        ensure!(
            code != Some(0) || value["result"]["request"]["id"] == id,
            "Mismatched snapshot"
        );
        Ok(value)
    }

    fn poll(&mut self) -> Result<()> {
        if let Some(race) = &mut self.running
            && let Some(exit) = race.process.try_wait()?
        {
            let race = self.running.take().unwrap();
            let result = self
                .outcome(&race.dir.0, &race.id, exit.code())
                .unwrap_or_else(|error| {
                    eprintln!("Race {} ({exit}): {error:#}", race.id);
                    json!({
                        "schema": 1, "request_id": race.id, "status": "failed",
                        "error": "Game exited without a valid matching outcome", "result": null
                    })
                });
            self.finished.insert(race.addon, result);
        }
        Ok(())
    }

    pub fn status(&mut self, addon: &str) -> Result<Response> {
        self.poll()?;
        if let Some(race) = &self.running
            && race.addon == addon
        {
            return Ok(Response::json(200, running(&race.id)));
        }
        Ok(match self.finished.get(addon) {
            Some(result) => Response::json(200, result.clone()),
            None => Response::error(404, "No race for this add-on"),
        })
    }
}
fn running(id: &str) -> Value {
    json!({"schema":1,"request_id":id,"status":"running"})
}
