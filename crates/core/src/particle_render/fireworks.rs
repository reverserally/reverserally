//! Final championship standings show the track at midnight under fireworks,
//! as GeneRally does: a shell climbs from the ground and bursts into stars of
//! one colour. Fireworks mode shows the same anywhere in a session. Presentation only: timed by the wall clock, with its own hashed
//! randomness, and it reads the camera and terrain heights, never the world.
use super::{
    hash,
    impacts::{Geometry, PixelScale},
    updated_projection,
};
use crate::simulation::Simulation;
use crate::{
    menu_shared::Season,
    race_flow::{Flow, Phase, ResultsPage},
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};
use reverserally_engine::lighting::{Lighting, StartTime};

const MIDNIGHT: Lighting = Lighting {
    start_time: StartTime::NIGHT,
    cycle_minutes: 0,
};
const MAX_SHELLS: usize = 12;
/// Shells start at least this share of the track's side inside its edge.
const MARGIN: f32 = 0.08;
/// Stars slow to a hang, then sink; neither follows the world's gravity.
const DRAG: f32 = 1.9;
const SINK: f32 = 5.;
const SEGMENTS: usize = 8;
/// Bursts that light the scenery at once; later ones only draw.
const LIGHTS: usize = 4;
/// Enough to tint scenery below a burst without washing out its paint.
const LIGHT_INTENSITY: f32 = 120_000_000.;
/// Each shell bursts in one of these.
const COLORS: [[f32; 3]; 8] = [
    [1., 0.16, 0.12],
    [1., 0.55, 0.08],
    [1., 0.9, 0.2],
    [0.25, 1., 0.3],
    [0.2, 0.85, 1.],
    [0.3, 0.4, 1.],
    [0.8, 0.3, 1.],
    [1., 0.35, 0.7],
];

#[derive(Component)]
pub struct FireworkMesh;

#[derive(Component)]
pub struct FireworkLight(usize);

/// One shell, fully described by its seed, start and launch point.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shell {
    seed: u32,
    launched: f32,
    origin: Vec3,
}

impl Shell {
    fn roll(&self, channel: i32) -> f32 {
        hash(channel, 0, self.seed)
    }
    fn rise(&self) -> f32 {
        0.9 + 0.4 * self.roll(0)
    }
    fn apex(&self) -> Vec3 {
        self.origin
            + Vec3::new(
                (self.roll(2) - 0.5) * 10.,
                30. + 18. * self.roll(1),
                (self.roll(3) - 0.5) * 10.,
            )
    }
    fn stars(&self) -> usize {
        36 + (self.roll(4) * 28.) as usize
    }
    fn speed(&self) -> f32 {
        26. + 14. * self.roll(5)
    }
    fn burn(&self) -> f32 {
        1.4 + 0.6 * self.roll(6)
    }
    fn color(&self) -> [f32; 3] {
        COLORS[((self.roll(7) * COLORS.len() as f32) as usize).min(COLORS.len() - 1)]
    }
    fn life(&self) -> f32 {
        self.rise() + self.burn()
    }
    /// The climbing shell slows to a stop at its apex.
    fn climb(&self, age: f32) -> Vec3 {
        let left = 1. - (age / self.rise()).clamp(0., 1.);
        self.origin.lerp(self.apex(), 1. - left * left)
    }
    fn star(&self, index: usize, since: f32) -> Vec3 {
        let i = index as i32;
        let lift = 2. * hash(i, 1, self.seed) - 1.;
        let turn = hash(i, 2, self.seed) * std::f32::consts::TAU;
        let flat = (1. - lift * lift).sqrt();
        let direction = Vec3::new(flat * turn.cos(), lift, flat * turn.sin());
        let speed = self.speed() * (0.72 + 0.28 * hash(i, 3, self.seed));
        self.apex() + direction * (speed * (1. - (-DRAG * since).exp()) / DRAG)
            - Vec3::Y * (0.5 * SINK * since * since)
    }
    /// Where a burst lights the ground from, and how strongly, as it fades.
    fn glow(&self, age: f32) -> Option<(Vec3, f32)> {
        let since = age - self.rise();
        (0. ..self.burn()).contains(&since).then(|| {
            let fade = 1. - since / self.burn();
            (
                self.apex() - Vec3::Y * (0.5 * SINK * since * since),
                fade * fade,
            )
        })
    }
}

/// A burst the audio has yet to sound: where it opened and its pitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pop {
    pub position: Vec3,
    pub pitch: f32,
}

