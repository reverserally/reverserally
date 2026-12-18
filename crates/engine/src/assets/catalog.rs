//! Read-only menu inventory. Directory symlinks are never traversed.
//!
//! The menu keeps a disposable summary of every listed file. A summary is
//! reused while the file keeps its canonical location, size and timestamps and
//! the build identity is unchanged, so an unchanged collection is listed without
//! opening its files. Changed files are read on every CPU.
use super::{car, display_path, records::read_bounded, track::Track};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

/// The menu's summary file under the data directory.
pub const CACHE_FILE: &str = "cache/asset-catalog.json";
/// A larger summary file is ignored and rebuilt.
const CACHE_LIMIT: usize = 256 * 1024 * 1024;

/// Directory-listing metadata that changes whenever a file is rewritten.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Stamp {
    length: u64,
    modified: u64,
    /// Creation time on Windows; inode and change time elsewhere.
    identity: [u64; 2],
}

impl Stamp {
    /// Absent when the platform reports no usable times; such a file is
    /// summarized afresh instead of from the cache.
    fn of(metadata: &fs::Metadata) -> Option<Self> {
        fn nanos(time: std::time::SystemTime) -> Option<u64> {
            let since = time.duration_since(std::time::UNIX_EPOCH).ok()?;
            since
                .as_secs()
                .checked_mul(1_000_000_000)?
                .checked_add(u64::from(since.subsec_nanos()))
        }
        #[cfg(unix)]
        let identity = {
            use std::os::unix::fs::MetadataExt;
            [
                metadata.ino(),
                (metadata.ctime() as u64)
                    .wrapping_mul(1_000_000_000)
                    .wrapping_add(metadata.ctime_nsec() as u64),
            ]
        };
        #[cfg(windows)]
        let identity = [metadata.created().ok().and_then(nanos).unwrap_or(0), 0];
        #[cfg(not(any(unix, windows)))]
        let identity = [0; 2];
        Some(Self {
            length: metadata.len(),
            modified: nanos(metadata.modified().ok()?)?,
            identity,
        })
    }
}

struct Found {
    path: PathBuf,
    /// Absent for the explicit file and when the listing has no usable times.
    stamp: Option<Stamp>,
}

/// One folder's matching files and its subfolders, each sorted by name.
struct Listing {
    files: Vec<Found>,
    folders: Vec<PathBuf>,
}

fn list(dir: &Path, suffix: &str) -> Result<Listing> {
    let mut entries = fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
    let mut listing = Listing {
        files: Vec::new(),
        folders: Vec::new(),
    };
    for e in &entries {
        if e.file_type()?.is_file()
            && e.path().extension().is_some_and(|s| {
                s.to_string_lossy().eq_ignore_ascii_case(suffix)
                    || (suffix == "trk" && s.to_string_lossy().eq_ignore_ascii_case("track"))
            })
        {
            // Windows answers this from the directory listing without opening the file.
            let stamp = e.metadata().ok().as_ref().and_then(Stamp::of);
            listing.files.push(Found {
                path: e.path(),
                stamp,
            });
        }
    }
    for e in entries {
        if e.file_type()?.is_dir() {
            listing.folders.push(e.path());
        }
    }
    Ok(listing)
}

/// Depth-first: each folder's files, then each subfolder in name order. The
/// folders of one depth are listed in parallel; the first failure in
/// depth-first order ends the walk, as it would one folder at a time.
fn walk(root: &Path, suffix: &str, paths: &mut Vec<Found>, dirs: &mut Vec<PathBuf>) -> Result<()> {
    // Deeper folders came from a listing, so they need no check (on Windows
    // it would open each one).
    ensure!(root.is_dir(), "Directory not found: {}", root.display());
    let mut listings = HashMap::new();
    let mut depth = vec![root.to_owned()];
    while !depth.is_empty() {
        let listed = crate::parallel::indexed(depth.len(), |i| list(&depth[i], suffix));
        let mut deeper = Vec::new();
        for (dir, listing) in depth.into_iter().zip(listed) {
            if let Ok(listing) = &listing {
                deeper.extend(listing.folders.iter().cloned());
            }
            listings.insert(dir, listing);
        }
        depth = deeper;
    }
    let mut pending = vec![root.to_owned()];
    while let Some(dir) = pending.pop() {
        let listing = listings.remove(&dir).expect("every folder was listed");
        dirs.push(dir);
        let listing = listing?;
        paths.extend(listing.files);
        pending.extend(listing.folders.into_iter().rev());
    }
    Ok(())
}
fn group(path: &Path, root: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(p) if p.as_os_str().is_empty() => "Tracks".into(),
        Ok(p) => display_path(p),
        Err(_) => display_path(path),
    }
}

