use super::*;

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let root = std::env::temp_dir().join(crate::profiles::new_id());
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn fallback_retries_only_inference_failures_once() {
    let mut calls = Vec::new();
    let result = with_worker_fallback(&Control::default(), Path::new("batch"), |workers, work| {
        calls.push((workers, work.to_path_buf()));
        if workers == 2 {
            Err(anyhow::Error::new(InferenceFailure).context("GPU allocation failed"))
        } else {
            Ok(17)
        }
    })
    .unwrap();
    assert_eq!(result, (1, 17));
    assert_eq!(
        calls,
        [
            (2, PathBuf::from("batch/attempt-2")),
            (1, PathBuf::from("batch/attempt-1"))
        ]
    );

    let mut calls = 0;
    let error = with_worker_fallback::<()>(&Control::default(), Path::new("logs"), |_, _| {
        calls += 1;
        Err(anyhow::Error::new(InferenceFailure))
    })
    .unwrap_err();
    assert_eq!(calls, 2);
    assert!(format!("{error:#}").contains("logs"));

    let mut calls = 0;
    let error = with_worker_fallback::<()>(&Control::default(), Path::new("batch"), |_, _| {
        calls += 1;
        Err(anyhow::anyhow!("Disk full"))
    })
    .unwrap_err();
    assert_eq!(calls, 1);
    assert!(error.to_string().contains("Disk full"));
}

#[test]
fn cancellation_prevents_the_single_worker_retry() {
    let control = Control::default();
    let mut calls = 0;
    let error = with_worker_fallback::<()>(&control, Path::new("batch"), |_, _| {
        calls += 1;
        control.cancel();
        Err(anyhow::Error::new(InferenceFailure))
    })
    .unwrap_err();
    assert_eq!(calls, 1);
    assert!(error.to_string().contains("cancelled"));
}

#[test]
fn completion_requires_saved_expected_masks() {
    let expected = BTreeMap::from([("track-00-material-09.png".into(), (0, 9))]);
    for line in [
        "input -> C:\\ü nicode\\track-00-material-09.png done\r\n",
        "input -> /output/track-00-material-09.png done\n",
    ] {
        assert_eq!(completion(line, &expected), Some((0, 9)));
    }
    for line in [
        "device track-00-material-09.png",
        "input -> /output/track-00-material-09.png",
        "input -> /output/track-00-material-08.png done",
        "input -> /output/track-00-material-09.png failed",
    ] {
        assert_eq!(completion(line, &expected), None);
    }
}

#[test]
fn child_process_failure_returns_an_error_and_retains_diagnostics() {
    let scratch = Scratch::new();
    let work = scratch.0.join("attempt");
    // The test executable rejects the runner's CLI flags and exits. This checks
    // real child ownership/error handling without a GPU or an admitted model.
    let runner = std::env::current_exe().unwrap();
    let tools = Tools {
        runner: &runner,
        models: &scratch.0,
        package: &model::WINDOWS,
    };
    let result = run_attempt(&[], tools, &scratch.0, &work, 1, &Control::default());
    let error = result.err().unwrap();
    assert!(error.is::<InferenceFailure>());
    assert!(format!("{error:#}").contains("exited with"));
    assert!(work.join("inference.log").is_file());
    assert_eq!(fs::read_dir(work.join("pending")).unwrap().count(), 0);
}

#[test]
fn collection_cache_hits_need_no_tools_or_work() {
    let scratch = Scratch::new();
    let root = Path::new(env!("GAME_ROOT")).join("assets");
    let track = root.join("tracks/RR/kaward.trk");
    let land = Track::decode(&fs::read(&track).unwrap()).unwrap().land;
    fs::write(
        scratch.0.join(filename(&land)),
        encode(&test_materials(&land)).unwrap(),
    )
    .unwrap();
    // Cross a batch boundary while reusing an existing portable cache.
    let tracks = vec![track; BATCH_SIZE + 1];
    let missing = scratch.0.join("unused");
    let report = prepare_many_controlled(
        &tracks,
        &missing,
        &missing,
        &scratch.0,
        &missing,
        &Control::default(),
    )
    .unwrap();
    assert_eq!(report["cached"], BATCH_SIZE + 1);
    assert_eq!(report["prepared"], 0);
    assert_eq!(report["batches"].as_array().unwrap().len(), 0);
    assert!(!missing.exists());
}

