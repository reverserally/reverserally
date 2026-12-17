//! Keep a runnable copy of the exact build that wrote a diagnostic trace.
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io,
    path::Path,
};

fn digest(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hash)?;
    Ok(reverserally_engine::assets::hex(&hash.finalize()))
}

// Link only archived copies to each other. A link to the live build or staged
// assets could change underneath a previously captured take.
fn snapshot(source: &Path, destination: &Path, pool: &Path) -> Result<()> {
    let hash = digest(source)?;
    let object = pool.join(&hash);
    if object.symlink_metadata().is_ok_and(|meta| meta.is_file())
        && fs::hard_link(&object, destination).is_ok()
    {
        // Preserve executable bits on Unix. Windows permissions also compare
        // incidental file attributes which can differ on a copied binary.
        if destination.symlink_metadata()?.is_file()
            && (!cfg!(unix)
                || destination.metadata()?.permissions() == source.metadata()?.permissions())
            && digest(destination)? == hash
        {
            return Ok(());
        }
        // A damaged cache entry must not invalidate a new take. Drop only
        // our link, leaving any earlier takes and the original object alone.
        fs::remove_file(destination)?;
    }
    fs::copy(source, destination)?;
    ensure!(
        digest(destination)? == hash,
        "Director archive mismatch for {}",
        source.display()
    );
    // Concurrent publishers and filesystems without hard links both leave
    // this take with its own complete copy.
    let _ = fs::hard_link(destination, object);
    Ok(())
}

fn tools(source: &Path, destination: &Path, pool: &Path) -> Result<()> {
    fs::create_dir(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = destination.join(entry.file_name());
        if kind.is_dir() {
            tools(&entry.path(), &path, pool)?;
        } else {
            ensure!(
                kind.is_file(),
                "Unexpected terrain asset: {}",
                entry.path().display()
            );
            snapshot(&entry.path(), &path, pool)?;
        }
    }
    Ok(())
}

pub(super) fn save(take: &Path) -> Result<()> {
    let executable = std::env::current_exe()?;
    let staged = executable.with_file_name("assets").join("terrain-tools");
    let pool = take.with_file_name(".director").join("objects");
    // An unwritable parent cache only disables deduplication.
    let _ = fs::create_dir_all(&pool);
    let pending = take.join("director.partial");
    fs::create_dir(&pending)?;
    let name = format!("native-director{}", std::env::consts::EXE_SUFFIX);
    snapshot(&executable, &pending.join(&name), &pool)?;
    if staged.try_exists()? {
        ensure!(
            !pending.canonicalize()?.starts_with(staged.canonicalize()?),
            "Capture outside the staged terrain tools directory"
        );
        let assets = pending.join("assets");
        fs::create_dir(&assets)?;
        tools(&staged, &assets.join("terrain-tools"), &pool)
            .with_context(|| format!("Archive {}", staged.display()))?;
    } else {
        eprintln!("No staged terrain tools. GR1 rendering will need assets/terrain-tools.");
    }
    // Archive only the game's known WAV files. The replay itself carries no
    // sound data and a future director cannot open this diagnostic trace.
    let sounds = Path::new("assets/sounds").join(reverserally_engine::assets::sounds::DEFAULT_PACK);
    let source = executable.with_file_name(&sounds);
    let destination = pending.join(&sounds);
    if source.is_dir() {
        fs::create_dir_all(&destination)?;
        for name in reverserally_audio::NAMES {
            let file = format!("{name}.wav");
            let wave = source.join(&file);
            if wave.try_exists()? {
                ensure!(
                    wave.symlink_metadata()?.is_file(),
                    "Invalid sound {}",
                    wave.display()
                );
                snapshot(&wave, &destination.join(file), &pool)?;
            }
        }
    } else {
        eprintln!("No staged RR sound pack. WAV export will need --sounds-dir.");
    }
    let archive = take.join("director");
    fs::rename(pending, &archive)?;
    eprintln!("Archived director: {}", archive.join(name).display());
    Ok(())
}
