//! F6 corridor diagnostics; presentation reads authoritative geometry, never edits it.
use super::*;
use anyhow::Context as _;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::PrimitiveTopology,
};
use reverserally_engine::physics::{
    gr2_ai::{Context, consistency::Mistake, corridor},
    records::Vehicle,
    shared::Shared,
    terrain::Heightmap,
    world::World as NativeWorld,
};

#[derive(Component)]
struct DriverLabel(usize);
#[derive(Component)]
struct Leader(usize);

#[derive(Clone, Copy)]
pub(super) struct DebugWorld<'a> {
    pub(super) cars: &'a [Vehicle],
    pub(super) skills: &'a [Option<u8>],
    pub(super) gr2_ai: &'a Option<Context>,
    heightmap: Option<&'a Heightmap>,
    recorded: Option<&'a [Option<reverserally_engine::recording::view::Driver>]>,
    guidance: Option<&'a reverserally_engine::recording::view::Guidance>,
    pub(super) tick: u64,
}
impl<'a> From<&'a NativeWorld> for DebugWorld<'a> {
    fn from(world: &'a NativeWorld) -> Self {
        Self {
            cars: &world.cars,
            skills: &world.skills,
            gr2_ai: &world.gr2_ai,
            heightmap: Some(&world.heightmap),
            recorded: None,
            guidance: None,
            tick: world.tick,
        }
    }
}

struct ReplayState {
    cars: Vec<Vehicle>,
    skills: Vec<Option<u8>>,
    gr2_ai: Option<Context>,
    heightmap: Option<Shared<Heightmap>>,
    recorded: Option<Vec<Option<reverserally_engine::recording::view::Driver>>>,
    guidance: Option<reverserally_engine::recording::view::Guidance>,
    tick: u64,
}
impl ReplayState {
    fn new(world: NativeWorld) -> Self {
        Self {
            cars: world.cars,
            skills: world.skills,
            gr2_ai: world.gr2_ai,
            heightmap: Some(world.heightmap),
            recorded: None,
            guidance: None,
            tick: world.tick,
        }
    }
    fn view(&self) -> DebugWorld<'_> {
        DebugWorld {
            cars: &self.cars,
            skills: &self.skills,
            gr2_ai: &self.gr2_ai,
            heightmap: self.heightmap.as_deref(),
            recorded: self.recorded.as_deref(),
            guidance: self.guidance.as_ref(),
            tick: self.tick,
        }
    }
    fn refresh(
        &mut self,
        schema: &reverserally_engine::recording::Schema,
        image: &[u8],
    ) -> Result<()> {
        let Some(ai) = &mut self.gr2_ai else {
            return Ok(());
        };
        let frame = schema.observe_gr2_debug(image, self.cars.len())?;
        // Context::restore validates all drivers before replacing them. Commit
        // the remaining small snapshot only after that succeeds.
        ai.restore(&frame.drivers)?;
        for (car, state) in self.cars.iter_mut().zip(frame.cars) {
            car.state = state;
        }
        self.tick = frame.tick;
        Ok(())
    }
}