#[test]
fn publication_checks_all_sources_and_cancellation_before_any_cache_write() {
    let scratch = Scratch::new();
    let source_a = scratch.0.join("a.trk");
    let source_b = scratch.0.join("b.trk");
    fs::write(&source_a, b"original a").unwrap();
    fs::write(&source_b, b"original b").unwrap();
    let tracks = vec![Candidate {
        land: Vec::new(),
        ids: Vec::new(),
        sources: vec![
            (Some(source_a), sha256(b"original a")),
            (None, sha256(b"loaded by a session")),
            (Some(source_b.clone()), sha256(b"original b")),
        ],
    }];
    let cache = scratch.0.join("cache");
    fs::write(&source_b, b"changed").unwrap();
    let error = publish(&tracks, &[], &cache, &Control::default()).unwrap_err();
    assert!(error.to_string().contains("Track changed"));
    assert!(!cache.exists());
    fs::write(&source_b, b"original b").unwrap();
    let control = Control::default();
    control.cancel();
    assert!(publish(&tracks, &[], &cache, &control).is_err());
    assert!(!cache.exists());
}

#[test]
fn concurrent_publication_accepts_only_an_independently_validated_cache() {
    let scratch = Scratch::new();
    let root = Path::new(env!("GAME_ROOT")).join("assets");
    let source = root.join("tracks/RR/kaward.trk");
    let raw = fs::read(&source).unwrap();
    let land = Track::decode(&raw).unwrap().land;
    let name = filename(&land);
    let pending = scratch.0.join("pending.rrmat");
    fs::write(&pending, encode(&test_materials(&land)).unwrap()).unwrap();
    let cache = scratch.0.join("cache");
    fs::create_dir(&cache).unwrap();
    let destination = cache.join(&name);
    fs::write(&destination, b"invalid").unwrap();
    let tracks = [Candidate {
        land,
        ids: Vec::new(),
        sources: vec![(Some(source), sha256(&raw))],
    }];
    let staged = [Staged {
        path: pending.clone(),
        name,
        report: serde_json::Value::Null,
    }];
    assert!(publish(&tracks, &staged, &cache, &Control::default()).is_err());
    assert_eq!(fs::read(&destination).unwrap(), b"invalid");
    assert!(pending.exists());
    // A different portable recipe cannot validate the exact destination that
    // lost the publication race, even though it is usable for ordinary loads.
    let mut other = test_materials(&tracks[0].land);
    other.metadata.recipe_sha256 = recipe_for(&model::MACOS);
    other.metadata.runner_sha256 = model::MACOS.sha256.into();
    other.metadata.runtime_sha256 = model::MACOS.runtime_hash().into();
    let other_path = cache.join(filename_for(&tracks[0].land, &model::MACOS));
    fs::write(&other_path, encode(&other).unwrap()).unwrap();
    assert!(load(&cache, &tracks[0].land).is_ok());
    assert!(publish(&tracks, &staged, &cache, &Control::default()).is_err());
    assert_eq!(fs::read(&destination).unwrap(), b"invalid");
    assert!(pending.exists());
    fs::remove_file(other_path).unwrap();
    fs::copy(&pending, &destination).unwrap();
    let before = fs::read(&destination).unwrap();
    publish(&tracks, &staged, &cache, &Control::default()).unwrap();
    assert!(!pending.exists());
    assert_eq!(fs::read(&destination).unwrap(), before);
    fs::copy(&destination, &pending).unwrap();
    fs::remove_file(&destination).unwrap();
    publish(&tracks, &staged, &cache, &Control::default()).unwrap();
    assert_eq!(fs::read(&destination).unwrap(), before);
    assert!(!pending.exists());
    assert_eq!(
        fs::read_dir(&cache).unwrap().count(),
        1,
        "Publication left temporary files"
    );
}
