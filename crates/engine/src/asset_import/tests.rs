use super::*;
use std::io::Cursor;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(crate::profiles::new_id());
        fs::create_dir(&path).unwrap();
        fs::create_dir(path.join("assets")).unwrap();
        Self(path)
    }
    fn source(&self, name: &str, bytes: &[u8]) -> Source {
        let path = self.0.join(crate::profiles::new_id());
        fs::write(&path, bytes).unwrap();
        Source {
            name: name.into(),
            path,
        }
    }
    fn import(&self, sources: &[Source]) -> Result<Report> {
        import(&self.0.join("assets"), sources)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn asset(name: &str) -> Vec<u8> {
    fs::read(Path::new(env!("GAME_ROOT")).join("assets").join(name)).unwrap()
}
fn track() -> Vec<u8> {
    asset(crate::android_bundle::DEFAULT_TRACK)
}
fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        zip.start_file(
            name,
            SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
        )
        .unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn imports_loose_assets_and_preserves_existing_files_and_source_bytes() {
    let fixture = Fixture::new();
    let track = track();
    let car = asset(crate::android_bundle::DEFAULT_CAR);
    let sources = [
        fixture.source("Test.TRK", &track),
        fixture.source("Pack.CAR", &car),
    ];
    assert_eq!(fixture.import(&sources).unwrap().imported, 2);
    let report = fixture.import(&sources).unwrap();
    assert_eq!(
        (report.imported, report.renamed, report.duplicates),
        (0, 0, 2)
    );
    assert_eq!(
        fs::read(fixture.0.join("assets/tracks/Test.TRK")).unwrap(),
        track
    );
    assert_eq!(fs::read(&sources[1].path).unwrap(), car);
    assert!(!fixture.0.join("assets/tracks/Test (1).TRK").exists());
    assert!(!fixture.0.join("assets/cars/Pack (1).CAR").exists());
    assert_eq!(
        fs::read(fixture.0.join("assets/cars/Pack.CAR")).unwrap(),
        car
    );
}

#[test]
fn zip_preserves_folders_and_case_and_imports_both_track_formats() {
    let fixture = Fixture::new();
    let track = track();
    let gr2 = asset("tracks/RR/Sokol.track");
    let car = asset(crate::android_bundle::DEFAULT_CAR);
    let zip = archive(&[
        ("Collection/Tracks/Roads/Race.trk", &track),
        ("Collection/Tracks/GR2/Race.track", &gr2),
        ("Collection/Cars/Pack.car", &car),
        ("Collection/readme.txt", b"Asset pack"),
    ]);
    let report = fixture
        .import(&[fixture.source("Collection.ZIP", &zip)])
        .unwrap();
    assert_eq!((report.imported, report.ignored), (3, 1));
    assert_eq!(
        fs::read(fixture.0.join("assets/tracks/Roads/Race.trk")).unwrap(),
        track
    );
    assert_eq!(
        fs::read(fixture.0.join("assets/tracks/GR2/Race.track")).unwrap(),
        gr2
    );
    assert_eq!(
        fs::read(fixture.0.join("assets/cars/Pack.car")).unwrap(),
        car
    );
}

#[test]
fn invalid_candidate_rejects_batch_before_any_publication() {
    let fixture = Fixture::new();
    let zip = archive(&[("Valid.trk", &track()), ("Broken.car", b"bad car")]);
    assert!(fixture.import(&[fixture.source("bad.zip", &zip)]).is_err());
    assert_eq!(fs::read_dir(fixture.0.join("assets")).unwrap().count(), 0);
    assert!(
        fixture
            .import(&[fixture.source("bad.zip", b"not a zip")])
            .is_err()
    );
    assert!(
        fixture
            .import(&[fixture.source("readme.txt", b"no assets")])
            .is_err()
    );
}

#[test]
fn traversal_absolute_windows_and_control_paths_are_rejected_even_for_ignored_files() {
    let fixture = Fixture::new();
    for name in [
        "../escape.trk",
        "/absolute.trk",
        "C:/drive.trk",
        "a\\escape.car",
        "a/../../readme.txt",
        "a//b.trk",
        "a/./b.trk",
        "a/line\nbreak.trk",
    ] {
        let zip = archive(&[(name, b"invalid")]);
        assert!(
            fixture
                .import(&[fixture.source("unsafe.zip", &zip)])
                .is_err(),
            "Accepted {name}"
        );
    }
    assert!(
        fixture
            .import(&[fixture.source("../file.trk", &track())])
            .is_err()
    );
    assert_eq!(fs::read_dir(fixture.0.join("assets")).unwrap().count(), 0);
}

#[test]
fn archive_symlinks_are_rejected() {
    let fixture = Fixture::new();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.add_symlink("link.trk", "../outside", SimpleFileOptions::default())
        .unwrap();
    let zip = zip.finish().unwrap().into_inner();
    assert!(fixture.import(&[fixture.source("link.zip", &zip)]).is_err());
}

#[test]
fn case_collisions_preserve_different_files_and_skip_identical_assets() {
    let fixture = Fixture::new();
    let track = track();
    fixture
        .import(&[fixture.source("race.trk", b"existing invalid file")])
        .unwrap_err();
    fs::create_dir(fixture.0.join("assets/tracks")).unwrap();
    fs::write(
        fixture.0.join("assets/tracks/race.trk"),
        b"keep rejected existing file",
    )
    .unwrap();
    let zip = archive(&[("Race.TRK", &track), ("RACE.trk", &track)]);
    let report = fixture
        .import(&[fixture.source("duplicates.zip", &zip)])
        .unwrap();
    assert_eq!(
        (report.imported, report.renamed, report.duplicates),
        (1, 1, 1)
    );
    assert_eq!(
        fs::read(fixture.0.join("assets/tracks/race.trk")).unwrap(),
        b"keep rejected existing file"
    );
    assert!(fixture.0.join("assets/tracks/Race (1).TRK").is_file());
    assert!(!fixture.0.join("assets/tracks/RACE (2).trk").exists());
    let report = fixture
        .import(&[fixture.source("again.zip", &zip)])
        .unwrap();
    assert_eq!(
        (report.imported, report.renamed, report.duplicates),
        (0, 0, 2)
    );
}

#[test]
fn zip_entry_count_and_per_asset_size_are_bounded() {
    let fixture = Fixture::new();
    let names: Vec<_> = (0..=MAX_FILES).map(|i| format!("{i}.txt")).collect();
    let files: Vec<_> = names.iter().map(|s| (s.as_str(), &b""[..])).collect();
    assert!(
        fixture
            .import(&[fixture.source("many.zip", &archive(&files))])
            .is_err()
    );
    // Patch central-directory uncompressed size, so a tiny malicious archive
    // cannot request an oversized allocation before its contents are read.
    let mut zip = archive(&[("large.trk", b"tiny")]);
    let central = zip.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    zip[central + 24..central + 28]
        .copy_from_slice(&(assets::track::MAX_SIZE as u32 + 1).to_le_bytes());
    assert!(
        fixture
            .import(&[fixture.source("large.zip", &zip)])
            .is_err()
    );
    assert_eq!(fs::read_dir(fixture.0.join("assets")).unwrap().count(), 0);
}

#[test]
fn corrupted_zip_checksum_is_rejected() {
    let fixture = Fixture::new();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "Race.trk",
        SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
    )
    .unwrap();
    zip.write_all(&track()).unwrap();
    let mut zip = zip.finish().unwrap().into_inner();
    let name_length = u16::from_le_bytes(zip[26..28].try_into().unwrap()) as usize;
    let extra_length = u16::from_le_bytes(zip[28..30].try_into().unwrap()) as usize;
    let last_payload_byte = 30 + name_length + extra_length + track().len() - 1;
    zip[last_payload_byte] ^= 1;
    assert!(
        fixture
            .import(&[fixture.source("corrupt.zip", &zip)])
            .is_err()
    );
}

