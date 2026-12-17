//! Plane, radial and scenery-surface contacts in recovered operation order.
use super::{math::*, records::Vehicle, vehicle::scenery_impact as impact, world::World};
#[derive(Default, Clone, Copy, Debug)]
pub struct Hit {
    pub force: V3,
    pub lever: V3,
    pub load: f32,
    pub active: bool,
}
#[derive(Clone, Copy)]
pub struct Response {
    pub thickness: f32,
    pub friction: f32,
    pub bounce: f32,
    pub correction: f32,
}
pub fn plane(v: &mut Vehicle, w: &mut World, origin: V3, mut normal: V3, r: Response) -> Hit {
    let relative = sub(v.state.vec(0x58), origin);
    let distance = yxz(relative, normal);
    if distance < 0.0 {
        normal = normal.map(|x| -x);
    }
    let radius = v.param(0x18);
    if distance <= -r.thickness - radius || distance >= radius + r.thickness {
        return Hit::default();
    }
    let [right, up, forward] = std::array::from_fn(|i| v.basis(i));
    let dims = v.definition.vec(0x10);
    let local = [
        yxz(right, normal) * dims[0],
        yxz(up, normal) * dims[1],
        yxz(forward, normal) * dims[2],
    ];
    let length = sqrt(yxz(local, local));
    let local: V3 = std::array::from_fn(|i| (-local[i] / length) * dims[i]);
    let support = add(
        add(scale(right, local[0]), scale(up, local[1])),
        scale(forward, local[2]),
    );
    let offset = add(sub(support, scale(normal, r.thickness)), relative);
    let pv = add(v.state.vec(0x64), cross(support, v.state.vec(0x70)));
    let inward = -yxz(pv, normal);
    let penetration = -yxz(offset, normal);
    let stiffness = ((r.correction - 1.0) * penetration) * r.correction * 100.0;
    let force_normal = inward * r.bounce - stiffness;
    if !(penetration > 0.0 && force_normal > 0.0) {
        return Hit::default();
    }
    v.state.set_vec(
        0x58,
        add(v.state.vec(0x58), scale(normal, penetration * r.correction)),
    );
    let mut tangent = sub(scale(normal.map(|x| -x), inward), pv);
    let length = sqrt(yxz(tangent, tangent));
    let root = sqrt(force_normal * 0.2);
    let cap = root * (v.state.get(0xd0) * r.friction);
    if length > cap {
        tangent = scale(tangent, cap / length);
    }
    let force = add(scale(normal, force_normal), tangent);
    let lever = sub(support, scale(up, yxz(up, support) * 0.8));
    let norm_force = yxz(force, force);
    let perpendicular = sub(
        lever,
        scale(force, yxz(force, lever) / (norm_force + 0.0001)),
    );
    let effective = 1.0 / (yxz(perpendicular, perpendicular) * v.state.get(0xc4) + 1.0);
    v.state.set_vec(
        0x70,
        add(
            v.state.vec(0x70),
            scale(cross(force, lever), v.state.get(0xc4) * effective),
        ),
    );
    v.state
        .set_vec(0x64, add(v.state.vec(0x64), scale(force, effective)));
    let strength = (norm_force * effective) * effective;
    let load = yxz(up, normal) * (effective * root);
    if load > 0.0 {
        v.state.set(0xb4, v.state.get(0xb4) + load);
        v.state.set(0xb8, v.state.get(0xb8) - xyz(up, lever) * load);
    }
    if strength > 50.0 {
        super::scenery_penalty::hit(w, strength, normal);
        impact(v, w, strength, lever, false);
    }
    Hit {
        force,
        lever,
        load: load.max(0.0),
        active: true,
    }
}
pub fn radial(
    v: &mut Vehicle,
    w: &mut World,
    origin: V3,
    direction: Option<V3>,
    r: Response,
) -> Hit {
    let mut relative = sub(v.state.vec(0x58), origin);
    let direction = direction.map(|d| divide(d, sqrt(yxz(d, d)) + 0.001));
    if let Some(d) = direction {
        relative = sub(relative, scale(d, yxz(relative, d)));
    }
    let radius = v.param(0x18) + r.thickness;
    if radius * radius <= yxz(relative, relative) {
        return Hit::default();
    }
    let [right, up, forward] = std::array::from_fn(|i| v.basis(i));
    let dims = v.definition.vec(0x10);
    let local = [
        xyz(right, relative) / dims[0],
        xyz(up, relative) / dims[1],
        xyz(forward, relative) / dims[2],
    ];
    let mut normal = add(
        scale(forward, local[2]),
        add(scale(right, local[0]), scale(up, local[1])),
    );
    if let Some(d) = direction {
        normal = sub(normal, scale(d, yxz(normal, d)));
    }
    normal = divide(normal, sqrt(yxz(normal, normal)) + 0.001);
    let weighted = [
        xyz(right, normal) * dims[0],
        xyz(up, normal) * dims[1],
        xyz(forward, normal) * dims[2],
    ];
    let length = sqrt(yxz(weighted, weighted));
    let sized: V3 = std::array::from_fn(|i| weighted[i] * dims[i]);
    let support = divide(
        add(
            add(scale(right, sized[0]), scale(up, sized[1])),
            scale(forward, sized[2]),
        ),
        length,
    );
    let offset = sub(
        sub(v.state.vec(0x58), support),
        add(scale(normal, r.thickness), origin),
    );
    let pv = add(v.state.vec(0x64), cross(v.state.vec(0x70), support));
    let outward = yxz(pv, normal);
    let depth = yxz(offset, normal);
    let force_normal = (((r.correction - 1.0) * depth) * r.correction) * 100.0 - outward * r.bounce;
    if !(depth < 0.0 && force_normal > 0.0) {
        return Hit::default();
    }
    let lever = sub(support, scale(up, xyz(up, support) * 0.8));
    v.state.set_vec(
        0x58,
        sub(v.state.vec(0x58), scale(normal, depth * r.correction)),
    );
    let mut tangent = sub(scale(normal, outward), pv);
    let length = sqrt(yxz(tangent, tangent));
    let root = sqrt(force_normal * 0.2);
    let cap = root * (v.state.get(0xd0) * r.friction);
    if length > cap {
        tangent = scale(tangent, cap / length);
    }
    let force = add(scale(normal, force_normal), tangent);
    let norm_force = yxz(force, force);
    let perpendicular = sub(
        lever,
        scale(force, xyz(force, lever) / (norm_force + 0.0001)),
    );
    let effective = 1.0 / (yxz(perpendicular, perpendicular) * v.state.get(0xc4) + 1.0);
    v.state.set_vec(
        0x70,
        add(
            v.state.vec(0x70),
            scale(cross(lever, force), v.state.get(0xc4) * effective),
        ),
    );
    v.state
        .set_vec(0x64, add(v.state.vec(0x64), scale(force, effective)));
    let strength = (effective * effective) * norm_force;
    let load = (xyz(up, normal) * root) * effective;
    if load > 0.0 {
        v.state.set(0xb4, v.state.get(0xb4) + load);
        v.state.set(0xb8, v.state.get(0xb8) + xyz(up, lever) * load);
    }
    if strength > 50.0 {
        super::scenery_penalty::hit(w, strength, normal);
        impact(v, w, strength, lever, true);
    }
    Hit {
        force,
        lever,
        load: load.max(0.0),
        active: true,
    }
}
pub fn surface(
    v: &mut Vehicle,
    w: &mut World,
    origin: V3,
    normal: V3,
    r: Response,
    flags: u8,
) -> Hit {
    let facing = if yxz(sub(v.state.vec(0x58), origin), normal) < 0.0 {
        normal.map(|x| -x)
    } else {
        normal
    };
    let body = v.state.get(0xb4);
    let mut hit = plane(v, w, origin, normal, r);
    if flags != 0 {
        v.state.set(0xb4, body);
        let load = hit.load;
        if load > 0.0 {
            let front = ((yxz(v.basis(2), hit.lever) / v.param(0x18) + 1.0) * 0.5).clamp(0.0, 1.0);
            let side = ((yxz(v.basis(0), hit.lever) / v.param(0x10) + 1.0) * 0.5).clamp(0.0, 1.0);
            let a = front * load;
            let b = (1.0 - front) * load;
            let other = 1.0 - side;
            for (i, addend) in [a * side, other * a, b * side, b * other]
                .into_iter()
                .enumerate()
            {
                v.state
                    .set(0xa4 + 4 * i, addend + v.state.get(0xa4 + 4 * i));
            }
            hit.load = 0.0;
        }
        if facing[1] > 0.0 {
            let plane = add(scale(facing, r.thickness), origin);
            for i in 0..4 {
                let mut p = v.point(i);
                let height = (((plane[2] - p[2]) * facing[2] + (plane[0] - p[0]) * facing[0])
                    / facing[1])
                    + plane[1];
                if height > p[1] {
                    p[1] = height;
                    v.set_point(i, p);
                    v.state.raw[0xe4 + i] = flags;
                }
            }
        }
    }
    hit
}
/// One generated geometry primitive: a plane, line or point contact.
pub fn geometry_contact(
    v: &mut Vehicle,
    w: &mut World,
    shape: &str,
    origin: V3,
    direction: Option<V3>,
    r: Response,
    flags: u8,
) {
    match shape {
        "plane" => {
            surface(v, w, origin, direction.expect("plane normal"), r, flags);
        }
        "line" => {
            radial(v, w, origin, direction, r);
        }
        "point" => {
            radial(v, w, origin, None, r);
        }
        _ => panic!("generated shape"),
    }
}
