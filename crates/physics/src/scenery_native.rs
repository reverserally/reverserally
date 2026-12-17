//! Direct procedural scenery for all admitted visual object kinds.
//! Visual RNG is private; geometry never advances the simulation RNG.
use crate::terrain_data::{height_sample, height_scale, height_side, validate_heights};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
pub mod codec;
#[expect(
    clippy::allow_attributes_without_reason,
    reason = "keep the original arithmetic and evaluation order in the geometry routines"
)]
#[path = "scenery_generated.rs"]
mod generated;

type V3 = [f32; 3];
pub use crate::assets::track::MAX_OBJECTS;
// A leaf tree emits 801 primitives. Allow every admitted placement to use
// the most detailed recipes, with room for their terrain/RNG-dependent branches.
pub const MAX_OBJECT_PRIMITIVES: usize = 1024;
pub const MAX_PRIMITIVES: usize = MAX_OBJECTS * MAX_OBJECT_PRIMITIVES;
const MAX_CACHE_BYTES: usize = 128 * 1024 * 1024;

pub(super) struct VisualRandom {
    pub table: [f32; 256],
    pub cursor: u8,
    seed: u32,
}
impl VisualRandom {
    fn new() -> Self {
        Self::from_seed(1)
    }
    pub(crate) fn from_seed(seed: u32) -> Self {
        let (table, seed) = crate::physics::rng::RandomState::from_seed(seed);
        Self {
            table: table.table,
            cursor: 0,
            seed,
        }
    }
    pub fn word(&mut self) -> u32 {
        crate::physics::rng::random_word(&mut self.seed)
    }
}
const PERSON_COLORS: [[u8; 5]; 4] = [
    [0, 241, 45, 120, 156],
    [90, 110, 148, 30, 248],
    [75, 75, 75, 60, 60],
    [0, 45, 60, 110, 105],
];
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Terrain {
    pub world_size: f32,
    pub heights: Vec<u8>,
    pub water_level: f32,
}
impl Terrain {
    pub fn validate(&self) -> Result<()> {
        validate_heights(&self.heights)?;
        ensure!(
            self.world_size.is_finite() && (1.0..=255.0).contains(&self.world_size),
            "Invalid world size"
        );
        ensure!(self.water_level.is_finite(), "Invalid water level");
        Ok(())
    }
    fn height(&self, x: f32, z: f32) -> f32 {
        let cell = self.world_size / (height_side(&self.heights) - 1) as f32;
        let gx = x.clamp(0.0, self.world_size - 0.001) / cell;
        let gz = z.clamp(0.0, self.world_size - 0.001) / cell;
        let (ix, iz) = (gx as usize, gz as usize);
        let (x, z) = (gx - ix as f32, gz - iz as f32);
        let (a, b) = (1.0 - x, 1.0 - z);
        let h = |dx, dz| {
            height_sample(
                &self.heights,
                (iz + dz) * height_side(&self.heights) + ix + dx,
            )
        };
        ((((h(0, 0) * a) * b + (h(1, 0) * x) * b) + (h(0, 1) * a) * z) + (h(1, 1) * x) * z)
            * height_scale(&self.heights)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Object {
    pub kind: u8,
    pub style: u8,
    pub position: V3,
    pub axis: V3,
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Primitive {
    pub kind: u8,
    pub shape: String,
    pub color: u32,
    pub points: Vec<V3>,
}

/// Existing RR/GR1 foliage recipes in a flat local frame. Each GR2 placement
/// owns its visual seed; it cannot advance either the GR1 recipe stream or the
/// physical world's RNG. The caller fits these leaves to its measured envelope.
pub(crate) fn foliage_template(kind: u8, seed: u32) -> Vec<Primitive> {
    assert!(matches!(kind, 4 | 5 | 6 | 19 | 20));
    static FLAT: std::sync::OnceLock<Terrain> = std::sync::OnceLock::new();
    let terrain = FLAT.get_or_init(|| Terrain {
        world_size: 200.,
        heights: vec![0; 4096],
        water_level: 0.,
    });
    let mut result = Vec::new();
    generated::dispatch(
        kind,
        terrain,
        [100., 0., 100.],
        [1., 0., 0.],
        &mut VisualRandom::from_seed(seed),
        &mut result,
    );
    result.retain(|p| p.shape == "triangle");
    result
}

/// The existing GR1 bridge in its local frame, shared by GR2's painted variants.
pub(crate) fn pedestrian_bridge_template() -> &'static [Primitive] {
    static BRIDGE: std::sync::OnceLock<Vec<Primitive>> = std::sync::OnceLock::new();
    BRIDGE.get_or_init(|| {
        let terrain = Terrain {
            world_size: 200.,
            heights: vec![0; 4096],
            water_level: 0.,
        };
        let mut result = Vec::new();
        generated::dispatch(
            30,
            &terrain,
            [0.; 3],
            [0., 0., 1.],
            &mut VisualRandom::new(),
            &mut result,
        );
        result
    })
}

/// Palette-independent disposable cache. The compiled recipe hash invalidates
/// old geometry without reading any source files or executable at runtime.
pub fn cached(
    terrain: &Terrain,
    objects: &[Object],
    directory: Option<&std::path::Path>,
) -> Result<(Vec<Primitive>, &'static str)> {
    use crate::assets::sha256;
    use std::{
        fs,
        io::Write,
        sync::atomic::{AtomicU64, Ordering},
    };
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    terrain.validate()?;
    ensure!(objects.len() <= MAX_OBJECTS, "Object budget exceeded");
    let Some(directory) = directory else {
        return Ok((generate(terrain, objects)?, "disabled"));
    };
    let identity = serde_json::to_vec(&serde_json::json!({
        "schema":"native-scenery-cache-v3", "seed":1,
        "gr2":sha256(include_bytes!("gr2_objects.rs")),
        "gr1_styles":sha256(include_bytes!("gr1_objects.rs")),
        "gr2_dimensions":sha256(include_bytes!("gr2_objects/dimensions.rs")),
        "gr2_roadside":sha256(include_bytes!("gr2_objects/roadside.rs")),
        "gr2_vegetation":sha256(include_bytes!("gr2_objects/vegetation.rs")),
        "gr2_structures":sha256(include_bytes!("gr2_objects/structures.rs")),
        "gr2_buildings":sha256(include_bytes!("gr2_objects/buildings.rs")),
        "gr2_vehicles":sha256(include_bytes!("gr2_objects/vehicles.rs")),
        "gr2_crossings":sha256(include_bytes!("gr2_objects/crossings.rs")),
        "gr2_shapes":sha256(include_bytes!("gr2_objects/shapes.rs")),
        "recipe":sha256(include_bytes!("scenery_generated.rs")),
        "sampler":sha256(include_bytes!("scenery_native.rs")),
        "codec":sha256(include_bytes!("scenery_native/codec.rs")),
        "terrain":terrain, "objects":objects
    }))?;
    let key = sha256(&identity);
    let path = directory.join(format!("native-v3-{key}.bin"));
    const HEADER_BYTES: usize = 4 + 64 + 64;
    if let Ok(bytes) = crate::assets::files::read_bounded(&path, MAX_CACHE_BYTES)
        && bytes.len() >= HEADER_BYTES
        && &bytes[..4] == b"SCN3"
        && &bytes[4..68] == key.as_bytes()
        && bytes[68..HEADER_BYTES] == *sha256(&bytes[HEADER_BYTES..]).as_bytes()
        && let Ok(primitives) = codec::decode(&bytes[HEADER_BYTES..])
    {
        return Ok((primitives, "hit"));
    }
    let primitives = generate(terrain, objects)?;
    let payload = codec::encode(&primitives)?;
    let checksum = sha256(&payload);
    let temp = directory.join(format!(
        ".native-{}-{}.tmp",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    ));
    let write = (|| -> Result<()> {
        fs::create_dir_all(directory)?;
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        ensure!(
            HEADER_BYTES + payload.len() <= MAX_CACHE_BYTES,
            "Scenery cache exceeds size limit"
        );
        let mut file = std::io::BufWriter::with_capacity(64 * 1024, file);
        file.write_all(b"SCN3")?;
        file.write_all(key.as_bytes())?;
        file.write_all(checksum.as_bytes())?;
        file.write_all(&payload)?;
        file.flush()?;
        file.get_ref().sync_all()?;
        drop(file);
        fs::rename(&temp, &path)?;
        Ok(())
    })();
    if let Err(error) = &write {
        eprintln!("Cannot store scenery cache {}: {error:#}", path.display());
        // Best-effort cleanup of the partial file.
        let _ = fs::remove_file(&temp);
    }
    Ok((
        primitives,
        if write.is_ok() {
            "stored"
        } else {
            "unavailable"
        },
    ))
}

pub fn generate(terrain: &Terrain, objects: &[Object]) -> Result<Vec<Primitive>> {
    generate_observed(terrain, objects, |_| {})
}

/// Retain object ownership without restarting the shared visual RNG per object.
pub fn generate_indexed(
    terrain: &Terrain,
    objects: &[Object],
) -> Result<(Vec<Primitive>, Vec<std::ops::Range<usize>>)> {
    let mut ranges = Vec::with_capacity(objects.len());
    let primitives = generate_observed(terrain, objects, |range| ranges.push(range))?;
    Ok((primitives, ranges))
}

fn generate_observed(
    terrain: &Terrain,
    objects: &[Object],
    mut observe: impl FnMut(std::ops::Range<usize>),
) -> Result<Vec<Primitive>> {
    terrain.validate()?;
    ensure!(objects.len() <= MAX_OBJECTS, "Object budget exceeded");
    let mut result = Vec::new();
    let mut rng = VisualRandom::new();
    for object in objects {
        ensure!(
            object
                .position
                .iter()
                .chain(&object.axis)
                .all(|v| v.is_finite() && v.abs() <= 65536.0),
            "Invalid object coordinates"
        );
        if matches!(object.kind, 0 | 31) {
            observe(result.len()..result.len());
            continue;
        }
        let first = result.len();
        if object.kind <= 36 && object.style != 0 {
            ensure!(
                crate::gr1_objects::source(object.kind)
                    .and_then(crate::gr2_objects::source)
                    .is_some_and(|s| usize::from(object.style) < s.styles.len()),
                "Unsupported GR1 object style"
            );
        }
        ensure!(
            crate::gr2_objects::generate(object, &mut result)?
                || generated::dispatch(
                    object.kind,
                    terrain,
                    object.position,
                    object.axis,
                    &mut rng,
                    &mut result
                ),
            "Unsupported scenery object kind {}",
            object.kind
        );
        if object.kind <= 36 {
            crate::gr1_objects::apply_style(object, first, &mut result);
        }
        ensure!(
            result.len() - first <= MAX_OBJECT_PRIMITIVES && result.len() <= MAX_PRIMITIVES,
            "Scenery primitive budget exceeded"
        );
        ensure!(
            result[first..]
                .iter()
                .flat_map(|p| p.points.iter().flatten())
                .all(|v| v.is_finite() && v.abs() <= 65536.0),
            "Invalid generated scenery coordinates"
        );
        observe(first..result.len());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indexed_generation_retains_record_ranges_and_shared_geometry() {
        let terrain = Terrain {
            world_size: 100.,
            heights: vec![128; 4096],
            water_level: 0.,
        };
        let objects: Vec<_> = [4, 31, 5]
            .into_iter()
            .map(|kind| Object {
                kind,
                style: 0,
                position: [50., 6.4, 50.],
                axis: [1., 0., 0.],
            })
            .collect();
        let (primitives, ranges) = generate_indexed(&terrain, &objects).unwrap();
        assert_eq!(primitives, generate(&terrain, &objects).unwrap());
        assert_eq!(ranges.len(), 3);
        assert_eq!(ranges[0].start, 0);
        assert!(!ranges[0].is_empty());
        assert_eq!(ranges[0].end, ranges[1].start);
        assert!(ranges[1].is_empty());
        assert_eq!(ranges[1].end, ranges[2].start);
        assert!(!ranges[2].is_empty());
        assert_eq!(ranges[2].end, primitives.len());
    }
    #[test]
    fn invalid_heightmap_and_unknown_kinds_fail_explicitly() {
        let mut terrain = Terrain {
            world_size: 255.0,
            heights: vec![128; 4096],
            water_level: 0.0,
        };
        assert!(
            generate(
                &terrain,
                &[Object {
                    kind: 255,
                    style: 0,
                    position: [100.0, 0.0, 100.0],
                    axis: [1.0, 0.0, 0.0]
                }]
            )
            .is_err()
        );
        terrain.heights.pop();
        assert!(generate(&terrain, &[]).is_err());
    }
}
