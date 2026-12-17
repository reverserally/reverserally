use reverserally_game::scenery_native::{MAX_OBJECTS, Object, Terrain, cached, generate};
use serde::Deserialize;
#[derive(Deserialize)]
struct Request {
    terrain: Terrain,
}

#[test]
fn cache_identity_corruption_and_no_executable_fallback() {
    let request: Request =
        serde_json::from_str(include_str!("../fixtures/native-scenery-v1.json")).unwrap();
    // A unique name keeps a folder left by an earlier failed run out of the way.
    let directory = std::env::temp_dir().join(format!(
        "native-scenery-test-{}-{}",
        std::process::id(),
        reverserally_game::profiles::new_id()
    ));
    std::fs::create_dir(&directory).unwrap();
    // 400 leaf trees exceed the old 250,000-primitive admission/cache cap.
    let objects = vec![
        Object {
            style: 0,
            kind: 5,
            position: [100., 6.4, 100.],
            axis: [1., 0., 0.]
        };
        400
    ];
    let (original, status) = cached(&request.terrain, &objects, Some(&directory)).unwrap();
    assert_eq!(status, "stored");
    assert_eq!(original.len(), 400 * 801);
    let (loaded, status) = cached(&request.terrain, &objects, Some(&directory)).unwrap();
    assert_eq!(status, "hit");
    assert_eq!(loaded, original);
    let path = std::fs::read_dir(&directory)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    // A valid geometry/color change must still fail the payload checksum.
    let mut corrupt = std::fs::read(&path).unwrap();
    corrupt[4 + 64 + 64 + 4 + 2] ^= 1;
    std::fs::write(&path, &corrupt).unwrap();
    let (repaired, status) = cached(&request.terrain, &objects, Some(&directory)).unwrap();
    assert_eq!(status, "stored");
    assert_eq!(repaired, original);
    // Reject another entry's identity even with a valid payload/checksum.
    let mut corrupt = std::fs::read(&path).unwrap();
    corrupt[4] ^= 1;
    std::fs::write(&path, &corrupt).unwrap();
    let (repaired, status) = cached(&request.terrain, &objects, Some(&directory)).unwrap();
    assert_eq!(status, "stored");
    assert_eq!(repaired, original);
    std::fs::write(&path, b"truncated").unwrap();
    let (repaired, status) = cached(&request.terrain, &objects, Some(&directory)).unwrap();
    assert_eq!(status, "stored");
    assert_eq!(repaired, original);
    let (_, status) = cached(&request.terrain, &objects[..2], Some(&directory)).unwrap();
    assert_eq!(status, "stored");
    // Only delete the exact files created by this isolated test.
    for entry in std::fs::read_dir(&directory).unwrap() {
        std::fs::remove_file(entry.unwrap().path()).unwrap();
    }
    std::fs::remove_dir(directory).unwrap();
}

#[test]
fn object_bound_remains_enforced_without_limiting_recipe_detail() {
    assert_eq!(MAX_OBJECTS, 65_535);
    let terrain = Terrain {
        world_size: 200.,
        heights: vec![0; 4096],
        water_level: 0.,
    };
    let mut objects = vec![
        Object {
            style: 0,
            kind: 1,
            position: [100., 0., 100.],
            axis: [1., 0., 0.]
        };
        MAX_OBJECTS
    ];
    assert_eq!(generate(&terrain, &objects).unwrap().len(), MAX_OBJECTS);
    objects.push(objects[0].clone());
    assert!(
        generate(&terrain, &objects)
            .unwrap_err()
            .to_string()
            .contains("Object budget")
    );
    assert!(cached(&terrain, &objects, None).is_err());
}
