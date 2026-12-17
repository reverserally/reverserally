//! Persistent presentation from recorded contact shades. This history belongs
//! to the viewer, independently of its much shorter smoke and spray history.
use super::{Contact, In, MAX_PLAYERS, Reader, Schema, bursts, decode_frame};
use crate::local_water::LocalWater;
use crate::physics::paged::Paged;
use crate::physics::{math, surfaces, tyres};
use anyhow::{Context, Result, ensure};
use std::{collections::VecDeque, io::Cursor, sync::Arc};

// Bound both the number of full maps and the recent changes kept for reverse.
const CHECKPOINTS: u64 = 8;
const UNDO_TICKS: usize = 500;
const UNDO_BYTES: usize = 12 * 1024 * 1024;
type Change = (u32, u8);

type Wear = [[u8; 4]; MAX_PLAYERS];

#[derive(Clone)]
struct Checkpoint {
    tick: u64,
    cells: Paged<u8>,
    water: LocalWater,
    wear: Wear,
}

struct Undo {
    wear: Wear,
    changes: Vec<Change>,
    water: LocalWater,
    bytes: usize,
}

#[derive(Clone)]
pub(in crate::recording) struct TyreMarks {
    tick: u64,
    size: f32,
    cells: Paged<u8>,
    water: LocalWater,
    wear: Wear,
    checkpoints: Vec<Checkpoint>,
    undo: VecDeque<Arc<Undo>>,
    undo_bytes: usize,
}

// Same 20 cm contact radius as wheel::update. Cap unusually small
// tracks so a recording cannot turn one sample into a map-wide edit.
fn footprint(point: [f32; 3], size: f32, side: usize) -> impl Iterator<Item = usize> {
    let cell = size / side as f32;
    let radius = (0.2 / cell).min(8.);
    let (x, z) = (point[0] / cell, point[2] / cell);
    let range =
        |v: f32| ((v - radius).ceil() as i32).max(0)..=((v + radius) as i32).min(side as i32 - 1);
    let columns = range(x);
    range(z).flat_map(move |row| {
        columns.clone().filter_map(move |col| {
            ((col as f32 - x).powi(2) + (row as f32 - z).powi(2) <= radius * radius)
                .then_some(row as usize * side + col as usize)
        })
    })
}

// Estimate wheel::update's wear counter from the recorded slip and load.
// Grass wears through to dirt under slip. Gravel, sand and snow also rut
// under rolling tyres, each within its own four-shade range.
fn rut(value: u8, counter: &mut u8, slip: f32, speed: f32, load: f32) -> u8 {
    let (amount, gain, boundary) = match value {
        8..=11 => (slip * load, 25., 16),
        12..=15 => (slip * 3. * load, 25., 16),
        _ => ((slip * 0.5 + speed * 0.25) * load, 30., (value / 4 + 1) * 4),
    };
    let fraction = 1. - 1. / (amount.max(0.) + 1.);
    let next = ((f32::from(*counter) + (fraction * gain).floor()) * 0.95) as u8;
    *counter = if next > 150 { next - 150 } else { next };
    let strength = if value < 16 {
        f32::from(next) * load * 0.05
    } else {
        f32::from(next) * 0.007
    };
    let wear = (1. - 1. / (strength + 1.)) * f32::from(boundary - value);
    (value + wear as u8).min(boundary - 1)
}

impl TyreMarks {
    fn new(schema: &Schema) -> Result<Self> {
        let fields = &schema.2.fields;
        let cells = Paged::from(
            fields
                .get("/view/material")
                .context("Missing replay terrain")?
                .data
                .clone(),
        );
        let water = schema
            .2
            .view_water
            .clone()
            .context("Missing replay water presentation")?;
        Ok(Self {
            tick: 0,
            size: water.grid.size,
            wear: Default::default(),
            checkpoints: vec![Checkpoint {
                tick: 0,
                cells: cells.clone(),
                water: water.clone(),
                wear: Default::default(),
            }],
            cells,
            water,
            undo: VecDeque::new(),
            undo_bytes: 0,
        })
    }

    fn restore(&mut self, target: u64) {
        if target < self.tick && self.tick - target <= self.undo.len() as u64 {
            while self.tick > target {
                let undo = self.undo.pop_back().unwrap();
                self.undo_bytes -= undo.bytes;
                self.water = undo.water.clone();
                self.wear = undo.wear;
                for &(index, old) in undo.changes.iter().rev() {
                    self.cells[index as usize] = old;
                }
                self.tick -= 1;
            }
            return;
        }
        let checkpoint = self
            .checkpoints
            .iter()
            .rev()
            .find(|c| c.tick <= target)
            .unwrap();
        if target < self.tick || checkpoint.tick > self.tick {
            self.tick = checkpoint.tick;
            self.cells = checkpoint.cells.clone();
            self.water = checkpoint.water.clone();
            self.wear = checkpoint.wear;
            self.undo.clear();
            self.undo_bytes = 0;
        }
    }

