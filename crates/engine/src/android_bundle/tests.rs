use super::*;

fn baseline() -> Bundle {
    Bundle {
        files: vec![Entry::new("FiraMono-LICENSE.txt".into(), b"fixture").unwrap()],
    }
}

#[test]
fn manifest_preserves_nested_case_and_rejects_escapes_duplicates_and_tools() {
    let mut bundle = baseline();
    bundle
        .files
        .push(Entry::new("tracks/[World Tour]/USA.TRK".into(), b"track bytes").unwrap());
    let bytes = serde_json::to_vec(&bundle).unwrap();
    let decoded = Bundle::parse(&bytes).unwrap();
    assert!(decoded.entry("tracks/[World Tour]/USA.TRK").is_some());
    for path in [
        "../escape.car",
        "/cars/escape.car",
        "cars/../escape.car",
        "cars//a.car",
        "cars\\a.car",
        "cars/C:a.car",
        "terrain-tools",
        "terrain-tools/windows/tool.exe",
    ] {
        assert!(
            Entry::new(path.into(), b"bytes").is_err(),
            "Accepted {path}"
        );
    }
    bundle
        .files
        .push(Entry::new("tracks/[world tour]/usa.trk".into(), b"duplicate").unwrap());
    assert!(bundle.validate().is_err());
    let mut missing = baseline();
    missing.files.remove(0);
    assert!(missing.validate().is_err());
}

#[test]
fn manifest_bounds_counts_total_sizes_and_payload_identity() {
    let entry = Entry::new("cars/test.car".into(), b"original").unwrap();
    assert!(entry.verify(b"original").is_ok());
    assert!(entry.verify(b"modified").is_err());
    assert!(entry.verify(b"short").is_err());
    let mut bundle = baseline();
    bundle.files = vec![entry.clone(); MAX_FILES + 1];
    assert!(bundle.validate().is_err());
    let mut bundle = baseline();
    for i in 0..7 {
        let mut large = Entry::new(format!("terrain/{i}.rrmat"), b"").unwrap();
        large.bytes = 80 * 1024 * 1024;
        bundle.files.push(large);
    }
    assert!(bundle.validate().is_err());
    let mut oversized = entry;
    oversized.bytes = 16 * 1024 * 1024 + 1;
    assert!(oversized.validate().is_err());
    assert!(Bundle::parse(&vec![b' '; MAX_MANIFEST_BYTES + 1]).is_err());
}

#[test]
fn the_rr_collection_every_package_ships_fits_the_apk_inventory() {
    // xtask compiles this file too, from its own folder below the repository.
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|dir| dir.join("assets"))
        .find(|assets| assets.join("cars/RR").is_dir())
        .unwrap();
    let files = crate::assets::distribution::distribution_files(&source).unwrap();
    for required in [
        "cars/RR/ReverseRally.car",
        "palettes/RR/ReverseRally.pal",
        "palettes/RR/README.md",
        "sounds/RR/engine.wav",
        "sounds/RR/README.md",
        "tracks/RR/README.md",
    ] {
        assert!(
            files.iter().any(|path| path == required),
            "Missing {required}"
        );
    }
    let bundle = Bundle {
        files: files
            .iter()
            .map(|path| Entry::new(path.clone(), &fs::read(source.join(path)).unwrap()))
            .collect::<Result<_>>()
            .unwrap(),
    };
    bundle.validate().unwrap();
}
