//! Strict `.car` pack reading and writing for the editor.
//!
//! Layout: `u32 1344`, `u32 count`, `count` records, an optional `RRHDGLB`
//! extension (see docs/FORMATS.md) and any unknown trailing bytes. Writing
//! re-reads the result with both this reader and the game's loader before
//! anything is published.
use super::{Authored, Car, Document, Hd, Imported, Overrides, Trailer, glb};
use crate::assets::{
    car::{self as game_car, MAX_PACK_BYTES},
    car_hd::{self, Entry, MAGIC, Manifest},
    sha256,
};
use crate::physics::records::Definition;
use anyhow::{Context, Result, bail, ensure};
use std::{collections::BTreeMap, sync::Arc};

const RECORD: usize = 1344;

pub fn read(bytes: &[u8]) -> Result<Document> {
    ensure!(bytes.len() <= MAX_PACK_BYTES, "Car pack exceeds 16 MiB");
    ensure!(bytes.len() >= 8, "Not a GeneRally car pack");
    let stride = u32::from_le_bytes(bytes[0..4].try_into()?) as usize;
    let count = u32::from_le_bytes(bytes[4..8].try_into()?) as usize;
    ensure!(
        stride == RECORD
            && count > 0
            && count <= super::MAX_CARS
            && 8 + count * RECORD <= bytes.len(),
        "Expected a standard GR1 .car header and complete records"
    );
    let mut cars = Vec::with_capacity(count);
    for i in 0..count {
        let raw = &bytes[8 + i * RECORD..8 + (i + 1) * RECORD];
        let car = game_car::Car::decode(raw).with_context(|| format!("Car {}", i + 1))?;
        car.validate_visual()
            .with_context(|| format!("Car {} has an invalid mesh", i + 1))?;
        cars.push(Car::new(Definition::from_bytes(raw)?));
    }
    let mut rest = &bytes[8 + count * RECORD..];
    if rest.starts_with(MAGIC) {
        let (manifest, payload, after) = car_hd::envelope(rest)?;
        ensure!(
            !manifest.models.is_empty() && manifest.models.len() <= count,
            "Invalid HD manifest"
        );
        for entry in &manifest.models {
            let i = entry.car_index;
            ensure!(
                i < count && cars[i].hd.is_none(),
                "Invalid or duplicate HD car index {i}"
            );
            let data = entry
                .payload_offset
                .checked_add(entry.payload_length)
                .filter(|_| entry.payload_length > 0)
                .and_then(|end| payload.get(entry.payload_offset..end))
                .with_context(|| format!("HD payload range for car {} is invalid", i + 1))?;
            ensure!(
                sha256(data) == entry.payload_sha256,
                "HD checksum mismatch for car {}",
                i + 1
            );
            ensure!(
                cars[i].appearance() == entry.appearance_sha256,
                "Car {}'s SD appearance no longer matches its HD model. \
                 The game shows SD for it; remove or re-attach the model in a copy of this pack",
                i + 1
            );
            cars[i].hd = Some(
                attachment(data, entry).with_context(|| format!("HD model for car {}", i + 1))?,
            );
        }
        rest = after;
    }
    let trailer = (!rest.is_empty()).then(|| Trailer {
        owner: cars[0].id,
        bytes: Arc::from(rest),
    });
    Ok(Document { cars, trailer })
}

fn attachment(bytes: &[u8], entry: &Entry) -> Result<Hd> {
    let overrides = Overrides::from_entry(entry);
    if overrides == Overrides::default()
        && let Some(authored) = glb::editable(bytes)
    {
        return Ok(Hd::Authored(authored));
    }
    Ok(Hd::Imported(Imported::new(
        Arc::from(bytes),
        overrides,
        entry.appearance_sha256.clone(),
        None,
    )?))
}

