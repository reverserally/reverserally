//! Cosmetic conditions belonging only to the editor's offscreen 3D view,
//! applied through the same lighting, fog, water and cloud code as races.
use bevy::prelude::*;
use bevy_egui::egui;
use reverserally_engine::{
    lighting::{Lighting, StartTime},
    weather::{Atmosphere, Weather},
};

const TIMES: [(StartTime, &str); 5] = [
    (StartTime::MORNING, "Morning"),
    (StartTime::NOON, "Noon"),
    (StartTime::AFTERNOON, "Afternoon"),
    (StartTime::EVENING, "Evening"),
    (StartTime::NIGHT, "Night"),
];
const WEATHER: [(Atmosphere, &str); 4] = [
    (Atmosphere::Clear, "Clear"),
    (Atmosphere::PartlyCloudy, "Partly cloudy"),
    (Atmosphere::Overcast, "Overcast"),
    (Atmosphere::Foggy, "Foggy"),
];

pub(super) struct Conditions {
    minute: u16,
    atmosphere: Atmosphere,
    /// Captures pin the water and cloud animation clock.
    pub(super) clock: Option<f32>,
}
impl Default for Conditions {
    fn default() -> Self {
        Self {
            minute: 12 * 60,
            atmosphere: Atmosphere::Clear,
            clock: None,
        }
    }
}
impl Conditions {
    pub fn set_defaults(&mut self, defaults: reverserally_editor_core::track_editor::Defaults) {
        self.minute = defaults
            .default_time_of_day
            .unwrap_or(StartTime::NOON)
            .minutes();
        self.atmosphere = defaults.default_weather.unwrap_or(Atmosphere::Clear);
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, enabled: bool) {
        ui.collapsing("Conditions", |ui| {
            ui.add_enabled_ui(enabled, |ui| {
                ui.label("Time of day");
                let selected = TIMES
                    .iter()
                    .find(|(time, _)| self.minute == (time.hour() * 60.) as u16)
                    .map_or("Custom", |(_, label)| *label);
                egui::ComboBox::from_id_salt("preview_time")
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        for (time, label) in TIMES {
                            ui.selectable_value(
                                &mut self.minute,
                                (time.hour() * 60.) as u16,
                                label,
                            );
                        }
                    });
                ui.add(
                    egui::Slider::new(&mut self.minute, 0..=1439)
                        .custom_formatter(|value, _| {
                            let minute = value.round() as u16;
                            format!("{:02}:{:02}", minute / 60, minute % 60)
                        })
                        .custom_parser(|text| {
                            let (hours, minutes) = text.split_once(':')?;
                            let hours: u16 = hours.trim().parse().ok()?;
                            let minutes: u16 = minutes.trim().parse().ok()?;
                            (hours < 24 && minutes < 60).then_some(f64::from(hours * 60 + minutes))
                        }),
                );
                ui.label("Weather");
                egui::ComboBox::from_id_salt("preview_weather")
                    .selected_text(
                        WEATHER
                            .iter()
                            .find(|(a, _)| *a == self.atmosphere)
                            .unwrap()
                            .1,
                    )
                    .show_ui(ui, |ui| {
                        for (atmosphere, label) in WEATHER {
                            ui.selectable_value(&mut self.atmosphere, atmosphere, label);
                        }
                    });
            });
            ui.weak(if enabled {
                "Preview only. Save track defaults under Track properties."
            } else {
                "Switch to 3D to adjust preview conditions."
            });
        });
    }

    /// The fixed clock a race with this start time and weather would use.
    fn lighting(&self) -> Lighting {
        // Sample the selected minute directly; the preview has no advancing clock.
        Lighting {
            start_time: StartTime::from_minutes(self.minute).unwrap(),
            ..Default::default()
        }
    }

    fn samples(
        &self,
    ) -> (
        reverserally_engine::lighting::Sample,
        reverserally_engine::weather::Sample,
    ) {
        let weather = Weather {
            atmosphere: Some(self.atmosphere),
            ..default()
        }
        .sample(0, 0., reverserally_engine::weather::Schedule::new(0, 0, 1));
        (self.lighting().sample(0, 0.).weather(weather), weather)
    }

    /// Apply to the preview's camera, sun and the scene's faded lights.
    pub fn apply(
        &self,
        world: &mut World,
        camera: Entity,
        sun: Entity,
        size: f32,
        scene: &[Entity],
    ) {
        let (sample, weather) = self.samples();
        let rgb = |c: [f32; 3]| Color::srgb(c[0], c[1], c[2]);
        let mut light = world.get_mut::<DirectionalLight>(sun).unwrap();
        light.color = rgb(sample.color);
        light.illuminance = sample.illuminance;
        *world.get_mut::<Transform>(sun).unwrap() =
            Transform::from_translation(Vec3::from_array(sample.direction))
                .looking_at(Vec3::ZERO, Vec3::Y);
        let mut ambient = world.get_mut::<AmbientLight>(camera).unwrap();
        ambient.color = rgb(sample.ambient_color);
        ambient.brightness = sample.ambient;
        world.get_mut::<Camera>(camera).unwrap().clear_color = rgb(sample.sky).into();
        // Gameplay's camera-relative fog range for the authored world size.
        let position = world.get::<Transform>(camera).unwrap().translation;
        if let Some(fog) = reverserally_core::weather::fog(sample.sky, weather, size, position) {
            world.entity_mut(camera).insert(fog);
        } else {
            world.entity_mut(camera).remove::<DistanceFog>();
        }
        // Water reflections and drifting cloud shadows on real time, as a
        // race animates them on its presentation clock.
        let seconds = world
            .get_resource::<Time<Real>>()
            .map_or(0., |time| (time.elapsed_secs_f64() % 100_000.) as f32);
        let seconds = self.clock.unwrap_or(seconds);
        let sky = reverserally_core::water_material::sky(self.lighting(), 0, weather, seconds);
        if let Some(mut background) = world.get_mut::<reverserally_core::skybox::OpenSky>(camera) {
            background.set_if_neq(reverserally_core::skybox::OpenSky::new(
                &sky,
                self.lighting().sun(0, 0.)[1],
                weather.fog,
            ));
        }
        if world.contains_resource::<Assets<reverserally_core::water_material::WaterMaterial>>()
            && world.contains_resource::<Assets<reverserally_core::water_material::WakeMaterial>>()
        {
            world.resource_scope(
                |world, mut surfaces: Mut<Assets<reverserally_core::water_material::WaterMaterial>>| {
                    let mut wakes =
                        world.resource_mut::<Assets<reverserally_core::water_material::WakeMaterial>>();
                    reverserally_core::water_material::apply_sky(sky, &mut surfaces, &mut wakes);
                },
            );
        }
        let shadows = reverserally_core::cloud_shadows::CloudShadows::at(self.lighting(), 0, &sky);
        if let Some(mut current) =
            world.get_mut::<reverserally_core::cloud_shadows::CloudShadows>(camera)
        {
            current.set_if_neq(shadows);
        }
        // Dusk/dawn strength of cached fixture light and glows, per mesh.
        let tag = reverserally_core::light_fade::tag(sample.headlights);
        for &entity in scene {
            if world
                .get::<reverserally_core::light_fade::Faded>(entity)
                .is_some()
                && let Some(mut current) = world.get_mut::<bevy::mesh::MeshTag>(entity)
            {
                current.set_if_neq(tag.clone());
            }
        }
    }
}