#[derive(Resource, Default)]
pub struct ReplayDebug {
    state: Option<ReplayState>,
    header: Option<std::sync::Arc<serde_json::Value>>,
    tick: Option<u64>,
    inputs: reverserally_core::bridge::InputFrame,
    pub error: Option<String>,
}
impl ReplayDebug {
    pub(super) fn world<'a>(&'a self, sim: &'a Simulation) -> Option<DebugWorld<'a>> {
        if sim.playback.is_some() {
            self.state
                .as_ref()
                .filter(|_| self.error.is_none())
                .map(ReplayState::view)
        } else {
            sim.bridge.world().ok().map(Into::into)
        }
    }
    fn refresh(&mut self, reader: &mut reverserally_engine::recording::Reader, ids: &[String]) {
        let same = self
            .header
            .as_ref()
            .is_some_and(|h| std::sync::Arc::ptr_eq(h, &reader.header));
        if same && self.tick == Some(reader.tick) {
            return;
        }
        if !same {
            self.state = None;
        }
        let next = (|| -> Result<()> {
            let inputs = recorded_inputs(reader, ids)?;
            if reader.schema.is_view() {
                let observation = reader.observation(0)?;
                let drivers = reader.schema.view_drivers(&reader.image)?;
                if let Some(state) = self.state.as_mut().filter(|_| same) {
                    state.cars = observation.sound.cars;
                    state.skills = observation.frame.ai_skills[..observation.frame.count].to_vec();
                    state.recorded = Some(drivers);
                    state.tick = observation.frame.source_tick;
                } else {
                    self.state = Some(ReplayState {
                        cars: observation.sound.cars,
                        skills: observation.frame.ai_skills[..observation.frame.count].to_vec(),
                        gr2_ai: None,
                        heightmap: None,
                        recorded: Some(drivers),
                        guidance: Some(reader.schema.view_guidance()?),
                        tick: observation.frame.source_tick,
                    });
                }
                self.inputs = inputs;
                return Ok(());
            }
            let result = if same && let Some(state) = &mut self.state {
                state.refresh(&reader.schema, &reader.image)
            } else {
                reader
                    .continuation()
                    .and_then(|cp| {
                        reverserally_engine::session::Session::from_checkpoint(
                            cp,
                            &serde_json::json!({}),
                        )
                    })
                    .map(|session| {
                        // Admit immutable geometry once, then discard the rest of the
                        // full session. Subsequent frames read only cars and drivers.
                        self.state = Some(ReplayState::new(session.world));
                    })
            };
            result?;
            self.inputs = inputs;
            Ok(())
        })();
        self.header = Some(reader.header.clone());
        self.tick = Some(reader.tick);
        match next {
            Ok(()) => {
                self.error = None;
            }
            Err(error) => {
                self.error = Some(error.to_string());
            }
        }
    }
}

pub(super) fn refresh_replay(
    mut sim: NonSendMut<Simulation>,
    effects: Res<reverserally_core::particle_debug::DebugControls>,
    mut cache: ResMut<ReplayDebug>,
) {
    #[cfg(feature = "ai-profile")]
    let _profile = reverserally_engine::ai_profile::CpuScope::new("replay_debug_snapshot");
    let Simulation {
        playback, bridge, ..
    } = &mut *sim;
    if effects.open
        && let Some(p) = playback
    {
        cache.refresh(&mut p.reader, &bridge.ids);
    } else if cache.header.is_some() {
        *cache = ReplayDebug::default();
    }
}

pub(super) fn configure(app: &mut App) {
    app.init_resource::<ReplayDebug>();
    app.add_systems(
        PostUpdate,
        labels
            .after(bevy::camera::CameraUpdateSystems)
            .before(bevy::ui::UiSystems::Prepare)
            .run_if(super::active)
            .run_if(reverserally_core::loading::idle),
    );
}

#[derive(Component)]
pub(super) struct Overlay {
    dynamic: bool,
}

pub(super) fn spawn(commands: &mut Commands, materials: &mut Assets<StandardMaterial>) {
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        cull_mode: None,
        depth_bias: 2.,
        ..default()
    });
    for dynamic in [false, true] {
        commands.spawn((
            Overlay { dynamic },
            Mesh3d::default(),
            MeshMaterial3d(material.clone()),
            Visibility::Hidden,
            NotShadowCaster,
            NotShadowReceiver,
            NoFrustumCulling,
        ));
    }
    for slot in 0..reverserally_core::bridge::MAX_PLAYERS {
        commands.spawn((
            Leader(slot),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                ..default()
            },
            UiTransform::default(),
            BackgroundColor(Color::srgba(1., 1., 1., 0.65)),
            GlobalZIndex(14),
            bevy::ui::FocusPolicy::Pass,
        ));
        commands.spawn((
            DriverLabel(slot),
            Text::default(),
            TextFont {
                font_size: FontSize::Px(12.),
                ..default()
            },
            TextColor(Color::WHITE),
            TextLayout {
                justify: Justify::Center,
                ..TextLayout::no_wrap()
            },
            BackgroundColor(Color::srgba(0.015, 0.025, 0.04, 0.8)),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                ..default()
            },
            GlobalZIndex(15),
            bevy::ui::FocusPolicy::Pass,
        ));
    }
}

