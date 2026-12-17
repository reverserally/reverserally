//! Lossless dynamic network state. Immutable context is admitted once in Welcome.
//! Native particles and drawing buffers remain simulation dependencies because
//! they consume the shared physical RNG. The five rasters travel by page: an
//! image keeps the world's copy-on-write pages, and a snapshot patches only
//! the pages that differ from the image it is relative to.
use crate::{
    physics::{
        encoding::Plan,
        pit_traffic::PitTraffic,
        rasters::{self, Rasters},
        records::PitRecord,
        world::World,
    },
    recording::{
        self, Schema,
        rewind::{apply_xor, xor_patch},
    },
};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read};

const MAGIC: &[u8; 4] = b"NPS5";
/// Hex digits of an image hash.
const HASH: usize = 64;
/// XOR spans of one page are at most the page plus 16 bytes; each page
/// patch also carries its index and length.
const PAGE_OVERHEAD: usize = 24;
/// The largest snapshot payload: a state patch and a patch of every page of
/// the largest supported rasters. Ordinary snapshots stay below 100 KiB.
pub const MAX_PAYLOAD: usize = 8
    + super::replication::MAX_IMAGE
    + 16
    + rasters::MAX_BYTES
    + rasters::MAX_PAGES * PAGE_OVERHEAD;
// Every page of a 2048x2048 surface, each patched in full, stays below the
// transport's 32 MiB wire bound.
const _: () = assert!(MAX_PAYLOAD < 30 * 1024 * 1024);

/// Check the surface before lobby Ready/admission. Both GR1 and GR2 sizes
/// are supported; their rasters travel by page.
pub fn validate_surface_dimensions(cells: usize) -> Result<()> {
    ensure!(
        crate::terrain_data::valid_surface_len(cells),
        "Unsupported multiplayer surface dimensions"
    );
    Ok(())
}

