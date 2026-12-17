//! Ghost entities are intentionally separate from real Car entities.
use super::*;
mod legend;
pub(super) const KEYS: [&str; 6] = [
    "qualifying_best",
    "track_record",
    "personal_best",
    "car_best",
    "personal_car_best",
    "personal_session_best",
];
pub(super) const COLORS: [[u8; 3]; 6] = [
    [160, 125, 255],
    [255, 70, 70],
    [70, 225, 255],
    [255, 155, 70],
    [255, 255, 255],
    [105, 245, 115],
];
const LABELS: [&str; 6] = ["SB", "TR", "PB", "TCR", "PCR", "PSB"];
#[derive(Component)]
pub(super) struct Legend;

#[derive(Component)]
pub(super) struct Ghost;
struct Slot {
    car: GhostCar,
    entity: Entity,
    meshes: Vec<Handle<Mesh>>,
    material: Handle<StandardMaterial>,
}
#[derive(Resource, Default)]
pub(super) struct Scene {
    panel: Option<Entity>,
    layout: Option<Node>,
    slots: [Option<Slot>; 6],
    labels: [Option<Entity>; 6],
    rejected: [Option<GhostCar>; 6],
}

/// The car a ghost draws: the SD mesh lap history kept of its car,
/// otherwise a generic shape.
#[derive(Clone)]
enum GhostCar {
    Mesh(Arc<reverserally_engine::assets::visual::Mesh>),
    Generic,
}

impl PartialEq for GhostCar {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Mesh(a), Self::Mesh(b)) => Arc::ptr_eq(a, b) || a == b,
            (Self::Generic, Self::Generic) => true,
            _ => false,
        }
    }
}

impl GhostCar {
    fn of(lap: &reverserally_engine::lap_database::ghosts::GhostLap) -> Self {
        lap.mesh
            .as_ref()
            .map_or(Self::Generic, |mesh| Self::Mesh(Arc::clone(mesh)))
    }
    fn asset(&self, sim: &Simulation) -> reverserally_core::car::Asset {
        let palette = sim.log.launch.track.scenery.palette.clone();
        match self {
            Self::Mesh(mesh) => reverserally_core::car::Asset::from_mesh("Ghost", mesh, palette),
            Self::Generic => generic_ghost(sim, palette),
        }
    }
}

/// A plain box the size of the race's first car, for a lap whose car is no
/// longer installed. The lap keeps its recorded time and path.
fn generic_ghost(sim: &Simulation, palette: Vec<[u8; 3]>) -> reverserally_core::car::Asset {
    let (low, high) = sim
        .log
        .launch
        .visuals
        .values()
        .next()
        .map(|visual| {
            visual.vertices.iter().fold(
                ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]),
                |(low, high), v| {
                    (
                        std::array::from_fn(|i| low[i].min(v[i])),
                        std::array::from_fn(|i| high[i].max(v[i])),
                    )
                },
            )
        })
        .filter(|(low, high)| (0..3).all(|i| low[i] < high[i]))
        .unwrap_or(([-0.9, 0., -2.], [0.9, 1.2, 2.]));
    let vertices: Vec<[f32; 3]> = (0..8)
        .map(|i| {
            [
                if i & 1 == 0 { low[0] } else { high[0] },
                if i & 2 == 0 { low[1] } else { high[1] },
                if i & 4 == 0 { low[2] } else { high[2] },
            ]
        })
        .collect();
    let indices = vec![
        0, 1, 3, 0, 3, 2, 4, 6, 7, 4, 7, 5, 0, 4, 5, 0, 5, 1, 2, 3, 7, 2, 7, 6, 0, 2, 6, 0, 6, 4,
        1, 5, 7, 1, 7, 3,
    ];
    reverserally_core::car::Asset {
        name: "Generic ghost".into(),
        normals: vec![[0.; 3]; vertices.len()],
        vertices,
        colors: vec![0; indices.len() / 3],
        indices,
        palette,
        wheels: Vec::new(),
        head_position: [0.; 3],
        show_head: false,
        hd_model: None,
        car_style: Default::default(),
        wheel_override: Default::default(),
        helmet_color: None,
        shadow: Default::default(),
    }
}
type GhostQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut Transform, &'static mut Visibility),
    (With<Ghost>, Without<Legend>),
>;
type LabelQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Text,
        &'static mut TextColor,
        &'static mut Visibility,
        &'static mut Node,
        &'static mut TextFont,
    ),
    (With<Legend>, Without<Ghost>),
