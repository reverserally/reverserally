//! Presentation-only views stored beside lap data, independently of lap sessions.
use anyhow::{Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pose {
    pub position: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
}

impl Pose {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.position.iter().all(|x| x.is_finite()) && self.yaw.is_finite(),
            "Invalid camera position or yaw"
        );
        ensure!(
            self.pitch.is_finite() && self.pitch.abs() <= std::f32::consts::FRAC_PI_2,
            "Invalid camera pitch"
        );
        ensure!(
            self.fov.is_finite() && self.fov > 0. && self.fov < std::f32::consts::PI,
            "Invalid camera field of view"
        );
        Ok(())
    }
}

fn open(path: &Path) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut connection = Connection::open(path)?;
    connection.busy_timeout(std::time::Duration::from_secs(5))?;
    connection.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;")?;
    let transaction =
        connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    super::schema::admit(&transaction, path)?;
    transaction.execute_batch(
        "CREATE TABLE IF NOT EXISTS custom_cameras (
            track_sha256 TEXT PRIMARY KEY, pose_json TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS camera_presets (
            slot INTEGER PRIMARY KEY CHECK(slot BETWEEN 1 AND 9), pose_json TEXT NOT NULL
        );",
    )?;
    transaction.commit()?;
    Ok(connection)
}

pub fn load(path: &Path, track: &str) -> Result<Option<Pose>> {
    let connection = open(path)?;
    let json: Option<String> = connection
        .query_row(
            "SELECT pose_json FROM custom_cameras WHERE track_sha256 = ?1",
            [track],
            |row| row.get(0),
        )
        .optional()?;
    json.map(|json| {
        let pose: Pose = serde_json::from_str(&json)?;
        pose.validate()?;
        Ok(pose)
    })
    .transpose()
}

pub fn save(path: &Path, track: &str, pose: Pose) -> Result<()> {
    pose.validate()?;
    open(path)?.execute(
        "INSERT INTO custom_cameras (track_sha256, pose_json) VALUES (?1, ?2)
         ON CONFLICT(track_sha256) DO UPDATE SET pose_json = excluded.pose_json",
        params![track, serde_json::to_string(&pose)?],
    )?;
    Ok(())
}

/// Global slots deliberately have no course identity.
pub fn load_presets(path: &Path) -> Result<[Option<Pose>; 9]> {
    let connection = open(path)?;
    let mut presets = [None; 9];
    let mut statement = connection.prepare("SELECT slot, pose_json FROM camera_presets")?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let slot: u32 = row.get(0)?;
        ensure!((1..=9).contains(&slot), "Invalid camera preset slot {slot}");
        let pose: Pose = serde_json::from_str(&row.get::<_, String>(1)?)?;
        pose.validate()?;
        presets[slot as usize - 1] = Some(pose);
    }
    Ok(presets)
}

pub fn save_preset(path: &Path, slot: usize, pose: Pose) -> Result<()> {
    ensure!((1..=9).contains(&slot), "Invalid camera preset slot {slot}");
    pose.validate()?;
    open(path)?.execute(
        "INSERT INTO camera_presets (slot, pose_json) VALUES (?1, ?2)
         ON CONFLICT(slot) DO UPDATE SET pose_json = excluded.pose_json",
        params![slot as u32, serde_json::to_string(&pose)?],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_presets_survive_reopen_and_replace_only_the_selected_slot() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(super::super::FILE_NAME);
        let pose = Pose {
            position: [10., 50., -20.],
            yaw: 0.7,
            pitch: -0.4,
            fov: 1.,
        };
        assert_eq!(load_presets(&path).unwrap(), [None; 9]);
        save(&path, "course", pose).unwrap();
        for slot in 1..=9 {
            save_preset(
                &path,
                slot,
                Pose {
                    yaw: slot as f32,
                    ..pose
                },
            )
            .unwrap();
        }
        let before = load_presets(&path).unwrap();
        save_preset(&path, 3, pose).unwrap();
        let mut expected = before;
        expected[2] = Some(pose);
        assert_eq!(load_presets(&path).unwrap(), expected);
        assert_eq!(load(&path, "course").unwrap(), Some(pose));
        for slot in [0, 10, usize::MAX] {
            assert!(save_preset(&path, slot, pose).is_err());
        }
        assert!(
            save_preset(
                &path,
                3,
                Pose {
                    fov: f32::NAN,
                    ..pose
                }
            )
            .is_err()
        );
        assert_eq!(load_presets(&path).unwrap(), expected);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn views_survive_reopen_and_replace_only_the_selected_track() {
        let directory = std::env::temp_dir().join(crate::profiles::new_id());
        let path = directory.join(super::super::FILE_NAME);
        let pose = Pose {
            position: [10., 50., -20.],
            yaw: 0.7,
            pitch: -0.4,
            fov: 1.,
        };
        assert_eq!(load(&path, "first").unwrap(), None);
        save(&path, "first", pose).unwrap();
        save(&path, "second", pose).unwrap();
        let moved = Pose {
            position: [30., 60., -10.],
            ..pose
        };
        save(&path, "first", moved).unwrap();
        assert_eq!(load(&path, "first").unwrap(), Some(moved));
        assert_eq!(load(&path, "second").unwrap(), Some(pose));
        assert!(
            save(
                &path,
                "first",
                Pose {
                    fov: f32::NAN,
                    ..pose
                }
            )
            .is_err()
        );
        assert_eq!(load(&path, "first").unwrap(), Some(moved));
        std::fs::remove_dir_all(directory).unwrap();
    }
}