#[derive(Default)]
struct Lines {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}
impl Lines {
    fn line(&mut self, a: [f32; 3], b: [f32; 3], color: [f32; 4]) {
        let d = Vec2::new(b[0] - a[0], b[2] - a[2]).normalize_or_zero() * 0.045;
        let n = Vec3::new(-d.y, 0., d.x);
        let a = Vec3::from(a);
        let b = Vec3::from(b);
        for p in [a + n, a - n, b + n, b + n, a - n, b - n] {
            self.positions.push(p.to_array());
            self.colors.push(color);
        }
    }
    fn mesh(self) -> Mesh {
        let normals = vec![[0., 1., 0.]; self.positions.len()];
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }
}
fn geometry(world: DebugWorld<'_>, dynamic: bool) -> Mesh {
    if let Some(drivers) = world.recorded {
        let mut lines = Lines::default();
        if dynamic {
            for (slot, driver) in drivers.iter().enumerate() {
                let Some(driver) = driver else {
                    continue;
                };
                let car = &world.cars[slot];
                let footprint = corridor::footprint(car);
                let color = if driver.clearance < -0.02 {
                    [1., 0.1, 0.1, 1.]
                } else {
                    [1.; 4]
                };
                let p = car.state.vec(0x58);
                let y = p[1] + car.param(0x14) + 0.1;
                for i in 0..footprint.len() {
                    let a = footprint[i];
                    let b = footprint[(i + 1) % footprint.len()];
                    lines.line([a[0], y, -a[1]], [b[0], y, -b[1]], color);
                }
                let color = if driver.mistake == 0 {
                    [1., 0.55, 0.1, 1.]
                } else {
                    [1., 0.3, 0.85, 1.]
                };
                lines.line(
                    [p[0], y, -p[2]],
                    [driver.target[0], driver.target_height, -driver.target[1]],
                    color,
                );
            }
        } else if let Some(guidance) = world.guidance {
            for i in 0..guidance.sections.len() {
                let a = guidance.sections[i];
                let b = guidance.sections[(i + 1) % guidance.sections.len()];
                for (j, color) in [[1., 0.85, 0.1, 1.], [0.2, 1., 0.3, 1.], [0.1, 0.8, 1., 1.]]
                    .into_iter()
                    .enumerate()
                {
                    lines.line(a[j], b[j], color);
                }
            }
        }
        return lines.mesh();
    }
    let ai = world.gr2_ai.as_ref().unwrap();
    let point = |p: [f32; 2]| {
        [
            p[0],
            world.heightmap.unwrap().height([p[0], 0., p[1]], true) + 0.16,
            -p[1],
        ]
    };
    let mut lines = Lines::default();
    if dynamic {
        for (slot, car) in world.cars.iter().enumerate() {
            if world.skills[slot].is_none() {
                continue;
            }
            let driver = &ai.drivers[slot];
            let footprint = corridor::footprint(car);
            let clearance = ai.clearance(slot, &footprint);
            let color = if clearance < -0.02 {
                [1., 0.1, 0.1, 1.]
            } else {
                [1., 1., 1., 1.]
            };
            let y = car.state.vec(0x58)[1] + car.param(0x14) + 0.1;
            for i in 0..footprint.len() {
                let a = footprint[i];
                let b = footprint[(i + 1) % footprint.len()];
                lines.line([a[0], y, -a[1]], [b[0], y, -b[1]], color);
            }
            let p = car.state.vec(0x58);
            let color = if driver.consistency.active(world.tick) == Mistake::None {
                [1., 0.55, 0.1, 1.]
            } else {
                [1., 0.3, 0.85, 1.]
            };
            lines.line([p[0], y, -p[2]], point(driver.target), color);
        }
    } else {
        let sections = &ai.route.corridor.sections;
        for i in 0..sections.len() {
            let a = &sections[i];
            let b = &sections[(i + 1) % sections.len()];
            lines.line(point(a.left), point(b.left), [1., 0.85, 0.1, 1.]);
            lines.line(point(a.right), point(b.right), [0.2, 1., 0.3, 1.]);
            lines.line(
                point(ai.route.samples[i].position),
                point(ai.route.samples[(i + 1) % sections.len()].position),
                [0.1, 0.8, 1., 1.],
            );
        }
    }
    lines.mesh()
}

