//! Download a verified release and unpack it into `.update/staging`.
use super::{DOWNLOAD, Manifest, STAGING, feed::Release, valid_path};
use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

/// Shared with the menu: bytes received so far, and a cancel request.
#[derive(Clone, Default)]
pub struct Progress {
    pub received: Arc<AtomicU64>,
    pub cancel: Arc<AtomicBool>,
}

impl Progress {
    fn check(&self) -> Result<()> {
        ensure!(!self.cancel.load(Ordering::Relaxed), Cancelled);
        Ok(())
    }
}

/// The tester cancelled; not an error worth reporting.
#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Update cancelled")
    }
}

impl std::error::Error for Cancelled {}

/// Stream the package, checking its size and SHA-256 against the signed feed.
pub fn download(release: &Release, directory: &Path, progress: &Progress) -> Result<PathBuf> {
    fs::create_dir_all(directory)?;
    let target = directory.join(format!("{}.zip", release.folder()));
    let partial = target.with_extension("zip.part");
    // Clear an interrupted download; `create_new` below reports one that remains.
    let _ = fs::remove_file(&partial);
    let result = (|| -> Result<()> {
        // Bounded so a stalled connection cannot hold the update lock forever.
        let mut response = super::agent(&release.url, Some(std::time::Duration::from_secs(3600)))
            .get(&release.url)
            .call()
            .with_context(|| format!("Download {}", release.url))?;
        let mut reader = response
            .body_mut()
            .with_config()
            .limit(release.bytes + 1)
            .reader();
        let mut file = fs::File::create_new(&partial)
            .with_context(|| format!("Create {}", partial.display()))?;
        let mut hash = Sha256::new();
        let mut buffer = vec![0; 256 * 1024];
        let mut received = 0u64;
        loop {
            progress.check()?;
            let count = reader.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            received += count as u64;
            ensure!(
                received <= release.bytes,
                "The download is larger than the signed size"
            );
            hash.update(&buffer[..count]);
            file.write_all(&buffer[..count])?;
            progress.received.store(received, Ordering::Relaxed);
        }
        ensure!(received == release.bytes, "The download ended early");
        ensure!(
            format!("{:x}", hash.finalize()) == release.sha256,
            "The download does not match the signed checksum"
        );
        file.sync_all()?;
        Ok(())
    })();
    if let Err(error) = result {
        // Best-effort cleanup; the download error is returned.
        let _ = fs::remove_file(&partial);
        return Err(error);
    }
    crate::file_publish::replace(&partial, &target)?;
    Ok(target)
}

/// Unpack only the files the package's manifest lists, checking each one.
pub fn unpack(
    archive: &Path,
    release: &Release,
    staging: &Path,
    progress: &Progress,
) -> Result<Manifest> {
    match fs::remove_dir_all(staging) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
        _ => (),
    }
    fs::create_dir_all(staging)?;
    let mut zip =
        zip::ZipArchive::new(fs::File::open(archive)?).context("Read the update package")?;
    let top = format!("{}/", release.folder());
    let manifest = {
        let mut entry = zip
            .by_name(&format!("{top}package.json"))
            .context("The update package has no package.json")?;
        ensure!(
            entry.size() <= Manifest::MAX_BYTES as u64,
            "package.json is too large"
        );
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        fs::write(staging.join("package.json"), &bytes)?;
        Manifest::parse(&bytes)?
    };
    let mut unpacked = std::collections::BTreeSet::new();
    for index in 0..zip.len() {
        progress.check()?;
        let mut entry = zip.by_index(index)?;
        let name = entry.name()?.into_owned();
        let relative = name
            .strip_prefix(&top)
            .with_context(|| format!("Unexpected {name} outside {top}"))?;
        if relative.is_empty() || relative == "package.json" {
            continue;
        }
        if entry.is_dir() {
            let directory = relative.trim_end_matches('/');
            ensure!(
                valid_path(directory),
                "Invalid folder {name} in the update package"
            );
            fs::create_dir_all(staging.join(directory))?;
            continue;
        }
        ensure!(
            !entry.is_symlink(),
            "The update package contains a link: {name}"
        );
        let expected = manifest
            .files
            .get(relative)
            .with_context(|| format!("{name} is not in the package manifest"))?;
        ensure!(unpacked.insert(relative.to_owned()), "Repeated {name}");
        let target = staging.join(relative);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = fs::File::create_new(&target)?;
        let mut hash = Sha256::new();
        let mut buffer = vec![0; 256 * 1024];
        let mut written = 0u64;
        let mut limited = (&mut entry).take(expected.bytes + 1);
        loop {
            let count = limited.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            written += count as u64;
            ensure!(
                written <= expected.bytes,
                "{name} is larger than its manifest entry"
            );
            hash.update(&buffer[..count]);
            file.write_all(&buffer[..count])?;
        }
        ensure!(
            written == expected.bytes && format!("{:x}", hash.finalize()) == expected.sha256,
            "{name} does not match the package manifest"
        );
        file.sync_all()?;
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&target, fs::Permissions::from_mode(mode & 0o755))?;
        }
    }
    for path in manifest.files.keys() {
        ensure!(
            unpacked.contains(path),
            "The update package is missing {path}"
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            staging.join(&manifest.executable),
            fs::Permissions::from_mode(0o755),
        )?;
    }
    Ok(manifest)
}