/// Encode a pack. Fails, without partial output, on any stale imported
/// binding, invalid authored body or size overflow.
pub fn write(doc: &Document, palette: &[[u8; 3]]) -> Result<Vec<u8>> {
    ensure!(
        !doc.cars.is_empty() && doc.cars.len() <= super::MAX_CARS,
        "A pack holds 1–{} cars",
        super::MAX_CARS
    );
    let mut out = Vec::with_capacity(8 + doc.cars.len() * RECORD);
    out.extend_from_slice(&(RECORD as u32).to_le_bytes());
    out.extend_from_slice(&(doc.cars.len() as u32).to_le_bytes());
    for car in &doc.cars {
        out.extend_from_slice(&car.record.raw);
    }
    let mut models = vec![];
    let mut payload: Vec<u8> = vec![];
    let mut offsets: BTreeMap<String, usize> = BTreeMap::new();
    for (i, car) in doc.cars.iter().enumerate() {
        let (bytes, overrides) = match &car.hd {
            None => continue,
            Some(Hd::Authored(a)) => (
                glb::encode_body(a, palette)
                    .with_context(|| format!("Car {} ({})", i + 1, car.name()))?,
                Overrides::default(),
            ),
            Some(Hd::Imported(m)) => {
                ensure!(
                    m.binding == car.appearance(),
                    "Car {} ({}): the SD appearance changed after its HD GLB was attached. \
                     Undo the SD change or attach the GLB again",
                    i + 1,
                    car.name()
                );
                (m.bytes.to_vec(), m.overrides.clone())
            }
        };
        let hash = sha256(&bytes);
        let offset = *offsets.entry(hash.clone()).or_insert_with(|| {
            payload.extend_from_slice(&bytes);
            payload.len() - bytes.len()
        });
        models.push(Entry {
            car_index: i,
            appearance_sha256: car.appearance(),
            payload_offset: offset,
            payload_length: bytes.len(),
            payload_sha256: hash,
            ..overrides.entry()
        });
    }
    if !models.is_empty() {
        let json = serde_json::to_vec(&Manifest { models })?;
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&u32::try_from(json.len())?.to_le_bytes());
        out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        out.extend_from_slice(&json);
        out.extend_from_slice(&payload);
    }
    if let Some(trailer) = &doc.trailer
        && doc.car(trailer.owner).is_some()
    {
        out.extend_from_slice(&trailer.bytes);
    }
    ensure!(
        out.len() <= MAX_PACK_BYTES,
        "Car pack would be {:.1} MiB; the limit is 16 MiB",
        out.len() as f64 / 1048576.
    );
    verify(doc, &out)?;
    Ok(out)
}

/// Both readers must accept the output and attach every HD model.
fn verify(doc: &Document, bytes: &[u8]) -> Result<()> {
    let reread = read(bytes).context("Saved pack failed to reopen")?;
    ensure!(
        reread.cars.len() == doc.cars.len()
            && reread
                .cars
                .iter()
                .zip(&doc.cars)
                .all(|(a, b)| a.record == b.record && a.hd.is_some() == b.hd.is_some()),
        "Saved pack differs after reopening"
    );
    let game = game_car::decode_pack(bytes)?;
    for (i, (car, source)) in game.iter().zip(&doc.cars).enumerate() {
        if let Some(warning) = &car.hd_warning {
            bail!(
                "Car {}: the game would ignore its HD model: {warning}",
                i + 1
            );
        }
        ensure!(
            car.hd.is_some() == source.hd.is_some(),
            "Car {}: the game would not load its HD model",
            i + 1
        );
    }
    Ok(())
}

/// Cars from another pack, with fresh identities and no unknown trailer.
pub fn import_cars(bytes: &[u8]) -> Result<Vec<Car>> {
    Ok(read(bytes)?.cars)
}

impl Authored {
    pub fn glb(&self, palette: &[[u8; 3]]) -> Result<Vec<u8>> {
        glb::encode_body(self, palette)
    }
}

/// Encode, verify and atomically publish a pack. `expected` holds the
/// destination's bytes when it was chosen; a concurrent change aborts.
pub fn save(
    doc: &Document,
    path: &std::path::Path,
    expected: Option<&[u8]>,
    palette: &[[u8; 3]],
) -> Result<Vec<u8>> {
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("car")),
        "Save with a .car extension"
    );
    let bytes = write(doc, palette)?;
    crate::file_publish::publish_checked(path, &bytes, expected, MAX_PACK_BYTES, "car")?;
    Ok(bytes)
}

/// Write a standalone file (GLB export) without overwriting unexpectedly.
pub fn export(path: &std::path::Path, bytes: &[u8], expected: Option<&[u8]>) -> Result<()> {
    crate::file_publish::publish_checked(path, bytes, expected, MAX_PACK_BYTES, "export")
}