/// One network image: every changing field except the rasters, the world's
/// shared raster pages, and a SHA-256 per page, so a new image hashes only
/// the pages that changed. Retaining an image costs only the pages the world
/// writes afterwards.
#[derive(Clone, Debug)]
pub struct Image {
    state: Vec<u8>,
    rasters: Rasters,
    pages: Vec<[u8; 32]>,
    hash: String,
}
impl Image {
    /// `previous`, when it has the same raster shape, supplies the hashes of
    /// pages still shared with it.
    pub(crate) fn new(state: Vec<u8>, rasters: Rasters, previous: Option<&Image>) -> Result<Self> {
        let pages = match previous.filter(|p| p.rasters.lengths() == rasters.lengths()) {
            Some(previous) => {
                let mut pages = previous.pages.clone();
                for index in rasters.changed_pages(&previous.rasters) {
                    pages[index] = Sha256::digest(rasters.page(index)?).into();
                }
                pages
            }
            None => (0..rasters.page_count())
                .map(|index| Ok(Sha256::digest(rasters.page(index)?).into()))
                .collect::<Result<_>>()?,
        };
        let hash = root(&state, &pages);
        Ok(Self {
            state,
            rasters,
            pages,
            hash,
        })
    }
    /// SHA-256 over the state and every page hash.
    pub fn hash(&self) -> &str {
        &self.hash
    }
    pub fn state(&self) -> &[u8] {
        &self.state
    }
    pub fn rasters(&self) -> &Rasters {
        &self.rasters
    }
    /// Memory this image holds beyond `previous`: its state, its page hashes
    /// and the raster pages it does not share with `previous`.
    pub fn retained_since(&self, previous: &Image) -> usize {
        self.state.len() + self.pages.len() * 32 + self.rasters.retained_since(&previous.rasters)
    }
    /// The patch that turns `base` into this image. Pages shared with `base`
    /// are skipped without reading them.
    pub fn encode(&self, base: &Image) -> Result<Vec<u8>> {
        ensure!(
            self.rasters.lengths() == base.rasters.lengths(),
            "Network rasters changed shape"
        );
        let mut out = Vec::new();
        blob(&mut out, &xor_patch(&base.state, &self.state)?)?;
        let count_at = out.len();
        out.extend([0; 4]);
        let mut count = 0_u32;
        for index in self.rasters.changed_pages(&base.rasters) {
            // A rewritten page can hold the same bytes again.
            if self.pages[index] == base.pages[index] {
                continue;
            }
            let patch = xor_patch(&base.rasters.page(index)?, &self.rasters.page(index)?)?;
            out.extend(u32::try_from(index)?.to_le_bytes());
            blob(&mut out, &patch)?;
            count += 1;
        }
        out[count_at..count_at + 4].copy_from_slice(&count.to_le_bytes());
        ensure!(out.len() <= MAX_PAYLOAD, "Network snapshot patch too large");
        Ok(out)
    }
    /// Take `other`'s page wherever this image holds the same bytes in its
    /// own allocation. A guest decodes each snapshot from an older baseline,
    /// so without this consecutive images would share no page the baseline
    /// lacks, and each would cost every page changed since that baseline
    /// instead of the pages changed since the previous snapshot.
    pub fn share_pages(&mut self, other: &Image) -> Result<()> {
        if self.rasters.lengths() != other.rasters.lengths() {
            return Ok(());
        }
        for index in self.rasters.changed_pages(&other.rasters) {
            if self.pages[index] == other.pages[index] {
                self.rasters.share_page(&other.rasters, index)?;
            }
        }
        Ok(())
    }
    /// Apply a patch from [`Image::encode`] to `base`. Every written page is
    /// validated and rehashed; unchanged pages keep `base`'s pages and hashes.
    pub fn decode(base: &Image, payload: &[u8], hash: &str) -> Result<Self> {
        ensure!(
            payload.len() <= MAX_PAYLOAD,
            "Network snapshot patch too large"
        );
        let mut c = Cursor::new(payload);
        let state_patch = read_slice(&mut c)?;
        let target = patch_lengths(state_patch)?.1;
        ensure!(
            target > 0 && target <= super::replication::MAX_IMAGE,
            "Network state exceeds image limit"
        );
        let mut state = base.state.clone();
        apply_xor(&mut state, state_patch, true)?;
        ensure!(state.starts_with(MAGIC), "Unknown network state schema");
        let count = number(&mut c)?;
        ensure!(
            count <= base.rasters.page_count(),
            "Too many network raster pages"
        );
        let mut rasters = base.rasters.clone();
        let mut pages = base.pages.clone();
        let mut previous = None;
        for _ in 0..count {
            let index = number(&mut c)?;
            ensure!(
                previous.is_none_or(|p| p < index),
                "Unordered network raster pages"
            );
            previous = Some(index);
            let length = base
                .rasters
                .page_len(index)
                .context("Network raster page out of range")?;
            let patch = read_slice(&mut c)?;
            ensure!(
                patch_lengths(patch)? == (length, length),
                "Network raster page length differs"
            );
            let mut bytes = base.rasters.page(index)?.into_owned();
            apply_xor(&mut bytes, patch, true)?;
            rasters.set_page(index, &bytes)?;
            pages[index] = Sha256::digest(&bytes).into();
        }
        ensure!(
            c.position() as usize == payload.len(),
            "Trailing network snapshot data"
        );
        let hash_now = root(&state, &pages);
        ensure!(hash_now == hash, "Snapshot content hash mismatch");
        Ok(Self {
            state,
            rasters,
            pages,
            hash: hash_now,
        })
    }
}
fn root(state: &[u8], pages: &[[u8; 32]]) -> String {
    let mut hash = Sha256::new();
    hash.update(MAGIC);
    hash.update(Sha256::digest(state));
    for page in pages {
        hash.update(page);
    }
    crate::assets::hex(&hash.finalize())
}
fn patch_lengths(patch: &[u8]) -> Result<(usize, usize)> {
    let header = patch.get(..8).context("Truncated snapshot patch")?;
    Ok((
        u32::from_le_bytes(header[..4].try_into()?) as usize,
        u32::from_le_bytes(header[4..].try_into()?) as usize,
    ))
}

