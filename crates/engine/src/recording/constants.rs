//! Session constants live in the schema, outside tick images and seek deltas.
use super::*;
use crate::reference::{Bytes, World as Fields};

#[derive(Default)]
pub(super) struct Constants {
    pub fields: Fields,
    pub slots: Vec<usize>,
    pub weather: Option<crate::weather::Weather>,
    pub water_grid: Option<crate::local_water::Grid>,
    pub view_water: Option<crate::local_water::LocalWater>,
}

pub(crate) fn moving(o: &ObjectRecord) -> bool {
    o.raw[28] == 1 || matches!(o.raw[0], 36 | 174 | 178)
}

impl Constants {
    pub fn new(world: &World) -> Self {
        let fields = world
            .field_views()
            .into_iter()
            .filter(|v| {
                v.path != "/drawing/heights"
                    && (!crate::physics::persistence::snapshot_mutable(&v.path)
                        || v.path == "/objects")
            })
            .map(|v| {
                (
                    v.path,
                    Bytes {
                        layout: v.layout,
                        data: v.data.into_owned(),
                    },
                )
            })
            .collect();
        Self::from_fields(fields).expect("native session constants")
    }

    pub(super) fn from_fields(fields: Fields) -> Result<Self> {
        if let Some(material) = fields.get("/view/material") {
            ensure!(
                crate::terrain_data::valid_surface_len(material.data.len())
                    && material.data.iter().all(|&m| m < 48),
                "Invalid replay terrain"
            );
        }
        let objects = fields
            .get("/objects")
            .map(|b| {
                ensure!(
                    b.layout == "bytes"
                        && b.data.len().is_multiple_of(52)
                        && b.data.len() / 52 <= crate::assets::track::MAX_OBJECTS,
                    "Invalid constant object records"
                );
                b.data
                    .as_chunks::<52>()
                    .0
                    .iter()
                    .map(|v| ObjectRecord::from_bytes(v))
                    .collect::<Result<Vec<_>>>()
            })
            .transpose()?
            .unwrap_or_default();
        let slots = objects
            .iter()
            .enumerate()
            .filter_map(|(i, o)| moving(o).then_some(i))
            .collect();
        let weather = fields
            .get("/world/weather")
            .map(|b| -> Result<crate::weather::Weather> {
                let weather: crate::weather::Weather = serde_json::from_slice(&b.data)?;
                weather.validate()?;
                Ok(weather)
            })
            .transpose()?;
        let water_grid = fields
            .get("/world/local_water_grid")
            .map(|b| -> Result<crate::local_water::Grid> {
                let grid: crate::local_water::Grid = serde_json::from_slice(&b.data)?;
                ensure!(
                    grid.size.is_finite() && grid.size > 0.,
                    "Invalid water grid"
                );
                Ok(grid)
            })
            .transpose()?;
        let view_water = fields
            .get("/view/size")
            .map(|b| -> Result<_> {
                let size = f32::from_le_bytes(b.data.as_slice().try_into()?);
                ensure!(size.is_finite() && size > 0., "Invalid replay world size");
                Ok(crate::local_water::LocalWater::new(size))
            })
            .transpose()?;
        Ok(Self {
            fields,
            slots,
            weather,
            water_grid,
            view_water,
        })
    }

    pub fn value(&self) -> Value {
        // Both diagnostic height paths refer to the same immutable map.
        json!(
            self.fields
                .iter()
                .filter(|(p, _)| p.as_str() != "/drawing/heights")
                .map(|(p, b)| Field {
                    path: p.clone(),
                    layout: b.layout.clone(),
                    hex: crate::assets::hex(&b.data)
                })
                .collect::<Vec<_>>()
        )
    }

    pub fn parse(value: &Value) -> Result<Self> {
        let rows: Vec<Field> = serde_json::from_value(value.clone())?;
        ensure!(
            rows.len() <= 4096 && rows.windows(2).all(|r| r[0].path < r[1].path),
            "Invalid constant field order"
        );
        let mut fields = Fields::new();
        let mut total = 0usize;
        for row in rows {
            ensure!(
                row.path != "/drawing/heights"
                    && (!crate::physics::persistence::snapshot_mutable(&row.path)
                        || row.path == "/objects"),
                "Mutable field in session constants"
            );
            total = total
                .checked_add(row.hex.len())
                .context("Constant data overflow")?;
            ensure!(total <= LIMIT * 2, "Session constants too large");
            fields.insert(
                row.path,
                Bytes {
                    layout: row.layout,
                    data: unhex(&row.hex)?,
                },
            );
        }
        Self::from_fields(fields)
    }

    pub fn objects(&self, bytes: &[u8]) -> Result<Vec<ObjectRecord>> {
        ensure!(
            bytes.len() == self.slots.len() * 52,
            "Invalid mutable object records"
        );
        let mut result = self
            .fields
            .get("/objects")
            .map(|b| {
                b.data
                    .as_chunks::<52>()
                    .0
                    .iter()
                    .map(|raw| ObjectRecord { raw: *raw })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        for (&slot, raw) in self.slots.iter().zip(bytes.as_chunks::<52>().0) {
            let record = ObjectRecord::from_bytes(raw)?;
            ensure!(
                record.raw[0] == result[slot].raw[0]
                    && record.raw[28] == result[slot].raw[28]
                    && (crate::gr2_objects::get(record.raw[0]).is_none()
                        || record.raw[1] == result[slot].raw[1]),
                "Mutable object identity changed"
            );
            result[slot] = record;
        }
        Ok(result)
    }
}