#[derive(Resource, Default)]
pub struct Show {
    running: bool,
    seed: u32,
    elapsed: f32,
    next: f32,
    launched: u32,
    shells: Vec<Shell>,
    pops: Vec<Pop>,
    /// A champion's show the audio has yet to cheer.
    cheer: bool,
}

impl Show {
    pub fn running(&self) -> bool {
        self.running
    }

    fn start(&mut self, seed: u32, cheer: bool) {
        *self = Self {
            running: true,
            seed,
            cheer,
            // The sky is dark for a moment before the first shell.
            next: 0.4,
            ..default()
        };
    }

    pub fn burst(&mut self, pop: Pop) {
        self.pops.push(pop);
    }

    pub fn champion(&mut self) {
        self.cheer = true;
    }

    /// Whether a champion's show has started since the last call.
    pub fn take_cheer(&mut self) -> bool {
        std::mem::take(&mut self.cheer)
    }

    /// The shells that burst in the latest step, each handed over once.
    pub fn take_pops(&mut self) -> Vec<Pop> {
        std::mem::take(&mut self.pops)
    }

    /// Launches what the elapsed time owes and drops shells that burnt out.
    fn advance(&mut self, seconds: f32, mut site: impl FnMut(u32) -> Vec3) {
        // A stalled frame must not answer with a salvo.
        let before = self.elapsed;
        self.elapsed += seconds.clamp(0., 0.1);
        let now = self.elapsed;
        // Unheard pops stay bounded when no audio takes them.
        self.pops.clear();
        for shell in &self.shells {
            let burst = shell.launched + shell.rise();
            if before < burst && burst <= now {
                self.pops.push(Pop {
                    position: shell.apex(),
                    pitch: 0.8 + 0.45 * shell.roll(8),
                });
            }
        }
        self.shells
            .retain(|shell| now - shell.launched < shell.life());
        while self.next <= now {
            let seed = self
                .seed
                .wrapping_add(self.launched.wrapping_mul(0x9e37_79b9));
            // One launch in four sends up two or three shells together.
            let salvo = match hash(0, 1, seed) {
                v if v < 0.75 => 1,
                v if v < 0.92 => 2,
                _ => 3,
            };
            for index in 0..salvo {
                if self.shells.len() == MAX_SHELLS {
                    break;
                }
                let seed = seed.wrapping_add(index * 7919);
                self.shells.push(Shell {
                    seed,
                    launched: self.next + index as f32 * 0.08,
                    origin: site(seed),
                });
            }
            self.launched = self.launched.wrapping_add(1);
            self.next += 0.3 + 0.7 * hash(0, 2, seed);
        }
    }
}

/// Fireworks mode, an easter egg left out of Help: Ctrl+Shift+F turns midnight
/// and the show on or off anywhere in a session, mid-race included. It lasts
/// until toggled again or the game closes, and is never saved.
#[derive(Resource, Default)]
pub struct Mode(pub bool);

pub fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    flow: Option<Res<Flow>>,
    options: Option<Res<crate::options_state::Editor>>,
    mut mode: ResMut<Mode>,
) {
    // Text fields own their letters and chords.
    if options.is_some_and(|editor| editor.open)
        || flow.is_some_and(|flow| flow.save_dialog.is_some())
    {
        return;
    }
    if keys.just_pressed(KeyCode::KeyF)
        && keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
        && keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
    {
        mode.0 = !mode.0;
    }
}

/// The final standings page of a decided championship, and nothing over it.
pub fn celebrating(flow: &Flow, season: Option<&Season>, sim: &Simulation) -> bool {
    flow.phase == Phase::Results
        && flow.results_page == ResultsPage::Season
        && sim.playback.is_none()
        && !sim.rewinding()
        && season.is_some_and(|season| !season.champions().is_empty())
}

/// A launch point on the ground the camera sees, inside the track square.
fn site(seed: u32, world_from_clip: Mat4, size: f32, height: &impl Fn(f32, f32) -> f32) -> Vec3 {
    let margin = size * MARGIN;
    let inside = |v: f32| (margin..=size - margin).contains(&v);
    for attempt in 0..8 {
        // Bursts open above their launch point, so leave the top of the view free.
        let seen = Vec2::new(
            hash(attempt, 3, seed) * 1.8 - 0.9,
            hash(attempt, 4, seed) * 1.4 - 0.9,
        );
        let near = world_from_clip.project_point3(seen.extend(1.));
        let ray = world_from_clip.project_point3(seen.extend(0.5)) - near;
        if ray.y.is_nan() || ray.y > -1e-4 {
            continue;
        }
        // A second step settles on sloped ground closely enough for a launch.
        let mut level = height(size * 0.5, size * 0.5);
        let mut point = near;
        for _ in 0..2 {
            point = near + ray * ((level - near.y) / ray.y);
            level = height(point.x, -point.z);
        }
        if inside(point.x) && inside(-point.z) && level.is_finite() {
            return Vec3::new(point.x, level, point.z);
        }
    }
    let x = margin + hash(8, 3, seed) * (size - 2. * margin);
    let z = margin + hash(8, 4, seed) * (size - 2. * margin);
    Vec3::new(x, height(x, z), -z)
}