    fn write(&mut self, index: usize, value: u8, changes: &mut Vec<Change>) {
        let old = self.cells[index];
        if old != value {
            changes.push((index as u32, old));
            self.cells[index] = value;
        }
    }

    fn contact(&mut self, contact: Contact, slipping: bool, changes: &mut Vec<Change>) {
        let side = self.cells.len().isqrt();
        let index = contact.index(self.size, side);
        let shade = contact.surface;
        // The centre sample is recorded after wear, including wetness and
        // earlier passes. Never spread rubber across paint, dirt or a bridge.
        self.write(index, shade, changes);
        if !slipping || contact.flag > 1 || !(2..=7).contains(&shade) {
            return;
        }
        for i in footprint(contact.point, self.size, side) {
            if (1..shade).contains(&self.cells[i]) {
                self.write(i, shade, changes);
            }
        }
    }

    // Like wheel::loose, move only pre-existing loose grains, revealing
    // their underlying surface and preserving the destination's material.
    fn scatter(&mut self, source: usize, drift: [f32; 2], seed: u32, changes: &mut Vec<Change>) {
        let side = self.cells.len().isqrt();
        let loose = self.cells[source];
        let row = (source / side) as i32;
        let col = (source % side) as i32;
        let key = seed ^ source as u32;
        let land = |v: i32, d: f32, key| {
            v.saturating_add((d * bursts::sample(key)) as i32)
                .clamp(0, side as i32 - 1) as usize
        };
        let target = land(row, drift[1], key ^ 0x9e37_79b9) * side + land(col, drift[0], key);
        if target == source {
            return;
        }
        let cover = match self.cells[target] {
            0 => 40,
            1..=7 => 41,
            8..=15 => 42,
            16..=19 => 43,
            20..=23 => 44,
            paint @ 28..=39 => 45 + (paint - 28) / 4,
            other => other,
        };
        self.write(target, cover, changes);
        self.write(
            source,
            [0, 1, 12, 16, 20, 28, 32, 36][(loose - 40) as usize],
            changes,
        );
    }

