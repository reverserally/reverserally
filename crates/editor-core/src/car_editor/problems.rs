//! Live checks for the problems panel and limit meters. Errors block saving;
//! warnings describe legal but probably unintended content.
use super::{Car, Document, Hd, Layer, glb, record};
use crate::assets::car::MAX_PACK_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
}

/// What a problem points at, so the UI can select it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Pack,
    Name,
    Physics,
    Hitbox,
    Wheel(usize),
    Layer(Layer),
    Triangle(Layer, usize),
    Vertex(Layer, usize),
    Hd,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// `None` for pack-level problems.
    pub car: Option<u64>,
    pub severity: Severity,
    pub target: Target,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Usage {
    pub label: &'static str,
    pub used: usize,
    pub limit: usize,
    /// Over the limit is an error rather than an impossible state.
    pub hard: bool,
}
impl Usage {
    pub fn fraction(&self) -> f32 {
        self.used as f32 / self.limit.max(1) as f32
    }
    pub fn over(&self) -> bool {
        self.used > self.limit
    }
}

pub fn usage(car: &Car) -> Vec<Usage> {
    let body = record::body(&car.record);
    let shadow = record::shadow(&car.record);
    let mut rows = vec![
        Usage {
            label: "SD vertices",
            used: body.vertices.len(),
            limit: record::MAX_BODY_VERTICES,
            hard: true,
        },
        Usage {
            label: "SD triangles",
            used: body.triangles.len(),
            limit: record::MAX_BODY_TRIANGLES,
            hard: true,
        },
        Usage {
            label: "Shadow vertices (physics)",
            used: shadow.vertices.len(),
            limit: record::MAX_PHYSICS_SHADOW_VERTICES,
            hard: false,
        },
        Usage {
            label: "Shadow triangles",
            used: shadow.triangles.len(),
            limit: record::MAX_SHADOW_TRIANGLES,
            hard: true,
        },
    ];
    let hd = match &car.hd {
        Some(Hd::Authored(a)) => Some(a.mesh.triangles.len()),
        Some(Hd::Imported(m)) => Some(m.model.indices.len() / 3),
        None => None,
    };
    if let Some(used) = hd {
        rows.push(Usage {
            label: "HD triangles",
            used,
            limit: super::MAX_HD_TRIANGLES,
            hard: true,
        });
    }
    rows
}

/// Upper bound on the saved size without encoding: records, generated GLBs,
/// imported bytes (without deduplication) and a manifest allowance.
pub fn estimated_size(doc: &Document) -> usize {
    let mut size = 8 + doc.cars.len() * 1344;
    let mut models = 0;
    for car in &doc.cars {
        size += match &car.hd {
            Some(Hd::Authored(a)) => glb::encode_body(a, &[]).map_or(0, |b| b.len()),
            Some(Hd::Imported(m)) => m.bytes.len(),
            None => continue,
        };
        models += 1;
    }
    if models > 0 {
        size += 24 + models * 320;
    }
    if let Some(t) = &doc.trailer
        && doc.car(t.owner).is_some()
    {
        size += t.bytes.len();
    }
    size
}

pub fn check(doc: &Document, size: usize) -> Vec<Problem> {
    let mut out = vec![];
    if size > MAX_PACK_BYTES {
        out.push(Problem {
            car: None,
            severity: Severity::Error,
            target: Target::Pack,
            message: format!(
                "Pack is about {:.1} MiB; the limit is 16 MiB",
                size as f64 / 1048576.
            ),
        });
    }
    for car in &doc.cars {
        out.extend(check_car(car));
    }
    out.sort_by_key(|p| p.severity);
    out
}