fn ai_input(action: i32, steering: f64) -> reverserally_core::bridge::Controls {
    [
        u8::from(action > 1),
        u8::from(action <= 0),
        u8::from(steering > 0.),
        u8::from(steering < 0.),
    ]
}

fn recorded_inputs(
    reader: &mut reverserally_engine::recording::Reader,
    ids: &[String],
) -> Result<reverserally_core::bridge::InputFrame> {
    let mut result = [[0; 4]; reverserally_core::bridge::MAX_PLAYERS];
    if reader.tick == 0 {
        return Ok(result);
    }
    let event = reader.transition(reader.tick - 1)?;
    let inputs: Vec<reverserally_core::bridge::Controls> =
        serde_json::from_value(event["input"].clone())?;
    anyhow::ensure!(
        inputs.len() == ids.len()
            && inputs
                .iter()
                .flatten()
                .copied()
                .all(reverserally_engine::physics::controls::valid),
        "Invalid replay debug input"
    );
    for (slot, id) in ids.iter().enumerate() {
        result[slot] = inputs[slot];
        let decision = &event["applied"]["decisions"][id];
        if !decision.is_null() {
            let action = decision["action"]
                .as_i64()
                .context("Missing replay debug action")?;
            let steering = decision["steering"]
                .as_f64()
                .context("Missing replay debug steering")?;
            result[slot] = ai_input(action.try_into()?, steering);
        }
    }
    Ok(result)
}

fn driver_text(
    world: DebugWorld<'_>,
    slot: usize,
    input: reverserally_core::bridge::Controls,
) -> Option<(String, Color)> {
    let skill = world.skills.get(slot)?;
    let mut inputs = String::new();
    for (pressed, letter) in [
        (input[0], 'A'),
        (input[3], 'R'),
        (input[2], 'L'),
        (input[1], 'B'),
    ] {
        if pressed != 0 {
            inputs.push(letter);
        }
    }
    if skill.is_none() {
        return (!inputs.is_empty()).then_some((inputs, Color::WHITE));
    }
    if let Some(drivers) = world.recorded {
        let driver = drivers.get(slot)?.as_ref()?;
        let mut text = format!("S{} C{}", skill.unwrap(), driver.consistency);
        if !inputs.is_empty() {
            text.push(' ');
            text.push_str(&inputs);
        }
        let mistake = match driver.mistake {
            0 => return Some((text, Color::WHITE)),
            1 => "Delayed lift",
            2 => "Late turn-in",
            3 => "Corner overspeed",
            _ => return None,
        };
        text.push('\n');
        text.push_str(mistake);
        return Some((text, Color::srgb(1., 0.45, 0.85)));
    }
    let driver = &world.gr2_ai.as_ref()?.drivers[slot];
    let skill = world.cars[slot].state.u32(0x4c);
    let mut text = format!("S{skill} C{}", driver.consistency.rating);
    if !inputs.is_empty() {
        text.push(' ');
        text.push_str(&inputs);
    }
    let mistake = match driver.consistency.active(world.tick) {
        Mistake::None => return Some((text, Color::WHITE)),
        Mistake::LateBraking => "Delayed lift",
        Mistake::LateTurnIn => "Late turn-in",
        Mistake::CornerSpeed => "Corner overspeed",
    };
    text.push('\n');
    text.push_str(mistake);
    Some((text, Color::srgb(1., 0.45, 0.85)))
}