    fn advance(&mut self, reader: &mut Reader, water_rate: f32, keep_undo: bool) -> Result<()> {
        // The live step uses the previous boundary's wheel positions before
        // updating them. Only mutate the viewer's copy of the ground and water.
        let previous = reader.schema.view_parts(&reader.image)?;
        let frame = decode_frame(previous.frame)?;
        let water = keep_undo.then(|| self.water.clone());
        let wear = self.wear;
        let mut changes = Vec::new();
        let mut wheels = In(Cursor::new(previous.wheels));
        wheels.f32()?;
        let mut previous_contacts = [[Contact::default(); 4]; MAX_PLAYERS];
        for contacts in &mut previous_contacts[..frame.count] {
            *contacts = wheels.wheels()?.0;
        }
        wheels.finish()?;
        reader.seek(self.tick + 1)?;
        let parts = reader.schema.view_parts(&reader.image)?;
        let roster = reader.roster.as_ref().context("Missing replay roster")?;
        ensure!(
            frame.count == roster.ids.len(),
            "Replay frame roster differs"
        );
        let mut r = In(Cursor::new(parts.wheels));
        r.f32()?; // impact
        let mut samples = Vec::with_capacity(frame.count);
        for (slot, contacts) in previous_contacts[..frame.count].iter().enumerate() {
            // The new slip belongs to the pass over the previous contact.
            let (current, slip) = r.wheels()?;
            samples.push((current, slip));
            if frame.consumables[slot].waiting {
                continue;
            }
            let v = frame.cars[slot].values;
            let velocity = [3, 4, 5].map(|i| v[i] as f32);
            let speed = math::sqrt(math::xyz(velocity, velocity));
            let drift = [3, 5].map(|i| (v[i] - v[i + 12] * v[18]) as f32);
            for (wheel, &contact) in contacts.iter().enumerate() {
                let load = v[20 + wheel] as f32;
                if contact.flag > 1 || load <= 0.001 {
                    self.wear[slot][wheel] = 0;
                    continue;
                }
                if frame.wheel_water[slot].paved[wheel] {
                    self.water.dry(
                        0,
                        contact.point,
                        frame.weather.wetness,
                        velocity[0].hypot(velocity[2]),
                        load,
                        frame.count,
                    );
                }
                let grip = surfaces::coefficient(&roster.definitions[slot], contact.surface, 0x2c)?
                    * tyres::grip(
                        frame.consumables[slot].wet_tyres,
                        contact.surface,
                        contact.flag,
                        frame.wheel_water[slot].wetness[wheel],
                    );
                let seed = (frame.source_tick as u32).wrapping_mul(0x85eb_ca6b)
                    ^ ((slot * 4 + wheel) as u32).rotate_left(24);
                let mut counter = self.wear[slot][wheel];
                let side = self.cells.len().isqrt();
                for index in footprint(contact.point, self.size, side) {
                    let value = self.cells[index];
                    match value {
                        8..=27 => {
                            let worn =
                                rut(value, &mut counter, slip[wheel / 2], speed, load * grip);
                            self.write(index, worn, &mut changes);
                        }
                        40..=47 => self.scatter(index, drift, seed, &mut changes),
                        _ => counter = 0,
                    }
                }
                self.wear[slot][wheel] = counter;
            }
        }
        r.finish()?;
        self.water
            .advance_rain(frame.weather.rain, frame.weather.wetness, water_rate);
        if frame.weather.wetness > 0. {
            let (_, _, weather) = super::frame_header(&mut In(Cursor::new(parts.frame)))?;
            if weather.wetness == 0. {
                self.water.rain += 1.;
            }
        }
        // Every observed centre already includes all cars' contributions.
        for (contacts, slip) in samples {
            for (wheel, contact) in contacts.into_iter().enumerate() {
                self.contact(contact, slip[wheel / 2] > 0., &mut changes);
            }
        }
        self.tick = reader.tick;
        if let Some(water) = water {
            let bytes = changes.capacity() * size_of::<Change>()
                + self
                    .water
                    .cells
                    .unshared_pages(&water.cells)
                    .map(|(_, p)| p.len())
                    .sum::<usize>();
            self.undo_bytes += bytes;
            self.undo.push_back(Arc::new(Undo {
                wear,
                changes,
                water,
                bytes,
            }));
            while self.undo.len() > UNDO_TICKS || self.undo_bytes > UNDO_BYTES {
                self.undo_bytes -= self.undo.pop_front().unwrap().bytes;
            }
        }
        let stride = reader.ticks.div_ceil(CHECKPOINTS).max(UNDO_TICKS as u64);
        if self.tick.is_multiple_of(stride) && self.tick > self.checkpoints.last().unwrap().tick {
            self.checkpoints.push(Checkpoint {
                tick: self.tick,
                cells: self.cells.clone(),
                water: self.water.clone(),
                wear: self.wear,
            });
        }
        Ok(())
    }
}

impl Reader {
    /// Just the bounded ground snapshots, up to the latest useful history
    /// start. Keep the display cursor untouched even on a bad future chunk.
    /// A cancelled scan can still hand off every fully reconstructed tick.
    pub fn warm_playback_surface(
        &mut self,
        through: u64,
        water_rate: f32,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<()> {
        ensure!(through <= self.ticks, "Replay tick outside recording");
        if !self.schema.is_view() || through == 0 || cancelled() {
            return Ok(());
        }
        let mut scan = self.fork()?;
        scan.seek(0)?;
        let mut marks = TyreMarks::new(&scan.schema)?;
        while marks.tick < through && !cancelled() {
            marks.advance(&mut scan, water_rate, false)?;
        }
        self.tyre_marks = Some(Box::new(marks));
        Ok(())
    }

    /// Only the presentation cursor needs the accumulated surface. Raw seeks
    /// for previews and exports still go straight to a keyframe.
    pub fn seek_playback(
        &mut self,
        target: u64,
        water_rate: f32,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<bool> {
        ensure!(target <= self.ticks, "Replay tick outside recording");
        if self.schema.is_view() {
            let mut marks = match self.tyre_marks.take() {
                Some(marks) => marks,
                None => Box::new(TyreMarks::new(&self.schema)?),
            };
            marks.restore(target);
            if marks.tick < target {
                self.seek(marks.tick)?;
            }
            while marks.tick < target {
                if cancelled() {
                    self.tyre_marks = Some(marks);
                    return Ok(false);
                }
                marks.advance(self, water_rate, true)?;
            }
            self.tyre_marks = Some(marks);
        }
        self.seek(target)?;
        Ok(true)
    }

    pub(in crate::recording) fn view_surface(&self) -> Option<(&Paged<u8>, &LocalWater)> {
        self.tyre_marks
            .as_ref()
            .filter(|m| m.tick == self.tick)
            .map(|m| (&m.cells, &m.water))
    }
}
