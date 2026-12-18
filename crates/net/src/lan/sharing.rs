//! Selected race files only, served from immutable memory on the transport worker.
use super::{Asset, Message, Packet, private::Progress};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub const CHUNK_BYTES: usize = 128 * 1024;
const TOTAL_BYTES: usize = 96 * 1024 * 1024;

#[derive(Clone, Copy)]
struct CacheLimits {
    bytes: u64,
    files: usize,
}
const CACHE_LIMITS: CacheLimits = CacheLimits {
    bytes: 256 * 1024 * 1024,
    files: 512,
};

pub fn limit(asset: &Asset) -> Result<usize> {
    ensure!(
        asset.name.len() <= 128
            && asset.sha256.len() == 64
            && asset.sha256.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid shared asset identity"
    );
    match asset.kind.as_str() {
        "tracks" => Ok(crate::assets::track::MAX_SIZE),
        "cars" | "car-packs" if !asset.reversed => Ok(crate::assets::car::MAX_PACK_BYTES),
        _ => anyhow::bail!("Only tracks and cars can be shared"),
    }
}

pub fn validate_manifest(assets: &[Asset]) -> Result<()> {
    ensure!(
        (2..=super::CAR_LIMIT + 1).contains(&assets.len()),
        "Invalid shared asset list"
    );
    ensure!(
        assets.iter().filter(|a| a.kind == "tracks").count() == 1,
        "Exactly one shared track required"
    );
    for (i, asset) in assets.iter().enumerate() {
        limit(asset)?;
        ensure!(
            !assets[..i].iter().any(|old| same(old, asset)),
            "Duplicate shared asset"
        );
    }
    Ok(())
}

fn same(a: &Asset, b: &Asset) -> bool {
    a.kind == b.kind && a.sha256 == b.sha256 && a.reversed == b.reversed
}

#[derive(Default)]
pub struct Catalog(Vec<(Asset, Arc<Vec<u8>>, String)>);
impl Catalog {
    /// Read and validate on a loading worker, never on the UI or physics thread.
    /// Cars from one pack share that file's bytes and count once in the budget.
    pub fn load(files: Vec<(Asset, PathBuf)>) -> Result<Arc<Self>> {
        ensure!(
            files.len() <= super::CAR_LIMIT + 1,
            "Too many shared assets"
        );
        let mut result = Self::default();
        let mut read: Vec<(PathBuf, Arc<Vec<u8>>, String)> = Vec::new();
        let mut total = 0;
        for (asset, path) in files {
            let (bytes, hash) = if let Some((_, bytes, hash)) =
                read.iter().find(|(p, ..)| *p == path)
            {
                ensure!(
                    bytes.len() <= limit(&asset)?,
                    "Shared asset exceeds file limit"
                );
                (bytes.clone(), hash.clone())
            } else {
                let bytes = Arc::new(crate::assets::records::read_bounded(&path, limit(&asset)?)?);
                let hash = crate::assets::sha256(&bytes);
                total += bytes.len();
                ensure!(total <= TOTAL_BYTES, "Shared catalogue exceeds byte budget");
                read.push((path, bytes.clone(), hash.clone()));
                (bytes, hash)
            };
            ensure!(
                super::matches_asset(&bytes, &asset)?,
                "Shared asset changed: {}",
                asset.name
            );
            result.0.push((asset, bytes, hash));
        }
        Ok(Arc::new(result))
    }
}

#[derive(Default)]
struct State {
    generation: u64,
    stopped: bool,
    catalog: Option<Arc<Catalog>>,
    request: Option<Packet>,
    outgoing: Option<Packet>,
    response: Option<Packet>,
    waiting: Option<(u64, u32)>,
    next_id: u64,
    served: usize,
    downloading: bool,
}