fn labels(
    context: (
        NonSend<Simulation>,
        Res<reverserally_core::particle_debug::DebugControls>,
        Res<ReplayDebug>,
    ),
    scale: Res<UiScale>,
    camera: Single<(&Camera, &Transform), With<FollowCamera>>,
    cars: Query<(&Car, &Transform)>,
    mut labels: Query<
        (
            &DriverLabel,
            &mut Text,
            &mut TextColor,
            &mut TextFont,
            &mut Node,
        ),
        Without<Leader>,
    >,
    mut leaders: Query<
        (&Leader, &mut Node, &mut UiTransform, &mut BackgroundColor),
        Without<DriverLabel>,
    >,
) {
    let (sim, effects, cache) = context;
    #[cfg(feature = "ai-profile")]
    let _profile = reverserally_engine::ai_profile::CpuScope::new("debug_labels");
    let world = cache
        .world(&sim)
        .filter(|_| effects.open && cache.error.is_none());
    let mut inputs = if sim.playback.is_some() {
        cache.inputs
    } else {
        sim.last_input
    };
    if sim.playback.is_none()
        && let Some(event) = sim.bridge.events.last()
    {
        for (slot, decision) in event.decisions.iter().enumerate() {
            if let Some(decision) = decision {
                inputs[slot] = ai_input(decision.action, decision.steering);
            }
        }
    }
    let (camera, transform) = *camera;
    let camera_transform = GlobalTransform::from(*transform);
    let viewport = camera.logical_viewport_size().unwrap_or_default();
    let scale = scale.0.max(0.01);
    let mut occupied = Vec::new();
    for (_, mut node, _, _) in &mut leaders {
        node.display = Display::None;
    }
    for (label, mut text, mut color, mut font, mut node) in &mut labels {
        node.display = Display::None;
        let Some((value, tint)) = world.and_then(|w| driver_text(w, label.0, inputs[label.0]))
        else {
            continue;
        };
        let Some((_, car)) = cars.iter().find(|(car, _)| car.0 == label.0) else {
            continue;
        };
        let Ok(anchor) =
            camera.world_to_viewport(&camera_transform, car.translation + Vec3::Y * 1.5)
        else {
            continue;
        };
        if !anchor.is_finite() || anchor.cmplt(Vec2::ZERO).any() || anchor.cmpgt(viewport).any() {
            continue;
        }
        let height = if value.contains('\n') { 34. } else { 18. };
        let width = value.lines().map(|s| s.len()).max().unwrap_or(0) as f32 * 7.5 + 8.;
        let size = Vec2::new(width, height);
        let position = place_label(anchor, size, viewport, &occupied);
        occupied.push((position, size));
        if text.0 != value {
            text.0 = value;
        }
        color.0 = tint;
        font.font_size = FontSize::Px(12. / scale);
        node.display = Display::Flex;
        node.width = px(size.x / scale);
        node.height = px(height / scale);
        node.left = px(position.x / scale);
        node.top = px(position.y / scale);
        if let Some((_, mut line, mut transform, mut color)) =
            leaders.iter_mut().find(|(l, _, _, _)| l.0 == label.0)
        {
            let end = anchor.clamp(position, position + size);
            let delta = end - anchor;
            let middle = (anchor + end) * 0.5;
            line.display = Display::Flex;
            line.width = px(delta.length() / scale);
            line.height = px(1. / scale);
            line.left = px((middle.x - delta.length() * 0.5) / scale);
            line.top = px((middle.y - 0.5) / scale);
            transform.rotation = Rot2::radians(delta.y.atan2(delta.x));
            color.0 = tint.with_alpha(0.65);
        }
    }
}

