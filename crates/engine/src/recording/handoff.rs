//! A finalized writer's pinned file and admitted startup bytes.
use super::*;

/// Hash the exact stored representation when it is written or fully admitted.
/// Rechecking those bytes and the complete header is equivalent to rechecking
/// their original decoded checksum, without decompressing the large INIT again.
#[derive(Clone)]
pub(super) struct StoredChunk {
    offset: u64,
    pub header: [u8; 72],
    digest: [u8; 32],
}

impl StoredChunk {
    pub fn new(offset: u64, header: [u8; 72], stored: &[u8]) -> Self {
        Self {
            offset,
            header,
            digest: Sha256::digest(stored).into(),
        }
    }

    pub fn admit(file: &File, offset: u64) -> Result<(Vec<u8>, Self)> {
        let (header, stored) = read_stored_chunk(file, offset)?;
        let admission = Self::new(offset, header, &stored);
        let decoded = decode_chunk(&header, stored)?;
        Ok((decoded, admission))
    }

    pub fn verify(&self, file: &File, offset: u64) -> Result<()> {
        ensure!(offset == self.offset, "Retained chunk offset changed");
        let (header, stored) = read_stored_chunk(file, offset)?;
        ensure!(header == self.header, "Retained chunk header changed");
        let digest: [u8; 32] = Sha256::digest(&stored).into();
        ensure!(digest == self.digest, "Retained chunk checksum differs");
        Ok(())
    }
}

pub(super) struct ClosedRecording {
    file: File,
    pub initial: Arc<Vec<u8>>,
    pub entries: Vec<Entry>,
    pub startup: Vec<StoredChunk>,
    pub length: u64,
    bookmarks: Vec<u64>,
}

impl ClosedRecording {
    pub fn new(writer: &ChunkWriter, initial: Arc<Vec<u8>>) -> Result<Self> {
        ensure!(writer.startup.len() == 2, "Missing admitted startup chunks");
        Ok(Self {
            file: writer.file.try_clone()?,
            initial,
            entries: writer.entries.clone(),
            startup: writer.startup.clone(),
            length: writer.file.metadata()?.len(),
            bookmarks: writer.bookmarks.clone(),
        })
    }

    pub fn validate_index(&self, footer: &[u8; 32], index: &Value) -> Result<()> {
        let saved_index = self
            .entries
            .iter()
            .find(|e| e.kind == *b"INDX")
            .context("Missing finalized index")?;
        let done = self.entries.last().context("Missing finalized footer")?;
        ensure!(
            u64::from_le_bytes(footer[8..16].try_into()?) == saved_index.offset
                && done.kind == *b"DONE"
                && u64::from_le_bytes(footer[16..24].try_into()?) == done.offset
                && u64::from_le_bytes(footer[24..32].try_into()?) == self.length,
            "Finalized recording footer changed"
        );
        let keyframes: Vec<_> = self
            .entries
            .iter()
            .filter(|entry| entry.kind == *b"KEYF" && entry.tick != 0)
            .map(|entry| json!([entry.tick, entry.offset]))
            .collect();
        ensure!(
            *index == json!({"keyframes":keyframes,"bookmarks":self.bookmarks}),
            "Finalized recording index changed"
        );
        Ok(())
    }
}

/// Only a successfully finalized recorder can produce this handoff. Its pinned
/// file survives autosave replacement; all bytes used for admission are checked.
pub struct FinishedRecording {
    closed: ClosedRecording,
    header: CachedHeader,
}

impl FinishedRecording {
    pub(super) fn new(closed: ClosedRecording, header: CachedHeader) -> Self {
        Self { closed, header }
    }