/// A camera-facing dot: a solid core inside a halo that fades to nothing.
fn dot(
    geometry: &mut Geometry,
    camera: &Transform,
    center: Vec3,
    radius: f32,
    color: [f32; 3],
    alpha: f32,
) {
    if alpha <= 0. {
        return;
    }
    let (right, up) = (*camera.right(), *camera.up());
    let rim = |index: usize, radius: f32| {
        let (sin, cos) = (index as f32 / SEGMENTS as f32 * std::f32::consts::TAU).sin_cos();
        center + (right * cos + up * sin) * radius
    };
    // Premultiplied: the core covers what is behind it, as GR1's flat dots
    // do, and the halo only adds light, so neither pales over lit ground.
    let lit = |gain: f32, cover: f32| {
        [
            color[0] * gain * alpha,
            color[1] * gain * alpha,
            color[2] * gain * alpha,
            cover * alpha,
        ]
    };
    let (core, halo, clear) = (lit(1.7, 1.), lit(0.55, 0.), [0.; 4]);
    for index in 0..SEGMENTS {
        geometry.colored_triangle(
            [center, rim(index, radius), rim(index + 1, radius)],
            [core; 3],
        );
        geometry.colored_triangle(
            [
                center,
                rim(index, radius * 2.8),
                rim(index + 1, radius * 2.8),
            ],
            [halo, clear, clear],
        );
    }
}

fn append(
    geometry: &mut Geometry,
    shell: &Shell,
    age: f32,
    camera: &Transform,
    pixels: PixelScale,
) {
    // World-sized up close, with a pixel floor so a far camera still shows it.
    let sized = |position: Vec3, world: f32, pixel: f32| world.max(pixels.at(position) * pixel);
    let since = age - shell.rise();
    if since < 0. {
        // The shell and the sparks it leaves behind on the way up.
        for step in 0..5 {
            let then = age - step as f32 * 0.05;
            if then < 0. {
                break;
            }
            let position = shell.climb(then);
            let fade = 1. - step as f32 / 5.;
            dot(
                geometry,
                camera,
                position,
                sized(position, 0.5, 1.8) * (0.5 + 0.5 * fade),
                [1., 0.8, 0.45],
                fade * fade,
            );
        }
        return;
    }
    let color = shell.color();
    for index in 0..shell.stars() {
        // Stars burn out at their own moment over the last third.
        let burn = shell.burn() * (0.68 + 0.32 * hash(index as i32, 4, shell.seed));
        let fade = ((burn - since) / 0.45).clamp(0., 1.);
        let position = shell.star(index, since);
        dot(
            geometry,
            camera,
            position,
            sized(position, 0.7, 2.2) * (0.6 + 0.4 * fade),
            color,
            fade,
        );
    }
}

pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let material = materials.add(StandardMaterial {
        unlit: true,
        alpha_mode: AlphaMode::Premultiplied,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        FireworkMesh,
        Mesh3d(meshes.add(Geometry::default().mesh())),
        MeshMaterial3d(material),
        Transform::default(),
        Visibility::Hidden,
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
    for index in 0..LIGHTS {
        commands.spawn((
            FireworkLight(index),
            PointLight {
                intensity: 0.,
                range: 110.,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

type FireworkCamera = (With<Camera3d>, Without<FireworkMesh>);
type Lights<'w, 's> = Query<
    'w,
    's,
    (
        &'static FireworkLight,
        &'static mut PointLight,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (Without<Camera3d>, Without<FireworkMesh>),
>;

/// Switches the scene to midnight and the show on with the standings page or
/// fireworks mode.
pub fn celebrate(
    mut sim: NonSendMut<Simulation>,
    flow: Option<Res<Flow>>,
    season: Option<Res<Season>>,
    mode: Res<Mode>,
    mut show: ResMut<Show>,
) {
    let champion = flow
        .as_deref()
        .is_some_and(|flow| celebrating(flow, season.as_deref(), &sim));
    let running = mode.0 || champion;
    let shown = running.then_some(MIDNIGHT);
    if sim.shown_lighting != shown {
        sim.shown_lighting = shown;
    }
    if running && !show.running {
        // Each show differs; this randomness never reaches the world.
        show.start(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.subsec_nanos()),
            // The stands cheer a champion, not fireworks mode.
            champion,
        );
    } else if !running && show.running {
        *show = Show::default();
    }
}

pub fn update(
    mut show: ResMut<Show>,
    time: Option<Res<Time<Real>>>,
    ground: Option<Res<crate::track::View>>,
    cameras: Query<(&Transform, &Projection, &Camera), FireworkCamera>,
    mut sprites: Query<(&Mesh3d, &mut Visibility), With<FireworkMesh>>,
    mut lights: Lights,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let mut geometry = Geometry::default();
    if show.running
        && let Ok((camera, projection, info)) = cameras.single()
    {
        let viewport = info.logical_viewport_size().unwrap_or(Vec2::ONE);
        let projection = updated_projection(projection, viewport);
        let track = ground.as_deref().and_then(|ground| ground.asset.as_ref());
        let height = |x: f32, z: f32| track.map_or(6.4, |track| track.height(x, z));
        let size = track.map_or(256., |track| track.world_size);
        let world_from_clip = camera.to_matrix() * projection.inverse();
        show.advance(time.map_or(0., |time| time.delta_secs()), |seed| {
            site(seed, world_from_clip, size, &height)
        });
        let pixels = PixelScale::new(camera, projection, viewport.y);
        for shell in &show.shells {
            append(
                &mut geometry,
                shell,
                show.elapsed - shell.launched,
                camera,
                pixels,
            );
        }
    }
    let glows: Vec<_> = show
        .shells
        .iter()
        .filter_map(|shell| Some((shell.color(), shell.glow(show.elapsed - shell.launched)?)))
        .take(LIGHTS)
        .collect();
    for (light, mut point, mut transform, mut visibility) in &mut lights {
        let glow = glows.get(light.0);
        visibility.set_if_neq(if glow.is_some() {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        if let Some(&([r, g, b], (position, strength))) = glow {
            point.color = Color::srgb(r, g, b);
            point.intensity = LIGHT_INTENSITY * strength;
            transform.translation = position;
        }
    }
    let visible = !geometry.positions.is_empty();
    for (mesh, mut visibility) in &mut sprites {
        visibility.set_if_neq(if visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        if visible {
            *meshes.get_mut(&mesh.0).unwrap() = std::mem::take(&mut geometry).mesh();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_launches_steadily_stays_bounded_and_survives_a_stalled_frame() {
        let mut show = Show::default();
        show.start(7, false);
        let mut most = 0;
        let (mut shells, mut pops) = (0, 0);
        for _ in 0..3600 {
            let before = show.shells.clone();
            show.advance(1. / 60., |_| Vec3::ZERO);
            shells += show
                .shells
                .iter()
                .filter(|shell| !before.contains(shell))
                .count();
            // Each burst is handed over once, where its shell stops.
            let burst = show.take_pops();
            assert!(show.take_pops().is_empty());
            for pop in &burst {
                assert!(show.shells.iter().any(|shell| shell.apex() == pop.position));
                assert!((0.8..=1.25).contains(&pop.pitch));
            }
            pops += burst.len();
            most = most.max(show.shells.len());
            let now = show.elapsed;
            assert!(
                show.shells
                    .iter()
                    .all(|shell| now - shell.launched < shell.life())
            );
        }
        assert!((2..=MAX_SHELLS).contains(&most));
        assert!(show.launched > 60);
        // Every shell pops once, bar those still climbing at the end.
        assert!(pops > 60 && pops <= shells && shells - pops <= MAX_SHELLS);
        // Pops nobody takes do not pile up.
        for _ in 0..600 {
            show.advance(1. / 60., |_| Vec3::ZERO);
            assert!(show.pops.len() <= MAX_SHELLS);
        }
        // A long stall counts as one short frame instead of a salvo.
        let before = show.launched;
        show.advance(30., |_| Vec3::ZERO);
        assert!(show.launched - before <= 1);
        let mut again = Show::default();
        again.start(7, false);
        let mut other = Show::default();
        other.start(8, false);
        for _ in 0..600 {
            again.advance(1. / 60., |_| Vec3::ZERO);
            other.advance(1. / 60., |_| Vec3::ZERO);
        }
        let mut first = Show::default();
        first.start(7, false);
        for _ in 0..600 {
            first.advance(1. / 60., |_| Vec3::ZERO);
        }
        assert_eq!(first.shells, again.shells);
        assert_ne!(first.shells, other.shells);
    }
}