#[test]
fn selected_bytes_and_expanded_bytes_are_bounded_before_publication() {
    let fixture = Fixture::new();
    let source = fixture.source("large.zip", b"");
    fs::OpenOptions::new()
        .write(true)
        .open(&source.path)
        .unwrap()
        .set_len(MAX_BYTES + 1)
        .unwrap();
    assert!(
        fixture
            .import(&[source])
            .unwrap_err()
            .to_string()
            .contains("Selected files exceed")
    );
    let mut zip = archive(&[("readme.txt", b"tiny")]);
    let central = zip.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    zip[central + 24..central + 28].copy_from_slice(&(MAX_BYTES as u32 + 1).to_le_bytes());
    assert!(
        fixture
            .import(&[fixture.source("expanded.zip", &zip)])
            .is_err()
    );
}

#[test]
fn duplicate_zip_entries_are_rejected_instead_of_silently_losing_one() {
    let fixture = Fixture::new();
    let mut zip = archive(&[("first.trk", &track()), ("other.trk", &track())]);
    // ZIP writers normally forbid duplicates. Change the second local and
    // central header names without changing their lengths or payload checksums.
    let mut offset = 0;
    while let Some(index) = zip[offset..]
        .windows(9)
        .position(|name| name == b"other.trk")
    {
        let start = offset + index;
        zip[start..start + 9].copy_from_slice(b"first.trk");
        offset = start + 9;
    }
    let error = fixture
        .import(&[fixture.source("duplicates.zip", &zip)])
        .unwrap_err();
    assert!(error.to_string().contains("duplicate entry names"));
    assert_eq!(fs::read_dir(fixture.0.join("assets")).unwrap().count(), 0);
}

