use crate::assets::{
    records::{read_bounded, replace},
    track::{MAX_SIZE, Track},
};
use anyhow::{Result, ensure};
use std::path::Path;

const HEADER: usize = 105;
const CAR: usize = 1344;
const DATES: usize = HEADER + 7 * CAR;
const TRAILER: usize = DATES + 7 * 16;

pub struct Lap {
    pub centiseconds: u64,
    pub driver: String,
    pub car_definition: Vec<u8>,
    pub unix_ms: u64,
}

pub struct Saved {
    pub previous: super::Records,
    pub records: super::Records,
    pub changed: bool,
}

#[derive(Clone, PartialEq, Eq)]
struct Entry {
    time: u16,
    driver: [u8; 13],
    car: [u8; CAR],
    date: [u8; 16],
}

fn stored<const N: usize>(bytes: &[u8], offset: usize) -> [u8; N] {
    let mut result = [0; N];
    if let Some(bytes) = bytes.get(offset..) {
        let count = bytes.len().min(N);
        result[..count].copy_from_slice(&bytes[..count]);
    }
    result
}

fn driver_name(name: &str) -> [u8; 13] {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_control() || c == '\u{00ad}' || c == '\u{00a0}' {
                ' '
            } else {
                c
            }
        })
        .collect();
    let name = clean.trim();
    let name = if name.is_empty() { "Driver" } else { name };
    let mut result = [0; 13];
    for (i, c) in name.chars().take(12).enumerate() {
        result[i] = (1..=255u8)
            .find(|&b| crate::assets::cp1252(&[b], false).is_ok_and(|s| s.starts_with(c)))
            .unwrap_or(b'?');
    }
    result
}

fn timestamp(unix_ms: u64) -> Result<[u8; 16]> {
    let seconds = unix_ms / 1000;
    let date = crate::track_records::date(seconds);
    let parts: Vec<u16> = date
        .split('-')
        .map(str::parse)
        .collect::<std::result::Result<_, _>>()?;
    ensure!(
        parts.len() == 3 && (1601..=30827).contains(&parts[0]),
        "Record date is outside SYSTEMTIME range"
    );
    let day_seconds = seconds % 86400;
    let fields = [
        parts[0],
        parts[1],
        ((seconds / 86400 + 4) % 7) as u16,
        parts[2],
        (day_seconds / 3600) as u16,
        (day_seconds / 60 % 60) as u16,
        (day_seconds % 60) as u16,
        (unix_ms % 1000) as u16,
    ];
    let mut bytes = [0; 16];
    for (field, out) in fields.into_iter().zip(bytes.as_chunks_mut::<2>().0) {
        *out = field.to_le_bytes();
    }
    Ok(bytes)
}

impl Entry {
    fn new(lap: &Lap) -> Result<Option<Self>> {
        let Ok(time) = u16::try_from(lap.centiseconds) else {
            return Ok(None);
        };
        if time == 0 {
            return Ok(None);
        }
        ensure!(
            lap.car_definition.len() == CAR,
            "Record car must contain exactly 1344 bytes"
        );
        let car = crate::assets::car::Car::decode(&lap.car_definition)?;
        car.validate_visual()?;
        Ok(Some(Self {
            time,
            driver: driver_name(&lap.driver),
            car: lap.car_definition.as_slice().try_into()?,
            date: timestamp(lap.unix_ms)?,
        }))
    }
}

/// Merge eligible laps into the seven saved slots. Repeating the same captured
/// laps is idempotent; equal times retain existing entries first.
pub fn save(path: &Path, course_sha256: &str, laps: &[Lap]) -> Result<Saved> {
    let path = path.canonicalize()?;
    let original = read_bounded(&path, MAX_SIZE)?;
    let track = Track::decode(&original)?;
    ensure!(
        track.gr2.is_none(),
        "GR2 source files are read-only; cannot write GR1 records"
    );
    ensure!(
        track.course_sha256() == course_sha256,
        "Track course changed since race launch"
    );
    let previous = track.records();
    let trailer = &original[track.main_end..];
    let mut entries: Vec<_> = (0..7)
        .filter_map(|slot| {
            let time = previous.slots[slot].as_ref()?.centiseconds as u16;
            Some(Entry {
                time,
                driver: stored(trailer, 14 + slot * 13),
                car: stored(trailer, HEADER + slot * CAR),
                date: stored(trailer, DATES + slot * 16),
            })
        })
        .collect();
    let before = entries.clone();
    let mut seen = Vec::new();
    for lap in laps {
        if let Some(entry) = Entry::new(lap)? {
            seen.push(entry.clone());
            let count = seen.iter().filter(|e| **e == entry).count();
            if entries.iter().filter(|e| **e == entry).count() < count {
                entries.push(entry);
            }
        }
    }
    if entries == before {
        return Ok(Saved {
            records: previous.clone(),
            previous,
            changed: false,
        });
    }
    entries.sort_by_key(|entry| entry.time);
    entries.truncate(7);
    if entries == before {
        return Ok(Saved {
            records: previous.clone(),
            previous,
            changed: false,
        });
    }
    let mut updated = original.clone();
    updated.resize(updated.len().max(track.main_end + TRAILER), 0);
    let trailer = &mut updated[track.main_end..];
    for slot in 0..7 {
        let entry = entries.get(slot);
        trailer[slot * 2..slot * 2 + 2]
            .copy_from_slice(&entry.map_or(6000, |e| e.time).to_le_bytes());
        trailer[14 + slot * 13..14 + (slot + 1) * 13]
            .copy_from_slice(&entry.map_or([0; 13], |e| e.driver));
        if let Some(entry) = entry {
            trailer[HEADER + slot * CAR..HEADER + (slot + 1) * CAR].copy_from_slice(&entry.car);
            trailer[DATES + slot * 16..DATES + (slot + 1) * 16].copy_from_slice(&entry.date);
        }
    }
    ensure!(
        updated.len() <= MAX_SIZE,
        "Updated track exceeds size limit"
    );
    let records = Track::decode(&updated)?.records();
    replace(&path, &original, &updated)?;
    Ok(Saved {
        previous,
        records,
        changed: true,
    })
}