/// What the menu lists for one file, apart from where it was found.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Summary {
    /// One item per car of a valid pack, without its path and group.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    cars: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    grid_slots: Option<usize>,
    /// Facts the track list marks, for a track that decoded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    track: Option<TrackFacts>,
    /// Car name and message for each ignored HD extension.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    hd_warnings: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct TrackFacts {
    gr2: bool,
    /// AI drivers can follow its racing line; see
    /// [`crate::physics::takeover::track_has_racing_line`].
    ai_route: bool,
    pit_crews: bool,
    /// [`Track::ai_track_length`], which fuel use is planned against.
    #[serde(default)]
    lap_length: u32,
}

/// The summary, and whether the file was read: a file that could not be
/// opened, perhaps only while another program holds it, is never stored.
fn summarize(path: &Path, is_car: bool) -> (Summary, bool) {
    let mut summary = Summary::default();
    let raw = match read_bounded(
        path,
        if is_car {
            car::MAX_PACK_BYTES
        } else {
            32 * 1024 * 1024
        },
    ) {
        Ok(raw) => raw,
        Err(e) => {
            summary.error = Some(e.to_string());
            return (summary, false);
        }
    };
    let result = (|| -> Result<()> {
        if is_car {
            let pack = car::decode_pack(&raw)?;
            for c in &pack {
                c.validate_visual()?;
                if let Some(warning) = &c.hd_warning {
                    summary.hd_warnings.push((c.name.clone(), warning.clone()));
                }
            }
            for (index, c) in pack.iter().enumerate() {
                let mut item = json!({"name":c.name,"index":index,"definition_hash":super::sha256(&c.definition.raw)});
                item["hd"] = json!(c.hd.is_some());
                if let Some(hd) = &c.hd {
                    use super::car_hd::{HeadStyle, WheelStyle};
                    item["hd_wheels"] = json!(hd.effective_wheel_style(true) != WheelStyle::Sphere);
                    item["hd_head"] = json!(hd.effective_head_style(true) == HeadStyle::Custom);
                    item["hd_texture"] = json!(hd.texture.is_some());
                }
                if let Err(e) = c.validate_definition() {
                    item["error"] = json!(e.to_string());
                } else if let Some(stats) = crate::car_performance::estimate(c) {
                    item["stats"] = json!(stats);
                }
                summary.cars.push(item);
            }
        } else {
            let track = Track::decode(&raw)?;
            track.validate_handling()?;
            summary.grid_slots = Some(track.grid_slots());
            summary.track = Some(TrackFacts {
                gr2: track.gr2.is_some(),
                ai_route: crate::physics::takeover::track_has_racing_line(&track),
                pit_crews: !track.pits.is_empty(),
                lap_length: track.ai_track_length(),
            });
        }
        Ok(())
    })();
    if let Err(e) = result {
        summary.error = Some(e.to_string());
    }
    (summary, true)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Cached {
    stamp: Stamp,
    /// The file's canonical path when it was summarized.
    resolved: PathBuf,
    summary: Summary,
}

/// Summaries keyed by each file's canonical root joined with its path inside it.
#[derive(Serialize, Deserialize)]
struct CacheFile {
    identity: String,
    files: BTreeMap<String, Cached>,
}

fn load(path: &Path) -> BTreeMap<String, Cached> {
    // A regenerable cache: a missing, unreadable or stale one is rebuilt.
    read_bounded(path, CACHE_LIMIT)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<CacheFile>(&bytes).ok())
        .filter(|cache| cache.identity == crate::release::IDENTITY)
        .map(|cache| cache.files)
        .unwrap_or_default()
}