#[derive(Clone, Default)]
pub struct Endpoint(Arc<Mutex<State>>);
impl Endpoint {
    pub fn serve(&self, catalog: Arc<Catalog>) {
        let mut state = self.0.lock().unwrap();
        if state
            .catalog
            .as_ref()
            .is_none_or(|old| !Arc::ptr_eq(old, &catalog))
        {
            state.served = 0;
            state.catalog = Some(catalog);
        }
    }
    pub(crate) fn reset(&self, generation: u64) {
        let mut state = self.0.lock().unwrap();
        state.generation = generation;
        state.request = None;
        state.outgoing = None;
        state.response = None;
        state.waiting = None;
        state.served = 0;
    }
    pub(crate) fn stop(&self) {
        self.0.lock().unwrap().stopped = true;
    }
    pub(crate) fn lifetime(&self) -> Lifetime {
        Lifetime(self.clone())
    }
    /// Consume transfer traffic before it can enter the race input queue.
    pub(crate) fn receive(&self, packet: Packet) -> Result<Option<Packet>> {
        let mut state = self.0.lock().unwrap();
        match &packet.message {
            Message::AssetRequest { request, asset, .. } => {
                limit(asset)?;
                ensure!(
                    *request > 0 && state.request.is_none(),
                    "Overlapping asset requests"
                );
                state.request = Some(packet);
            }
            Message::AssetChunk {
                request, offset, ..
            } => {
                if state.waiting.is_none_or(|(id, _)| *request < id) && *request <= state.next_id {
                    return Ok(None);
                }
                ensure!(
                    state.waiting == Some((*request, *offset)) && state.response.is_none(),
                    "Unsolicited asset chunk"
                );
                state.response = Some(packet);
            }
            Message::AssetUnavailable { request } => {
                if state.waiting.is_none_or(|(id, _)| *request < id) && *request <= state.next_id {
                    return Ok(None);
                }
                ensure!(
                    state.waiting.is_some_and(|(id, _)| id == *request) && state.response.is_none(),
                    "Unsolicited asset rejection"
                );
                state.response = Some(packet);
            }
            _ => return Ok(Some(packet)),
        }
        Ok(None)
    }
    pub(crate) fn outgoing(&self, generation: u64) -> Result<Option<Packet>> {
        let mut state = self.0.lock().unwrap();
        if let Some(packet) = state.outgoing.take() {
            return Ok((packet.generation == generation).then_some(packet));
        }
        if state.catalog.is_none() {
            return Ok(None);
        }
        let Some(packet) = state.request.take() else {
            return Ok(None);
        };
        if packet.generation != generation {
            return Ok(None);
        }
        let Message::AssetRequest {
            request,
            asset,
            offset,
        } = packet.message
        else {
            unreachable!()
        };
        let mut reply = Packet::new(Message::AssetUnavailable { request });
        if let Some((_, bytes, hash)) = state
            .catalog
            .as_ref()
            .unwrap()
            .0
            .iter()
            .find(|(a, _, _)| same(a, &asset))
        {
            let start = offset as usize;
            ensure!(
                start < bytes.len() && start.is_multiple_of(CHUNK_BYTES),
                "Invalid asset offset"
            );
            let end = (start + CHUNK_BYTES).min(bytes.len());
            reply.message = Message::AssetChunk {
                request,
                offset,
                total: bytes.len() as u32,
                sha256: hash.clone(),
            };
            reply.image = bytes[start..end].to_vec();
            state.served += reply.image.len();
            ensure!(
                state.served <= TOTAL_BYTES,
                "Shared asset byte budget exceeded"
            );
        }
        reply.generation = generation;
        Ok(Some(reply))
    }
    pub fn client(&self, generation: u64) -> Client {
        Client {
            endpoint: self.clone(),
            generation,
        }
    }
}

#[derive(Clone)]
pub struct Client {
    endpoint: Endpoint,
    generation: u64,
}