pub struct State {
    plan: Plan,
    selected: Vec<usize>,
    /// Admission bytes of every schema field; raster fields stay empty.
    initial: Vec<Vec<u8>>,
    objects: usize,
    cones: Vec<usize>,
    pits: usize,
    pit_traffic: Option<usize>,
    lengths: [usize; 5],
    /// Schema positions of the raster fields, in [`rasters::PATHS`] order.
    raster_fields: [usize; 5],
}
/// Every field a race can change, as rewind and replay capture it. Rasters
/// travel by page, and cones and pits have compact encodings.
fn dynamic(path: &str) -> bool {
    crate::physics::persistence::snapshot_mutable(path)
        && !matches!(path, "/objects" | "/pits")
        && !rasters::PATHS.contains(&path)
}
impl State {
    pub fn new(world: &World) -> Result<Self> {
        validate_surface_dimensions(world.material.len())?;
        ensure!(
            (1..=super::CAR_LIMIT).contains(&world.cars.len()),
            "Invalid network roster size"
        );
        let schema = Schema::new(world);
        let image = schema.capture(world, &())?;
        let mut cursor = Cursor::new(image.as_slice());
        let mut initial = schema
            .fields()
            .iter()
            .map(|_| read_blob(&mut cursor))
            .collect::<Result<Vec<_>>>()?;
        let position = |path: &str| {
            schema
                .fields()
                .iter()
                .position(|(p, _)| p == path)
                .with_context(|| format!("Missing network field {path}"))
        };
        let mut raster_fields = [0; 5];
        for (field, path) in raster_fields.iter_mut().zip(rasters::PATHS) {
            *field = position(path)?;
            initial[*field] = Vec::new();
        }
        let selected: Vec<_> = schema
            .fields()
            .iter()
            .enumerate()
            .filter_map(|(i, (p, _))| dynamic(p).then_some(i))
            .collect();
        let rows: Vec<_> = selected
            .iter()
            .map(|&i| schema.fields()[i].clone())
            .collect();
        Ok(Self {
            plan: Plan::selected(&rows, world)?,
            selected,
            objects: position("/objects")?,
            cones: schema.object_slots().to_vec(),
            pits: position("/pits")?,
            pit_traffic: position("/world/pit_traffic").ok(),
            lengths: Rasters::of(world).lengths(),
            raster_fields,
            initial,
        })
    }
    /// The Welcome payload for `admission`: the pit records idle crews are
    /// encoded against, the admission image hash, then the admission state.
    /// A guest admitted after crews have moved cannot derive the host's pit
    /// base from its checkpoint.
    pub fn welcome(&self, admission: &Image) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        blob(&mut out, &self.initial[self.pits])?;
        ensure!(admission.hash.len() == HASH, "Invalid admission image hash");
        out.extend_from_slice(admission.hash.as_bytes());
        out.extend_from_slice(&admission.state);
        super::replication::validate_size(&out)?;
        Ok(out)
    }
    /// The guest's side of [`State::welcome`]: the context for `world`, the
    /// host's checkpoint, and the admission image both ends patch keyframes
    /// against. The checkpoint must reproduce the host's admission state and
    /// rasters.
    pub fn admit(world: &World, welcome: &[u8]) -> Result<(Self, Image)> {
        super::replication::validate_size(welcome)?;
        let mut c = Cursor::new(welcome);
        let pits = read_slice(&mut c)?;
        let start = c.position() as usize;
        let hash = welcome
            .get(start..start + HASH)
            .context("Truncated admission image hash")?;
        let admitted = &welcome[start + HASH..];
        let mut state = Self::new(world)?;
        ensure!(
            pits.len() == state.initial[state.pits].len(),
            "Admitted pit count differs"
        );
        state.initial[state.pits] = pits.to_vec();
        let image = state.capture_encoded(world, state.race(admitted)?, None)?;
        ensure!(
            image.state == admitted,
            "Network admission image differs from checkpoint"
        );
        ensure!(
            image.hash.as_bytes() == hash,
            "Network admission rasters differ from checkpoint"
        );
        Ok((state, image))
    }
    /// Capture `world` and `race`. `previous`, the last capture, lets the new
    /// image reuse the hashes of pages the world has not written since.
    pub fn capture(
        &self,
        world: &World,
        race: &impl serde::Serialize,
        previous: Option<&Image>,
    ) -> Result<Image> {
        self.capture_encoded(world, &recording::encode_typed(race)?, previous)
    }
    /// The same with already encoded race state.
    pub fn capture_encoded(
        &self,
        world: &World,
        race: &[u8],
        previous: Option<&Image>,
    ) -> Result<Image> {
        let rasters = Rasters::of(world);
        ensure!(
            rasters.lengths() == self.lengths,
            "Network rasters differ from admitted track"
        );
        // Keep field addresses stable: put growing race data last.
        let pits = encode_pits(
            &self.initial[self.pits],
            &world.pits,
            world.pit_traffic.as_ref(),
        )?;
        // Admission lengths are a capacity hint, not a constraint on growing
        // fields. Append dynamic state directly, then fill its section length.
        let dynamic_size = self
            .selected
            .iter()
            .map(|&i| 4 + self.initial[i].len())
            .sum::<usize>()
            + self.cones.len() * 52
            + 4
            + pits.len();
        let mut state = Vec::with_capacity(12 + dynamic_size + race.len());
        state.extend_from_slice(MAGIC);
        let length_at = state.len();
        state.extend_from_slice(&[0; 4]);
        self.plan.append(world, &mut state)?;
        for &i in &self.cones {
            state.extend_from_slice(&world.objects[i].raw);
        }
        blob(&mut state, &pits)?;
        let dynamic_size = state.len() - length_at - 4;
        ensure!(
            dynamic_size <= super::replication::MAX_IMAGE,
            "Network section too large"
        );
        state[length_at..length_at + 4].copy_from_slice(&(dynamic_size as u32).to_le_bytes());
        blob(&mut state, race)?;
        super::replication::validate_size(&state)?;
        Image::new(state, rasters, previous)
    }
    /// The encoded race state inside an image's state bytes.
    pub fn race<'a>(&self, state: &'a [u8]) -> Result<&'a [u8]> {
        ensure!(state.starts_with(MAGIC), "Unknown network state schema");
        let mut c = Cursor::new(&state[4..]);
        read_slice(&mut c)?;
        let race = read_slice(&mut c)?;
        ensure!(
            c.position() as usize == state.len() - 4,
            "Trailing network state"
        );
        Ok(race)
    }
    /// Reconstitute the native recording format locally, with empty raster
    /// fields: restore and observation take the image's shared raster pages.
    /// Unsent immutable fields use the validated admission context.
    pub fn expand(&self, image: &Image) -> Result<Vec<u8>> {
        let mut expanded = Vec::new();
        self.read_image(image, Some(&mut expanded), false)?;
        Ok(expanded)
    }
    /// The complete recording image, rasters included, as the schema
    /// captures it. For diagnostics and checks; GR2 images exceed 20 MiB.
    pub fn complete(&self, image: &Image) -> Result<Vec<u8>> {
        let mut complete = Vec::new();
        self.read_image(image, Some(&mut complete), true)?;
        Ok(complete)
    }

    /// Check a superseded prediction baseline without building an observation.
    pub fn validate(&self, image: &Image) -> Result<()> {
        self.read_image(image, None, false)
    }

    fn read_image(
        &self,
        image: &Image,
        output: Option<&mut Vec<u8>>,
        with_rasters: bool,
    ) -> Result<()> {
        ensure!(
            image.rasters.lengths() == self.lengths,
            "Network surface differs from admitted track"
        );
        let state = &image.state;
        super::replication::validate_size(state)?;
        ensure!(state.starts_with(MAGIC), "Unknown network state schema");
        let mut c = Cursor::new(&state[4..]);
        let dynamic = read_slice(&mut c)?;
        let race = read_slice(&mut c)?;
        recording::decode_typed::<serde::de::IgnoredAny>(race)?;
        ensure!(
            c.position() as usize == state.len() - 4,
            "Trailing network state"
        );
        // Borrow immutable admission fields and incoming dynamic fields. Only
        // packed pits need reconstruction; cones are copied once, directly
        // into the final observation image.
        let mut fields: Vec<&[u8]> = self.initial.iter().map(Vec::as_slice).collect();
        let mut d = Cursor::new(dynamic);
        for &i in &self.selected {
            fields[i] = read_slice(&mut d)?;
        }
        let objects_end = d.position() as usize + self.cones.len() * 52;
        ensure!(objects_end <= dynamic.len(), "Truncated network objects");
        fields[self.objects] = &dynamic[d.position() as usize..objects_end];
        d.set_position(objects_end as u64);
        let traffic = self
            .pit_traffic
            .map(|i| PitTraffic::from_state_bytes(fields[i]))
            .transpose()?;
        let pits = decode_pits(
            &self.initial[self.pits],
            read_slice(&mut d)?,
            traffic.as_ref(),
        )?;
        fields[self.pits] = &pits;
        ensure!(
            d.position() as usize == dynamic.len(),
            "Trailing physical fields"
        );
        let size = fields.iter().map(|f| 4 + f.len()).sum::<usize>() + 4 + race.len();
        ensure!(
            size <= super::replication::MAX_IMAGE,
            "Expanded network state too large"
        );
        let raster_bytes: Vec<Vec<u8>> = if with_rasters {
            rasters::PATHS
                .iter()
                .map(|path| image.rasters.field(path).context("Missing network raster"))
                .collect::<Result<_>>()?
        } else {
            Vec::new()
        };
        for (&field, bytes) in self.raster_fields.iter().zip(&raster_bytes) {
            fields[field] = bytes;
        }
        if let Some(expanded) = output {
            expanded.reserve_exact(size + raster_bytes.iter().map(Vec::len).sum::<usize>());
            for field in fields {
                blob(expanded, field)?;
            }
            blob(expanded, race)?;
        }
        Ok(())
    }
}

