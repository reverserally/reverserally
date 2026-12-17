use super::{Reader, cp1252};
use crate::physics::records::Definition;
use anyhow::{Result, bail, ensure};
use serde_json::{Value, json};

/// Complete `.car` file, including legacy records, HD models and opaque trailers.
pub const MAX_PACK_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Car {
    pub name: String,
    pub definition: Definition,
    pub hd: Option<super::car_hd::Model>,
    pub hd_warning: Option<String>,
}
impl Car {
    pub fn decoded_value(&self, index: usize) -> Result<Value> {
        self.validate_visual()?;
        const SURFACES: [&str; 14] = [
            "oil",
            "tarmac",
            "tarmac_2",
            "grass",
            "mud",
            "gravel",
            "gravel_2",
            "sand",
            "sand_2",
            "snow",
            "ice",
            "kerb",
            "kerb_2",
            "loose_gravel",
        ];
        const PERFORMANCE: [&str; 8] = [
            "air_resistance",
            "downforce",
            "power",
            "top_speed",
            "sliding",
            "mass",
            "balance",
            "ai_value",
        ];
        const WHEELS: [&str; 4] = ["right_front", "left_front", "right_rear", "left_rear"];
        let d = &self.definition;
        let named = |names: &[&str], offset: usize| {
            names
                .iter()
                .enumerate()
                .map(|(i, &k)| (k.into(), json!(f64::from(d.get(offset + i * 4)))))
                .collect::<serde_json::Map<_, _>>()
        };
        let vectors = |offset: usize, n: usize| {
            (0..n)
                .map(|i| d.vec(offset + i * 12).map(f64::from))
                .collect::<Vec<_>>()
        };
        let body = usize::from(d.raw[0xbc]);
        // A zero presentation normal selects the renderer's per-face fallback.
        // Keep nonfinite authored values in the raw definition and its identity.
        let normals: Vec<_> = (0..body)
            .map(|i| {
                let normal = d.vec(0x2e8 + i * 12);
                if normal.iter().all(|v| v.is_finite()) {
                    normal
                } else {
                    [0.; 3]
                }
            })
            .collect();
        let shadow = usize::from(d.raw[0xbd]);
        let indices = usize::from(d.raw[0xbe]);
        let shadow_indices = usize::from(d.raw[0xbf]);
        let positions = WHEELS
            .iter()
            .enumerate()
            .map(|(i, &k)| {
                (
                    k.into(),
                    Value::Object(named(&["x", "y", "z"], 0x504 + i * 12)),
                )
            })
            .collect::<serde_json::Map<_, _>>();
        Ok(
            json!({"index":index,"name":self.name,"file_offset":8+index*1344,"record_sha256":super::sha256(&d.raw),
            "performance":named(&PERFORMANCE,0x9c),"grip":named(&SURFACES,0x2c),"slowdown":named(&SURFACES,0x64),
            "geometry":{"body_size":named(&["x","y","z"],0x10),"wheel_sizes":named(&WHEELS,0x1c),"wheel_positions":positions,"head_position":named(&["x","y","z"],0x534)},
            "mesh":{"vertices":vectors(0x180,body),"normals":normals,"indices":d.raw[0xc1..0xc1+indices],"colors":d.raw[0x139..0x139+indices/3],
            "shadow_vertices":vectors(0x450,shadow),"shadow_indices":d.raw[0x161..0x161+shadow_indices],"show_head":d.raw[0xc0]==0},"original_record_hex":super::hex(&d.raw)}),
        )
    }
    pub fn decode(data: &[u8]) -> Result<Self> {
        let definition = Definition::from_bytes(data)?;
        let name = cp1252(&data[..16], false)?;
        // Same active parameter ranges as parse_car_file; padding remains opaque.
        for (offset, count) in [
            (0x9c, 8),
            (0x2c, 14),
            (0x64, 14),
            (0x10, 3),
            (0x1c, 4),
            (0x504, 12),
            (0x534, 3),
        ] {
            for i in 0..count {
                ensure!(
                    definition.get(offset + i * 4).is_finite(),
                    "Nonfinite car parameter at {:#x}",
                    offset + i * 4
                );
            }
        }
        Ok(Self {
            name,
            definition,
            hd: None,
            hd_warning: None,
        })
    }
    pub fn validate_handling(&self) -> Result<()> {
        self.validate_definition()?;
        ensure!(
            (0..3).all(|i| self.definition.get(0x10 + 4 * i) > 0.0),
            "Positive dimensions required"
        );
        Ok(())
    }
    pub fn validate_definition(&self) -> Result<()> {
        let d = &self.definition;
        ensure!(d.raw[0xbd] <= 10, "At most ten contact points required");
        ensure!(d.get(0xb0) > 0.0, "Positive mass required");
        ensure!(
            (0..usize::from(d.raw[0xbd]) * 3).all(|i| d.get(0x450 + i * 4).is_finite()),
            "Nonfinite contact point"
        );
        Ok(())
    }
    pub fn validate_visual(&self) -> Result<()> {
        let d = &self.definition;
        let (nv, ns, ni, nsi) = (d.raw[0xbc], d.raw[0xbd], d.raw[0xbe], d.raw[0xbf]);
        ensure!(
            nv <= 30 && ns <= 15 && ni <= 120 && nsi <= 30 && ni % 3 == 0 && nsi % 3 == 0,
            "Invalid mesh counts"
        );
        ensure!(d.raw[0xc0] <= 1, "Unsupported head flag");
        ensure!(
            d.raw[0xc1..0xc1 + usize::from(ni)].iter().all(|&i| i < nv)
                && d.raw[0x161..0x161 + usize::from(nsi)]
                    .iter()
                    .all(|&i| i < ns),
            "Triangle index outside active vertices"
        );
        for (offset, count) in [(0x180, nv), (0x450, ns)] {
            ensure!(
                (0..usize::from(count) * 3).all(|i| d.get(offset + 4 * i).is_finite()),
                "Nonfinite active mesh data"
            );
        }
        ensure!(
            (0..4).all(|i| d.get(0x1c + 4 * i) >= 0.0),
            "Negative wheel radius"
        );
        Ok(())
    }
}
pub fn decode_pack(data: &[u8]) -> Result<Vec<Car>> {
    ensure!(data.len() <= MAX_PACK_BYTES, "Car pack exceeds 16 MiB");
    let mut r = Reader::new(data, 0, data.len())?;
    let stride = r.u32()?;
    let count = r.u32()? as usize;
    ensure!(
        stride == 1344
            && count > 0
            && count
                .checked_mul(1344)
                .and_then(|n| n.checked_add(8))
                .is_some_and(|end| end <= data.len()),
        "Invalid car pack stride/count/size"
    );
    // Original loader reads only the declared records, then closes the stream.
    let mut cars = (0..count)
        .map(|_| Car::decode(r.take(1344)?))
        .collect::<Result<Vec<_>>>()?;
    super::car_hd::attach(&mut cars, &data[8 + count * 1344..]);
    Ok(cars)
}
pub fn decode_palette(data: &[u8]) -> Result<Vec<[u8; 3]>> {
    let mut r = Reader::new(data, 0, data.len())?;
    ensure!(r.take(4)? == b"RIFF", "Expected RIFF palette");
    let length = r.u32()? as usize;
    let overstated = length.checked_add(4) == Some(data.len()); // Declared total is length + 8.
    ensure!(
        (length.checked_add(8) == Some(data.len()) || overstated) && r.take(4)? == b"PAL ",
        "Palette RIFF size/type mismatch"
    );
    let mut colors = None;
    let mut tolerated = false;
    while r.pos < data.len() {
        let tag = r.take(4)?;
        let size = r.u32()? as usize;
        // Fake GR2 palettes omit four trailing bytes but retain both larger sizes.
        // Accept only a final data chunk ending exactly after all 256 entries.
        const PAYLOAD_SIZE: usize = 4 + 256 * 4;
        let chunk = if overstated
            && tag == b"data"
            && size == PAYLOAD_SIZE + 4
            && data.len() - r.pos == PAYLOAD_SIZE
        {
            tolerated = true;
            r.take(PAYLOAD_SIZE)?
        } else {
            r.take(size)?
        };
        if tag == b"data" {
            ensure!(colors.is_none(), "Duplicate palette data");
            let mut p = Reader::new(chunk, 0, chunk.len())?;
            ensure!(
                p.u16()? == 0x300 && p.u16()? == 256,
                "Expected version-0x300 256-color palette"
            );
            let mut entries = Vec::with_capacity(256);
            for _ in 0..256 {
                let value = p.take(4)?;
                entries.push([value[0], value[1], value[2]]);
            }
            colors = Some(entries);
        }
        if !size.is_multiple_of(2) {
            r.take(1)?;
        }
    }
    ensure!(!overstated || tolerated, "Palette RIFF size mismatch");
    colors.ok_or_else(|| anyhow::anyhow!("Missing palette data"))
}
fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            'ß' => "ss".chars().collect::<Vec<_>>(),
            'µ' => vec!['μ'],
            _ => c.to_lowercase().collect(),
        })
        .collect()
}
pub fn select(cars: &[Car], name: Option<&str>, index: Option<usize>) -> Result<usize> {
    ensure!(name.is_none() || index.is_none(), "Choose name or index");
    if let Some(i) = index {
        ensure!(i < cars.len(), "Car index outside pack");
        return Ok(i);
    }
    let name = fold(name.unwrap_or("Formula"));
    let mut found = None;
    for (i, c) in cars.iter().enumerate() {
        if fold(&c.name) == name {
            if found.is_some() {
                bail!("Ambiguous car name; select an index");
            }
            found = Some(i);
        }
    }
    found.ok_or_else(|| anyhow::anyhow!("Car name absent from pack"))
}
