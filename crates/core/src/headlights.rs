//! Car-attached presentation lights; no physics, wall-clock or replay state.
use bevy::prelude::*;

#[derive(Component)]
pub struct Headlight;
pub const INTENSITY: f32 = 1_000_000.;

pub fn spawn(commands: &mut Commands, car: Entity, positions: [Vec3; 2], enabled: bool) {
    for position in positions {
        commands.spawn((
            Headlight,
            ChildOf(car),
            SpotLight {
                color: Color::srgb(1., 0.95, 0.8),
                // Artistic output balances the game's bright moon/ambient fill.
                intensity: INTENSITY,
                range: 24.,
                radius: 0.085,
                inner_angle: 15_f32.to_radians(),
                outer_angle: 28_f32.to_radians(),
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(position).looking_to(Vec3::new(0., -0.12, 1.), Vec3::Y),
            visibility(enabled),
        ));
    }
}

fn visibility(enabled: bool) -> Visibility {
    if enabled {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

pub fn update(
    graphics: Res<crate::graphics::Settings>,
    sim: NonSend<crate::simulation::Simulation>,
    mut lamps: Query<(&mut Visibility, &mut SpotLight), With<Headlight>>,
) {
    let strength = if graphics.headlights {
        sim.light().headlights
    } else {
        0.
    };
    for (mut lamp, mut light) in &mut lamps {
        lamp.set_if_neq(visibility(strength > 0.));
        let intensity = INTENSITY * strength;
        if light.intensity != intensity {
            light.intensity = intensity;
        }
    }
}