pub(crate) struct Lifetime(Endpoint);
impl Drop for Lifetime {
    fn drop(&mut self) {
        self.0.stop();
    }
}
impl Client {
    /// One outstanding chunk, with a fixed file bound and a whole-download deadline.
    pub fn download(
        &self,
        asset: &Asset,
        directory: &Path,
        progress: &Progress,
    ) -> Result<PathBuf> {
        let max = limit(asset)?;
        loop {
            progress.check()?;
            let mut state = self.endpoint.0.lock().unwrap();
            ensure!(
                !state.stopped && state.generation == self.generation,
                "Asset connection closed or changed"
            );
            if !state.downloading {
                state.downloading = true;
                break;
            }
            drop(state);
            std::thread::sleep(Duration::from_millis(2));
        }
        let result = self.download_inner(asset, max, directory, progress);
        let mut state = self.endpoint.0.lock().unwrap();
        state.downloading = false;
        state.waiting = None;
        state.outgoing = None;
        state.response = None;
        result
    }
    fn download_inner(
        &self,
        asset: &Asset,
        max: usize,
        directory: &Path,
        progress: &Progress,
    ) -> Result<PathBuf> {
        let started = Instant::now();
        let mut bytes = Vec::new();
        let mut identity = None;
        loop {
            progress.check()?;
            let request = {
                let mut state = self.endpoint.0.lock().unwrap();
                ensure!(
                    !state.stopped && state.generation == self.generation,
                    "Asset connection closed or changed"
                );
                state.next_id = state
                    .next_id
                    .checked_add(1)
                    .context("Asset request IDs exhausted")?;
                let id = state.next_id;
                let offset = bytes.len() as u32;
                state.waiting = Some((id, offset));
                state.outgoing = Some(Packet {
                    generation: self.generation,
                    message: Message::AssetRequest {
                        request: id,
                        asset: asset.clone(),
                        offset,
                    },
                    image: Vec::new(),
                });
                id
            };
            let packet = loop {
                progress.check()?;
                ensure!(
                    started.elapsed() < Duration::from_secs(90),
                    "Asset download timed out: {}",
                    asset.name
                );
                let mut state = self.endpoint.0.lock().unwrap();
                ensure!(
                    !state.stopped && state.generation == self.generation,
                    "Asset connection closed or changed"
                );
                if let Some(packet) = state.response.take() {
                    state.waiting = None;
                    break packet;
                }
                drop(state);
                std::thread::sleep(Duration::from_millis(2));
            };
            let Message::AssetChunk {
                request: id,
                offset,
                total,
                sha256,
            } = packet.message
            else {
                anyhow::bail!("Host cannot share asset: {}", asset.name);
            };
            ensure!(
                id == request && offset as usize == bytes.len(),
                "Out-of-order asset chunk"
            );
            let total = total as usize;
            ensure!(
                total > 0 && total <= max && sha256.len() == 64,
                "Invalid asset download size/hash"
            );
            let next = (bytes.len() + CHUNK_BYTES).min(total);
            ensure!(
                next > bytes.len() && packet.image.len() == next - bytes.len(),
                "Invalid asset chunk size"
            );
            if let Some(old) = &identity {
                ensure!(
                    old == &(total, sha256.clone()),
                    "Shared asset changed during download"
                );
            } else {
                check_cache_space(directory, asset, total as u64, CACHE_LIMITS)?;
                identity = Some((total, sha256.clone()));
            }
            bytes.extend_from_slice(&packet.image);
            if bytes.len() == total {
                ensure!(
                    crate::assets::sha256(&bytes) == sha256,
                    "Downloaded asset checksum mismatch"
                );
                progress.check()?;
                return publish(asset, &bytes, directory);
            }
        }
    }
}

fn publish(asset: &Asset, bytes: &[u8], directory: &Path) -> Result<PathBuf> {
    publish_with_limits(asset, bytes, directory, CACHE_LIMITS)
}

fn cache_path(directory: &Path, asset: &Asset) -> PathBuf {
    // Neither the host's label nor any supplied path becomes a local path.
    directory
        .join("assets")
        .join(if asset.kind == "car-packs" {
            "cars"
        } else {
            &asset.kind
        })
        .join("[Multiplayer]")
}

fn asset_path(directory: &Path, asset: &Asset) -> PathBuf {
    let suffix = if asset.kind == "tracks" { "trk" } else { "car" };
    cache_path(directory, asset).join(format!(
        "{}-{}.{}",
        asset.sha256,
        u8::from(asset.reversed),
        suffix
    ))
}

/// Count every entry, including abandoned stages and unrelated files. Never follow links.
/// The early scan is advisory; publication repeats it under a cross-process lock.
fn check_cache_space(
    directory: &Path,
    asset: &Asset,
    incoming: u64,
    limits: CacheLimits,
) -> Result<()> {
    let mut files = 0usize;
    let mut bytes = 0u64;
    let full = "Multiplayer asset cache limit reached; remove unused files from assets/cars/[Multiplayer] or assets/tracks/[Multiplayer] and retry";
    for kind in ["tracks", "cars"] {
        let path = directory.join("assets").join(kind).join("[Multiplayer]");
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            metadata => ensure!(
                metadata?.file_type().is_dir(),
                "Multiplayer cache must be a regular directory: {}",
                path.display()
            ),
        }
        for entry in fs::read_dir(&path)? {
            let entry = entry?;
            let metadata = fs::symlink_metadata(entry.path())?;
            ensure!(
                metadata.file_type().is_file(),
                "Unexpected non-file in multiplayer cache: {}",
                entry.path().display()
            );
            files += 1;
            bytes = bytes
                .checked_add(metadata.len())
                .context("Multiplayer cache size overflow")?;
            ensure!(files <= limits.files && bytes <= limits.bytes, "{full}");
        }
    }
    if !asset_path(directory, asset).try_exists()? {
        ensure!(
            files < limits.files && incoming <= limits.bytes.saturating_sub(bytes),
            "{full}"
        );
    }
    Ok(())
}