#[test]
fn imports_palettes_and_complete_sound_packs_from_zip_and_loose_samples() {
    let fixture = Fixture::new();
    let palette = asset("palettes/RR/ReverseRally.pal");
    let sample = asset("sounds/RR/engine.wav");
    let zip = archive(&[
        ("Collection/Palettes/Night.PAL", &palette),
        ("Collection/Sounds/Custom/ENGINE.WAV", &sample),
        ("Collection/Sounds/Custom/skid.wav", &sample),
        ("Collection/Sounds/Custom/damage.wav", &sample),
        ("Collection/Sounds/Custom/ding.wav", &sample),
        ("Collection/Sounds/Custom/yeah.wav", &sample),
        ("Collection/Sounds/Custom/P24.WAV", &sample),
        ("Collection/Sounds/Custom/PIT-RELEASE.WAV", &sample),
        ("Collection/Sounds/music.wav", &sample),
    ]);
    let report = fixture
        .import(&[fixture.source("presentation.zip", &zip)])
        .unwrap();
    assert_eq!((report.imported, report.ignored), (8, 1));
    assert_eq!(
        fs::read(fixture.0.join("assets/palettes/Night.PAL")).unwrap(),
        palette
    );
    assert!(assets::sounds::complete(
        &fixture.0.join("assets/sounds/Custom")
    ));
    for name in ["p24.wav", "pit-release.wav"] {
        assert_eq!(
            fs::read(fixture.0.join("assets/sounds/Custom").join(name)).unwrap(),
            sample
        );
    }
    fixture
        .import(&[fixture.source("ENGINE.WAV", &sample)])
        .unwrap();
    assert_eq!(
        fs::read(fixture.0.join("assets/sounds/Default/engine.wav")).unwrap(),
        sample
    );
    assert!(!assets::sounds::complete(
        &fixture.0.join("assets/sounds/Default")
    ));
}

#[test]
fn invalid_palette_or_sound_rejects_the_entire_selection_before_publication() {
    let fixture = Fixture::new();
    for (name, bad) in [
        ("bad.pal", b"bad palette".as_slice()),
        ("engine.wav", b"bad WAV".as_slice()),
    ] {
        let sources = [
            fixture.source("Good.trk", &track()),
            fixture.source(name, bad),
        ];
        assert!(fixture.import(&sources).is_err());
        assert_eq!(fs::read_dir(fixture.0.join("assets")).unwrap().count(), 0);
    }
}

