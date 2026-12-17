//! Bounded, reversible live state history. No file access or physics in seeks.
use super::{Captured, LIMIT, count, slice, u32out};
use crate::physics::shared::Shared;
use anyhow::{Context, Result, ensure};
use std::sync::Arc;
use std::{collections::VecDeque, io::Cursor};

const IMAGE_RESERVE: usize = 64 * 1024;

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub ticks: usize,
    /// Retained image, patch and index capacities, excluding temporary capture buffers.
    pub max_bytes: usize,
}
impl Config {
    pub fn seconds(seconds: u32) -> Self {
        Self {
            ticks: seconds as usize * 100,
            max_bytes: LIMIT,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Memory {
    pub image_bytes: usize,
    pub cache_bytes: usize,
    pub patch_bytes: usize,
    pub index_bytes: usize,
    pub transitions: usize,
}
impl Memory {
    pub fn total_bytes(self) -> usize {
        self.image_bytes + self.cache_bytes + self.patch_bytes + self.index_bytes
    }
}

struct Transition {
    // One XOR patch serves both directions, including growing/shrinking images.
    patch: Arc<Vec<u8>>,
}

pub struct History {
    pub config: Config,
    image: Shared<Vec<u8>>,
    identity: Arc<()>,
    oldest: u64,
    newest: u64,
    tick: u64,
    patches: VecDeque<Transition>,
    patch_bytes: usize,
    terrain: Option<Arc<crate::physics::encoding::TerrainCache>>,
}
impl History {
    pub fn new(config: Config, tick: u64, mut image: Vec<u8>) -> Result<Self> {
        ensure!(
            config.ticks > 0 && config.ticks <= 360_000,
            "Invalid rewind duration"
        );
        ensure!(
            config.max_bytes > 0 && config.max_bytes <= LIMIT,
            "Invalid rewind memory limit"
        );
        image.shrink_to_fit();
        ensure!(
            image.len() <= config.max_bytes,
            "Rewind image exceeds memory limit"
        );
        Ok(Self {
            config,
            image: image.into(),
            identity: Arc::new(()),
            oldest: tick,
            newest: tick,
            tick,
            patches: VecDeque::new(),
            patch_bytes: 0,
            terrain: None,
        })
    }
    pub fn range(&self) -> std::ops::RangeInclusive<u64> {
        self.oldest..=self.newest
    }
    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn image(&self) -> &[u8] {
        &self.image
    }
    pub fn memory(&self) -> Memory {
        Memory {
            image_bytes: self.image.capacity(),
            cache_bytes: self.terrain.as_ref().map_or(0, |v| v.retained_bytes()),
            patch_bytes: self.patch_bytes,
            index_bytes: self.patches.capacity() * std::mem::size_of::<Transition>(),
            transitions: self.patches.len(),
        }
    }
    pub fn push_world(
        &mut self,
        tick: u64,
        schema: &super::Schema,
        world: &crate::physics::world::World,
        race: &impl serde::Serialize,
    ) -> Result<()> {
        ensure!(
            self.tick == self.newest && self.newest.checked_add(1) == Some(tick),
            "Nonconsecutive rewind capture"
        );
        // Construct and validate the complete patch before touching retained state.
        let (patch, terrain) =
            schema.capture_patch(world, race, &self.image, self.terrain.as_deref())?;
        apply_reserved(&mut self.image, &patch, self.config.max_bytes)?;
        self.terrain = Some(Arc::new(terrain));
        self.identity = Arc::new(());
        self.retain(tick, Arc::new(patch));
        Ok(())
    }
    pub fn prepare(&self, image: Vec<u8>) -> Result<Captured> {
        let mut captured = Captured::new(self.image.clone(), image)?;
        captured.base = self.identity.clone();
        Ok(captured)
    }
    pub fn push(&mut self, tick: u64, image: Vec<u8>) -> Result<()> {
        let captured = self.prepare(image)?;
        self.push_prepared(tick, &captured)
    }
    pub fn push_prepared(&mut self, tick: u64, captured: &Captured) -> Result<()> {
        ensure!(
            self.tick == self.newest && self.newest.checked_add(1) == Some(tick),
            "Nonconsecutive rewind capture"
        );
        ensure!(
            captured.matches(&self.image, &self.identity),
            "Rewind capture base differs"
        );
        apply_reserved(&mut self.image, &captured.patch, self.config.max_bytes)?;
        self.identity = captured.next.clone();
        self.terrain = captured.terrain.clone();
        self.retain(tick, Arc::clone(&captured.patch));
        Ok(())
    }
    fn retain(&mut self, tick: u64, patch: Arc<Vec<u8>>) {
        self.patch_bytes += patch.capacity();
        self.patches.push_back(Transition { patch });
        if self.image.capacity() + self.terrain.as_ref().map_or(0, |v| v.retained_bytes())
            > self.config.max_bytes
        {
            // The cache is optional: under a small budget fall back to a full
            // capture next time instead of exceeding the retained-memory limit.
            self.terrain = None;
        }
        self.newest = tick;
        self.tick = tick;
        while self.patches.len() > self.config.ticks
            || self.memory().total_bytes() > self.config.max_bytes
        {
            if let Some(old) = self.patches.pop_front() {
                self.patch_bytes -= old.patch.capacity();
                self.oldest += 1;
            } else {
                self.patches.shrink_to_fit();
                break;
            }
        }
        // Release unused index capacity when memory pressure shortened the window.
        if self.memory().total_bytes() > self.config.max_bytes {
            self.patches.shrink_to_fit();
        }
    }
    pub fn seek(&mut self, target: u64) -> Result<()> {
        ensure!(
            self.range().contains(&target),
            "Tick outside retained rewind history"
        );
        if self.tick != target {
            self.terrain = None;
            self.identity = Arc::new(());
        }
        while self.tick != target {
            let forward = self.tick < target;
            let index = (self.tick - self.oldest - u64::from(!forward)) as usize;
            apply_xor(&mut self.image, &self.patches[index].patch, forward)?;
            if forward {
                self.tick += 1;
            } else {
                self.tick -= 1;
            }
        }
        Ok(())
    }
    /// Drop old transitions to share the rewind budget with observation sidecars.
    pub fn trim_before(&mut self, tick: u64) -> Result<()> {
        ensure!(
            tick >= self.oldest && tick <= self.tick,
            "Invalid rewind history trim"
        );
        while self.oldest < tick {
            self.patch_bytes -= self.patches.pop_front().unwrap().patch.capacity();
            self.oldest += 1;
        }
        self.patches.shrink_to_fit();
        Ok(())
    }

    /// Commit a branch at the cursor; discarded future ticks cannot be replayed.
    pub fn branch(&mut self) {
        while self.newest > self.tick {
            self.patch_bytes -= self.patches.pop_back().unwrap().patch.capacity();
            self.newest -= 1;
        }
    }
}

/// Apply a generated patch in place, retaining bounded room for variable tails.
pub(super) fn apply_reserved(image: &mut Vec<u8>, patch: &[u8], limit: usize) -> Result<()> {
    #[cfg(feature = "ai-profile")]
    let _scope = crate::ai_profile::CpuScope::new("history_patch_apply");
    let len = u32::from_le_bytes(patch[4..8].try_into().unwrap()) as usize;
    ensure!(len <= limit, "Replay image exceeds memory limit");
    let target = len.saturating_add(IMAGE_RESERVE).min(limit);
    if len > image.capacity() {
        image.reserve_exact(target - image.len());
    }
    apply_xor(image, patch, true)?;
    if image.capacity() > limit || image.capacity() > target.saturating_add(IMAGE_RESERVE) {
        image.shrink_to(target);
    }
    Ok(())
}
pub fn xor_patch(before: &[u8], after: &[u8]) -> Result<Vec<u8>> {
    xor_patch_ranges(
        before,
        after,
        std::slice::from_ref(&(0..before.len().max(after.len()))),
    )
}
/// Only spans whose source pages changed need a byte comparison. Caller owns
/// the image/cache association and must include moved fields and resized tails.
pub(crate) fn xor_patch_ranges(
    before: &[u8],
    after: &[u8],
    ranges: &[std::ops::Range<usize>],
) -> Result<Vec<u8>> {
    let n = before.len().max(after.len());
    ensure!(n <= LIMIT, "Rewind image limit");
    let mut merged: Vec<std::ops::Range<usize>> = Vec::new();
    for range in ranges {
        ensure!(
            range.start <= range.end && range.end <= n,
            "Invalid changed snapshot span"
        );
        if range.is_empty() {
            continue;
        }
        if let Some(last) = merged.last_mut() {
            ensure!(
                range.start >= last.start,
                "Unordered changed snapshot spans"
            );
            if range.start <= last.end {
                last.end = last.end.max(range.end);
                continue;
            }
        }
        merged.push(range.clone());
    }
    let mut out = Vec::new();
    u32out(&mut out, before.len())?;
    u32out(&mut out, after.len())?;
    for range in merged {
        append_xor(&mut out, before, after, range, 0)?;
    }
    out.shrink_to_fit();
    Ok(out)
}

fn append_xor(
    out: &mut Vec<u8>,
    before: &[u8],
    after: &[u8],
    range: std::ops::Range<usize>,
    offset: usize,
) -> Result<()> {
    let different =
        |i: usize| before.get(i).copied().unwrap_or(0) != after.get(i).copied().unwrap_or(0);
    let end = range.end;
    let mut i = range.start;
    while i < end {
        // Most of the world is unchanged terrain/geometry. Compare whole pages
        // before falling back to small spans around moving records.
        if i + 4096 <= end
            && i + 4096 <= before.len().min(after.len())
            && before[i..i + 4096] == after[i..i + 4096]
        {
            i += 4096;
            continue;
        }
        if i + 64 <= end
            && i + 64 <= before.len().min(after.len())
            && before[i..i + 64] == after[i..i + 64]
        {
            i += 64;
            continue;
        }
        if !different(i) {
            i += 1;
            continue;
        }
        let start = i;
        let mut last = i + 1;
        i += 1;
        while i < end {
            if different(i) {
                last = i + 1;
            }
            if i.saturating_sub(last) > 12 {
                break;
            }
            i += 1;
        }
        i = last;
        u32out(out, offset + start)?;
        u32out(out, i - start)?;
        out.extend(
            (start..i)
                .map(|p| before.get(p).copied().unwrap_or(0) ^ after.get(p).copied().unwrap_or(0)),
        );
    }
    Ok(())
}

/// Builds the same reversible image format without materializing a second world.
/// Unchanged shared pages advance the cursor without reading or copying bytes.
pub(crate) struct PatchBuilder<'a> {
    before: &'a [u8],
    out: Vec<u8>,
    position: usize,
}
impl<'a> PatchBuilder<'a> {
    pub(crate) fn new(before: &'a [u8]) -> Self {
        Self {
            before,
            out: vec![0; 8],
            position: 0,
        }
    }
    pub(crate) fn position(&self) -> usize {
        self.position
    }
    pub(crate) fn write(&mut self, bytes: &[u8]) -> Result<()> {
        #[cfg(feature = "ai-profile")]
        let _scope = crate::ai_profile::CpuScope::new("history_patch_generate");
        let end = self
            .position
            .checked_add(bytes.len())
            .context("Snapshot size overflow")?;
        ensure!(end <= LIMIT, "Rewind image limit");
        let old = self
            .before
            .get(self.position..end.min(self.before.len()))
            .unwrap_or_default();
        append_xor(&mut self.out, old, bytes, 0..bytes.len(), self.position)?;
        self.position = end;
        Ok(())
    }
    pub(crate) fn skip(&mut self, bytes: usize) -> Result<()> {
        let end = self
            .position
            .checked_add(bytes)
            .context("Snapshot size overflow")?;
        ensure!(
            end <= self.before.len(),
            "Unchanged snapshot span outside image"
        );
        self.position = end;
        Ok(())
    }
    pub(crate) fn finish(mut self) -> Result<Vec<u8>> {
        #[cfg(feature = "ai-profile")]
        let _scope = crate::ai_profile::CpuScope::new("history_patch_generate");
        if self.position < self.before.len() {
            append_xor(
                &mut self.out,
                &self.before[self.position..],
                &[],
                0..self.before.len() - self.position,
                self.position,
            )?;
        }
        self.out[..4].copy_from_slice(&u32::try_from(self.before.len())?.to_le_bytes());
        self.out[4..8].copy_from_slice(&u32::try_from(self.position)?.to_le_bytes());
        self.out.shrink_to_fit();
        Ok(self.out)
    }
}

impl crate::physics::encoding::PatchSink for PatchBuilder<'_> {
    fn position(&self) -> usize {
        self.position()
    }
    fn skip(&mut self, len: usize) -> Result<()> {
        PatchBuilder::skip(self, len)
    }
    fn write(&mut self, bytes: &[u8]) -> Result<()> {
        PatchBuilder::write(self, bytes)
    }
}
/// Changed byte indices relative to a selected payload. XOR zeroes in merged
/// spans are ignored, so unchanged terrain does not trigger a GPU revision.
pub(super) fn changed_indices(patch: &[u8], span: &std::ops::Range<usize>) -> Result<Vec<usize>> {
    let mut cursor = Cursor::new(patch);
    count(&mut cursor)?;
    count(&mut cursor)?;
    let mut indices = Vec::new();
    while cursor.position() < patch.len() as u64 {
        let start = count(&mut cursor)?;
        let data = slice(&mut cursor)?;
        let low = start.max(span.start);
        let high = (start + data.len()).min(span.end);
        for at in low..high {
            if data[at - start] != 0 {
                indices.push(at - span.start);
            }
        }
    }
    Ok(indices)
}
pub fn apply_xor(image: &mut Vec<u8>, patch: &[u8], forward: bool) -> Result<()> {
    let mut cursor = Cursor::new(patch);
    let before = count(&mut cursor)?;
    let after = count(&mut cursor)?;
    let (source, target) = if forward {
        (before, after)
    } else {
        (after, before)
    };
    ensure!(image.len() == source, "Rewind image length mismatch");
    ensure!(before.max(after) <= LIMIT, "Rewind image limit");
    let mut end = 0;
    while cursor.position() < patch.len() as u64 {
        let start = count(&mut cursor)?;
        let data = slice(&mut cursor)?;
        ensure!(
            !data.is_empty()
                && start >= end
                && start <= before.max(after)
                && data.len() <= before.max(after) - start,
            "Invalid XOR patch"
        );
        if source > target {
            ensure!(
                image[end.max(target)..start.max(target)]
                    .iter()
                    .all(|v| *v == 0),
                "Missing XOR tail bytes"
            );
            for (i, value) in data.iter().enumerate() {
                if start + i >= target {
                    ensure!(*value == image[start + i], "Invalid XOR tail bytes");
                }
            }
        }
        end = start + data.len();
    }
    if source > target {
        ensure!(
            image[end.max(target)..source].iter().all(|v| *v == 0),
            "Missing XOR tail bytes"
        );
    }
    image.resize(before.max(after), 0);
    cursor.set_position(8);
    while cursor.position() < patch.len() as u64 {
        let start = count(&mut cursor)?;
        let data = slice(&mut cursor)?;
        for (value, xor) in image[start..start + data.len()].iter_mut().zip(data) {
            *value ^= xor;
        }
    }
    image.truncate(target);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streamed_patches_roundtrip_growth_shrinkage_and_page_boundaries() {
        let before: Vec<u8> = (0..10000).map(|i| (i % 251) as u8).collect();
        for size in [0, 1, 63, 64, 4095, 4096, 9999, 10000, 12000] {
            let mut after = before.clone();
            after.resize(size, 37);
            for index in [0, 63, 64, 4095, 4096, 9998, 11000] {
                if let Some(v) = after.get_mut(index) {
                    *v ^= 17;
                }
            }
            for chunk in [1, 63, 4096, 5000] {
                let mut builder = PatchBuilder::new(&before);
                for bytes in after.chunks(chunk) {
                    builder.write(bytes).unwrap();
                }
                let patch = builder.finish().unwrap();
                let mut image = before.clone();
                apply_xor(&mut image, &patch, true).unwrap();
                assert_eq!(image, after);
                apply_xor(&mut image, &patch, false).unwrap();
                assert_eq!(image, before);
            }
        }
        let mut builder = PatchBuilder::new(&before);
        builder.skip(before.len()).unwrap();
        assert!(builder.skip(1).is_err());
        assert_eq!(builder.finish().unwrap().len(), 8);
    }
    #[test]
    fn prepared_patch_respects_smaller_history_budget() {
        let before = vec![0; 4096];
        let after = vec![7; 4096];
        let mut history = History::new(
            Config {
                ticks: 100,
                max_bytes: 8192,
            },
            0,
            before.clone(),
        )
        .unwrap();
        let captured = Captured::new(before.into(), after.clone()).unwrap();
        history.push_prepared(1, &captured).unwrap();
        assert_eq!(history.image(), after);
        assert!(history.memory().total_bytes() <= history.config.max_bytes);
    }

    #[test]
    fn recording_and_rewind_share_patches_and_update_images_in_place() {
        use crate::recording::{COMPATIBILITY, Reader, Writer};
        use serde_json::json;
        let path =
            std::env::temp_dir().join(format!("shared-capture-{}.rrr", crate::profiles::new_id()));
        let header = json!({"compatibility":COMPATIBILITY,"observation_schema":5,"schema":{"fields":[["/test","raw"]],"constants":[]}});
        let mut writer = Writer::new(&path, header, vec![0; 4096]).unwrap();
        let mut history = History::new(Config::seconds(1), 0, vec![0; 4096]).unwrap();
        for tick in 1..=12 {
            let old_pointer = writer.previous.as_ptr();
            let history_pointer = history.image.as_ptr();
            let image = vec![tick as u8; 4096];
            let captured = writer.prepare(image).unwrap();
            let patch = Arc::clone(&captured.patch);
            history.push_prepared(tick, &captured).unwrap();
            assert!(Arc::ptr_eq(&history.patches.back().unwrap().patch, &patch));
            writer
                .push_prepared(tick, captured, json!({"race":null}), true)
                .unwrap();
            assert_eq!(writer.previous.as_ptr(), old_pointer);
            assert_eq!(history.image.as_ptr(), history_pointer);
            assert_eq!(*writer.previous, *history.image);
            assert!(Arc::ptr_eq(&writer.identity, &history.identity));
        }
        let bad = Captured::new(vec![99; 4096].into(), vec![0; 4096]).unwrap();
        assert!(history.push_prepared(13, &bad).is_err());
        assert_eq!(history.tick(), 12);
        // A seek must invalidate lineage even when the cursor returns to a
        // branch with the same tick number. Stale patches must not be accepted.
        let stale = writer.prepare(vec![13; 4096]).unwrap();
        history.seek(5).unwrap();
        history.branch();
        assert!(history.push_prepared(6, &stale).is_err());
        assert_eq!(history.image(), vec![5; 4096]);
        drop(stale);
        writer.finish("completed").unwrap();
        let mut reader = Reader::open(&path).unwrap();
        for tick in [0, 5, 3, 4, 1] {
            history.seek(tick).unwrap();
            reader.seek(tick).unwrap();
            assert_eq!(history.image(), reader.image);
        }
        drop(reader);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn fixed_width_history_retains_thirty_seconds_and_branches_exactly() {
        fn image(tick: u64) -> Vec<u8> {
            let mut image = tick.to_le_bytes().to_vec();
            image.extend(b"Repeated checkpoint and pit state for multiple race cars".repeat(1024));
            image.extend((-0_f64).to_le_bytes());
            image.extend(tick.to_le_bytes());
            image
        }
        let config = Config {
            ticks: 3000,
            max_bytes: 4 * 1024 * 1024,
        };
        let mut history = History::new(config, 0, image(0)).unwrap();
        for tick in 1..=3000 {
            history.push(tick, image(tick)).unwrap();
            assert!(history.memory().total_bytes() <= config.max_bytes);
        }
        assert_eq!(history.range(), 0..=3000);
        for tick in [0, 1, 1500, 2999, 3000, 1500] {
            history.seek(tick).unwrap();
            assert_eq!(history.image(), image(tick));
        }
        history.branch();
        history.push(1501, vec![7]).unwrap();
        history.push(1502, vec![7, 8]).unwrap();
        history.trim_before(1480).unwrap();
        for (tick, expected) in [
            (1480, image(1480)),
            (1502, vec![7, 8]),
            (1500, image(1500)),
            (1501, vec![7]),
        ] {
            history.seek(tick).unwrap();
            assert_eq!(history.image(), expected);
        }
        assert!(history.seek(1479).is_err());
        assert!(history.seek(1503).is_err());
    }

    #[test]
    fn malformed_xor_patches_leave_the_image_unchanged() {
        let mut image = vec![1, 2, 3];
        let original = image.clone();
        let valid = xor_patch(&image, &[9, 2]).unwrap();
        for end in 0..valid.len() {
            let mut image = original.clone();
            if apply_xor(&mut image, &valid[..end], true).is_err() {
                assert_eq!(image, original);
            }
        }
        let mut invalid = valid;
        u32out(&mut invalid, 3).unwrap();
        u32out(&mut invalid, 1).unwrap();
        invalid.push(9);
        assert!(apply_xor(&mut image, &invalid, true).is_err());
        assert_eq!(image, original);
    }
    #[test]
    fn bidirectional_history_preserves_resizing_bits_and_branching() {
        let images = [
            vec![0, 128, 0, 255],
            vec![0, 128, 9, 0, 1],
            vec![],
            vec![255, 0],
        ];
        let mut history = History::new(Config::seconds(5), 40, images[0].clone()).unwrap();
        for (i, image) in images.iter().enumerate().skip(1) {
            history.push(40 + i as u64, image.clone()).unwrap();
        }
        for tick in [40, 43, 41, 42, 40, 43, 41] {
            history.seek(tick).unwrap();
            assert_eq!(history.image(), images[(tick - 40) as usize]);
        }
        assert!(history.seek(39).is_err());
        assert_eq!(history.tick(), 41);
        assert!(history.push(42, vec![7]).is_err());
        history.branch();
        history.push(42, vec![7]).unwrap();
        assert!(history.seek(43).is_err());
        history.seek(40).unwrap();
        assert_eq!(history.image(), images[0]);
        history.seek(42).unwrap();
        assert_eq!(history.image(), [7]);
    }
    #[test]
    fn time_and_allocated_memory_bound_the_retained_window() {
        for config in [
            Config {
                ticks: 3,
                max_bytes: 4096,
            },
            Config {
                ticks: 100,
                max_bytes: 100,
            },
        ] {
            let mut history = History::new(config, 0, vec![0; 40]).unwrap();
            for tick in 1..=20 {
                history.push(tick, vec![tick as u8; 40]).unwrap();
                assert!(history.memory().total_bytes() <= config.max_bytes);
                assert!(history.memory().transitions <= config.ticks);
            }
            let oldest = *history.range().start();
            history.seek(oldest).unwrap();
            assert_eq!(history.image(), vec![oldest as u8; 40]);
        }
        assert!(History::new(Config::seconds(0), 0, vec![]).is_err());
    }

    #[test]
    fn explicit_trimming_keeps_retained_ticks_bidirectional() {
        let mut history = History::new(Config::seconds(5), 0, vec![0]).unwrap();
        for tick in 1..=10 {
            history.push(tick, vec![tick as u8]).unwrap();
        }
        history.trim_before(4).unwrap();
        assert_eq!(history.range(), 4..=10);
        assert!(history.seek(3).is_err());
        for tick in [4, 10, 7, 4] {
            history.seek(tick).unwrap();
            assert_eq!(history.image(), [tick as u8]);
        }
        assert!(history.trim_before(5).is_err()); // Cannot trim past the cursor.
        assert!(history.trim_before(3).is_err());
        assert_eq!(history.range(), 4..=10);
    }
}