// Extended service records already contain the visible crew's exact worker
// state. Send a reference instead of sending those 392 bytes a second time.
// Reserve a fixed slot per crew, so service handoffs don't shift later bytes.
// Unused bytes compress to zero; idle/departing animation is deltas of raw state.
const PIT_SLOT: usize = 393;
fn encode_pits(base: &[u8], pits: &[PitRecord], traffic: Option<&PitTraffic>) -> Result<Vec<u8>> {
    ensure!(base.len() == pits.len() * 392, "Changed pit count");
    let mut out = vec![0; pits.len() * PIT_SLOT];
    for (crew, (original, pit)) in base.as_chunks::<392>().0.iter().zip(pits).enumerate() {
        let row = &mut out[crew * PIT_SLOT..(crew + 1) * PIT_SLOT];
        if let Some(slot) = traffic.and_then(|t| {
            t.services.iter().position(|s| {
                s.as_ref()
                    .is_some_and(|s| s.crew == crew && s.record == *pit)
            })
        }) {
            row[0] = 1;
            row[1] = u8::try_from(slot)?;
        } else if original != &pit.raw {
            row[0] = 2;
            row[1..].copy_from_slice(&pit.raw);
        }
    }
    Ok(out)
}
fn decode_pits(base: &[u8], encoded: &[u8], traffic: Option<&PitTraffic>) -> Result<Vec<u8>> {
    ensure!(base.len().is_multiple_of(392), "Invalid admitted pits");
    ensure!(
        encoded.len() == base.len() / 392 * PIT_SLOT,
        "Invalid pit slots"
    );
    let mut out = Vec::with_capacity(base.len());
    for (crew, original) in base.as_chunks::<392>().0.iter().enumerate() {
        let row = &encoded[crew * PIT_SLOT..(crew + 1) * PIT_SLOT];
        match row[0] {
            0 => {
                ensure!(row[1..].iter().all(|&v| v == 0), "Invalid idle pit padding");
                out.extend_from_slice(original);
            }
            1 => {
                ensure!(row[2..].iter().all(|&v| v == 0), "Invalid service padding");
                let service = traffic
                    .and_then(|t| t.services.get(usize::from(row[1])))
                    .and_then(Option::as_ref)
                    .ok_or_else(|| anyhow::anyhow!("Missing referenced pit service"))?;
                ensure!(service.crew == crew, "Wrong referenced pit crew");
                out.extend_from_slice(&service.record.raw);
            }
            2 => out.extend_from_slice(&row[1..]),
            _ => anyhow::bail!("Unknown pit state tag"),
        }
    }
    Ok(out)
}
fn blob(out: &mut Vec<u8>, bytes: &[u8]) -> Result<()> {
    ensure!(bytes.len() <= MAX_PAYLOAD, "Network section too large");
    out.extend(u32::try_from(bytes.len())?.to_le_bytes());
    out.extend(bytes);
    Ok(())
}
fn number(c: &mut Cursor<&[u8]>) -> Result<usize> {
    let mut n = [0; 4];
    c.read_exact(&mut n)?;
    Ok(u32::from_le_bytes(n) as usize)
}
fn read_blob(c: &mut Cursor<&[u8]>) -> Result<Vec<u8>> {
    Ok(read_slice(c)?.to_vec())
}
fn read_slice<'a>(c: &mut Cursor<&'a [u8]>) -> Result<&'a [u8]> {
    let n = number(c)?;
    ensure!(
        n <= c.get_ref().len().saturating_sub(c.position() as usize),
        "Invalid network section length"
    );
    let start = c.position() as usize;
    c.set_position((start + n) as u64);
    Ok(&c.get_ref()[start..start + n])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visible_crews_reference_services_and_preserve_idle_animation_exactly() {
        use crate::physics::{pit_traffic::Service, pits};
        let mut original = PitRecord::default();
        original.raw[0] = 6;
        let base = original.raw.to_vec();
        let mut traffic = PitTraffic::for_track(2, std::slice::from_ref(&original), &[]);
        let mut serving = original.clone();
        pits::assign(&mut serving, 1);
        serving.set_vec(0x4c, [1.25, -0.0, 3.5]);
        serving.raw[3] = 140;
        traffic.services[1] = Some(Service {
            crew: 0,
            record: serving.clone(),
        });
        let encoded = encode_pits(&base, std::slice::from_ref(&serving), Some(&traffic)).unwrap();
        assert_eq!(&encoded[..2], &[1, 1]);
        assert!(
            encoded[2..].iter().all(|&v| v == 0),
            "Duplicate visible worker record"
        );
        assert_eq!(
            decode_pits(&base, &encoded, Some(&traffic)).unwrap(),
            serving.raw
        );
        assert!(decode_pits(&base, &encoded, None).is_err());
        for slot in [0, 24] {
            let mut bad = encoded.clone();
            bad[1] = slot;
            assert!(decode_pits(&base, &bad, Some(&traffic)).is_err());
        }
        let mut bad = encoded.clone();
        bad[2] = 1;
        assert!(decode_pits(&base, &bad, Some(&traffic)).is_err());
        traffic.services[1].as_mut().unwrap().crew = 1;
        assert!(decode_pits(&base, &encoded, Some(&traffic)).is_err());
        let mut idle = original.clone();
        idle.raw[0] = 99;
        idle.set_vec(0xac, [0.25, 1.5, -0.0]);
        let encoded = encode_pits(&base, std::slice::from_ref(&idle), None).unwrap();
        assert_eq!(encoded[0], 2);
        assert_eq!(decode_pits(&base, &encoded, None).unwrap(), idle.raw);
        assert!(decode_pits(&base, &encoded[..encoded.len() - 1], None).is_err());
        assert_eq!(decode_pits(&base, &vec![0; PIT_SLOT], None).unwrap(), base);
        assert!(decode_pits(&base, &[0, 0], None).is_err());
        assert!(decode_pits(&base, &[3], None).is_err());
        assert!(decode_pits(&base, &[2, 4, 0, 0, 0, 0, 0, 0, 0], None).is_err());
    }

    #[test]
    fn guests_admitted_after_crews_move_use_the_hosts_pit_base() {
        let start = crate::lan::replication::tests::world();
        let host = State::new(&start).unwrap();
        let mut later = start.clone();
        if let Some(pit) = later.pits.first_mut() {
            // An idle crew that has moved since the race started.
            pit.raw[0] ^= 1;
        }
        let image = host.capture(&later, &(), None).unwrap();
        let welcome = host.welcome(&image).unwrap();
        let (guest, admitted) = State::admit(&later, &welcome).unwrap();
        assert_eq!(admitted.hash(), image.hash());
        assert_eq!(
            guest.expand(&admitted).unwrap(),
            host.expand(&image).unwrap()
        );
        assert_eq!(
            guest.complete(&admitted).unwrap(),
            Schema::new(&later).capture(&later, &()).unwrap()
        );
        let base = 4 + host.initial[host.pits].len() + HASH;
        let mut wrong = welcome.clone();
        wrong[base + 8 + 10] ^= 1;
        assert!(State::admit(&later, &wrong).is_err());
        assert!(State::admit(&later, &welcome[..welcome.len() - 1]).is_err());
        let mut wrong = welcome.clone();
        wrong[base - 1] ^= 1;
        assert!(State::admit(&later, &wrong).is_err());
        // A checkpoint whose rasters differ is refused at admission, not by
        // the first keyframe's hash.
        let mut drawn = later.clone();
        drawn.material[5] = (drawn.material[5] + 1) % 48;
        let error = State::admit(&drawn, &welcome).err().unwrap().to_string();
        assert!(error.contains("rasters differ"), "{error}");
    }

    #[test]
    fn malformed_state_sections_are_refused_and_leave_the_admission_intact() {
        let world = crate::lan::replication::tests::world();
        let state = State::new(&world).unwrap();
        let image = state.capture(&world, &(), None).unwrap();
        let expanded = state.expand(&image).unwrap();
        let refused = |bytes: Vec<u8>| {
            let image = Image::new(bytes, image.rasters().clone(), Some(&image)).unwrap();
            state.expand(&image).is_err() && state.validate(&image).is_err()
        };
        let bytes = image.state();
        for end in [0, 3, 7, 8, bytes.len() / 2, bytes.len() - 1] {
            assert!(refused(bytes[..end].to_vec()), "{end}");
        }
        let mut wrong = bytes.to_vec();
        wrong[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(refused(wrong));
        let mut wrong = bytes.to_vec();
        wrong.push(0);
        assert!(refused(wrong));
        assert_eq!(state.expand(&image).unwrap(), expanded);
    }

    #[test]
    fn both_supported_surface_sizes_are_accepted() {
        assert!(validate_surface_dimensions(512 * 512).is_ok());
        assert!(validate_surface_dimensions(2048 * 2048).is_ok());
        assert!(validate_surface_dimensions(123).is_err());
    }
}