#[test]
fn zip_sound_packs_never_merge_into_existing_partial_packs() {
    let fixture = Fixture::new();
    let old = fixture.0.join("assets/sounds/Packs/Custom");
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("engine.wav"), b"keep this existing sample").unwrap();
    let sample = asset("sounds/RR/engine.wav");
    let names: Vec<_> = assets::sounds::REQUIRED_NAMES
        .iter()
        .map(|name| format!("Sounds/Packs/Custom/{name}.wav"))
        .collect();
    let files: Vec<_> = names
        .iter()
        .map(|name| (name.as_str(), sample.as_slice()))
        .collect();
    let report = fixture
        .import(&[fixture.source("pack.zip", &archive(&files))])
        .unwrap();
    assert_eq!((report.imported, report.renamed), (5, 5));
    assert_eq!(
        fs::read(old.join("engine.wav")).unwrap(),
        b"keep this existing sample"
    );
    assert!(!assets::sounds::complete(&old));
    let packs = assets::sounds::discover_nested(&fixture.0.join("assets/sounds")).unwrap();
    assert_eq!(packs.len(), 1);
    assert!(packs[0].path.ends_with("Custom (1)"));
    let report = fixture
        .import(&[fixture.source("again.zip", &archive(&files))])
        .unwrap();
    assert_eq!(
        (report.imported, report.renamed, report.duplicates),
        (0, 0, 5)
    );
    assert!(!old.with_file_name("Custom (2)").exists());
}

#[test]
fn repeating_mixed_zip_imports_skips_every_asset_including_sound_packs() {
    let fixture = Fixture::new();
    let car = asset(crate::android_bundle::DEFAULT_CAR);
    let track = track();
    let palette = asset("palettes/RR/ReverseRally.pal");
    let sample = asset("sounds/RR/engine.wav");
    let zip = archive(&[
        ("Collection/cars/Rahli.car", &car),
        ("Collection/tracks/Race.trk", &track),
        ("Collection/palettes/RR/ReverseRally.pal", &palette),
        ("Collection/sounds/Default/engine.wav", &sample),
        ("Collection/sounds/Default/skid.wav", &sample),
        ("Collection/sounds/Default/damage.wav", &sample),
        ("Collection/sounds/Default/ding.wav", &sample),
        ("Collection/sounds/Default/yeah.wav", &sample),
        ("Collection/notes.txt", b"unsupported"),
    ]);
    // Identical selections in one operation must also be idempotent.
    let sources = [
        fixture.source("first.zip", &zip),
        fixture.source("second.zip", &zip),
    ];
    let first = fixture.import(&sources).unwrap();
    assert_eq!((first.imported, first.duplicates, first.ignored), (8, 8, 2));
    for _ in 0..2 {
        let report = fixture.import(&sources).unwrap();
        assert_eq!(
            (
                report.imported,
                report.renamed,
                report.duplicates,
                report.ignored
            ),
            (0, 0, 16, 2)
        );
        assert!(report.to_string().contains("16 already present"));
    }
    for folder in ["cars", "tracks", "palettes", "sounds"] {
        assert_eq!(
            fs::read_dir(fixture.0.join("assets").join(folder))
                .unwrap()
                .count(),
            1
        );
    }
    assert_eq!(
        fs::read(fixture.0.join("assets/cars/Rahli.car")).unwrap(),
        car
    );
    assert_eq!(
        fs::read_dir(fixture.0.join("assets/sounds/Default"))
            .unwrap()
            .count(),
        5
    );
}