>;
type GhostAssets<'w> = (
    ResMut<'w, Scene>,
    ResMut<'w, Assets<Mesh>>,
    ResMut<'w, Assets<StandardMaterial>>,
);
type Presentation<'w, 's> = (
    Res<'w, ViewState>,
    Res<'w, reverserally_core::graphics::Settings>,
    Single<'w, 's, &'static Window>,
    Res<'w, UiScale>,
    Option<Res<'w, reverserally_race_ui::hud::modern::Preferences>>,
    Res<'w, reverserally_core::particle_debug::DebugControls>,
);

/// Shared by recorded lap ghosts and non-contact AI cars near humans.
pub use reverserally_core::render_shared::proximity_fade;

pub(super) fn clear(
    mut commands: Commands,
    mut scene: ResMut<Scene>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for slot in scene.slots.iter_mut().filter_map(Option::take) {
        commands.entity(slot.entity).despawn();
        for mesh in slot.meshes {
            meshes.remove(mesh.id());
        }
        materials.remove(slot.material.id());
    }
    for entity in scene.labels.iter_mut().filter_map(Option::take) {
        commands.entity(entity).despawn();
    }
    if let Some(entity) = scene.panel.take() {
        commands.entity(entity).despawn();
    }
    scene.layout = None;
    scene.rejected = std::array::from_fn(|_| None);
}

