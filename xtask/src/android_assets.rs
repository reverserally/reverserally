use crate::android_bundle::{Bundle, Entry, MANIFEST, asset_name, file_limit};
use anyhow::{Context, Result, ensure};
use std::{fs, io::Read, path::Path};

pub(super) fn stage(root: &Path) -> Result<()> {
    let root = root.canonicalize()?;
    // The licenses for the fonts embedded in the executable, then the playable
    // RR collection the desktop and browser packages ship. Startup copies it
    // into private storage; other content comes through Add assets.
    let mut sources = vec![
        (
            "FiraMono-LICENSE.txt".to_owned(),
            root.join("resources/fonts/LICENSE"),
        ),
        (
            "Barlow-LICENSE.txt".to_owned(),
            root.join("resources/fonts/Barlow-LICENSE"),
        ),
    ];
    let assets = root.join("assets");
    for path in crate::assets::distribution::distribution_files(&assets)? {
        let source = assets.join(&path);
        sources.push((path, source));
    }
    let mut files = Vec::new();
    for (path, source) in sources {
        let limit = file_limit(&path).with_context(|| format!("The APK cannot carry {path}"))?;
        let mut bytes = Vec::new();
        fs::File::open(&source)
            .with_context(|| format!("Read {}", source.display()))?
            .take(limit + 1)
            .read_to_end(&mut bytes)?;
        files.push((path, bytes));
    }
    let bundle = Bundle {
        files: files
            .iter()
            .map(|(path, bytes)| Entry::new(path.clone(), bytes))
            .collect::<Result<_>>()?,
    };
    bundle.validate()?;
    // This is a disposable, fixed build directory, never a selected asset root.
    // Resolve and check both paths before replacing its previous contents.
    let tools = root.join(".tools");
    fs::create_dir_all(&tools)?;
    ensure!(
        tools.canonicalize()? == tools,
        "APK staging parent must not redirect outside the checkout"
    );
    let destination = tools.join("android-spike-assets");
    if destination.try_exists()? {
        let kind = fs::symlink_metadata(&destination)?.file_type();
        ensure!(
            kind.is_dir() && !kind.is_symlink() && destination.canonicalize()? == destination,
            "APK staging directory must stay inside the checkout"
        );
        fs::remove_dir_all(&destination).context("Replace generated APK asset staging")?;
    }
    fs::create_dir(&destination)?;
    for (index, (_, bytes)) in files.iter().enumerate() {
        let path = destination.join(asset_name(index));
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, bytes)?;
    }
    let bytes = serde_json::to_vec_pretty(&bundle)?;
    Bundle::parse(&bytes)?;
    fs::write(destination.join(MANIFEST), bytes)?;
    println!(
        "Staged {} Android asset files ({} bytes)",
        bundle.files.len(),
        bundle.files.iter().map(|entry| entry.bytes).sum::<u64>()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn staging_adds_the_rr_collection_to_font_notices_and_removes_stale_payloads() {
        let root = std::env::temp_dir().join(format!(
            "android-stage-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let shipped = [
            "cars/RR/Aeon Cars.car",
            "palettes/RR/README.md",
            "palettes/RR/ReverseRally.pal",
            "palettes/RR/rr-default.gpl",
            "tracks/RR/README.md",
            "tracks/RR/Sokol.track",
            "terrain/prepared.rrmat",
            "sounds/RR/README.md",
            "sounds/RR/engine.wav",
        ];
        for name in shipped.iter().chain(&[
            "cars/RR/notes.txt",
            "sounds/RR/synthesize.js",
            "palettes/Default.pal",
            "sounds/Default/engine.wav",
            "cars/Optional.car",
            "tracks/Optional.trk",
            "tracks/[GR2]/Test.track",
            "terrain/prepared.rejected",
            "terrain-tools/windows/runner.exe",
        ]) {
            let path = root.join("assets").join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"fixture bytes").unwrap();
        }
        fs::create_dir_all(root.join("resources/fonts")).unwrap();
        fs::write(root.join("resources/fonts/LICENSE"), b"font notice").unwrap();
        fs::write(
            root.join("resources/fonts/Barlow-LICENSE"),
            b"label font notice",
        )
        .unwrap();
        stage(&root).unwrap();
        let destination = root.join(".tools/android-spike-assets");
        fs::write(destination.join("stale.exe"), b"old staging file").unwrap();
        fs::write(destination.join(asset_name(999)), b"old bundled track").unwrap();
        stage(&root).unwrap();
        assert!(!destination.join("stale.exe").exists());
        assert!(!destination.join(asset_name(999)).exists());
        assert!(
            !destination
                .join("terrain-tools/windows/runner.exe")
                .exists()
        );
        let bundle = Bundle::parse(&fs::read(destination.join(MANIFEST)).unwrap()).unwrap();
        let mut paths: Vec<_> = bundle.files.iter().map(|e| e.path.as_str()).collect();
        paths.sort_unstable();
        let mut expected = shipped.to_vec();
        expected.extend(["Barlow-LICENSE.txt", "FiraMono-LICENSE.txt"]);
        expected.sort_unstable();
        assert_eq!(paths, expected);
        assert!(
            bundle
                .files
                .iter()
                .all(|entry| !entry.path.ends_with(".exe"))
        );
        for (index, entry) in bundle.files.iter().enumerate() {
            entry.read(&destination.join(asset_name(index))).unwrap();
        }
        assert_eq!(
            fs::read(root.join("assets/tracks/[GR2]/Test.track")).unwrap(),
            b"fixture bytes"
        );
        fs::remove_dir_all(root).unwrap();
    }
}