#[test]
fn matching_numbered_variants_are_found_before_filling_gaps_or_renaming() {
    let fixture = Fixture::new();
    let car = asset(crate::android_bundle::DEFAULT_CAR);
    let mut different = car.clone();
    different.push(1); // Opaque trailing data is part of source identity.
    let folder = fixture.0.join("assets/cars");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("Rahli.car"), &different).unwrap();
    fs::write(folder.join("Rahli (2).car"), &car).unwrap();
    let report = fixture
        .import(&[fixture.source("RAHLI.CAR", &car)])
        .unwrap();
    assert_eq!((report.imported, report.duplicates), (0, 1));
    assert!(!folder.join("RAHLI (1).CAR").exists());
    let mut another = car.clone();
    another.push(2);
    let source = fixture.source("Rahli.car", &another);
    let report = fixture.import(&[source]).unwrap();
    assert_eq!((report.imported, report.renamed), (1, 1));
    assert_eq!(fs::read(folder.join("Rahli (1).car")).unwrap(), another);
    assert_eq!(fs::read(folder.join("Rahli.car")).unwrap(), different);
    let report = fixture
        .import(&[fixture.source("Rahli.car", &another)])
        .unwrap();
    assert_eq!((report.imported, report.duplicates), (0, 1));
    assert_eq!(fs::read_dir(folder).unwrap().count(), 3);
}

#[test]
fn changed_zip_sound_pack_is_preserved_once_without_mixing_samples() {
    let fixture = Fixture::new();
    let original = asset("sounds/RR/engine.wav");
    let replacement = asset("sounds/RR/skid.wav");
    assert_ne!(original, replacement);
    let names: Vec<_> = assets::sounds::REQUIRED_NAMES
        .iter()
        .map(|slot| format!("Sounds/Custom/{slot}.wav"))
        .collect();
    let mut files: Vec<_> = names
        .iter()
        .map(|name| (name.as_str(), original.as_slice()))
        .collect();
    fixture
        .import(&[fixture.source("original.zip", &archive(&files))])
        .unwrap();
    files[0].1 = &replacement;
    let zip = archive(&files);
    let first = fixture
        .import(&[fixture.source("changed.zip", &zip)])
        .unwrap();
    assert_eq!((first.imported, first.renamed, first.duplicates), (5, 5, 0));
    let second = fixture
        .import(&[fixture.source("changed.zip", &zip)])
        .unwrap();
    assert_eq!((second.imported, second.duplicates), (0, 5));
    let root = fixture.0.join("assets/sounds");
    assert_eq!(fs::read(root.join("Custom/engine.wav")).unwrap(), original);
    assert_eq!(
        fs::read(root.join("Custom (1)/engine.wav")).unwrap(),
        replacement
    );
    assert_eq!(fs::read_dir(root).unwrap().count(), 2);
}

#[test]
fn optional_fuel_sample_imports_and_participates_in_pack_identity() {
    let fixture = Fixture::new();
    let sample = asset("sounds/RR/engine.wav");
    let names: Vec<_> = assets::sounds::REQUIRED_NAMES
        .iter()
        .map(|slot| format!("Sounds/Custom/{slot}.wav"))
        .collect();
    let mut files: Vec<_> = names
        .iter()
        .map(|name| (name.as_str(), sample.as_slice()))
        .collect();
    fixture
        .import(&[fixture.source("basic.zip", &archive(&files))])
        .unwrap();
    files.push(("Sounds/Custom/FUEL.WAV", &sample));
    let zip = archive(&files);
    let report = fixture
        .import(&[fixture.source("with-fuel.zip", &zip)])
        .unwrap();
    assert_eq!((report.imported, report.renamed), (6, 6));
    let root = fixture.0.join("assets/sounds");
    assert!(!root.join("Custom/fuel.wav").exists());
    assert_eq!(fs::read(root.join("Custom (1)/fuel.wav")).unwrap(), sample);
    let report = fixture
        .import(&[fixture.source("with-fuel.zip", &zip)])
        .unwrap();
    assert_eq!((report.imported, report.duplicates), (0, 6));
    assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
    let report = fixture
        .import(&[fixture.source("FUEL.WAV", &sample)])
        .unwrap();
    assert_eq!(report.imported, 1);
    assert_eq!(fs::read(root.join("Default/fuel.wav")).unwrap(), sample);
}
