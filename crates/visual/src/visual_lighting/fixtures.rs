//! Cached light sources fitted to native streetlamps and pedestrian bridge spans.
use super::*;

#[derive(Clone)]
pub struct LightFixture {
    pub position: Vec3,
    pub direction: Vec3,
    pub intensity: f32,
    pub range: f32,
    pub inner_angle: f32,
    pub outer_angle: f32,
    pub channel: usize,
}

fn reflect(point: Vec3) -> Vec3 {
    Vec3::new(point.x, point.y, -point.z)
}

impl LightFixture {
    pub fn street(position: Vec3) -> Self {
        Self {
            position,
            direction: Vec3::NEG_Y,
            intensity: 4_000_000.,
            range: 18.,
            inner_angle: 20_f32.to_radians(),
            outer_angle: 60_f32.to_radians(),
            channel: 3,
        }
    }

    fn white(position: Vec3, direction: Vec3, intensity: f32, range: f32) -> Self {
        Self {
            position: reflect(position),
            direction: reflect(direction).normalize(),
            intensity,
            range,
            inner_angle: 20_f32.to_radians(),
            outer_angle: 60_f32.to_radians(),
            channel: 0,
        }
    }

    pub fn bounds(&self) -> (Vec2, Vec2) {
        let center = reflect(self.position).xz();
        (
            center - Vec2::splat(self.range),
            center + Vec2::splat(self.range),
        )
    }

    /// Source-space diffuse illumination, retaining the fixture's cone and range.
    pub fn irradiance(&self, point: Vec3, normal: Vec3, two_sided: bool) -> f32 {
        let delta = self.position - reflect(point);
        let distance = delta.length();
        if distance >= self.range || distance < 0.001 {
            return 0.;
        }
        let toward = delta / distance;
        let cone = ground_lighting::smooth(
            self.outer_angle.cos(),
            self.inner_angle.cos(),
            (-toward).dot(self.direction),
        );
        let incidence = reflect(normal).dot(toward);
        let diffuse = if two_sided {
            incidence.abs()
        } else {
            incidence.max(0.)
        };
        let fade = 1. - ground_lighting::smooth(self.range * 0.75, self.range, distance);
        (self.intensity / 4_000_000.) * 2. * cone * diffuse * fade
            / (1. + distance * distance / 36.)
    }
}

#[derive(Default)]
pub struct Fixtures {
    pub heads: Vec<Primitive>,
    pub lights: Vec<LightFixture>,
}

fn cuboid(kind: u8, color: u8, center: Vec3, axes: [Vec3; 3]) -> Primitive {
    Primitive {
        kind,
        shape: Shape::Box,
        color: u32::from(color),
        points: std::iter::once(center)
            .chain(axes)
            .map(|point| point.to_array())
            .collect(),
    }
}

pub fn build(primitives: &[Primitive]) -> Fixtures {
    let mut fixtures = Fixtures::default();
    for p in primitives {
        if !matches!(p.shape, Shape::Box) {
            continue;
        }
        let [center, across, up, along] = p.points[..] else {
            continue;
        };
        let (center, across, up, along) = (
            Vec3::from(center),
            Vec3::from(across),
            Vec3::from(up),
            Vec3::from(along),
        );
        if p.kind == 8 && luminous(p) {
            fixtures
                .lights
                .push(LightFixture::street(reflect(center) - Vec3::Y * 0.35));
        } else if (p.kind == 30 && p.color == 184)
            || (p.kind == 220 && across.length() > 1. && along.length() > 9.)
        {
            // The single central span box provides its heading, width and height.
            // Edge fixtures sit above the walking deck; downlights sit below it.
            let side = across.normalize_or_zero();
            let forward = along.normalize_or_zero();
            for offset in [-0.65, 0., 0.65] {
                let base = center + along * offset;
                for edge in [-1., 1.] {
                    let head = base + across * edge + up + Vec3::Y * 0.12;
                    fixtures.heads.push(cuboid(
                        p.kind,
                        176,
                        head,
                        [forward * 0.35, Vec3::Y * 0.08, side * 0.08],
                    ));
                }
                let head = base - up - Vec3::Y * 0.12;
                fixtures.heads.push(cuboid(
                    p.kind,
                    176,
                    head,
                    [forward * 0.35, Vec3::Y * 0.08, side * 0.18],
                ));
                fixtures.lights.push(LightFixture::white(
                    head - Vec3::Y * 0.12,
                    Vec3::NEG_Y,
                    1_200_000.,
                    12.,
                ));
            }
        }
    }
    fixtures
}
