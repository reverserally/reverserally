use super::*;

#[derive(Component)]
pub(super) struct LightingButton(pub(super) LightingPreset);

pub(super) fn controls(commands: &mut Commands, root: Entity) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(24),
                top: px(126),
                width: px(540),
                height: px(30),
                column_gap: px(8),
                ..default()
            },
            ZIndex(10),
            ChildOf(root),
        ))
        .with_children(|row| {
            for (index, preset) in LightingPreset::ALL.into_iter().enumerate() {
                row.spawn((
                    Button,
                    LightingButton(preset),
                    Node {
                        padding: UiRect::axes(px(12), px(6)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.16, 0.21, 0.24)),
                ))
                .with_children(|button| {
                    button.spawn((
                        Text::new(format!("{} {preset:?}", index + 1)),
                        TextFont {
                            font_size: 15.0.into(),
                            ..default()
                        },
                    ));
                });
            }
        });
}

pub(super) fn input(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Query<(&LightingButton, &Interaction), Changed<Interaction>>,
    mut g: ResMut<Gallery>,
) {
    for (key, preset) in [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
    ]
    .into_iter()
    .zip(LightingPreset::ALL)
    {
        if keys.just_pressed(key) {
            g.lighting = preset;
        }
    }
    for (button, interaction) in &buttons {
        if *interaction == Interaction::Pressed {
            g.lighting = button.0;
        }
    }
}

pub(super) fn update(
    mut commands: Commands,
    g: Res<Gallery>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform)>,
    mut buttons: Query<(&LightingButton, &mut BackgroundColor)>,
    mut cameras: Query<&mut Camera, With<GalleryCamera>>,
    mut previous: Local<Option<LightingPreset>>,
) {
    if *previous == Some(g.lighting) {
        return;
    }
    *previous = Some(g.lighting);
    let sample = g.lighting.sample();
    ambient.brightness = sample.ambient;
    ambient.color = Color::srgb_from_array(sample.ambient_color);
    // Keep the caption/control margins dark while changing each scene's sky.
    for mut camera in &mut cameras {
        camera.clear_color = ClearColorConfig::Custom(Color::srgb_from_array(sample.sky));
    }
    for (mut light, mut transform) in &mut sun {
        light.color = Color::srgb_from_array(sample.color);
        light.illuminance = sample.illuminance;
        *transform = Transform::from_translation(Vec3::from(sample.direction) * 30.)
            .looking_at(Vec3::ZERO, Vec3::Y);
    }
    for (button, mut color) in &mut buttons {
        color.0 = if button.0 == g.lighting {
            Color::srgb(0.15, 0.48, 0.57)
        } else {
            Color::srgb(0.16, 0.21, 0.24)
        };
    }
    commands.queue(move |world: &mut World| {
        reverserally_core::scenery::gallery::illuminate(world, sample.headlights)
    });
}