fn store(path: &Path, files: BTreeMap<String, Cached>) -> Result<()> {
    let bytes = serde_json::to_vec(&CacheFile {
        identity: crate::release::IDENTITY.into(),
        files,
    })?;
    ensure!(
        bytes.len() <= CACHE_LIMIT,
        "Asset summaries exceed size limit"
    );
    let parent = path.parent().context("Asset summary path has no folder")?;
    fs::create_dir_all(parent)?;
    let stage = parent.join(format!(".asset-catalog-{}.tmp", crate::profiles::new_id()));
    let result = fs::write(&stage, &bytes)
        .and_then(|()| crate::file_publish::replace(&stage, path))
        .map_err(Into::into);
    if result.is_err() {
        // Best-effort cleanup; the write error is returned.
        let _ = fs::remove_file(&stage);
    }
    result
}

pub fn catalog(
    cars_dir: &Path,
    tracks_dir: &Path,
    car_extra: Option<&Path>,
    track_extra: Option<&Path>,
) -> Value {
    catalog_directories(&[cars_dir], &[tracks_dir], car_extra, track_extra)
}

/// List every car and track, reading every file.
pub fn catalog_directories(
    cars_dirs: &[&Path],
    tracks_dirs: &[&Path],
    car_extra: Option<&Path>,
    track_extra: Option<&Path>,
) -> Value {
    catalog_directories_cached(cars_dirs, tracks_dirs, car_extra, track_extra, None)
}

