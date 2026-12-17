use super::{Reader, cp1252};
use anyhow::{Result, ensure};
use serde_json::{Value, json};

pub const MAX_SIZE: usize = 32 * 1024 * 1024;
/// The TRK object count includes the six starting-grid records.
pub const MAX_OBJECTS: usize = u16::MAX as usize;
// No version number is stored in this layout.
const HEADERLESS_GR1: u16 = 0;
const HEADERLESS_METADATA_BYTES: usize = 536;
// Seven u16 times followed by seven 13-byte driver names, after main data.
const RECORD_HEADER_BYTES: usize = 105;
const RECORD_CAR_BYTES: usize = 1344;
// Original loader: seven 1344-byte cars, then
// seven 16-byte SYSTEMTIME values, in slot order.
const RECORD_DATES_OFFSET: usize = RECORD_HEADER_BYTES + 7 * RECORD_CAR_BYTES;

fn record_name(bytes: &[u8]) -> Option<String> {
    let name = cp1252(bytes, true).expect("replacement decoding");
    let name = name
        .chars()
        .map(|c| {
            if c.is_control() || c == '\u{00ad}' || c == '\u{00a0}' {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .to_owned();
    (!name.is_empty()).then_some(name)
}

fn record_car_name(trailer: &[u8], slot: usize) -> Option<String> {
    let offset = RECORD_HEADER_BYTES + slot * RECORD_CAR_BYTES;
    let car = trailer.get(offset..offset + RECORD_CAR_BYTES)?;
    // GR1 reads twelve CP1252 name bytes, skips four
    // padding bytes and explicitly terminates the name at byte twelve.
    record_name(&car[..12])
}

fn record_car_definition(trailer: &[u8], slot: usize) -> Option<Vec<u8>> {
    let offset = RECORD_HEADER_BYTES + slot * RECORD_CAR_BYTES;
    let mut bytes = trailer.get(offset..offset + RECORD_CAR_BYTES)?.to_vec();
    // Match the original loader's terminated name; opaque file padding is
    // preserved in Track.raw and must not be interpreted as name characters.
    bytes[12..16].fill(0);
    // Invalid car bytes only cost the record its car; its time still shows.
    let car = super::car::Car::decode(&bytes).ok()?;
    car.validate_visual().ok()?;
    Some(bytes)
}

fn record_date(trailer: &[u8], slot: usize) -> Option<String> {
    let offset = RECORD_DATES_OFFSET + slot * 16;
    let data = trailer.get(offset..offset + 16)?;
    let word = |i: usize| u16::from_le_bytes([data[i * 2], data[i * 2 + 1]]);
    let (year, month, day) = (word(0), word(1), word(3));
    if !(1601..=30827).contains(&year) {
        return None;
    }
    let days = match month {
        2 => {
            if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => return None,
    };
    (1..=days)
        .contains(&day)
        .then(|| format!("{year:04}-{month:02}-{day:02}"))
}
pub const LAND_PALETTE: [u8; 16] = [
    14, 19, 37, 67, 52, 82, 82, 101, 103, 107, 112, 117, 0, 67, 67, 67,
];
fn reverse_angle(angle: u16) -> u16 {
    ((u32::from(angle) + 31416) % 62832) as u16
}
#[derive(Clone, Debug)]
pub struct Object {
    pub kind: u8,
    pub auxiliary: u8,
    pub x: u16,
    pub z: u16,
    pub angle: u16,
}
#[derive(Clone, Debug)]
pub struct Track {
    pub gr2: Option<super::gr2::Native>,
    pub reversed: bool,
    pub raw: Vec<u8>,
    pub version: u16,
    pub size: u8,
    pub water: u8,
    pub view_angle: i16,
    pub rotation: i16,
    pub zoom: u8,
    pub camera_height: u8,
    pub finish_line: u8,
    pub land: Vec<u8>,
    pub heights: Vec<u8>,
    pub objects: Vec<Object>,
    pub pits: Vec<[u16; 3]>,
    pub checkpoints: Vec<[u16; 4]>,
    pub limiters: Vec<[u16; 4]>,
    pub ai_line: Vec<[u16; 2]>,
    pub pit_line: Vec<[u16; 2]>,
    pub author: String,
    pub description: String,
    pub reserved: [u8; 8],
    pub main_end: usize,
}
// N * 2 is not available as an array length without generic_const_exprs.
#[expect(
    clippy::chunks_exact_to_as_chunks,
    reason = "N * 2 is not available as an array length without generic_const_exprs"
)]
fn rows<const N: usize>(r: &mut Reader<'_>, count: usize) -> Result<Vec<[u16; N]>> {
    let bytes = r.take(
        count
            .checked_mul(N * 2)
            .ok_or_else(|| anyhow::anyhow!("Count overflow"))?,
    )?;
    Ok(bytes
        .chunks_exact(N * 2)
        .map(|row| std::array::from_fn(|i| u16::from_le_bytes([row[i * 2], row[i * 2 + 1]])))
        .collect())
}
/// Whether `point` is on the checkpoint line `[x1, z1, x2, z2]` as GR1 tests
/// it: between its ends and within one world unit of it. GR1 collects the
/// next checkpoint on any tick the car is there, so a car finishing a lap on
/// a first checkpoint drawn over the finish line collects both.
pub fn on_checkpoint([x1, z1, x2, z2]: [f64; 4], [x, z]: [f64; 2]) -> bool {
    let (dx, dz) = (x2 - x1, z2 - z1);
    let length = dx.hypot(dz);
    let (px, pz) = (x - x1, z - z1);
    let along = (dx * px + dz * pz) / length;
    let across = (px * dz - dx * pz) / length;
    along > 0. && along < length && across.abs() < 1.
}

impl Track {
    /// Resolve a session override without changing the source file or its bytes.
    pub fn decode_with_object_style(
        data: &[u8],
        style: crate::settings::ForceObjectStyle,
    ) -> Result<Self> {
        if data.starts_with(b"GR2TRK") {
            return super::gr2::decode_with_object_style(data, style);
        }
        Self::decode(data)
    }

    pub fn checkpoints_world(&self) -> Vec<[f64; 4]> {
        self.gr2.as_ref().map_or_else(
            || {
                self.checkpoints
                    .iter()
                    .map(|g| g.map(|v| f64::from(v) * (f64::from(self.size) / 1024.)))
                    .collect()
            },
            |g| g.gates.clone(),
        )
    }
    pub fn pose(&self, index: usize) -> ([f32; 3], f32) {
        if let Some(g) = &self.gr2 {
            let [x, z, a] = g.objects[index];
            return ([x, 0., z], a);
        }
        let o = &self.objects[index];
        (
            [
                (f32::from(o.x) * (f32::from(self.size) / 512.)) * 0.5,
                0.,
                (f32::from(o.z) * (f32::from(self.size) / 512.)) * 0.5,
            ],
            f32::from(o.angle) / 10000.,
        )
    }

    pub fn water_level(&self) -> f32 {
        if self.version == 8 {
            f32::from(self.water) * (18.0 / 255.0)
        } else {
            f32::from(self.water) * 0.05
        }
    }

    /// Number of authored starts, before the scenery records.
    pub fn grid_slots(&self) -> usize {
        self.gr2.as_ref().map_or(6, |g| g.grid_slots)
    }

    /// Build a runtime course variant without rewriting the original asset bytes.
    pub fn reverse(&mut self) -> Result<()> {
        let grid_slots = self.grid_slots();
        ensure!(!self.reversed, "Track is already reversed");
        self.validate_handling()?;
        let &[x, z, ex, ez] = self
            .checkpoints
            .last()
            .ok_or_else(|| anyhow::anyhow!("Reverse track requires a finish checkpoint"))?;
        let (dx, dz) = (f64::from(ex) - f64::from(x), f64::from(ez) - f64::from(z));
        let length = dx * dx + dz * dz;
        ensure!(
            length > 0.,
            "Reverse track requires a nonzero finish checkpoint"
        );
        let mut starts = self.objects[..grid_slots].to_vec();
        for start in &mut starts {
            let side =
                dx * (f64::from(start.z) - f64::from(z)) - dz * (f64::from(start.x) - f64::from(x));
            ensure!(side != 0., "Reverse grid lies on the finish checkpoint");
            start.angle = reverse_angle(start.angle);
        }
        // Keep the authored coordinates: the back of the original grid becomes
        // the front when cars face the opposite direction.
        starts.reverse();
        self.objects[..grid_slots].clone_from_slice(&starts);
        let count = self.checkpoints.len();
        self.checkpoints[..count - 1].reverse();
        self.ai_line.reverse();
        self.pit_line.reverse();
        for pit in &mut self.pits {
            pit[2] = reverse_angle(pit[2]);
        }
        if let Some(g) = &mut self.gr2 {
            for p in &mut g.objects[..grid_slots] {
                p[2] = (p[2] + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
            }
            g.objects[..grid_slots].reverse();
            let n = g.gates.len();
            g.gates[..n - 1].reverse();
            g.racing.reverse();
            g.pit_line.reverse();
            for guidance in [&mut g.racing_guidance, &mut g.pit_guidance] {
                guidance.reverse();
                for p in guidance {
                    *p = [(p[0] + 180.).rem_euclid(360.), -p[2], -p[1]];
                }
            }
            for p in &mut g.pits {
                p[2] = (p[2] + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
            }
        }
        self.reversed = true;
        Ok(())
    }

    /// Course identity hashes authored main data and driving direction only.
    /// The entire saved-record trailer (cars, timestamps and signatures as well
    /// as lap times/names) is mutable and is not part of the authored course.
    pub fn course_sha256(&self) -> String {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        if self.reversed {
            hash.update(b"reverserally-reverse-course-v3\0");
        }
        if let Some(g) = &self.gr2 {
            // Defaults and the preview are metadata, not a different driving course.
            hash.update(&self.raw[..15]);
            let properties_len = u64::from_le_bytes(self.raw[15..23].try_into().unwrap())
                - g.properties_extension.len() as u64;
            hash.update(properties_len.to_le_bytes());
            hash.update(&self.raw[23..87]);
            hash.update(&self.raw[95..g.properties_extension.start]);
            hash.update(&self.raw[g.properties_extension.end..g.course_end]);
            if g.defaults.use_gr1_objects {
                hash.update(b"reverserally-gr1-objects-v1\0");
            }
        } else {
            hash.update(&self.raw[..self.main_end]);
        }
        super::hex(&hash.finalize())
    }

    pub fn records(&self) -> crate::track_records::Records {
        use crate::track_records::{Record, Records};
        if self.reversed || self.gr2.is_some() {
            return Records::unavailable();
        }
        let trailer = &self.raw[self.main_end..];
        let mut records = Records {
            available: trailer.len() >= RECORD_HEADER_BYTES,
            ..Default::default()
        };
        if records.available {
            for (slot, record) in records.slots.iter_mut().enumerate() {
                let time = u16::from_le_bytes([trailer[slot * 2], trailer[slot * 2 + 1]]);
                if time != 0
                    && let Some(name) = record_name(&trailer[14 + slot * 13..14 + (slot + 1) * 13])
                {
                    *record = Some(Record {
                        driver: name,
                        centiseconds: u64::from(time),
                        date: record_date(trailer, slot),
                        car_name: record_car_name(trailer, slot),
                        car_definition: record_car_definition(trailer, slot),
                        car_mesh: None,
                        colors: None,
                        helmet_color: None,
                    });
                }
            }
        }
        records
    }
    pub fn decoded_value(&self) -> Value {
        let mut value = self.decoded_value_without_maps();
        value["landmap"] = json!(self.land);
        value["heights"] = json!(self.heights);
        value
    }
    /// Every decoded field but the land and height maps, which launches
    /// carry as bytes.
    pub fn decoded_value_without_maps(&self) -> Value {
        use std::collections::BTreeMap;
        let mut objects:Vec<_>=self.objects.iter().map(|o|json!({"kind":o.kind,"auxiliary":o.auxiliary,"raw_position":[o.x,o.z],"raw_angle":o.angle,
            "position":[f64::from(o.x)*f64::from(self.size)/1024.0,f64::from(o.z)*f64::from(self.size)/1024.0],"heading":-f64::from(o.angle)/10000.0})).collect();
        if let Some(g) = &self.gr2 {
            for (o, p) in objects.iter_mut().zip(&g.objects) {
                o["position"] = json!([p[0], p[1]]);
                o["heading"] = json!(-p[2]);
            }
        }
        let starts: Vec<_> = objects.iter().take(self.grid_slots()).cloned().collect();
        let mut land_counts = BTreeMap::<String, usize>::new();
        for v in &self.land {
            *land_counts.entry(v.to_string()).or_default() += 1;
        }
        let mut omitted = BTreeMap::<String, usize>::new();
        for o in self.objects.iter().skip(self.grid_slots()) {
            *omitted.entry(o.kind.to_string()).or_default() += 1;
        }
        let unknown: Vec<_> = (16..=u8::MAX).filter(|v| self.land.contains(v)).collect();
        let mut value = json!({"schema":1,"reversed":self.reversed,"course_sha256":self.course_sha256(),"format_version":self.version,"world_size":self.size,"water_level":if self.gr2.is_some() {f64::from(self.water_level())} else {f64::from(self.water)*0.05},
            "view_angle":self.view_angle,"view_rotation":self.rotation,"original_zoom":self.zoom,"camera_height":self.camera_height,"finish_line_flag":self.finish_line,
            "objects":objects,"starts":starts,"pits":self.pits,"checkpoints":self.checkpoints,
            "limiters":self.limiters,"ai_line":self.ai_line,"pit_line":self.pit_line,"author":self.author,"description":self.description,
            "lap_length_meters":self.ai_track_length(),"calculated_lap_length_meters":self.calculated_lap_length_meters(),
            "reserved_hex":super::hex(&self.reserved),"main_data_end":self.main_end,"trailer_bytes":self.raw.len()-self.main_end,
            "trailer_sha256":super::sha256(&self.raw[self.main_end..]),"records":self.records(),"land_counts":land_counts,"omitted_objects":omitted,"unknown_land_ids":unknown});
        value["source_format"] = json!(if self.gr2.is_some() {
            "gr2-track-v8"
        } else {
            "gr1-trk"
        });
        if let Some(g) = &self.gr2 {
            value["checkpoints"] = json!(
                g.gates
                    .iter()
                    .map(|gate| gate.map(|v| v * 1024. / f64::from(self.size)))
                    .collect::<Vec<_>>()
            );
            value["import_notice"] = json!(format!(
                "Experimental GR2: full terrain; authored starts; RR handling and scenery; {} pit-limit polygons use RR's GR1 limiter",
                g.limiter_polygons.len()
            ));
            value["limiter_polygons"] = json!(
                g.limiter_polygons
                    .iter()
                    .map(|p| p.vertices())
                    .collect::<Vec<_>>()
            );
        }
        value
    }
    pub fn decode(data: &[u8]) -> Result<Self> {
        if data.starts_with(b"GR2TRK") {
            return super::gr2::decode(data);
        }
        ensure!(
            (20..=MAX_SIZE).contains(&data.len()),
            "Track truncated or exceeds 32 MiB"
        );
        let mut r = Reader::new(data, 0, data.len())?;
        let headerless = &data[2..4] != b"GR";
        let version = if headerless {
            HEADERLESS_GR1
        } else {
            let version = r.u16()?;
            r.take(2)?;
            ensure!(
                [0x102, 0x103, 0x105, 0x10a, 0x110, 0x120].contains(&version),
                "Unsupported track format"
            );
            version
        };
        let main_end = r.u32()? as usize;
        ensure!(
            main_end >= 20 && main_end <= data.len(),
            "Invalid main boundary"
        );
        let mut r = Reader::new(data, r.pos, main_end)?;
        let (size, water, view_angle, rotation) = (r.u8()?, r.u8()?, r.i16()?, r.i16()?);
        ensure!(size != 0, "World size must be positive");
        let (zoom, finish_line) = if version >= 0x105 {
            (r.u8()?, r.u8()?)
        } else {
            (105, 1)
        };
        let count = if headerless || version == 0x102 {
            usize::from(r.u16()?)
        } else {
            r.u32()? as usize
        };
        ensure!((1..=262144).contains(&count), "Invalid land run count");
        let mut land = Vec::with_capacity(262144);
        for _ in 0..count {
            let word = r.u16()?;
            let len = usize::from(word >> 4);
            ensure!(
                len > 0 && land.len() + len <= 262144,
                "Invalid land run expansion"
            );
            land.resize(land.len() + len, (word & 15) as u8);
        }
        ensure!(land.len() == 262144, "Incomplete land map");
        ensure!(r.u16()? == 4096, "Invalid height size");
        let heights = r.take(4096)?.to_vec();
        let count = if headerless {
            usize::from(r.u8()?)
        } else {
            usize::from(r.u16()?)
        };
        let mut objects = Vec::with_capacity(count);
        for _ in 0..count {
            objects.push(Object {
                kind: r.u8()?,
                auxiliary: r.u8()?,
                x: r.u16()?,
                z: r.u16()?,
                angle: r.u16()?,
            });
        }
        let n = usize::from(r.u8()?);
        let pits = rows(&mut r, n)?;
        let n = usize::from(r.u8()?);
        let checkpoints = rows(&mut r, n)?;
        let limiters = if version == 0x120 {
            let n = usize::from(r.u8()?);
            rows(&mut r, n)?
        } else {
            vec![]
        };
        let n = if headerless {
            usize::from(r.u8()?)
        } else {
            usize::from(r.u16()?)
        };
        let ai_line = rows(&mut r, n)?;
        let n = usize::from(r.u8()?);
        let pit_line = rows(&mut r, n)?;
        let mut reserved = [0; 8];
        let (author, description) = if !headerless || main_end - r.pos == HEADERLESS_METADATA_BYTES
        {
            reserved[..2].copy_from_slice(r.take(2)?);
            let author = cp1252(r.take(30)?, true)?;
            let description = cp1252(r.take(500)?, true)?;
            reserved[2..4].copy_from_slice(r.take(2)?);
            if headerless {
                ensure!(
                    reserved[..4] == [0xff; 4],
                    "Invalid headerless GR1 metadata markers"
                );
            }
            (author, description)
        } else {
            (String::new(), String::new())
        };
        if headerless {
            reserved[4..6].copy_from_slice(r.take(2)?);
        } else {
            reserved[4..].copy_from_slice(r.take(4)?);
        }
        ensure!(r.pos == main_end, "Track main boundary mismatch");
        Ok(Self {
            gr2: None,
            reversed: false,
            raw: data.to_vec(),
            version,
            size,
            water,
            view_angle,
            rotation,
            zoom,
            camera_height: 100,
            finish_line,
            land,
            heights,
            objects,
            pits,
            checkpoints,
            limiters,
            ai_line,
            pit_line,
            author,
            description,
            reserved,
            main_end,
        })
    }
    pub fn validate_handling(&self) -> Result<()> {
        let grid_slots = self.grid_slots();
        ensure!((6..=8).contains(&grid_slots), "Invalid starting grid size");
        ensure!(
            self.land.iter().all(|&id| id < 16),
            "Unsupported authored land ID"
        );
        // GR1 uses the first six records as starts by position. Winton tracks
        // use kind 1 there; retain their tags without treating them as scenery.
        ensure!(
            (grid_slots..=MAX_OBJECTS).contains(&self.objects.len())
                && self.objects[..grid_slots]
                    .iter()
                    .all(|o| o.kind == 0 || self.gr2.is_none() && o.kind == 1),
            "{grid_slots} leading grid records with supported markers and <={MAX_OBJECTS} objects required"
        );
        ensure!(
            self.objects[grid_slots..]
                .iter()
                .all(|o| (1..=32).contains(&o.kind)
                    || (34..=36).contains(&o.kind)
                    || self.gr2.is_some()
                        && crate::gr2_objects::get(o.kind)
                            .is_some_and(|s| (o.auxiliary as usize) < s.styles.len())),
            "Unsupported scenery kind"
        );
        ensure!(
            self.objects[..grid_slots]
                .iter()
                .all(|o| o.x <= 1024 && o.z <= 1024),
            "Grid outside authored world"
        );
        ensure!(
            self.pits.len() <= if self.gr2.is_some() { 8 } else { 6 }
                && self.pits.iter().all(|p| p[0] <= 1024 && p[1] <= 1024),
            "Invalid pit count/coordinates"
        );
        Ok(())
    }
    pub fn ai_track_length(&self) -> u32 {
        if let Some(g) = &self.gr2 {
            if g.racing.len() < 2 {
                return 0;
            }
            return g
                .racing
                .iter()
                .zip(g.racing.iter().cycle().skip(1))
                .map(|(a, b)| ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt())
                .sum::<f32>() as u32;
        }
        if self.version == HEADERLESS_GR1 {
            return u32::from(u16::from_le_bytes(
                self.raw[self.main_end - 2..self.main_end]
                    .try_into()
                    .expect("headerless GR1 lap length"),
            ));
        }
        u32::from_le_bytes(
            self.raw[self.main_end - 4..self.main_end]
                .try_into()
                .expect("metadata"),
        )
    }
    /// TrackEditor sums the closed horizontal AI line in screen coordinates,
    /// divides each segment by its float32 screen/world scale, then truncates.
    /// The game itself displays/uses the cached integer returned above.
    pub fn calculated_lap_length_meters(&self) -> u32 {
        calculated_lap_length_meters(&self.ai_line, self.size)
    }
    pub fn cleared_records(&self) -> Result<Vec<u8>> {
        ensure!(
            self.gr2.is_none(),
            "GR2 source files are read-only; no GR1 record reset"
        );
        ensure!(
            self.raw.len() - self.main_end >= RECORD_HEADER_BYTES,
            "Stored record header is missing or truncated"
        );
        let mut result = self.raw.clone();
        for slot in 0..7 {
            result[self.main_end + slot * 2..self.main_end + slot * 2 + 2]
                .copy_from_slice(&6000u16.to_le_bytes());
        }
        result[self.main_end + 14..self.main_end + RECORD_HEADER_BYTES].fill(0);
        Ok(result)
    }
}

pub fn calculated_lap_length_meters(points: &[[u16; 2]], world_size: u8) -> u32 {
    if points.len() < 2 || world_size == 0 {
        return 0;
    }
    let scale = 512.0f32 / f32::from(world_size);
    let segment = |a: [u16; 2], b: [u16; 2]| {
        let dx = f32::from(b[0]) * 0.5 - f32::from(a[0]) * 0.5;
        let dz = (512.0 - f32::from(b[1]) * 0.5) - (512.0 - f32::from(a[1]) * 0.5);
        (f64::from(dx * dx + dz * dz).sqrt() as f32) / scale
    };
    let mut meters = 0.0f32;
    for pair in points.windows(2) {
        meters += segment(pair[0], pair[1]);
    }
    meters += segment(*points.last().unwrap(), points[0]);
    meters as u32
}

/// Original kilometer races take the first whole lap beyond the requested
/// distance, including an extra lap when the division is exact.
pub fn kilometer_laps(kilometers: u32, lap_meters: u32) -> Result<u32> {
    ensure!(
        (1..=999).contains(&kilometers),
        "Race kilometers must be 1..999"
    );
    ensure!(
        lap_meters > 0,
        "Kilometer racing requires a positive stored track length; save a valid AI racing line in the track editor"
    );
    let laps = ((kilometers as f32 * 1000.0) / lap_meters as f32) as u32 + 1;
    ensure!(
        laps <= u32::from(u16::MAX),
        "Kilometer distance requires more than 65535 laps; reduce the distance"
    );
    Ok(laps)
}