/// The staged game must start and identify itself as the signed release.
pub fn check_executable(staging: &Path, manifest: &Manifest, release: &Release) -> Result<()> {
    let executable = staging.join(&manifest.executable);
    let mut command = std::process::Command::new(&executable);
    command.arg("--version").stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command
        .output()
        .with_context(|| format!("Start the new version {}", executable.display()))?;
    let printed = String::from_utf8_lossy(&output.stdout);
    let expected = format!("reverserally-game {}", release.build());
    if !output.status.success() || printed.trim() != expected {
        bail!(
            "The new version did not start as {expected}: {}{}",
            printed.trim(),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}

/// Download, verify, unpack and check a release, ready to swap.
pub fn prepare(root: &Path, release: &Release, progress: &Progress) -> Result<()> {
    let _lock = super::lock(root)?;
    let directory = root.join(super::DIRECTORY);
    let archive = download(release, &directory.join(DOWNLOAD), progress)?;
    let staging = directory.join(STAGING);
    let manifest = unpack(&archive, release, &staging, progress)?;
    check_executable(&staging, &manifest, release)?;
    fs::remove_file(archive)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeMap, net::TcpListener};

    /// Serve fixed responses over loopback HTTP: a body, or a redirect.
    fn serve(routes: Vec<(&'static str, Result<Vec<u8>, &'static str>)>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let routes: BTreeMap<_, _> = routes.into_iter().collect();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut request = Vec::new();
                let mut byte = [0];
                while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap() == 1 {
                    request.push(byte[0]);
                }
                let request = String::from_utf8(request).unwrap();
                let path = request.split(' ').nth(1).unwrap_or("/").to_owned();
                let response = match routes.get(path.as_str()) {
                    Some(Ok(body)) => {
                        let mut response = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        )
                        .into_bytes();
                        response.extend(body);
                        response
                    }
                    Some(Err(location)) => format!(
                        "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    )
                    .into_bytes(),
                    None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        .to_vec(),
                };
                let _ = stream.write_all(&response);
            }
        });
        format!("http://{address}")
    }

    fn release(url: String, bytes: &[u8]) -> Release {
        Release {
            schema: 1,
            platform: "linux-x64".into(),
            version: "0.5.0".into(),
            commit: "0123456789abcdef0123456789abcdef01234567".into(),
            url,
            bytes: bytes.len() as u64,
            sha256: crate::assets::sha256(bytes),
            notes: String::new(),
        }
    }

    fn scratch() -> PathBuf {
        std::env::temp_dir().join(format!("rr-stage-{}", crate::profiles::new_id()))
    }

    #[test]
    fn downloads_follow_redirects_and_must_match_the_signed_size_and_checksum() {
        let payload = b"package bytes".to_vec();
        let server = serve(vec![
            ("/moved.zip", Err("/package.zip")),
            ("/package.zip", Ok(payload.clone())),
            ("/longer.zip", Ok(b"package bytes and more".to_vec())),
        ]);
        let directory = scratch();
        let progress = Progress::default();
        let file = download(
            &release(format!("{server}/moved.zip"), &payload),
            &directory,
            &progress,
        )
        .unwrap();
        assert_eq!(fs::read(&file).unwrap(), payload);
        assert_eq!(
            progress.received.load(Ordering::Relaxed),
            payload.len() as u64
        );
        fs::remove_file(&file).unwrap();

        let mut wrong = release(format!("{server}/package.zip"), &payload);
        wrong.sha256 = crate::assets::sha256(b"other");
        assert!(
            format!("{:#}", download(&wrong, &directory, &progress).unwrap_err())
                .contains("checksum")
        );
        let longer = release(format!("{server}/longer.zip"), &payload);
        assert!(download(&longer, &directory, &progress).is_err());
        let missing = release(format!("{server}/missing.zip"), &payload);
        assert!(download(&missing, &directory, &progress).is_err());
        let cancelled = Progress::default();
        cancelled.cancel.store(true, Ordering::Relaxed);
        let error = download(
            &release(format!("{server}/package.zip"), &payload),
            &directory,
            &cancelled,
        )
        .unwrap_err();
        assert!(error.is::<Cancelled>());
        // Nothing partial is left behind.
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 0);
        fs::remove_dir_all(directory).unwrap();
    }

    /// A release ZIP as the builder archives it: one top folder.
    fn archive(path: &Path, entries: &[(&str, Option<&[u8]>)]) {
        let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
            .unix_permissions(0o644);
        for (name, bytes) in entries {
            match bytes {
                Some(bytes) => {
                    zip.start_file(*name, options).unwrap();
                    zip.write_all(bytes).unwrap();
                }
                None => zip.add_directory(*name, options).unwrap(),
            }
        }
        zip.finish().unwrap();
    }

    fn manifest(files: &[(&str, &[u8])]) -> Vec<u8> {
        let listed: BTreeMap<_, _> = files
            .iter()
            .map(|(path, bytes)| {
                (*path, serde_json::json!({"bytes": bytes.len(), "sha256": crate::assets::sha256(bytes)}))
            })
            .collect();
        serde_json::to_vec(
            &serde_json::json!({"schema": 3, "executable": "reverserally", "files": listed}),
        )
        .unwrap()
    }

    #[test]
    fn unpacking_accepts_exactly_the_listed_files_with_matching_contents() {
        let directory = scratch();
        fs::create_dir_all(&directory).unwrap();
        let files: [(&str, &[u8]); 2] =
            [("reverserally", b"game"), ("assets/cars/RR/a.car", b"car")];
        let package = manifest(&files);
        let top = "reverserally-v0.5.0-linux-x64";
        let path = directory.join("package.zip");
        let release = release("http://127.0.0.1:1/package.zip".into(), b"");
        type Entries = Vec<(String, Option<Vec<u8>>)>;
        let good = |extra: &[(&str, Option<&[u8]>)]| -> Entries {
            let mut entries: Entries = vec![
                (format!("{top}/"), None),
                (format!("{top}/package.json"), Some(package.clone())),
                (format!("{top}/reverserally"), Some(b"game".to_vec())),
                (format!("{top}/assets/cars/RR/a.car"), Some(b"car".to_vec())),
                (format!("{top}/replays/"), None),
            ];
            entries.extend(
                extra
                    .iter()
                    .map(|(name, bytes)| (format!("{top}/{name}"), bytes.map(<[u8]>::to_vec))),
            );
            entries
        };
        let write = |entries: Entries| {
            let entries: Vec<_> = entries
                .iter()
                .map(|(n, b)| (n.as_str(), b.as_deref()))
                .collect();
            archive(&path, &entries);
        };
        let staging = directory.join("staging");
        write(good(&[]));
        let unpacked = unpack(&path, &release, &staging, &Progress::default()).unwrap();
        assert_eq!(unpacked.files.len(), 2);
        assert_eq!(
            fs::read(staging.join("assets/cars/RR/a.car")).unwrap(),
            b"car"
        );
        assert!(staging.join("replays").is_dir());
        assert_eq!(fs::read(staging.join("package.json")).unwrap(), package);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(staging.join("reverserally"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o755);
        }
        let unlisted: [(&str, Option<&[u8]>); 1] = [("extra.txt", Some(b"x"))];
        let escape: [(&str, Option<&[u8]>); 1] = [("../escape.txt", Some(b"x"))];
        for (entries, message) in [
            (good(&unlisted), "not in the package manifest"),
            (good(&escape), "not in the package manifest"),
            (
                good(&[])
                    .into_iter()
                    .filter(|(n, _)| !n.ends_with("a.car"))
                    .collect(),
                "missing assets/cars/RR/a.car",
            ),
            (
                good(&[])
                    .into_iter()
                    .map(|(n, b)| {
                        if n.ends_with("a.car") {
                            (n, Some(b"CAR".to_vec()))
                        } else {
                            (n, b)
                        }
                    })
                    .collect(),
                "does not match",
            ),
            (
                good(&[])
                    .into_iter()
                    .map(|(n, b)| (n.replacen(top, "reverserally-v0.4.9-linux-x64", 1), b))
                    .collect(),
                "no package.json",
            ),
        ] {
            write(entries);
            let error = unpack(&path, &release, &staging, &Progress::default()).unwrap_err();
            assert!(format!("{error:#}").contains(message), "{error:#}");
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn the_staged_game_must_identify_itself_as_the_signed_release() {
        use std::os::unix::fs::PermissionsExt;
        let staging = scratch();
        fs::create_dir_all(&staging).unwrap();
        let release = release("https://example.org/package.zip".into(), b"");
        let manifest = Manifest::parse(&manifest(&[("reverserally", b"")])).unwrap();
        for (printed, accepted) in [
            ("reverserally-game 0.5.0+0123456", true),
            ("reverserally-game 0.4.1+aaaaaaa", false),
        ] {
            let game = staging.join("reverserally");
            fs::write(
                &game,
                format!("#!/bin/sh\ntest \"$1\" = --version && echo '{printed}'\n"),
            )
            .unwrap();
            fs::set_permissions(&game, fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(
                check_executable(&staging, &manifest, &release).is_ok(),
                accepted
            );
        }
        fs::remove_dir_all(staging).unwrap();
    }

    #[test]
    fn public_offer_wins_and_only_a_verified_fallback_can_replace_a_missing_offer() {
        use crate::updater::feed::tests::{description, signer};
        let (key, sign) = signer();
        let (_, untrusted) = signer();
        let server = serve(vec![
            ("/public/linux-x64.json", Ok(sign(&description("1.0.0")))),
            ("/same/linux-x64.json", Ok(sign(&description("0.6.5")))),
            ("/stale/linux-x64.json", Ok(sign(&description("0.6.4")))),
            ("/bad/linux-x64.json", Ok(untrusted(&description("2.0.0")))),
            ("/legacy/linux-x64.json", Ok(sign(&description("1.1.0")))),
        ]);
        let check = |first: &str, second: &str| {
            crate::updater::check_feeds(
                &format!("{server}/{first}/ {server}/{second}/"),
                &[key],
                "linux-x64",
                "0.6.5",
            )
        };
        assert_eq!(check("public", "legacy").unwrap().unwrap().version, "1.0.0");
        for first in ["same", "stale", "bad", "missing"] {
            assert_eq!(check(first, "legacy").unwrap().unwrap().version, "1.1.0");
        }
        assert!(check("missing", "bad").is_err());
        assert!(check("same", "stale").unwrap().is_none());
        assert!(
            crate::updater::check_feeds(&format!("{server}/public/"), &[key], "linux-x64", "1.0.0")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn checks_offer_only_signed_newer_releases_from_the_feed() {
        let (key, sign) = crate::updater::feed::tests::signer();
        let newer = sign(&crate::updater::feed::tests::description("0.5.0"));
        let older = sign(&crate::updater::feed::tests::description("0.4.0"));
        let server = serve(vec![
            ("/linux-x64.json", Ok(newer)),
            ("/older.json", Ok(older)),
            ("/broken.json", Ok(b"not a feed".to_vec())),
        ]);
        let check = |path: &str| {
            crate::updater::check(&format!("{server}{path}"), &[key], "linux-x64", "0.4.1")
        };
        assert_eq!(check("/linux-x64.json").unwrap().unwrap().version, "0.5.0");
        assert!(check("/older.json").unwrap().is_none());
        assert!(check("/broken.json").is_err());
        assert!(check("/missing.json").is_err());
        // Only loopback test servers may use plain HTTP.
        assert!(
            crate::updater::check(
                "http://downloads.example.org/x.json",
                &[key],
                "linux-x64",
                "0.4.1"
            )
            .is_err()
        );
    }
}
