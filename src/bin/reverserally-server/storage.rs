//! The server mutex serializes revision checks, backup rotation and publication.
//! Only the authenticated add-on ID and a validated slot can select a file.
use super::http::{Request, Response};
use anyhow::{Result, ensure};
use reverserally_game::{
    assets::{files::read_bounded, sha256},
    file_publish, profiles,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

pub const MAX_SAVE: usize = 4 * 1024 * 1024;
const MAX_SLOTS: usize = 32;
const BACKUPS: [&str; 3] = ["1", "2", "3"];

pub fn valid_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_'))
}

fn file_type(path: &Path) -> std::io::Result<Option<fs::FileType>> {
    match path.symlink_metadata() {
        Ok(meta) => Ok(Some(meta.file_type())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn list(directory: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(names),
        Err(e) => return Err(e.into()),
    };
    for entry in entries {
        let entry = entry?;
        let file = entry.file_name();
        if let Some(name) = file
            .to_str()
            .and_then(|s| s.strip_prefix("slot-"))
            .and_then(|s| s.strip_suffix(".json"))
            && valid_name(name)
            && entry.file_type()?.is_file()
        {
            ensure!(names.len() < MAX_SLOTS, "Too many save slots");
            names.push(name.to_owned());
        }
    }
    names.sort();
    Ok(names)
}

fn etag(bytes: &[u8]) -> String {
    format!("\"{}\"", sha256(bytes))
}

fn precondition(req: &Request, previous: Option<&[u8]>) -> Option<Response> {
    let matches = match (req.if_match.as_deref(), req.if_none_match.as_deref()) {
        (Some(tag), None) => previous.is_some_and(|bytes| tag == etag(bytes)),
        (None, Some("*")) if req.method == "PUT" => previous.is_none(),
        (None, None) => {
            return Some(Response::error(
                428,
                "Supply the save ETag or create with If-None-Match: *",
            ));
        }
        _ => return Some(Response::error(400, "Invalid save precondition")),
    };
    (!matches).then(|| Response::error(412, "Save changed. Reload before editing."))
}

pub fn handle(data: &Path, addon: &str, route: &str, req: &Request) -> Result<Response> {
    let root = data.join("addon-data");
    let directory = root.join(format!("saves-{addon}"));
    for dir in [&root, &directory] {
        if file_type(dir)?.is_some_and(|t| !t.is_dir()) {
            return Ok(Response::error(403, "Invalid save directory"));
        }
    }
    if route == "storage" && req.method == "GET" {
        return Ok(Response::json(
            200,
            json!({"schema":1,"slots":list(&directory)?}),
        ));
    }
    let Some(tail) = route.strip_prefix("storage/") else {
        return Ok(Response::error(404, "Unknown save path"));
    };
    let mut segments = tail.split('/');
    let Some(name) = segments.next().filter(|name| valid_name(name)) else {
        return Ok(Response::error(404, "Invalid save name"));
    };
    let mut path = directory.join(format!("slot-{name}.json"));
    match (segments.next(), segments.next(), segments.next()) {
        (None, None, None) => {}
        (Some("backups"), Some(index), None) if req.method == "GET" && BACKUPS.contains(&index) => {
            path.set_extension(format!("bak{index}.json"));
        }
        _ => return Ok(Response::error(404, "Unknown backup")),
    }
    let previous = match file_type(&path)? {
        Some(t) if t.is_file() => Some(read_bounded(&path, MAX_SAVE)?),
        Some(_) => return Ok(Response::error(403, "Invalid save file")),
        None => None,
    };
    match req.method.as_str() {
        "GET" => {
            let Some(bytes) = previous else {
                return Ok(Response::error(404, "Save not found"));
            };
            let mut response = Response::file("application/json", bytes);
            response.etag = Some(etag(&response.bytes));
            Ok(response)
        }
        "PUT" | "DELETE" => change(&directory, &path, previous.as_deref(), req),
        _ => Ok(Response::error(404, "Unknown endpoint")),
    }
}

fn change(
    directory: &Path,
    path: &Path,
    previous: Option<&[u8]>,
    req: &Request,
) -> Result<Response> {
    if let Some(error) = precondition(req, previous) {
        return Ok(error);
    }
    if req.method == "PUT" {
        if !serde_json::from_slice::<Value>(&req.body).is_ok_and(|v| v.is_object()) {
            return Ok(Response::error(400, "Store a JSON object"));
        }
        if previous.is_none() && list(directory)?.len() >= MAX_SLOTS {
            return Ok(Response::error(409, "Save slot limit reached"));
        }
    }
    // Check the whole backup chain before moving or removing any file.
    let mut backups = Vec::new();
    for index in BACKUPS {
        let backup = path.with_extension(format!("bak{index}.json"));
        let kind = file_type(&backup)?;
        if kind.is_some_and(|t| !t.is_file()) {
            return Ok(Response::error(403, "Invalid backup file"));
        }
        backups.push((backup, kind.is_some()));
    }
    if req.method == "DELETE" {
        for (backup, exists) in backups {
            if exists {
                fs::remove_file(backup)?;
            }
        }
        fs::remove_file(path)?;
        return Ok(Response::json(200, json!({"schema":1,"deleted":true})));
    }
    if previous != Some(req.body.as_slice()) {
        fs::create_dir_all(directory)?;
        if let Some(bytes) = previous {
            rotate(&backups, bytes)?;
        }
        file_publish::publish_checked(path, &req.body, previous, MAX_SAVE, "addon")?;
    }
    let mut response = Response::json(200, json!({"schema":1,"saved":true}));
    response.etag = Some(etag(&req.body));
    Ok(response)
}

fn rotate(backups: &[(PathBuf, bool)], bytes: &[u8]) -> Result<()> {
    let (newest, exists) = &backups[0];
    // A retry after failed publication may already have this backup.
    if *exists && read_bounded(newest, MAX_SAVE)? == bytes {
        return Ok(());
    }
    // Reserve the space for a complete copy before displacing any history.
    let stage = newest.with_file_name(format!(".rr-backup-{}.tmp", profiles::new_id()));
    file_publish::write_new(&stage, bytes)?;
    let result = (|| {
        for pair in backups.windows(2).rev() {
            if pair[0].1 {
                file_publish::replace(&pair[0].0, &pair[1].0)?;
            }
        }
        file_publish::replace(&stage, newest)
    })();
    if result.is_err() {
        let _ = fs::remove_file(stage);
    }
    result.map_err(Into::into)
}
