//! Read-only mapping from the physical car state to mixer parameters.
use reverserally_engine::physics::records::Vehicle;

// Pitch rate uses drivetrain speed / gearing,
// integer Hz, divided by the original 22050 Hz mixer rate; underwater halves it.
pub(super) fn engine_pitch(drive: f32, gearing: f32, submerged: bool) -> f32 {
    let hz = ((drive.abs() * 4. + 50.) / gearing) * if submerged { 5000. } else { 10000. };
    if hz.is_finite() {
        (hz.trunc() / 22050.).clamp(0.05, 8.)
    } else {
        1.
    }
}

// Original hundredth-dB
// attenuation reduces to sqrt((100 * accumulator + 1) / 1e10) at full volume.
pub(super) fn effect_gain(accumulator: f32) -> f32 {
    (((accumulator.clamp(0., 1e8) * 100. + 1.) / 1e10).sqrt()).clamp(0., 1.)
}

pub(super) fn skid_contact_energy(
    material: u8,
    flag: u8,
    load: f32,
    slip: f32,
    damping: f32,
) -> f32 {
    if flag > 1
        || slip <= 0.
        || load <= 0.
        || !((1..8).contains(&material) || (28..40).contains(&material))
    {
        return 0.;
    }
    // Tyre slip alone is insufficient. Gentle slowing,
    // including finished AI cars, stays silent below the original threshold.
    // Subtract before accumulating contacts; do not impose a minimum gain.
    ((slip * load * 0.4 / damping) - 1.).max(0.) * 1e7
}

#[derive(Clone, Copy)]
pub(super) enum Surface<'a> {
    Paged(&'a reverserally_engine::physics::paged::Paged<u8>),
    Flat(&'a [u8]),
}
impl Surface<'_> {
    fn len(self) -> usize {
        match self {
            Self::Paged(v) => v.len(),
            Self::Flat(v) => v.len(),
        }
    }
}
impl std::ops::Index<usize> for Surface<'_> {
    type Output = u8;
    fn index(&self, i: usize) -> &u8 {
        match self {
            Self::Paged(v) => &v[i],
            Self::Flat(v) => &v[i],
        }
    }
}
#[cfg(test)]
impl<'a> From<&'a Vec<u8>> for Surface<'a> {
    fn from(v: &'a Vec<u8>) -> Self {
        Self::Flat(v)
    }
}
pub(super) fn skid_energy<'a>(
    v: &Vehicle,
    previous: &[f64; 25],
    count: usize,
    cell: f32,
    material: impl Into<Surface<'a>>,
) -> f32 {
    let material = material.into();
    // The original wheel pass runs after tyre forces, before ground contact
    // replaces the loads. Reuse the preceding tick's contact loads and entry
    // speed, with the same grip weighting as native before_world.
    let velocity = [previous[3] as f32, previous[4] as f32, previous[5] as f32];
    let speed = reverserally_engine::physics::math::sqrt(reverserally_engine::physics::math::xyz(
        velocity, velocity,
    ));
    let damping = ((v.state.get(0xa0).abs() + 40.) * 0.0001) * (speed + 10.);
    let mut energy = 0.;
    let side = reverserally_engine::terrain_data::surface_side(material.len());
    for wheel in 0..4 {
        if v.state.raw[0xe4 + wheel] > 1 {
            continue;
        }
        let slip = v.state.get(0xbc + 4 * (wheel / 2));
        // Read the contact's material. Original emission sums the rasterized
        // footprint during wheel drawing; this bounded center sample approximates it.
        let p = v.point(wheel);
        let x = (p[0] / cell) as i32;
        let z = (p[2] / cell) as i32;
        if (0..side as i32).contains(&x) && (0..side as i32).contains(&z) {
            let material = material[z as usize * side + x as usize];
            if !((1..8).contains(&material) || (28..40).contains(&material)) {
                continue;
            }
            let grip = if count == 1 {
                v.param(0x2c + 4 * reverserally_engine::physics::surfaces::index(material))
            } else {
                reverserally_engine::physics::surfaces::coefficient(&v.definition, material, 0x2c)
                    .expect("Admitted road material")
            };
            let load = previous[20 + wheel] as f32 * grip;
            energy += skid_contact_energy(material, v.state.raw[0xe4 + wheel], load, slip, damping);
        }
    }
    energy
}