/// [`catalog_directories`] reusing the summaries `cache` holds for unchanged
/// files, then storing the summaries of this listing there. Summaries of
/// files outside these directories are kept. An unreadable cache only costs
/// reading every file; failing to store it is reported on stderr.
pub fn catalog_directories_cached(
    cars_dirs: &[&Path],
    tracks_dirs: &[&Path],
    car_extra: Option<&Path>,
    track_extra: Option<&Path>,
    cache: Option<&Path>,
) -> Value {
    // Without a cache, `previous` and `next` stay empty.
    let previous = cache.map(load).unwrap_or_default();
    let mut next = BTreeMap::new();
    // Canonical roots listed completely; their old summaries are replaced.
    let mut listed = Vec::new();
    let mut cars = Vec::new();
    let mut tracks = Vec::new();
    let mut groups = Vec::<String>::new();
    let mut known_groups = HashSet::new();
    let mut warnings = Vec::new();
    let mut add_group = |g: String, groups: &mut Vec<String>| {
        if known_groups.insert(g.clone()) {
            groups.push(g);
        }
    };
    for (is_car, roots, extra) in [
        (true, cars_dirs, car_extra),
        (false, tracks_dirs, track_extra),
    ] {
        let mut seen = HashSet::new();
        let mut seen_relative = HashSet::new();
        let mut seen_roots = HashSet::new();
        // Canonical paths only key the cache and drop duplicates. An unresolvable
        // path falls back to its absolute form; reading the file reports its error.
        let explicit_file = extra.and_then(|p| fs::canonicalize(p).ok());
        let roots: Vec<_> = roots
            .iter()
            .copied()
            .filter_map(|root| {
                let canonical = fs::canonicalize(root).ok();
                let resolved = canonical.clone().unwrap_or_else(|| {
                    std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf())
                });
                seen_roots.insert(resolved).then_some((root, canonical))
            })
            .collect();
        let last = roots.len();
        for (root_index, (root, canonical_root)) in roots.into_iter().enumerate() {
            let mut found = Vec::new();
            let mut dirs = Vec::new();
            match walk(
                root,
                if is_car { "car" } else { "trk" },
                &mut found,
                &mut dirs,
            ) {
                Ok(()) => listed.extend(canonical_root.clone()),
                Err(e) => {
                    warnings.push(e.to_string());
                    found.clear();
                }
            }
            if !is_car {
                for dir in &dirs {
                    add_group(group(dir, root), &mut groups);
                }
            }
            let mut keys: Vec<Option<String>> = found
                .iter()
                .map(|f| {
                    f.stamp?;
                    let relative = f.path.strip_prefix(root).ok()?;
                    canonical_root
                        .as_ref()?
                        .join(relative)
                        .into_os_string()
                        .into_string()
                        .ok()
                })
                .collect();
            let mut hits: Vec<Option<&Cached>> = found
                .iter()
                .zip(&keys)
                .map(|(f, key)| {
                    let cached = previous.get(key.as_ref()?)?;
                    (f.stamp == Some(cached.stamp)).then_some(cached)
                })
                .collect();
            let unresolved: Vec<_> = (0..found.len()).filter(|&i| hits[i].is_none()).collect();
            let mut canonical: Vec<Option<PathBuf>> = hits
                .iter()
                .map(|hit| hit.map(|c| c.resolved.clone()))
                .collect();
            for (i, resolved) in unresolved
                .iter()
                .zip(crate::parallel::indexed(unresolved.len(), |j| {
                    fs::canonicalize(&found[unresolved[j]].path).ok()
                }))
            {
                canonical[*i] = resolved;
            }
            if let Some(extra) = extra.filter(|_| root_index + 1 == last) {
                let resolved = fs::canonicalize(extra).ok();
                if resolved.is_none() || !canonical.contains(&resolved) {
                    found.push(Found {
                        path: extra.to_owned(),
                        stamp: None,
                    });
                    keys.push(None);
                    hits.push(None);
                    canonical.push(resolved);
                }
            }
            let mut included = Vec::new();
            for (i, f) in found.iter().enumerate() {
                let resolved = canonical[i].clone().unwrap_or_else(|| {
                    std::path::absolute(&f.path).unwrap_or_else(|_| f.path.clone())
                });
                if !seen.insert(resolved.clone()) {
                    continue;
                }
                // Earlier roots own a relative path, even when that file is
                // invalid. Keep an explicitly selected file visible as well.
                if let Ok(relative) = f.path.strip_prefix(root)
                    && !seen_relative.insert(relative.to_path_buf())
                    && explicit_file.as_ref() != Some(&resolved)
                {
                    continue;
                }
                included.push((i, resolved));
            }
            let unread: Vec<_> = included
                .iter()
                .map(|&(i, _)| i)
                .filter(|&i| hits[i].is_none())
                .collect();
            let mut fresh: HashMap<_, _> = unread
                .iter()
                .copied()
                .zip(crate::parallel::indexed(unread.len(), |j| {
                    summarize(&found[unread[j]].path, is_car)
                }))
                .collect();
            for (i, resolved) in included {
                let path = &found[i].path;
                let (summary, read) = match hits[i] {
                    Some(hit) => (hit.summary.clone(), true),
                    None => fresh.remove(&i).expect("summarized above"),
                };
                if let (true, Some(key), Some(stamp), Some(canonical)) = (
                    read && cache.is_some(),
                    &keys[i],
                    found[i].stamp,
                    &canonical[i],
                ) && canonical.to_str().is_some()
                {
                    next.insert(
                        key.clone(),
                        Cached {
                            stamp,
                            resolved: canonical.clone(),
                            summary: summary.clone(),
                        },
                    );
                }
                let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                for (name, warning) in &summary.hd_warnings {
                    warnings.push(format!("{} / {name}: {warning}", path.display()));
                }
                if let Some(e) = &summary.error {
                    warnings.push(format!(
                        "{}: {e}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    ));
                }
                if is_car {
                    for mut item in summary.cars {
                        item["path"] = json!(display_path(&resolved));
                        item["group"] = json!(stem);
                        cars.push(item);
                    }
                } else {
                    let mut entry = json!({"path":display_path(&resolved),"name":stem,"group":group(path.parent().unwrap_or(root),root)});
                    add_group(entry["group"].as_str().unwrap().to_owned(), &mut groups);
                    if let Some(slots) = summary.grid_slots {
                        entry["grid_slots"] = json!(slots);
                    }
                    if let Some(facts) = summary.track {
                        entry["gr2"] = json!(facts.gr2);
                        entry["ai_route"] = json!(facts.ai_route);
                        entry["pit_crews"] = json!(facts.pit_crews);
                        entry["lap_length"] = json!(facts.lap_length);
                    }
                    if let Some(e) = summary.error {
                        entry["error"] = json!(e);
                    }
                    tracks.push(entry);
                }
            }
            // Shadowed duplicates keep their summaries for when they are listed again.
            for (key, hit) in keys.iter().zip(&hits) {
                if let (Some(key), Some(hit)) = (key, hit) {
                    next.entry(key.clone()).or_insert_with(|| (*hit).clone());
                }
            }
        }
    }
    if let Some(cache) = cache {
        for (key, cached) in &previous {
            if !listed.iter().any(|root| Path::new(key).starts_with(root)) {
                next.entry(key.clone()).or_insert_with(|| cached.clone());
            }
        }
        if next != previous
            && let Err(e) = store(cache, next)
        {
            eprintln!("Cannot store asset summaries in {}: {e:#}", cache.display());
        }
    }
    groups.sort_by_key(|s| s.to_lowercase());
    groups.dedup();
    // `json!` would copy every entry.
    Value::Object(serde_json::Map::from_iter([
        ("cars".to_owned(), Value::Array(cars)),
        ("tracks".to_owned(), Value::Array(tracks)),
        ("groups".to_owned(), json!(groups)),
        ("warnings".to_owned(), json!(warnings)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            let s = Self(
                std::env::temp_dir().join(format!("rr-catalog-{}", crate::profiles::new_id())),
            );
            fs::create_dir(&s.0).unwrap();
            s
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn asset(path: &str) -> PathBuf {
        Path::new(env!("GAME_ROOT")).join("assets").join(path)
    }

    /// An HD pack, a legacy pack and an invalid pack; GR1 and GR2 tracks in
    /// nested folders, one invalid.
    fn collection(root: &Path) -> (PathBuf, PathBuf) {
        let (cars, tracks) = (root.join("cars"), root.join("tracks"));
        for dir in [&cars, &tracks.join("a/b"), &tracks.join("B")] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::copy(asset("cars/RR/ReverseRally.car"), cars.join("Cars.car")).unwrap();
        fs::copy(asset("cars/RR/ReverseRally.car"), cars.join("BTCC.car")).unwrap();
        fs::write(cars.join("Broken.car"), b"not a car pack").unwrap();
        fs::copy(asset("tracks/RR/kaward.trk"), tracks.join("c.trk")).unwrap();
        fs::copy(asset("tracks/RR/kaward.trk"), tracks.join("a/x.trk")).unwrap();
        fs::copy(asset("tracks/RR/Aragon.track"), tracks.join("a/b/y.track")).unwrap();
        fs::write(tracks.join("B/z.trk"), b"not a track").unwrap();
        (cars, tracks)
    }

    #[test]
    fn decoded_tracks_list_their_format_route_and_crews() {
        let scratch = Scratch::new();
        let (cars, tracks) = collection(&scratch.0);
        let value = listing(&cars, &tracks, None);
        let entry = |name: &str| {
            value["tracks"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["name"] == name)
                .unwrap()
                .clone()
        };
        let kaward = Track::decode(&fs::read(asset("tracks/RR/kaward.trk")).unwrap()).unwrap();
        let pargy = Track::decode(&fs::read(asset("tracks/RR/Aragon.track")).unwrap()).unwrap();
        for (name, track) in [("c", kaward), ("y", pargy)] {
            let entry = entry(name);
            assert_eq!(entry["gr2"], json!(track.gr2.is_some()));
            assert_eq!(entry["ai_route"], json!(true));
            assert_eq!(entry["pit_crews"], json!(!track.pits.is_empty()));
        }
        assert_eq!(entry("y")["gr2"], json!(true));
        // A file that does not decode has no facts to show.
        let broken = entry("z");
        assert!(broken["error"].is_string());
        assert!(broken.get("gr2").is_none() && broken.get("ai_route").is_none());
    }

    fn listing(cars: &Path, tracks: &Path, cache: Option<&Path>) -> Value {
        catalog_directories_cached(&[cars], &[tracks], None, None, cache)
    }

    fn column(value: &Value, kind: &str, field: &str) -> Vec<String> {
        value[kind]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e[field].as_str().unwrap().to_owned())
            .collect()
    }

    fn rewrite(cache: &Path, edit: impl FnOnce(&mut Value)) {
        let mut value: Value = serde_json::from_slice(&fs::read(cache).unwrap()).unwrap();
        edit(&mut value);
        fs::write(cache, serde_json::to_vec(&value).unwrap()).unwrap();
    }

    fn cached_keys(cache: &Path) -> Vec<String> {
        let value: Value = serde_json::from_slice(&fs::read(cache).unwrap()).unwrap();
        value["files"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect()
    }

    fn key(cache: &Path, path: &Path) -> String {
        let canonical = fs::canonicalize(path).unwrap();
        cached_keys(cache)
            .into_iter()
            .find(|k| Path::new(k) == canonical)
            .unwrap_or_else(|| panic!("{} is not cached", canonical.display()))
    }

    #[test]
    fn walk_lists_folders_depth_first_in_name_order() {
        let scratch = Scratch::new();
        let (cars, tracks) = collection(&scratch.0);
        let value = listing(&cars, &tracks, None);
        assert_eq!(column(&value, "tracks", "name"), ["c", "x", "y", "z"]);
        assert_eq!(
            value["groups"],
            json!(["a", &display_path(&Path::new("a").join("b")), "B", "Tracks"])
        );
        let packs = column(&value, "cars", "group");
        let first_legacy = packs.iter().position(|g| g == "Cars").unwrap();
        assert!(first_legacy > 0 && packs[..first_legacy].iter().all(|g| g == "BTCC"));
        let warnings = value["warnings"].as_array().unwrap();
        for file in ["Broken.car: ", "z.trk: "] {
            assert!(
                warnings
                    .iter()
                    .any(|w| w.as_str().unwrap().starts_with(file))
            );
        }
    }

    #[test]
    fn summaries_list_unchanged_files_without_reading_them() {
        let scratch = Scratch::new();
        let (cars, tracks) = collection(&scratch.0);
        let cache = scratch.0.join("data").join(CACHE_FILE);
        let full = listing(&cars, &tracks, None);
        assert!(
            full["cars"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["hd"] == true)
        );
        assert_eq!(listing(&cars, &tracks, Some(&cache)), full);
        let stored = fs::read(&cache).unwrap();
        assert_eq!(listing(&cars, &tracks, Some(&cache)), full);
        assert_eq!(
            fs::read(&cache).unwrap(),
            stored,
            "an unchanged listing rewrote"
        );

        // A summary the file does not match proves it was not read.
        let kaward = key(&cache, &tracks.join("c.trk"));
        rewrite(&cache, |v| {
            v["files"][&kaward]["summary"]["grid_slots"] = json!(99)
        });
        assert_eq!(
            listing(&cars, &tracks, Some(&cache))["tracks"][0]["grid_slots"],
            99
        );

        // A new modification time is a changed file.
        fs::File::options()
            .write(true)
            .open(tracks.join("c.trk"))
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000))
            .unwrap();
        assert_eq!(listing(&cars, &tracks, Some(&cache)), full);

        // So is a new size with the old time.
        let x = tracks.join("a/x.trk");
        let modified = fs::metadata(&x).unwrap().modified().unwrap();
        let mut bytes = fs::read(&x).unwrap();
        bytes.push(0);
        fs::write(&x, &bytes).unwrap();
        fs::File::options()
            .write(true)
            .open(&x)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        let x_key = key(&cache, &x);
        rewrite(&cache, |v| {
            v["files"][&x_key]["summary"]["grid_slots"] = json!(99)
        });
        assert_eq!(
            listing(&cars, &tracks, Some(&cache)),
            listing(&cars, &tracks, None)
        );

        // Removed and moved files are listed as they are now.
        fs::remove_file(tracks.join("B/z.trk")).unwrap();
        fs::rename(cars.join("Cars.car"), cars.join("Moved.car")).unwrap();
        let now = listing(&cars, &tracks, Some(&cache));
        assert_eq!(now, listing(&cars, &tracks, None));
        assert_eq!(column(&now, "tracks", "name"), ["c", "x", "y"]);
        let keys = cached_keys(&cache);
        assert!(
            keys.iter()
                .all(|k| !k.ends_with("z.trk") && !k.ends_with("Cars.car"))
        );
        assert!(keys.iter().any(|k| k.ends_with("Moved.car")));
    }

    #[test]
    fn summaries_of_other_collections_are_kept() {
        let scratch = Scratch::new();
        let (cars, tracks) = collection(&scratch.0);
        let (other_cars, other_tracks) = collection(&scratch.0.join("other"));
        let cache = scratch.0.join(CACHE_FILE);
        listing(&cars, &tracks, Some(&cache));
        listing(&other_cars, &other_tracks, Some(&cache));
        let first = key(&cache, &tracks.join("c.trk"));
        rewrite(&cache, |v| {
            v["files"][&first]["summary"]["grid_slots"] = json!(99)
        });
        // Listing only the other collection keeps the first one's summaries.
        listing(&other_cars, &other_tracks, Some(&cache));
        assert_eq!(
            listing(&cars, &tracks, Some(&cache))["tracks"][0]["grid_slots"],
            99
        );
    }

    #[test]
    fn summaries_from_another_build_or_unreadable_are_rebuilt() {
        let scratch = Scratch::new();
        let (cars, tracks) = collection(&scratch.0);
        let cache = scratch.0.join(CACHE_FILE);
        let full = listing(&cars, &tracks, None);
        listing(&cars, &tracks, Some(&cache));
        let kaward = key(&cache, &tracks.join("c.trk"));
        rewrite(&cache, |v| {
            v["identity"] = json!("another build");
            v["files"][&kaward]["summary"]["grid_slots"] = json!(99);
        });
        assert_eq!(listing(&cars, &tracks, Some(&cache)), full);
        let value: Value = serde_json::from_slice(&fs::read(&cache).unwrap()).unwrap();
        assert_eq!(value["identity"], crate::release::IDENTITY);
        fs::write(&cache, b"{ truncated").unwrap();
        assert_eq!(listing(&cars, &tracks, Some(&cache)), full);
        assert!(serde_json::from_slice::<Value>(&fs::read(&cache).unwrap()).is_ok());
        // A cache that cannot be stored still lists everything.
        let blocked = scratch.0.join("blocked");
        fs::write(&blocked, b"a file, not a folder").unwrap();
        assert_eq!(
            listing(&cars, &tracks, Some(&blocked.join("asset-catalog.json"))),
            full
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_file_that_cannot_be_opened_is_read_again_next_time() {
        use std::os::windows::fs::OpenOptionsExt;
        let scratch = Scratch::new();
        let (cars, tracks) = collection(&scratch.0);
        let cache = scratch.0.join(CACHE_FILE);
        let full = listing(&cars, &tracks, None);
        let locked = fs::File::options()
            .read(true)
            .share_mode(0)
            .open(tracks.join("c.trk"))
            .unwrap();
        assert!(listing(&cars, &tracks, Some(&cache))["tracks"][0]["error"].is_string());
        drop(locked);
        assert_eq!(listing(&cars, &tracks, Some(&cache)), full);
    }
}