pub(super) fn update(
    mut commands: Commands,
    sim: NonSend<Simulation>,
    state: Presentation<'_, '_>,
    assets: GhostAssets<'_>,
    mut ghosts: GhostQuery<'_, '_>,
    mut labels: LabelQuery<'_, '_>,
    editor: Option<Res<reverserally_core::options_state::Editor>>,
) {
    let (view, graphics, window, scale, preferences, controls) = state;
    let (mut scene, mut meshes, mut materials) = assets;
    let alpha = view.render_alpha(&sim);
    let options = editor
        .as_ref()
        .and_then(|e| e.effective.as_ref())
        .map(|args| args.preferences.ghosts)
        .unwrap_or_else(|| sim.log.settings.ghosts.unwrap_or_default());
    let mut enabled = options.enabled();
    enabled[0] &= sim.race.as_ref().is_some_and(|race| race.qualifying);
    let opacity = f32::from(options.opacity) / 100.;
    let data = sim.ghost_view(view.follow_player, f64::from(alpha));
    if data.is_none() {
        for (_, mut visibility) in &mut ghosts {
            *visibility = Visibility::Hidden;
        }
        for (_, _, mut visibility, _, _) in &mut labels {
            *visibility = Visibility::Hidden;
        }
        if let Some(panel) = scene.panel {
            commands.entity(panel).insert(Visibility::Hidden);
        }
        return;
    }
    let preferences = preferences
        .as_deref()
        .copied()
        .unwrap_or_default()
        .for_weather(&sim);
    let (panel_node, factor) = legend::layout(
        &window,
        scale.0,
        preferences,
        controls.fps,
        (
            sim.current.count,
            reverserally_race_ui::hud::modern::pinned_count(&sim),
            reverserally_race_ui::hud::modern::meter_count(&sim),
        ),
        enabled.iter().filter(|&&v| v).count(),
        sim.rewinding(),
    );
    let panel = *scene.panel.get_or_insert_with(|| {
        commands
            .spawn((
                Hud,
                legend::Panel,
                GlobalZIndex(10),
                BackgroundColor(reverserally_core::ui_theme::GLASS),
            ))
            .id()
    });
    if scene.layout.as_ref() != Some(&panel_node) {
        commands.entity(panel).insert(panel_node.clone());
        scene.layout = Some(panel_node);
    }
    commands
        .entity(panel)
        .insert(if view.hud_hidden || !enabled.iter().any(|&v| v) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    let mut shown = [None; 6];
    for kind in 0..6 {
        let selected = data
            .as_ref()
            .and_then(|(bank, _)| bank.laps.get(view.follow_player))
            .and_then(|laps| laps[kind].as_ref())
            .filter(|lap| enabled[kind] && !shown.contains(&Some(lap.id)));
        let candidate = data
            .as_ref()
            .and_then(|(bank, _)| bank.laps.get(view.follow_player))
            .and_then(|laps| laps[kind].as_ref());
        let color_kind = candidate
            .and_then(|lap| shown.iter().position(|id| *id == Some(lap.id)))
            .unwrap_or(kind);
        let text = match candidate {
            Some(lap) => format!(
                "{:<3} {:>7}{}",
                LABELS[kind],
                reverserally_race_ui::hud::time(lap.duration),
                if lap.standing { "*" } else { "" }
            ),
            None => format!("{:<3} {:>7}", LABELS[kind], "--.--"),
        };
        let color = if candidate.is_some() {
            Color::srgb_u8(
                COLORS[color_kind][0],
                COLORS[color_kind][1],
                COLORS[color_kind][2],
            )
        } else {
            Color::srgb_u8(155, 165, 175)
        };
        let visibility = if enabled[kind] && data.is_some() && !view.hud_hidden {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let entity = *scene.labels[kind].get_or_insert_with(|| {
            commands
                .spawn((
                    Legend,
                    Hud,
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(reverserally_core::ui_theme::FONT_BODY),
                        ..default()
                    },
                    TextColor(color),
                    reverserally_core::ui_theme::SHADOW,
                    Visibility::Hidden,
                    legend::row(enabled[kind], factor),
                    ChildOf(panel),
                ))
                .id()
        });
        if let Ok((mut value, mut tint, mut visible, mut node, mut font)) = labels.get_mut(entity) {
            if **value != text {
                **value = text;
            }
            tint.0 = color;
            *visible = visibility;
            node.set_if_neq(legend::row(enabled[kind], factor));
            if font.font_size != FontSize::Px(reverserally_core::ui_theme::FONT_BODY * factor) {
                font.font_size = FontSize::Px(reverserally_core::ui_theme::FONT_BODY * factor);
            }
        } else {
            commands.entity(entity).insert((
                Text::new(text),
                TextColor(color),
                visibility,
                TextFont {
                    font_size: FontSize::Px(reverserally_core::ui_theme::FONT_BODY * factor),
                    ..default()
                },
            ));
        }
        if let Some(lap) = selected {
            shown[kind] = Some(lap.id);
        }
        if let Some(lap) = selected {
            let car = GhostCar::of(lap);
            if scene.rejected[kind].as_ref() == Some(&car) {
                continue;
            }
            let replaced = scene.slots[kind]
                .as_ref()
                .is_none_or(|slot| slot.car != car);
            if replaced {
                if let Some(slot) = scene.slots[kind].take() {
                    commands.entity(slot.entity).despawn();
                    for mesh in slot.meshes {
                        meshes.remove(mesh.id());
                    }
                    materials.remove(slot.material.id());
                }
                let mut asset = car.asset(&sim);
                if asset.validate_ghost().is_err() {
                    eprintln!("Stored ghost car rejected for {}", KEYS[kind]);
                    scene.rejected[kind] = Some(car);
                    continue;
                }
                asset.set_hd_options(
                    graphics.hd_cars,
                    graphics.default_wheel_style,
                    !graphics.default_sd_head,
                );
                let material = materials.add(StandardMaterial {
                    base_color: Color::srgba_u8(
                        COLORS[kind][0],
                        COLORS[kind][1],
                        COLORS[kind][2],
                        (opacity * 255.) as u8,
                    ),
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    cull_mode: None,
                    ..default()
                });
                let (entity, handles) = reverserally_core::car::spawn_ghost(
                    &mut commands,
                    &mut meshes,
                    &asset,
                    material.clone(),
                    (graphics.car_shading, graphics.real_spheres),
                );
                commands
                    .entity(entity)
                    .insert((Ghost, Name::new(format!("Ghost {}", KEYS[kind]))));
                scene.slots[kind] = Some(Slot {
                    car,
                    entity,
                    meshes: handles,
                    material,
                });
            }
        }
        let Some(slot) = &scene.slots[kind] else {
            continue;
        };
        let pose =
            selected.and_then(|lap| data.as_ref().and_then(|(_, tick)| lap.path.pose(*tick)));
        let (transform, visibility) = if let Some((position, rotation)) = pose {
            let distance = (0..sim.current.count)
                .map(|i| {
                    super::pose(&sim.previous.cars[i])
                        .translation
                        .lerp(super::pose(&sim.current.cars[i]).translation, alpha)
                        .distance(position)
                })
                .fold(f32::INFINITY, f32::min);
            let fade = proximity_fade(distance, 5.5);
            if let Some(mut material) = materials.get_mut(&slot.material) {
                material.base_color = Color::srgba(
                    COLORS[kind][0] as f32 / 255.,
                    COLORS[kind][1] as f32 / 255.,
                    COLORS[kind][2] as f32 / 255.,
                    opacity * fade,
                );
            }
            (
                Transform::from_translation(position).with_rotation(rotation),
                if fade > 0. {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
            )
        } else {
            (Transform::default(), Visibility::Hidden)
        };
        if let Ok((mut t, mut v)) = ghosts.get_mut(slot.entity) {
            *t = transform;
            *v = visibility;
        } else {
            commands.entity(slot.entity).insert((transform, visibility));
        }
    }
}