pub fn check_car(car: &Car) -> Vec<Problem> {
    let mut out = vec![];
    let mut push = |severity, target, message: String| {
        out.push(Problem {
            car: Some(car.id),
            severity,
            target,
            message,
        })
    };
    let r = &car.record;
    if car.name().trim().is_empty() {
        push(Severity::Error, Target::Name, "Car has no name".into());
    }
    for field in record::Field::all() {
        if !record::field(r, field).is_finite() {
            push(
                Severity::Error,
                Target::Physics,
                format!("{} is not a finite number", field.label()),
            );
        }
    }
    if record::field(r, record::Field::Performance(5)).partial_cmp(&0.)
        != Some(std::cmp::Ordering::Greater)
    {
        push(
            Severity::Error,
            Target::Physics,
            "Mass must be positive".into(),
        );
    }
    if !record::hitbox(r).iter().all(|v| *v > 0. && v.is_finite()) {
        push(
            Severity::Error,
            Target::Hitbox,
            "Collision box dimensions must be positive".into(),
        );
    }
    for i in 0..4 {
        let w = record::wheel(r, i);
        if !(w.radius >= 0. && w.radius.is_finite()) || !w.position.iter().all(|v| v.is_finite()) {
            push(
                Severity::Error,
                Target::Wheel(i),
                format!(
                    "{} wheel needs a finite, non-negative radius",
                    record::WHEELS[i]
                ),
            );
        }
    }
    if !record::head_position(r).iter().all(|v| v.is_finite()) {
        push(
            Severity::Error,
            Target::Physics,
            "Head position must be finite".into(),
        );
    }
    let body = record::body(r);
    if body.triangles.is_empty() {
        push(
            Severity::Warning,
            Target::Layer(Layer::Body),
            "SD body has no triangles; GR1 and SD rendering show only wheels".into(),
        );
    }
    mesh_checks(&body, Layer::Body, Severity::Warning, &mut push);
    let shadow = record::shadow(r);
    if shadow.vertices.len() > record::MAX_PHYSICS_SHADOW_VERTICES {
        push(
            Severity::Error,
            Target::Layer(Layer::Shadow),
            format!(
                "Shadow has {} vertices; the physics accepts at most {}",
                shadow.vertices.len(),
                record::MAX_PHYSICS_SHADOW_VERTICES
            ),
        );
    }
    mesh_checks(&shadow, Layer::Shadow, Severity::Warning, &mut push);
    match &car.hd {
        Some(Hd::Authored(a)) => {
            if a.mesh.triangles.is_empty() {
                push(
                    Severity::Error,
                    Target::Layer(Layer::Hd),
                    "HD body has no triangles; add some or remove the HD model".into(),
                );
            }
            if a.mesh.triangles.len() > super::MAX_HD_TRIANGLES {
                push(
                    Severity::Error,
                    Target::Layer(Layer::Hd),
                    format!("HD body exceeds {} triangles", super::MAX_HD_TRIANGLES),
                );
            }
            mesh_checks(&a.mesh, Layer::Hd, Severity::Error, &mut push);
        }
        Some(Hd::Imported(m)) if m.binding != car.appearance() => push(
            Severity::Error,
            Target::Hd,
            "SD appearance changed after the HD GLB was attached; undo the change or attach the GLB again"
                .into(),
        ),
        _ => {}
    }
    out
}

fn mesh_checks(
    mesh: &super::Mesh,
    layer: Layer,
    degenerate: Severity,
    push: &mut impl FnMut(Severity, Target, String),
) {
    let mut reported = 0;
    for i in 0..mesh.triangles.len() {
        if mesh.degenerate(i) {
            reported += 1;
            if reported <= 20 {
                push(
                    degenerate,
                    Target::Triangle(layer, i),
                    format!(
                        "{} triangle {} has no area{}",
                        layer.label(),
                        i + 1,
                        if degenerate == Severity::Warning {
                            " and is not drawn"
                        } else {
                            ""
                        }
                    ),
                );
            }
        }
    }
    if reported > 20 {
        push(
            degenerate,
            Target::Layer(layer),
            format!("{} more triangles have no area", reported - 20),
        );
    }
    for (i, used) in mesh.used_vertices().into_iter().enumerate() {
        if !used {
            push(
                Severity::Warning,
                Target::Vertex(layer, i),
                format!(
                    "{} vertex {} is not used by any triangle",
                    layer.label(),
                    i + 1
                ),
            );
        }
    }
}
