use super::*;

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "replay-export-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn writer(&self) -> Writer {
        Writer::autosave(&self.0, json!({
            "compatibility":COMPATIBILITY,"observation_schema":5,
            "schema":{"fields":[["/test","raw"]],"constants":[]},
            "race_history":{"ids":["driver"],"drivers":[{"start_tick":0,"lap_ticks":[],"events":[]}],"events":[]}
        }), vec![0; 1024]).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn push(writer: &mut Writer, start: u64, end: u64) {
    for tick in start..=end {
        let mut image = vec![0; 1024];
        image[..8].copy_from_slice(&tick.to_le_bytes());
        let race = if tick.is_multiple_of(100) {
            json!([{"player":"driver","tick":tick,"completed_laps":tick/100,"gate":1,"crossing_fraction":0.5}])
        } else {
            Value::Null
        };
        writer
            .push_blocking(
                tick,
                image,
                json!({"race":race,
            "applied":{"contacts":if tick % 17 < 3 {vec![json!({})]} else {vec![]}},
            "pit_changed":tick.is_multiple_of(73)}),
            )
            .unwrap();
    }
}
fn compare(source: &Reader, path: &Path) {
    let mut source = source.fork().unwrap();
    let mut saved = Reader::open_verified(path).unwrap();
    assert_eq!(saved.ticks, source.ticks);
    assert_eq!(saved.bookmarks, source.bookmarks);
    for tick in 0..=source.ticks {
        source.seek(tick).unwrap();
        saved.seek(tick).unwrap();
        assert_eq!(saved.image, source.image);
        assert_eq!(saved.history, source.history);
        if tick < source.ticks {
            assert_eq!(
                saved.transition(tick).unwrap(),
                source.transition(tick).unwrap()
            );
        }
    }
    // Preserve compressed data, metadata, timestamps and original chunk offsets.
    let bytes = fs::read(path).unwrap();
    let end = saved
        .entries
        .iter()
        .find(|e| e.kind == *b"INDX")
        .unwrap()
        .offset as usize;
    let mut original = vec![0; end];
    read_exact_at(&source.file, &mut original, 0).unwrap();
    assert_eq!(&bytes[..end], original);
}

#[test]
fn live_exports_pin_the_available_prefix_and_leave_the_writer_and_cursor_intact() {
    let f = Fixture::new();
    let mut writer = f.writer();
    let empty = writer.view().unwrap().recv().unwrap().unwrap();
    let zero = f.0.join("zero.rrr");
    empty.save(&zero).unwrap().recv().unwrap().unwrap();
    compare(&empty, &zero);
    push(&mut writer, 1, 537);
    let mut pinned = writer.view().unwrap().recv().unwrap().unwrap();
    pinned.seek(23).unwrap();
    let cursor = pinned.image.clone();
    let path = f.0.join("pinned.rrr");
    let pending = pinned.save(&path).unwrap();
    push(&mut writer, 538, 641);
    writer.finish("completed").unwrap();
    // Replace the pathname with another session before using the pinned handle again.
    let mut replacement = f.writer();
    push(&mut replacement, 1, 3);
    replacement.finish("replacement").unwrap();
    pending.recv().unwrap().unwrap();
    compare(&pinned, &path);
    let second = f.0.join("after-replacement.rrr");
    pinned.save(&second).unwrap().recv().unwrap().unwrap();
    compare(&pinned, &second);
    assert_eq!(pinned.tick, 23);
    assert_eq!(pinned.image, cursor);
    assert_eq!(
        Reader::open_verified(&f.0.join("autosave.rrr"))
            .unwrap()
            .ticks,
        3
    );
    assert!(pinned.save(&path).unwrap().recv().unwrap().is_err());
    let reserved = f.0.join("AUTOSAVE.rrr");
    assert!(pinned.save(&reserved).is_err());
    let occupied = f.0.join("occupied.rrr");
    fs::write(occupied.with_extension("rrr.partial"), b"keep").unwrap();
    assert!(pinned.save(&occupied).unwrap().recv().unwrap().is_err());
    assert_eq!(
        fs::read(occupied.with_extension("rrr.partial")).unwrap(),
        b"keep"
    );
}

#[test]
fn complete_and_interrupted_exports_preserve_states_history_and_compressed_chunks() {
    let f = Fixture::new();
    let mut writer = f.writer();
    push(&mut writer, 1, 537);
    writer.finish("completed").unwrap();
    let original = f.0.join("autosave.rrr");
    let reader = Reader::open_verified(&original).unwrap();
    let copy = f.0.join("complete.rrr");
    reader.save(&copy).unwrap().recv().unwrap().unwrap();
    compare(&reader, &copy);
    let bytes = fs::read(&original).unwrap();
    assert_eq!(fs::read(copy).unwrap(), bytes);
    let index = reader
        .entries
        .iter()
        .find(|e| e.kind == *b"INDX")
        .unwrap()
        .offset as usize;
    let done = reader
        .entries
        .iter()
        .find(|e| e.kind == *b"DONE")
        .unwrap()
        .offset as usize;
    let tail = reader
        .entries
        .iter()
        .rev()
        .find(|e| e.kind == *b"TICK")
        .unwrap()
        .offset as usize;
    // Truncated tick batch, missing/truncated index, complete index, truncated DONE/footer.
    for (i, end) in [
        tail + 75,
        index,
        index + 75,
        done,
        done + 75,
        bytes.len() - 1,
    ]
    .into_iter()
    .enumerate()
    {
        let partial = f.0.join(format!("interrupted-{i}.rrr.partial"));
        fs::write(&partial, &bytes[..end]).unwrap();
        let mut recovered = Reader::open(&partial).unwrap();
        recovered.seek(123).unwrap();
        let export = f.0.join(format!("recovered-{i}.rrr"));
        recovered.save(&export).unwrap().recv().unwrap().unwrap();
        compare(&recovered, &export);
    }
}
