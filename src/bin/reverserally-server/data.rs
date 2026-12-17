//! Only the published views are part of the results interface.
use super::http::Response;
use anyhow::{Result, ensure};
use reverserally_game::{lap_database, profiles};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{Value, json};
use std::{fs, path::Path};

pub fn drivers(data: &Path) -> Result<Value> {
    let path = data.join("settings/profiles");
    let mut list = Vec::new();
    if path.try_exists()? {
        // profiles::load also seeds defaults and recovers pending statistics.
        // Leave those writes to the game.
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let path = entry.path();
            if !entry.file_type()?.is_file()
                || path.extension().is_none_or(|s| s != "json")
                || path.file_stem().is_some_and(|s| s == "multiplayer")
            {
                continue;
            }
            let driver = match profiles::read_one(&path) {
                Ok(driver) => driver,
                Err(error) => {
                    eprintln!("Skipping {}: {error:#}", path.display());
                    continue;
                }
            };
            ensure!(list.len() < 4096, "Too many profiles");
            list.push(json!({
                "profile_id": driver.id, "name": driver.name, "short_name": driver.short_name,
                "controller": driver.controller, "primary_color": driver.primary_color,
                "secondary_color": driver.secondary_color, "helmet_color": driver.helmet_color
            }));
        }
    }
    list.sort_by(|a, b| a["profile_id"].as_str().cmp(&b["profile_id"].as_str()));
    Ok(json!({"schema":1,"profiles":list}))
}

pub fn results(data: &Path, route: &str) -> Result<Response> {
    let (path, query) = route.split_once('?').unwrap_or((route, ""));
    let after = match query {
        "" => 0,
        s => match s
            .strip_prefix("after=")
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|v| *v >= 0)
        {
            Some(n) => n,
            None => return Ok(Response::error(400, "Expected a nonnegative sequence")),
        },
    };
    let id = path
        .strip_prefix("results/")
        .filter(|id| profiles::valid_id(id) && query.is_empty());
    let events = path == "events";
    if id.is_none() && !events && path != "results" {
        return Ok(Response::error(404, "Unknown query"));
    }
    let db = data.join(lap_database::FILE_NAME);
    let mut conn = if db.try_exists()? {
        Some(Connection::open_with_flags(
            db,
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?)
    } else {
        None
    };
    let tx = conn.as_mut().map(Connection::transaction).transpose()?;
    let ready = match &tx {
        Some(tx) => tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='view' AND name='result_events_v1')",
            [], |r| r.get::<_,bool>(0)
        )?,
        None => false,
    };
    if let Some(id) = id {
        if let Some(tx) = tx.filter(|_| ready)
            && let Some((text, current)) = tx
                .query_row(
                    "SELECT snapshot_json,is_current FROM results_v1 WHERE result_id=?1",
                    [id],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)),
                )
                .optional()?
        {
            return Ok(Response::json(
                200,
                json!({"schema":1,"is_current":current,"result":serde_json::from_str::<Value>(&text)?}),
            ));
        }
        return Ok(Response::error(404, "Unknown result"));
    }
    let mut items = Vec::new();
    if let Some(tx) = tx.filter(|_| ready) {
        let sql = if events {
            "SELECT sequence,result_id,event,reason,created_unix_ms FROM result_events_v1 WHERE sequence>?1 ORDER BY sequence LIMIT 100"
        } else {
            "SELECT e.sequence,e.result_id,r.track_name,r.completed_unix_ms,json_extract(r.snapshot_json,'$.request.id')
             FROM result_events_v1 e JOIN current_results_v1 r USING(result_id)
             WHERE e.sequence>?1 AND e.event='published' ORDER BY e.sequence LIMIT 100"
        };
        let mut stmt = tx.prepare(sql)?;
        let mut rows = stmt.query([after])?;
        while let Some(row) = rows.next()? {
            let sequence = row.get::<_, i64>(0)?;
            let result_id = row.get::<_, String>(1)?;
            items.push(if events {
                json!({
                    "sequence": sequence, "result_id": result_id,
                    "event": row.get::<_, String>(2)?, "reason": row.get::<_, Option<String>>(3)?,
                    "created_unix_ms": row.get::<_, i64>(4)?
                })
            } else {
                json!({
                    "sequence": sequence, "result_id": result_id,
                    "track_name": row.get::<_, String>(2)?, "completed_unix_ms": row.get::<_, i64>(3)?,
                    "request_id": row.get::<_, Option<String>>(4)?
                })
            });
        }
    }
    Ok(Response::json(200, json!({"schema":1,"items":items})))
}