    pub fn prefix(&self, tick: u64, image: Vec<u8>) -> Result<Prefix> {
        Prefix::open_file(
            self.closed.file.try_clone()?,
            tick,
            image,
            Some(&self.header),
            Some(&self.closed),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir()
                .join(format!("recorder-handoff-{}", crate::profiles::new_id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn recording(&self, name: &str) -> (PathBuf, FinishedRecording) {
            let path = self.0.join(name);
            let mut writer = Writer::new(
                &path,
                json!({
                    "compatibility":COMPATIBILITY,"observation_schema":5,
                    "schema":{"fields":[["/test","raw"]],"constants":[]}
                }),
                state(0),
            )
            .unwrap();
            for tick in 1..=650 {
                writer
                    .push_blocking(tick, state(tick), json!({"race":null}))
                    .unwrap();
            }
            (path, writer.finish_retained("completed").unwrap())
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    fn state(tick: u64) -> Vec<u8> {
        let mut bytes = vec![0; 8192];
        bytes[..8].copy_from_slice(&tick.to_le_bytes());
        bytes
    }

    #[test]
    fn finalized_handoff_preserves_boundaries_branches_and_replaced_paths() {
        let fixture = Fixture::new();
        let (path, handoff) = fixture.recording("source.rrr");
        for tick in [0, 1, 499, 500, 537, 600, 650] {
            let prefix = handoff.prefix(tick, state(tick)).unwrap();
            let disk = Prefix::open(&path, tick, state(tick)).unwrap();
            assert!(Arc::ptr_eq(&prefix.initial, &handoff.closed.initial));
            assert_eq!(prefix.header, disk.header);
            assert_eq!(prefix.image, disk.image);
            assert_eq!(prefix.history, disk.history);
            assert_eq!(prefix.end, disk.end);
            assert_eq!(prefix.index, disk.index);
            assert_eq!(prefix.tail, disk.tail);
            let branch = fixture.0.join(format!("branch-{tick}.rrr"));
            let mut writer = Writer::from_prefix(&branch, prefix, false).unwrap();
            writer
                .push_blocking(tick + 1, state(999), json!({"race":null}))
                .unwrap();
            let next = writer.finish_retained("completed").unwrap();
            let mut reader = Reader::open_verified(&branch).unwrap();
            reader.seek(tick).unwrap();
            assert_eq!(reader.image, state(tick));
            reader.seek(tick + 1).unwrap();
            assert_eq!(reader.image, state(999));
            assert!(next.prefix(tick + 1, state(999)).is_ok());
        }
        assert!(handoff.prefix(537, state(538)).is_err());
        assert!(handoff.prefix(651, state(651)).is_err());
        fs::rename(&path, fixture.0.join("original.rrr")).unwrap();
        fs::write(&path, b"different recording at the old path").unwrap();
        assert!(handoff.prefix(537, state(537)).is_ok());
        assert!(Prefix::open(&path, 537, state(537)).is_err());
    }

    #[test]
    fn finalized_handoff_rejects_changed_startup_tail_index_and_footer() {
        let fixture = Fixture::new();
        let (path, handoff) = fixture.recording("source.rrr");
        let entries = &handoff.closed.entries;
        let find = |kind: &[u8; 4], tick| {
            entries
                .iter()
                .find(|e| e.kind == *kind && e.tick == tick)
                .unwrap()
                .offset
        };
        let offsets = [
            0,                       // container magic
            find(b"INIT", 0) + 8,    // metadata sequence/header
            find(b"INIT", 0) + 72,   // compressed metadata
            find(b"KEYF", 0) + 72,   // retained initial state
            find(b"KEYF", 500) + 72, // selected anchor
            find(b"TICK", 500) + 72, // selected reconstruction tail
            find(b"INDX", 650) + 72,
            handoff.closed.length - 8, // saved length
        ];
        let mut file = File::options().read(true).write(true).open(&path).unwrap();
        for offset in offsets {
            let mut byte = [0];
            read_exact_at(&file, &mut byte, offset).unwrap();
            file.seek(SeekFrom::Start(offset)).unwrap();
            file.write_all(&[byte[0] ^ 1]).unwrap();
            file.flush().unwrap();
            assert!(
                handoff.prefix(600, state(600)).is_err(),
                "Accepted corruption at {offset}"
            );
            file.seek(SeekFrom::Start(offset)).unwrap();
            file.write_all(&byte).unwrap();
            file.flush().unwrap();
            assert!(handoff.prefix(600, state(600)).is_ok());
        }
        file.set_len(handoff.closed.length - 1).unwrap();
        assert!(handoff.prefix(600, state(600)).is_err());
    }

    #[test]
    fn failed_finalization_never_returns_a_handoff_or_overwrites_a_destination() {
        let fixture = Fixture::new();
        let header = json!({"compatibility":COMPATIBILITY,"observation_schema":5});
        let path = fixture.0.join("worker-error.rrr");
        let mut writer = Writer::new(&path, header.clone(), state(0)).unwrap();
        writer
            .push_blocking(1, state(1), json!({"race":true}))
            .unwrap();
        assert!(writer.finish_retained("completed").is_err());
        assert!(!path.exists());
        assert!(path.with_extension("rrr.partial").exists());

        let path = fixture.0.join("occupied.rrr");
        let writer = Writer::new(&path, header, state(0)).unwrap();
        fs::write(&path, b"preserve this file").unwrap();
        assert!(writer.finish_retained("completed").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"preserve this file");
        assert!(path.with_extension("rrr.partial").exists());
    }
}
