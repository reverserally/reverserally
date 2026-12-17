use super::{
    collision::{self, Response},
    cone_generated as cone, geometry_generated,
    math::*,
    records::{ObjectRecord, Vehicle},
    vehicle::allocate,
    world::World,
};
pub fn boundaries(size: f32) -> [(V3, V3); 4] {
    let end = size + 1.0;
    [
        ([-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        ([end, 0.0, 0.0], [-1.0, 0.0, 0.0]),
        ([0.0, 0.0, -1.0], [0.0, 0.0, 1.0]),
        ([0.0, 0.0, end], [0.0, 0.0, -1.0]),
    ]
}
pub fn move_objects(w: &mut World) {
    #[cfg(test)]
    if w.objects.exhaustive() {
        for o in w
            .objects
            .contact_records()
            .iter_mut()
            .filter(|o| o.raw[0] != 0)
        {
            move_one(o, &w.heightmap);
        }
        return;
    }
    for id in w.objects.moving() {
        if w.objects[id].raw[0] != super::gr2_cones::KIND {
            move_one(&mut w.objects.contact_records()[id], &w.heightmap);
        }
    }
}
fn move_one(o: &mut ObjectRecord, heightmap: &super::terrain::Heightmap) {
    if o.raw[28] != 1 || o.raw[0] == super::gr2_cones::KIND {
        return;
    }
    let mut pos = add(o.vec(4), divide(o.vec(36), 100.0));
    pos[1] = heightmap.height(pos, true);
    o.set_vec(4, pos);
    let vel = scale(o.vec(36), 0.95);
    o.set_vec(36, vel);
    if f64::from(xyz(vel, vel)) < 0.01 {
        o.set_vec(36, [0.0; 3]);
        o.raw[29] = 0;
    }
}
pub(super) fn basis(axis: V3) -> V3 {
    let side = cross([0.0, 1.0, 0.0], axis);
    cross(axis, divide(side, sqrt(yxz(side, side)) + 0.001))
}
fn response(thickness: f32) -> Response {
    Response {
        thickness,
        friction: 1.0,
        bounce: 0.1,
        correction: 0.01,
    }
}
pub fn car_cone(v: &mut Vehicle, w: &mut World, o: &mut ObjectRecord) {
    let pos = o.vec(4);
    let relative = sub(v.state.vec(0x58), pos);
    let radius = v.param(0x18) + 2.8;
    if radius * radius <= relative[0] * relative[0] + relative[2] * relative[2] {
        return;
    }
    let up = [0.0, 1.0, 0.0];
    if 1.7 > (relative[0] * 0.0 + relative[1]) + relative[2] * 0.0 {
        collision::radial(v, w, pos, Some(up), response(0.7));
    }
    for (height, thickness) in [(0.4, 0.8), (1.7, 0.5)] {
        let hit = collision::radial(v, w, add(pos, scale(up, height)), None, response(thickness));
        o.set_vec(
            36,
            sub(o.vec(36), scale(hit.force, 1.0 / (o.get(32) * 100.0))),
        );
    }
    if xyz(o.vec(36), o.vec(36)) > 0.0 {
        o.raw[29] = 1;
    }
}
pub fn car_person(v: &mut Vehicle, w: &mut World, o: &ObjectRecord, scratch: &mut V3) {
    let pos = o.vec(4);
    let relative = sub(v.state.vec(0x58), pos);
    let radius = v.param(0x18) + 1.5;
    if radius * radius <= relative[0] * relative[0] + relative[2] * relative[2] {
        return;
    }
    *scratch = o.vec(16);
    let up = basis(*scratch);
    let mut force = [0.0; 3];
    if 1.5 > yxz(relative, up) {
        collision::radial(v, w, pos, Some(up), response(0.5));
    }
    for height in [0.0, 1.0, 2.0] {
        let origin = if height == 0.0 {
            pos
        } else {
            add(pos, scale(up, height))
        };
        let hit = collision::radial(v, w, origin, None, response(0.8));
        force = add(force, hit.force);
    }
    if yxz(force, force) > 1.0 {
        let vel = v.state.vec(0x64);
        let speed = sqrt(yxz(vel, vel));
        if speed > 10.0 {
            allocate(
                w,
                8,
                ((speed * speed) * 5.0) as i64 as u8,
                add(pos, scale(up, 1.4)),
                vel,
            );
        }
    }
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct SceneryContact {
    pub car: usize,
    pub object: usize,
    pub kind: u8,
    pub position: V3,
    pub velocity_change: f32,
    pub correction: f32,
    pub impact: bool,
}

fn observe_contact(v: &Vehicle, w: &mut World, object: usize, before: (V3, V3, f32)) {
    if !w.observe_scenery {
        return;
    }
    let dv = sub(v.state.vec(0x64), before.1);
    let dp = sub(v.state.vec(0x58), before.0);
    // Horizontal changes exclude ordinary bridge/deck support.
    let velocity_change = sqrt(yxz(dv, dv));
    let correction = sqrt(yxz(dp, dp));
    if velocity_change > 0.01 || correction > 0.001 || w.impact != before.2 {
        w.scenery_contacts.push(SceneryContact {
            car: usize::from(v.state.raw[0]),
            object,
            kind: w.objects[object].raw[0],
            position: v.state.vec(0x58),
            velocity_change,
            correction,
            impact: w.impact != before.2,
        });
    }
}

pub(super) fn sunk_tyre(v: &mut Vehicle, w: &mut World, o: &ObjectRecord, scratch: &mut V3) {
    // Sunk tyres are ride-over kerbs. Keep their native rounded bump response
    // without starting, refreshing or clearing a scenery-impact penalty.
    let penalty = w.scenery_penalty_ticks[w.contact_car];
    geometry_generated::dispatch(v, w, 10, o.vec(4), o.vec(16), scratch);
    w.scenery_penalty_ticks[w.contact_car] = penalty;
}

pub fn car_dispatch(v: &mut Vehicle, w: &mut World) {
    #[cfg(test)]
    if w.objects.exhaustive() {
        let mut scratch = [0.; 3];
        for i in 6..w.objects.len() {
            let mut o = w.objects[i].clone();
            let before = (v.state.vec(0x58), v.state.vec(0x64), w.impact);
            let previous_heights: [f32; 4] = std::array::from_fn(|wheel| v.point(wheel)[1]);
            match o.raw[0] {
                10 => sunk_tyre(v, w, &o, &mut scratch),
                32 => car_person(v, w, &o, &mut scratch),
                36 => car_cone(v, w, &mut o),
                super::gr2_cones::KIND => super::gr2_cones::strike(v, w, &mut o),
                kind if kind <= 36 && super::gr2_objects::gr1_car(v, w, &o, &mut scratch) => {}
                kind if crate::gr2_objects::get(kind).is_some() => {
                    super::gr2_objects::car(v, w, &o)
                }
                kind => geometry_generated::dispatch(v, w, kind, o.vec(4), o.vec(16), &mut scratch),
            }
            observe_contact(v, w, i, before);
            for (wheel, old_height) in previous_heights.into_iter().enumerate() {
                if v.point(wheel)[1] > old_height && v.state.raw[0xe4 + wheel] >= 2 {
                    w.local_water.contacts[w.contact_car][wheel] =
                        if crate::local_water::paved_deck(o.raw[0]) {
                            1
                        } else {
                            crate::local_water::NO_SURFACE
                        };
                }
            }
            if w.objects[i] != o {
                w.objects.contact_records()[i] = o;
            }
        }
        super::bollards::support(v, &mut w.bollard_wheels[w.contact_car]);
        return;
    }
    let mut scratch = [0.0; 3];
    let mut first = 6;
    loop {
        let position = v.state.vec(0x58);
        let candidates = w.objects.candidates(position, v.param(0x18), first);
        let mut moved = false;
        for i in candidates {
            let mut o = w.objects[i].clone();
            let before = (v.state.vec(0x58), v.state.vec(0x64), w.impact);
            let previous_heights: [f32; 4] = std::array::from_fn(|wheel| v.point(wheel)[1]);
            match o.raw[0] {
                10 => sunk_tyre(v, w, &o, &mut scratch),
                32 => car_person(v, w, &o, &mut scratch),
                36 => car_cone(v, w, &mut o),
                super::gr2_cones::KIND => super::gr2_cones::strike(v, w, &mut o),
                kind if kind <= 36 && super::gr2_objects::gr1_car(v, w, &o, &mut scratch) => {}
                kind if crate::gr2_objects::get(kind).is_some() => {
                    super::gr2_objects::car(v, w, &o)
                }
                kind => geometry_generated::dispatch(v, w, kind, o.vec(4), o.vec(16), &mut scratch),
            }
            observe_contact(v, w, i, before);
            for (wheel, old_height) in previous_heights.into_iter().enumerate() {
                if v.point(wheel)[1] > old_height && v.state.raw[0xe4 + wheel] >= 2 {
                    w.local_water.contacts[w.contact_car][wheel] =
                        if crate::local_water::paved_deck(o.raw[0]) {
                            1
                        } else {
                            crate::local_water::NO_SURFACE
                        };
                }
            }
            if w.objects[i] != o {
                w.objects.contact_records()[i] = o;
            }
            first = i + 1;
            // Corrections can expose new later contacts. Never revisit earlier
            // records, and retain the shared scratch across candidate refreshes.
            let after = v.state.vec(0x58);
            if position[0].to_bits() != after[0].to_bits()
                || position[2].to_bits() != after[2].to_bits()
            {
                moved = true;
                break;
            }
        }
        if !moved {
            break;
        }
    }
    super::bollards::support(v, &mut w.bollard_wheels[w.contact_car]);
}
fn cone_person(v: &mut ObjectRecord, o: &ObjectRecord, scratch: &mut V3) {
    let pos = o.vec(4);
    let relative = sub(v.vec(4), pos);
    let radius = v.get(48) + 1.5;
    if radius * radius <= relative[0] * relative[0] + relative[2] * relative[2] {
        return;
    }
    *scratch = o.vec(16);
    let up = basis(*scratch);
    if 1.5 > yxz(relative, up) {
        cone::line(v, pos, up, 0.5);
    }
    cone::point(v, pos, 0.8, 1.0);
    cone::point(v, add(pos, scale(up, 1.0)), 0.8, 1.0);
    cone::point(v, add(pos, scale(up, 2.0)), 0.8, 1.0);
}
pub fn world_contacts(w: &mut World) {
    for i in w.objects.moving() {
        let o = &w.objects[i];
        if o.raw[28] != 1 || o.raw[29] != 1 || o.raw[0] == super::gr2_cones::KIND {
            continue;
        }
        let mut mover = o.clone();
        cone_contacts(w, i, &mut mover);
        if w.objects[i] != mover {
            w.objects.contact_records()[i] = mover;
        }
    }
}

pub(super) fn cone_contacts(w: &mut World, i: usize, mover: &mut ObjectRecord) {
    for (origin, direction) in boundaries(w.drawing.size) {
        cone::plane(mover, origin, direction, 1.0);
    }
    let mut scratch = [0.0; 3];
    let mut first = 6;
    loop {
        let position = mover.vec(4);
        let query_radius = mover.get(48);
        let candidates = w.objects.candidates(position, query_radius, first);
        let mut moved = false;
        for j in candidates {
            if i == j {
                continue;
            }
            let mut right = w.objects[j].clone();
            let (a, b) = (&mut *mover, &mut right);
            if super::gr2_objects::gr1_cone(a, b, &mut scratch) {
            } else if crate::gr2_objects::get(b.raw[0]).is_some() {
                super::gr2_objects::cone(a, b);
            } else if b.raw[0] == 32 {
                cone_person(a, b, &mut scratch);
            } else {
                cone::dispatch(a, b, &mut scratch);
            }
            first = j + 1;
            let after = a.vec(4);
            if w.objects[j] != right {
                w.objects.contact_records()[j] = right;
            }
            if position[0].to_bits() != after[0].to_bits()
                || position[2].to_bits() != after[2].to_bits()
            {
                moved = true;
                break;
            }
        }
        if !moved {
            break;
        }
    }
}
