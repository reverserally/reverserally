//! Reusable temporary track/car/palette/roster test fixture shared by unit and integration tests.
use reverserally_engine::physics::records::Definition;
use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

pub struct Fixture(pub PathBuf);

impl Fixture {
    pub fn new() -> Self {
        Self::with_objects(&[])
    }

    pub fn qualifying_route(&self, straight_run_up: bool) {
        let path = self.0.join("test.trk");
        let mut track = fs::read(&path).unwrap();
        let old: Vec<u8> = [[512u16, 512], [700, 512], [700, 700], [512, 700]]
            .into_iter()
            .flatten()
            .flat_map(u16::to_le_bytes)
            .collect();
        let new = if straight_run_up {
            [[100u16, 512], [900, 512], [900, 900], [100, 900]]
        } else {
            [[512u16, 400], [700, 400], [700, 700], [512, 700]]
        };
        if let Some(offset) = track.windows(old.len()).position(|bytes| bytes == old) {
            let new: Vec<u8> = new
                .into_iter()
                .flatten()
                .flat_map(u16::to_le_bytes)
                .collect();
            track[offset..offset + new.len()].copy_from_slice(&new);
            fs::write(path, track).unwrap();
        }
    }

    #[cfg(feature = "graphics")]
    pub fn skill_assignment(
        &self,
        game: &reverserally_engine::settings::Game,
    ) -> reverserally_engine::ai_skills::Assignment {
        let roster: Vec<serde_json::Value> =
            serde_json::from_slice(&fs::read(self.0.join("roster.json")).unwrap()).unwrap();
        reverserally_engine::ai_skills::Assignment::new(
            &crate::menu_shared::skill_roster(&roster).unwrap(),
            game,
            123,
        )
        .unwrap()
    }

    pub fn with_objects(objects: &[[u8; 8]]) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "menu-session-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let mut d = Definition::default();
        d.raw[..7].copy_from_slice(b"Formula");
        d.set_vec(0x10, [1., 1., 2.]);
        for i in 0..4 {
            d.set(0x1c + i * 4, 0.3);
            d.set_vec(
                0x504 + i * 12,
                [
                    if i % 2 == 0 { 0.5 } else { -0.5 },
                    0.,
                    if i < 2 { 0.8 } else { -0.8 },
                ],
            );
        }
        for i in 0..14 {
            d.set(0x2c + i * 4, 1.);
            d.set(0x64 + i * 4, 0.01);
        }
        for (offset, value) in [
            (0x9c, 0.01),
            (0xa0, 1.),
            (0xa4, 2.),
            (0xa8, 20.),
            (0xac, 1.),
            (0xb0, 100.),
            (0xb4, 0.5),
            (0xb8, 1.),
        ] {
            d.set(offset, value);
        }
        let mut pack = Vec::from(1344u32.to_le_bytes());
        pack.extend(1u32.to_le_bytes());
        pack.extend(d.raw);
        fs::write(dir.join("test.car"), pack).unwrap();
        let mut body = vec![255, 0];
        body.extend(450i16.to_le_bytes());
        body.extend(0i16.to_le_bytes());
        body.extend([105, 1]);
        body.extend(65u32.to_le_bytes());
        for _ in 0..64 {
            body.extend((4095u16 * 16 + 1).to_le_bytes());
        }
        body.extend((64u16 * 16 + 1).to_le_bytes());
        body.extend(4096u16.to_le_bytes());
        body.extend([0; 4096]);
        body.extend((6 + objects.len() as u16).to_le_bytes());
        for i in 0..6 {
            body.extend([0, 0]);
            body.extend((512u16 + i * 8).to_le_bytes());
            body.extend(512u16.to_le_bytes());
            body.extend(0u16.to_le_bytes());
        }
        for object in objects {
            body.extend(object);
        }
        body.extend([0, 2]);
        for row in [[400u16, 600, 650, 600], [650, 450, 400, 450]] {
            for value in row {
                body.extend(value.to_le_bytes());
            }
        }
        body.push(0);
        body.extend(4u16.to_le_bytes());
        for [x, z] in [[512u16, 512u16], [700, 512], [700, 700], [512, 700]] {
            body.extend(x.to_le_bytes());
            body.extend(z.to_le_bytes());
        }
        body.push(0);
        body.extend([0; 538]);
        let mut track = Vec::from(0x120u16.to_le_bytes());
        track.extend(b"GR");
        track.extend((body.len() as u32 + 8).to_le_bytes());
        track.extend(body);
        let end = track.len();
        track[end - 4..end].copy_from_slice(&187u32.to_le_bytes());
        fs::write(dir.join("test.trk"), track).unwrap();
        let mut palette = Vec::from(&b"RIFF"[..]);
        palette.extend(1040u32.to_le_bytes());
        palette.extend(b"PAL data");
        palette.extend(1028u32.to_le_bytes());
        palette.extend(0x300u16.to_le_bytes());
        palette.extend(256u16.to_le_bytes());
        for c in 0..=255 {
            palette.extend([c, c, c, 0]);
        }
        fs::write(dir.join("test.pal"), palette).unwrap();
        fs::write(
            dir.join("roster.json"),
            serde_json::to_vec(&json!([
                {"car":"test.car","car_index":0,"controller":"human"},
                {"car":"test.car","car_index":0,"controller":"ai","skill":100}
            ]))
            .unwrap(),
        )
        .unwrap();
        Self(dir)
    }
}