fn place_label(anchor: Vec2, size: Vec2, viewport: Vec2, occupied: &[(Vec2, Vec2)]) -> Vec2 {
    let preferred = anchor - Vec2::new(size.x * 0.5, size.y + 8.);
    let limit = (viewport - size).max(Vec2::ZERO);
    let mut best = (f32::INFINITY, preferred.clamp(Vec2::ZERO, limit));
    for y in -16..=16 {
        for x in -3..=3 {
            let p =
                (preferred + Vec2::new(x as f32 * 72., y as f32 * 20.)).clamp(Vec2::ZERO, limit);
            if occupied.iter().any(|&(q, s)| {
                (p.cmplt(q + s + Vec2::splat(3.)) & (p + size + Vec2::splat(3.)).cmpgt(q)).all()
            }) {
                continue;
            }
            let score = p.distance_squared(preferred);
            if score < best.0 {
                best = (score, p);
            }
        }
    }
    best.1
}
pub(super) fn update(
    sim: NonSend<Simulation>,
    cache: Res<ReplayDebug>,
    effects: Res<reverserally_core::particle_debug::DebugControls>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut overlays: Query<(&Overlay, &mut Mesh3d, &mut Visibility)>,
) {
    #[cfg(feature = "ai-profile")]
    let _profile = reverserally_engine::ai_profile::CpuScope::new("debug_mesh");
    // Replay snapshots are restored from the displayed image without running AI.
    let world = cache.world(&sim).filter(|w| {
        w.gr2_ai.is_some() || w.recorded.is_some_and(|d| d.iter().any(Option::is_some))
    });
    for (overlay, mut mesh, mut visibility) in &mut overlays {
        *visibility = if effects.open && world.is_some() {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *visibility == Visibility::Hidden {
            continue;
        }
        let world = world.unwrap();
        if let Some(mut existing) = meshes.get_mut(&mesh.0) {
            if overlay.dynamic {
                *existing = geometry(world, true);
            }
        } else {
            mesh.0 = meshes.add(geometry(world, overlay.dynamic));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverserally_engine::{
        assets::{car, track::Track},
        physics::{ai_module, world::Participant},
    };

    fn assert_debug_matches(actual: DebugWorld<'_>, expected: &NativeWorld) {
        if expected.gr2_ai.is_none() {
            assert!(actual.gr2_ai.is_none());
            return;
        }
        assert_eq!(actual.tick, expected.tick);
        assert_eq!(actual.cars, expected.cars);
        assert_eq!(actual.skills, expected.skills);
        assert_eq!(
            actual.gr2_ai.as_ref().unwrap().drivers,
            expected.gr2_ai.as_ref().unwrap().drivers
        );
        for dynamic in [false, true] {
            let a = geometry(actual, dynamic);
            let b = geometry(expected.into(), dynamic);
            for attribute in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_COLOR] {
                assert_eq!(a.attribute(attribute), b.attribute(attribute));
            }
        }
        for slot in 0..expected.cars.len() {
            assert_eq!(
                driver_text(actual, slot, [0; 4]),
                driver_text(expected.into(), slot, [0; 4])
            );
        }
    }

    #[test]
    fn gr2_debug_covers_every_ai_and_reads_effective_skill_without_changing_world() {
        let track =
            Track::decode(include_bytes!("../../../../assets/tracks/RR/Aragon.track")).unwrap();
        let car = car::decode_pack(include_bytes!(
            "../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(1);
        let roster: Vec<_> = [None, Some(90), Some(100)]
            .into_iter()
            .enumerate()
            .map(|(i, skill)| Participant {
                id: reverserally_engine::physics::world::IDS[i].into(),
                car: car.clone(),
                skill,
            })
            .collect();
        let mut world =
            NativeWorld::construct(&track, &roster, 0, Default::default(), 0, None, false).unwrap();
        ai_module::select(&mut world, &track, ai_module::AiModule::Gr2).unwrap();
        world.cars[1].state.set_u32(0x4c, 110);
        let ai = world.gr2_ai.as_mut().unwrap();
        ai.drivers[1].consistency =
            reverserally_engine::physics::gr2_ai::consistency::State::new(5, 0, 1).unwrap();
        let mut state = serde_json::to_value(&ai.drivers[2].consistency).unwrap();
        state["rating"] = serde_json::json!(0);
        state["mistake"] = serde_json::json!("CornerSpeed");
        state["until"] = serde_json::json!(100);
        state["next_allowed"] = serde_json::json!(400);
        state["severity"] = serde_json::json!(0.5);
        ai.drivers[2].consistency = serde_json::from_value(state).unwrap();
        let before = world.fields();
        for (input, letters) in [
            ([1, 0, 0, 0], "A"),
            ([1, 0, 0, 1], "AR"),
            ([0, 1, 1, 0], "LB"),
            ([1, 1, 1, 1], "ARLB"),
        ] {
            assert_eq!(driver_text((&world).into(), 0, input).unwrap().0, letters);
            assert_eq!(
                driver_text((&world).into(), 1, input).unwrap().0,
                format!("S110 C5 {letters}")
            );
        }
        for (action, steering, input) in [
            (100, -1., [1, 0, 0, 1]),
            (0, 1., [0, 1, 1, 0]),
            (1, 0., [0; 4]),
            (-100, 0., [0, 1, 0, 0]),
        ] {
            assert_eq!(ai_input(action, steering), input);
        }
        assert!(driver_text((&world).into(), 0, [0; 4]).is_none());
        assert!(driver_text((&world).into(), 3, [0; 4]).is_none());
        assert_eq!(
            driver_text((&world).into(), 1, [0; 4]).unwrap().0,
            "S110 C5"
        );
        assert_eq!(
            driver_text((&world).into(), 2, [0; 4]).unwrap().0,
            "S100 C0\nCorner overspeed"
        );
        let vertices: usize = world.cars[1..]
            .iter()
            .map(|car| (corridor::footprint(car).len() + 1) * 6)
            .sum();
        assert_eq!(
            geometry((&world).into(), true)
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .len(),
            vertices
        );
        assert_eq!(world.fields(), before);
        // The overlay's small snapshot must match a full recorded world even
        // across backwards seeks, effective-skill changes and mistake expiry.
        let schema = reverserally_engine::recording::Schema::new(&world);
        let mut snapshot = ReplayState::new(world.clone());
        for tick in [0, 99, 100, 5, 5] {
            world.tick = tick;
            world.cars[1].state.set_u32(0x4c, 110 + tick as u32);
            let ai = world.gr2_ai.as_mut().unwrap();
            ai.drivers[2].target = [10. + tick as f32, 20.];
            let image = schema.capture(&world, &serde_json::Value::Null).unwrap();
            let saved = world.fields();
            snapshot.refresh(&schema, &image).unwrap();
            assert_debug_matches(snapshot.view(), &world);
            assert!(
                snapshot
                    .heightmap
                    .as_ref()
                    .unwrap()
                    .ptr_eq(&world.heightmap)
            );
            assert!(
                snapshot
                    .gr2_ai
                    .as_ref()
                    .unwrap()
                    .route
                    .ptr_eq(&world.gr2_ai.as_ref().unwrap().route)
            );
            assert_eq!(world.fields(), saved);
            // A malformed frame cannot partially update the visible snapshot.
            assert!(
                snapshot
                    .refresh(&schema, &image[..image.len() - 1])
                    .is_err()
            );
            assert_debug_matches(snapshot.view(), &world);
            assert!(schema.observe_gr2_debug(&image, 0).is_err());
            assert!(schema.observe_gr2_debug(&image, 2).is_err());
        }
        world.tick = 100;
        assert_eq!(
            driver_text((&world).into(), 2, [0; 4]).unwrap().0,
            "S100 C0"
        );
    }
}