fn lock_cache(directory: &Path) -> Result<fs::File> {
    let directory = directory.join("assets");
    fs::create_dir_all(&directory)?;
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(directory.join(".multiplayer-cache.lock"))?;
    file.try_lock()
        .context("Multiplayer asset cache is busy in another game instance; retry shortly")?;
    Ok(file)
}

fn publish_with_limits(
    asset: &Asset,
    bytes: &[u8],
    directory: &Path,
    limits: CacheLimits,
) -> Result<PathBuf> {
    ensure!(
        super::matches_asset(bytes, asset)?,
        "Downloaded asset content mismatch"
    );
    let _lock = lock_cache(directory)?;
    check_cache_space(directory, asset, bytes.len() as u64, limits)?;
    let path = asset_path(directory, asset);
    // Reusing a complete existing entry consumes no additional quota or staging space.
    if path.try_exists()? {
        let existing = crate::assets::records::read_bounded(&path, limit(asset)?)?;
        ensure!(
            super::matches_asset(&existing, asset)?,
            "Cached multiplayer asset is incompatible: {}",
            path.display()
        );
        return Ok(path);
    }
    let directory = cache_path(directory, asset);
    fs::create_dir_all(&directory)?;
    let staged = directory.join(format!(".{}.part", crate::profiles::new_id()));
    let result = (|| -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staged)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        match crate::file_publish::create(&staged, &path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                let existing = crate::assets::records::read_bounded(&path, limit(asset)?)?;
                ensure!(
                    super::matches_asset(&existing, asset)?,
                    "Cached multiplayer asset is incompatible: {}",
                    path.display()
                );
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    })();
    // Hard-link publication leaves the stage behind; the publication result is returned.
    let _ = fs::remove_file(staged);
    result?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lan::transport::{Connection, Peer};
    use std::net::{TcpListener, TcpStream};

    fn fixture(track: bool, reversed: bool) -> (Asset, PathBuf, Vec<u8>) {
        fixture_at(
            if track {
                "assets/tracks/RR/kaward.trk"
            } else {
                "assets/cars/RR/Aeon Cars.car"
            },
            reversed,
        )
    }
    fn fixture_at(relative: &str, reversed: bool) -> (Asset, PathBuf, Vec<u8>) {
        let track = !relative.ends_with(".car");
        let path = Path::new(env!("GAME_ROOT")).join(relative);
        let bytes = fs::read(&path).unwrap();
        let sha256 = if track {
            let mut decoded = crate::assets::track::Track::decode(&bytes).unwrap();
            if reversed {
                decoded.reverse().unwrap();
            }
            decoded.course_sha256()
        } else {
            crate::assets::sha256(
                &crate::assets::car::decode_pack(&bytes).unwrap()[0]
                    .definition
                    .raw,
            )
        };
        (
            Asset {
                kind: if track { "tracks" } else { "cars" }.into(),
                name: "../../untrusted-name".into(),
                sha256,
                reversed,
            },
            path,
            bytes,
        )
    }
    fn temp() -> PathBuf {
        let path = std::env::temp_dir().join(crate::profiles::new_id());
        fs::create_dir(&path).unwrap();
        path
    }
    fn pair() -> (Connection, Connection) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        (
            Connection::new(listener.accept().unwrap().0, Peer::Client).unwrap(),
            Connection::new(stream, Peer::Host).unwrap(),
        )
    }

    #[test]
    fn tcp_downloads_whole_track_and_car_without_overwriting_and_reuses_cache() {
        let directory = temp();
        let (host, guest) = pair();
        let track = fixture(true, true);
        // GR2 content keeps the cache's `.trk` name; loading reads the content.
        let gr2 = fixture_at("assets/tracks/RR/Sokol.track", false);
        let car = fixture(false, false);
        host.assets.serve(
            Catalog::load(vec![
                (track.0.clone(), track.1),
                (gr2.0.clone(), gr2.1),
                (car.0.clone(), car.1),
            ])
            .unwrap(),
        );
        let client = guest.assets.client(0);
        for (asset, bytes) in [(track.0, track.2), (gr2.0, gr2.2), (car.0, car.2)] {
            let path = client
                .download(&asset, &directory, &Progress::default())
                .unwrap();
            assert!(
                path.starts_with(
                    directory
                        .join("assets")
                        .join(&asset.kind)
                        .join("[Multiplayer]")
                )
            );
            assert_eq!(fs::read(&path).unwrap(), bytes);
            if asset.kind == "tracks" {
                let cached = crate::assets::track::Track::decode(&fs::read(&path).unwrap());
                assert_eq!(cached.unwrap().gr2.is_some(), bytes.starts_with(b"GR2TRK"));
            }
            assert_eq!(
                client
                    .download(&asset, &directory, &Progress::default())
                    .unwrap(),
                path
            );
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
        drop(guest);
        drop(host);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn missing_unselected_and_non_simulation_assets_cannot_be_requested() {
        let directory = temp();
        let (host, guest) = pair();
        let (mut asset, path, _) = fixture(false, false);
        host.assets
            .serve(Catalog::load(vec![(asset.clone(), path)]).unwrap());
        asset.sha256 = "f".repeat(64);
        let error = guest
            .assets
            .client(0)
            .download(&asset, &directory, &Progress::default())
            .unwrap_err();
        assert!(error.to_string().contains("Host cannot share"));
        assert!(fs::read_dir(&directory).unwrap().next().is_none());
        for kind in ["sounds", "palettes", "../tracks"] {
            asset.kind = kind.into();
            assert!(limit(&asset).is_err());
        }
        drop(guest);
        drop(host);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn cache_conflicts_and_source_changes_are_rejected_without_mutating_files() {
        let directory = temp();
        let (asset, _, bytes) = fixture(false, false);
        let path = publish(&asset, &bytes, &directory).unwrap();
        fs::write(&path, b"unrelated work").unwrap();
        assert!(publish(&asset, &bytes, &directory).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"unrelated work");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        let source = directory.join("source.car");
        fs::write(&source, b"changed source").unwrap();
        assert!(Catalog::load(vec![(asset, source)]).is_err());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn cancellation_late_responses_disconnect_and_generation_changes_are_bounded() {
        let directory = temp();
        let (asset, _, _) = fixture(false, false);
        for action in 0..3 {
            let endpoint = Endpoint::default();
            let client = endpoint.client(0);
            let expected = asset.clone();
            let output = directory.clone();
            let progress = Progress::default();
            let worker_progress = progress.clone();
            let download =
                std::thread::spawn(move || client.download(&expected, &output, &worker_progress));
            let started = Instant::now();
            while endpoint.outgoing(0).unwrap().is_none() {
                assert!(started.elapsed() < Duration::from_secs(5));
                std::thread::yield_now();
            }
            match action {
                0 => progress.cancel(),
                1 => endpoint.stop(),
                2 => endpoint.reset(1),
                _ => unreachable!(),
            }
            assert!(download.join().unwrap().is_err());
        }
        let endpoint = Endpoint::default();
        {
            let mut state = endpoint.0.lock().unwrap();
            state.next_id = 2;
            state.waiting = Some((2, 0));
        }
        assert!(
            endpoint
                .receive(Packet::new(Message::AssetUnavailable { request: 1 }))
                .unwrap()
                .is_none()
        );
        assert!(endpoint.0.lock().unwrap().response.is_none());
        assert!(
            endpoint
                .receive(Packet::new(Message::AssetUnavailable { request: 3 }))
                .is_err()
        );
        endpoint.reset(1);
        assert!(
            endpoint
                .client(0)
                .download(&asset, &directory, &Progress::default())
                .is_err()
        );
        endpoint.stop();
        assert!(
            endpoint
                .client(1)
                .download(&asset, &directory, &Progress::default())
                .is_err()
        );
        assert!(fs::read_dir(&directory).unwrap().next().is_none());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn transfer_rejects_bad_offsets_overlap_and_exhausted_byte_budget() {
        let endpoint = Endpoint::default();
        let (asset, path, _) = fixture(false, false);
        endpoint.serve(Catalog::load(vec![(asset.clone(), path)]).unwrap());
        let request = |id, offset| {
            Packet::new(Message::AssetRequest {
                request: id,
                asset: asset.clone(),
                offset,
            })
        };
        endpoint.receive(request(1, 1)).unwrap();
        assert!(endpoint.receive(request(2, 0)).is_err());
        assert!(endpoint.outgoing(0).is_err());
        endpoint.0.lock().unwrap().served = TOTAL_BYTES;
        endpoint.receive(request(3, 0)).unwrap();
        assert!(endpoint.outgoing(0).is_err());
    }

    #[test]
    fn download_rejects_corruption_content_mismatch_and_invalid_chunk_lengths() {
        for failure in 0..6 {
            let directory = temp();
            let endpoint = Endpoint::default();
            let (asset, _, bytes) = fixture(false, false);
            let worker = endpoint.client(0);
            let output = directory.clone();
            let expected = asset.clone();
            let download = std::thread::spawn(move || {
                worker.download(&expected, &output, &Progress::default())
            });
            let started = Instant::now();
            let request = loop {
                assert!(started.elapsed() < Duration::from_secs(5));
                if let Some(packet) = endpoint.outgoing(0).unwrap() {
                    break packet;
                }
                std::thread::yield_now();
            };
            let Message::AssetRequest { request, .. } = request.message else {
                panic!()
            };
            let mut reply = Packet {
                generation: 0,
                message: Message::AssetChunk {
                    request,
                    offset: 0,
                    total: bytes.len() as u32,
                    sha256: crate::assets::sha256(&bytes),
                },
                image: bytes,
            };
            if let Message::AssetChunk { total, sha256, .. } = &mut reply.message {
                match failure {
                    0 => reply.image[8] ^= 1,
                    1 => {
                        reply.image[8] ^= 1;
                        *sha256 = crate::assets::sha256(&reply.image);
                    }
                    2 => *total = (crate::assets::car::MAX_PACK_BYTES + 1) as u32,
                    3 => *total = 0,
                    4 => reply.image.clear(),
                    5 => *sha256 = "f".repeat(64),
                    _ => unreachable!(),
                }
            }
            endpoint.receive(reply).unwrap();
            assert!(download.join().unwrap().is_err());
            assert!(fs::read_dir(&directory).unwrap().next().is_none());
            fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn manifests_require_one_track_and_unique_cars_with_valid_identities() {
        let track = fixture(true, false).0;
        let car = fixture(false, false).0;
        assert!(validate_manifest(&[track.clone(), car.clone()]).is_ok());
        assert!(validate_manifest(&[track.clone(), car.clone(), car.clone()]).is_err());
        assert!(validate_manifest(&[car.clone(), car.clone()]).is_err());
        let mut reverse_car = car.clone();
        reverse_car.reversed = true;
        assert!(validate_manifest(&[track.clone(), reverse_car]).is_err());
        let mut bad = car;
        bad.sha256 = "../not-a-content-hash".into();
        assert!(validate_manifest(&[track, bad]).is_err());
    }

    fn rejected_download(asset: Asset, bytes: Vec<u8>) -> String {
        let directory = temp();
        let endpoint = Endpoint::default();
        let client = endpoint.client(0);
        let output = directory.clone();
        let download =
            std::thread::spawn(move || client.download(&asset, &output, &Progress::default()));
        let started = Instant::now();
        let packet = loop {
            assert!(started.elapsed() < Duration::from_secs(5));
            if let Some(packet) = endpoint.outgoing(0).unwrap() {
                break packet;
            }
            std::thread::yield_now();
        };
        let Message::AssetRequest { request, .. } = packet.message else {
            panic!()
        };
        assert!(bytes.len() <= CHUNK_BYTES);
        endpoint
            .receive(Packet {
                generation: 0,
                message: Message::AssetChunk {
                    request,
                    offset: 0,
                    total: bytes.len() as u32,
                    sha256: crate::assets::sha256(&bytes),
                },
                image: bytes,
            })
            .unwrap();
        let error = format!("{:#}", download.join().unwrap().unwrap_err());
        assert!(
            fs::read_dir(&directory).unwrap().next().is_none(),
            "Rejected content must create no cache files"
        );
        fs::remove_dir_all(directory).unwrap();
        error
    }

    #[test]
    fn matching_host_hashes_cannot_admit_invalid_selected_or_unused_cars_or_hd() {
        for failure in 0..5 {
            let (mut asset, _, mut bytes) = fixture(false, false);
            let expected_error = match failure {
                0 => {
                    bytes[8 + 0xbc] = 31;
                    "Invalid mesh counts"
                }
                1 => {
                    bytes[8 + 0xb0..8 + 0xb4].copy_from_slice(&0f32.to_le_bytes());
                    "Positive mass required"
                }
                2 => {
                    bytes[8 + 0x10..8 + 0x14].copy_from_slice(&0f32.to_le_bytes());
                    "Positive dimensions required"
                }
                3 => {
                    bytes[8 + 1344 + 0xbc] = 31;
                    "Invalid mesh counts"
                }
                4 => {
                    let count = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
                    bytes.truncate(8 + 1344 * count);
                    bytes.extend_from_slice(crate::assets::car_hd::MAGIC);
                    "Invalid shared car HD extension"
                }
                _ => unreachable!(),
            };
            // The attacker also supplies the hash for its malformed car definition.
            asset.sha256 = crate::assets::sha256(&bytes[8..8 + 1344]);
            assert!(crate::assets::car::decode_pack(&bytes).is_ok());
            let error = rejected_download(asset, bytes);
            assert!(error.contains(expected_error), "{error}");
        }
    }

    #[test]
    fn car_pack_titles_are_preserved_but_cannot_be_selected_for_driving() {
        let (asset, _, mut bytes) = fixture(false, false);
        let count = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        // Community packs use an inert first record as a title. Reproduce its
        // zero dimensions/mass, single wheel radius and hidden head.
        let mut title = [0u8; 1344];
        title[..7].copy_from_slice(b"F1 2020");
        title[0x1c..0x20].copy_from_slice(&1f32.to_le_bytes());
        title[0xc0] = 1;
        bytes.splice(8..8, title);
        bytes[4..8].copy_from_slice(&(count + 1).to_le_bytes());
        let pack = crate::assets::car::decode_pack(&bytes).unwrap();
        assert!(pack[0].validate_handling().is_err());
        assert!(crate::lan::matches_asset(&bytes, &asset).unwrap());

        let whole_pack = Asset {
            kind: "car-packs".into(),
            name: "F1 2020".into(),
            sha256: crate::assets::sha256(&bytes),
            reversed: false,
        };
        assert!(crate::lan::matches_asset(&bytes, &whole_pack).unwrap());
        let mut different_title = bytes.clone();
        different_title[8] = b'X';
        assert!(crate::lan::matches_asset(&different_title, &asset).unwrap());
        assert!(!crate::lan::matches_asset(&different_title, &whole_pack).unwrap());

        let directory = temp();
        let source = directory.join("source.car");
        fs::write(&source, &bytes).unwrap();
        let (host, guest) = pair();
        host.assets
            .serve(Catalog::load(vec![(asset.clone(), source)]).unwrap());
        let cached = guest
            .assets
            .client(0)
            .download(&asset, &directory, &Progress::default())
            .unwrap();
        assert_eq!(fs::read(cached).unwrap(), bytes);
        drop(guest);
        drop(host);
        fs::remove_dir_all(directory).unwrap();

        let mut selected_title = asset.clone();
        selected_title.sha256 = crate::assets::sha256(&title);
        assert!(
            rejected_download(selected_title, bytes.clone()).contains("Positive mass required")
        );
        // Non-drivable entries still cannot hide malformed mesh data or NaNs.
        bytes[8 + 0xbc] = 31;
        assert!(rejected_download(asset.clone(), bytes.clone()).contains("Invalid mesh counts"));
        bytes[8 + 0xbc] = 0;
        bytes[8 + 0xb0..8 + 0xb4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(rejected_download(asset, bytes).contains("Nonfinite car parameter"));
    }

    #[test]
    fn matching_host_hash_does_not_admit_an_invalid_track_grid() {
        let (mut asset, _, mut bytes) = fixture(true, false);
        let track = crate::assets::track::Track::decode(&bytes).unwrap();
        let offset = if track.version >= 0x105 { 16 } else { 14 };
        let (count, width) = if track.version == 0x102 {
            (
                u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap()) as usize,
                2,
            )
        } else {
            (
                u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize,
                4,
            )
        };
        let first_object = offset + width + count * 2 + 2 + 4096 + 2;
        bytes[first_object + 2..first_object + 4].copy_from_slice(&1025u16.to_le_bytes());
        asset.sha256 = crate::assets::track::Track::decode(&bytes)
            .unwrap()
            .course_sha256();
        assert!(rejected_download(asset, bytes).contains("Grid outside authored world"));
    }

    fn renamed_car() -> (Asset, Vec<u8>) {
        let (mut asset, _, mut bytes) = fixture(false, false);
        bytes[8] ^= 1;
        asset.sha256 = crate::assets::sha256(&bytes[8..8 + 1344]);
        (asset, bytes)
    }

    #[test]
    fn cache_quota_combines_tracks_and_cars_and_allows_reuse_at_the_exact_limit() {
        let directory = temp();
        let (car, _, car_bytes) = fixture(false, false);
        let (track, _, track_bytes) = fixture(true, false);
        let limits = CacheLimits {
            bytes: (car_bytes.len() + track_bytes.len()) as u64,
            files: 2,
        };
        let car_path = publish_with_limits(&car, &car_bytes, &directory, limits).unwrap();
        let track_path = publish_with_limits(&track, &track_bytes, &directory, limits).unwrap();
        let (another, another_bytes) = renamed_car();
        assert!(
            publish_with_limits(&another, &another_bytes, &directory, limits)
                .unwrap_err()
                .to_string()
                .contains("cache limit reached")
        );
        assert_eq!(
            publish_with_limits(&car, &car_bytes, &directory, limits).unwrap(),
            car_path
        );
        assert_eq!(fs::read(&car_path).unwrap(), car_bytes);
        assert_eq!(fs::read(&track_path).unwrap(), track_bytes);
        assert_eq!(fs::read_dir(car_path.parent().unwrap()).unwrap().count(), 1);
        assert_eq!(
            fs::read_dir(track_path.parent().unwrap()).unwrap().count(),
            1
        );
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn cache_counts_abandoned_and_unrecognized_files_and_enforces_bytes_separately() {
        let directory = temp();
        let (car, _, bytes) = fixture(false, false);
        let path = cache_path(&directory, &car);
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("leftover.part"), [0; 7]).unwrap();
        fs::write(path.join("unrelated.bin"), [0; 9]).unwrap();
        let by_count = CacheLimits {
            bytes: u64::MAX,
            files: 2,
        };
        assert!(publish_with_limits(&car, &bytes, &directory, by_count).is_err());
        let by_bytes = CacheLimits {
            bytes: bytes.len() as u64 + 15,
            files: 100,
        };
        assert!(publish_with_limits(&car, &bytes, &directory, by_bytes).is_err());
        let exact = CacheLimits {
            bytes: bytes.len() as u64 + 16,
            files: 3,
        };
        publish_with_limits(&car, &bytes, &directory, exact).unwrap();
        assert_eq!(fs::read(path.join("leftover.part")).unwrap(), [0; 7]);
        assert_eq!(fs::read(path.join("unrelated.bin")).unwrap(), [0; 9]);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn independent_cache_writers_share_the_lock_and_cannot_race_past_quota() {
        let directory = temp();
        let (car, _, bytes) = fixture(false, false);
        let limits = CacheLimits {
            bytes: bytes.len() as u64,
            files: 1,
        };
        let lock = lock_cache(&directory).unwrap();
        assert!(
            publish_with_limits(&car, &bytes, &directory, limits)
                .unwrap_err()
                .to_string()
                .contains("cache is busy")
        );
        drop(lock);
        let barrier = Arc::new(std::sync::Barrier::new(3));
        let writers = [(car, bytes), renamed_car()].map(|(asset, bytes)| {
            let barrier = barrier.clone();
            let directory = directory.clone();
            std::thread::spawn(move || {
                barrier.wait();
                publish_with_limits(&asset, &bytes, &directory, limits)
            })
        });
        barrier.wait();
        let results = writers.map(|writer| writer.join().unwrap());
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        let cached = directory.join("assets/cars/[Multiplayer]");
        assert_eq!(fs::read_dir(cached).unwrap().count(), 1);
        fs::remove_dir_all(directory).unwrap();
    }
}