impl Default for Fixture {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // Scanners can briefly retain newly seeded WAV files on Windows. A file
        // they hold stays pending deletion, so its directory is not yet empty.
        let started = std::time::Instant::now();
        loop {
            match reverserally_engine::file_publish::retry(|| fs::remove_dir_all(&self.0)) {
                Err(error)
                    if error.kind() == std::io::ErrorKind::DirectoryNotEmpty
                        && started.elapsed() < Duration::from_secs(5) =>
                {
                    std::thread::sleep(Duration::from_millis(20));
                }
                result => break result.unwrap(),
            }
        }
    }
}

pub fn picture_definition(mut definition: Definition) -> Definition {
    definition.raw[0xbc] = 8;
    definition.raw[0xbe] = 36;
    definition.raw[0xc1..0xc1 + 36].copy_from_slice(&[
        0, 1, 2, 0, 2, 3, 4, 6, 5, 4, 7, 6, 0, 4, 5, 0, 5, 1, 1, 5, 6, 1, 6, 2, 2, 6, 7, 2, 7, 3,
        3, 7, 4, 3, 4, 0,
    ]);
    for (i, point) in [
        [-0.65, 0.25, -1.5],
        [0.65, 0.25, -1.5],
        [0.65, 0.25, 1.5],
        [-0.65, 0.25, 1.5],
        [-0.65, 0.8, -1.5],
        [0.65, 0.8, -1.5],
        [0.65, 0.8, 1.5],
        [-0.65, 0.8, 1.5],
    ]
    .into_iter()
    .enumerate()
    {
        definition.set_vec(0x180 + i * 12, point);
    }
    definition
}

pub fn lap_context(
    track_sha256: &str,
    mode: &str,
    physics: reverserally_engine::lap_database::Physics,
) -> reverserally_engine::lap_database::Context {
    reverserally_engine::lap_database::Context {
        session_id: None,
        track_sha256: track_sha256.into(),
        track_name: String::new(),
        mode: mode.into(),
        track_format: None,
        run_source: "interactive".into(),
        resumed: false,
        game_version: None,
        physics,
        official_record: None,
        lap_start: 0,
        resumed_from: None,
        tick_hz: None,
        traffic: None,
        probe: None,
    }
}

pub fn seed_reverse_record_laps(fixture: &Fixture, hash: &str, definition: &Definition) -> PathBuf {
    use reverserally_engine::lap_database::{Lap, Physics, Snapshot, Writer};
    let path = fixture.0.join(reverserally_engine::lap_database::FILE_NAME);
    let pack = fixture.0.join("gone.car");
    let player = reverserally_engine::session::Driver {
        id: "reverse-driver".into(),
        label: "Reverse driver".into(),
        car_name: "Formula".into(),
        car: pack.to_string_lossy().into_owned(),
        car_index: 0,
        definition: definition.raw.to_vec(),
        definition_sha256: reverserally_engine::assets::sha256(&definition.raw),
        primary_color: Some([10, 120, 230]),
        secondary_color: Some([230, 40, 80]),
        ..Default::default()
    };
    let (_bridge, session) = crate::bridge::Bridge::start(
        &fixture.0,
        json!({"roster":fixture.0.join("roster.json"),"track":fixture.0.join("test.trk"),
            "palette":fixture.0.join("test.pal"),"no_scenery":true,"reverse_track":true}),
    )
    .unwrap();
    let mut physics = session.metadata;
    physics.roster = vec![player.clone()];
    let writer =
        Writer::open(&path, lap_context(hash, "race", Physics::session(&physics))).unwrap();
    for number in 1..=9 {
        let ticks = if number == 1 || number == 9 {
            1
        } else {
            700 + number as u64 * 20
        };
        writer
            .record(Lap {
                effective_skill: None,
                peak_skill: None,
                weather: Default::default(),
                participant: player.clone(),
                number,
                start_tick: 100,
                end_tick: 100 + ticks,
                start_sample_tick: 100,
                start: Snapshot::default(),
                end: Snapshot::default(),
                grip: None,
                in_lap: false,
                out_lap: false,
                service_ticks: 0,
                pit_stops: 0,
                partial: number == 9,
                traffic_samples: 0,
                traffic_fraction: None,
                excursion_ticks: None,
                sectors: Vec::new(),
                trajectory: None,
            })
            .unwrap();
    }
    writer.flush().unwrap();
    drop(writer);
    path
}

#[cfg(feature = "graphics")]
pub fn render_test_world() -> bevy::prelude::World {
    use bevy::prelude::*;
    let mut world = World::new();
    world.init_resource::<Assets<Mesh>>();
    world.init_resource::<Assets<StandardMaterial>>();
    world.init_resource::<Assets<Image>>();
    world.init_resource::<Assets<crate::ground_material::GroundMaterial>>();
    world.init_resource::<Assets<crate::outside_material::OutsideMaterial>>();
    world.init_resource::<Assets<crate::precipitation_material::PrecipitationMaterial>>();
    world.init_resource::<Assets<crate::cloud_material::CloudMaterial>>();
    world.init_resource::<Assets<crate::cloud_material::sprites::SpriteMaterial>>();
    world.init_resource::<Assets<bevy::render::storage::ShaderBuffer>>();
    world.init_resource::<ButtonInput<bevy::input::keyboard::Key>>();
    world.init_resource::<ButtonInput<KeyCode>>();
    world.init_resource::<UiScale>();
    world.init_resource::<Messages<bevy::window::WindowCloseRequested>>();
    world.init_resource::<Messages<bevy::app::AppExit>>();
    world.init_resource::<Messages<bevy::input::mouse::MouseWheel>>();
    world.spawn(Window {
        focused: true,
        ..default()
    });
    world
}
