//! On-demand track thumbnails: no simulation, native session warm-up or telemetry.
use anyhow::{Context, Result, ensure};
use bevy::{
    camera::{ScalingMode, visibility::RenderLayers},
    core_pipeline::tonemapping::Tonemapping,
    ecs::{resource::IsResource, system::SystemState},
    light::{DirectionalLightShadowMap, ShadowFilteringMethod},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{PipelineCache, TextureFormat},
    },
    winit::WinitSettings,
};
use serde::Deserialize;
use std::{
    collections::{HashSet, VecDeque},
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
mod export;
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub use export::CameraExporter;

const CACHE_SIZE: usize = 8;
const PAPER: Color = Color::srgb_u8(220, 230, 238);

#[derive(Clone, Default)]
pub struct Config {
    pub force_object_style: reverserally_engine::settings::ForceObjectStyle,
    pub root: PathBuf,
    pub palette: Option<PathBuf>,
    pub no_scenery: bool,
    pub no_trees: bool,
    pub no_bushes: bool,
    pub scenery_cache: Option<PathBuf>,
    pub shadow_mode: crate::graphics::ShadowMode,
    pub terrain_filter: Option<crate::graphics::TerrainFilter>,
    pub terrain_reconstruction: bool,
    pub outside_world: bool,
    pub no_boundary_wall: bool,
}

pub use reverserally_engine::track_records::{Record as LapRecord, Records};

pub trait TimeText {
    fn time_text(&self) -> String;
}
impl TimeText for LapRecord {
    fn time_text(&self) -> String {
        crate::race::format_ticks(self.centiseconds)
    }
}

/// A record table whose best time, if any, is this one, for tests.
pub fn test_records(available: bool, best: Option<u64>) -> Records {
    let mut records = Records {
        available,
        ..Default::default()
    };
    records.slots[0] = best.map(|centiseconds| LapRecord {
        driver: "Record holder".into(),
        centiseconds,
        date: None,
        car_name: None,
        car_definition: None,
        car_mesh: None,
        colors: None,
        helmet_color: None,
    });
    records
}

#[derive(Clone)]
pub struct Info {
    pub gr2: bool,
    pub name: String,
    pub author: String,
    pub description: Option<String>,
    pub description_open: bool,
    pub lap_length_meters: Option<u32>,
    pub records: Records,
    pub reverse: bool,
    pub record_notice: String,
    course_sha256: String,
    pub resetting: bool,
    pub notice: String,
    source_sha256: String,
    pub status: String,
    pub image: Option<Handle<Image>>,
    pub record_car_image: Option<Handle<Image>>,
    /// Dynamic baseline the next round here would start from.
    pub baseline: crate::track_baseline::Baseline,
    path: PathBuf,
    key: u64,
    requested: bool,
}

#[derive(Clone)]
struct Cached {
    key: u64,
    author: String,
    lap_length_meters: u32,
    source_sha256: String,
    records: Records,
    course_sha256: String,
    image: Handle<Image>,
}

impl Info {
    pub fn track_record(&self) -> Option<&LapRecord> {
        self.records.slots[0].as_ref()
    }

    pub fn best_times(&self) -> Vec<(String, String)> {
        self.records.slots[1..]
            .iter()
            .flatten()
            .map(|r| (r.driver.clone(), r.time_text()))
            .collect()
    }
    /// The course shown: its file and direction.
    pub fn course(&self) -> (PathBuf, bool) {
        (self.path.clone(), self.reverse)
    }

    /// Recalibrate AI starts a calibration session on this course.
    pub fn can_recalibrate(&self) -> bool {
        self.baseline.adaptive && !self.resetting
    }
    pub fn can_reset(&self) -> bool {
        !self.reverse
            && !self.gr2
            && self.image.is_some()
            && !self.resetting
            && !self.requested
            && self.records.available
            && self.records.slots.iter().any(Option::is_some)
    }
}

struct Job {
    child: Child,
    key: u64,
    started: Instant,
    output: PathBuf,
    error: PathBuf,
}

impl Drop for Job {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Scene {
    entities: Vec<Entity>,
    key: u64,
    author: String,
    lap_length_meters: u32,
    source_sha256: String,
    records: Records,
    course_sha256: String,
    image: Handle<Image>,
    frames: u32,
    started: Instant,
    requested: Instant,
    imported: Instant,
    report: PathBuf,
}

struct RecordMetadata {
    gr2: bool,
    author: String,
    description: String,
    lap_length_meters: u32,
    source_sha256: String,
    course_sha256: String,
    records: Records,
}

impl RecordMetadata {
    fn read(
        path: &Path,
        reverse: bool,
        database: &Path,
        style: reverserally_engine::settings::ForceObjectStyle,
    ) -> Result<Self> {
        use reverserally_engine::assets::{
            records::read_bounded,
            sha256,
            track::{MAX_SIZE, Track},
        };
        let mut track = Track::decode_with_object_style(&read_bounded(path, MAX_SIZE)?, style)?;
        // Course identity includes direction; the authored thumbnail needs no reversal.
        track.reversed = reverse;
        let records = if reverse {
            reverserally_engine::lap_database::records::read_reverse(
                database,
                &track.course_sha256(),
            )?
        } else if track.gr2.is_some() {
            reverserally_engine::lap_database::records::read_gr2(database, &track.course_sha256())?
        } else {
            track.records()
        };
        Ok(Self {
            gr2: track.gr2.is_some(),
            author: track.author.trim().into(),
            description: track.description.clone(),
            lap_length_meters: track.ai_track_length(),
            source_sha256: sha256(&track.raw),
            course_sha256: track.course_sha256(),
            records,
        })
    }
}

#[derive(Resource, Default)]
pub struct State {
    pub closed_by_key: bool,
    pub config: Config,
    pub info: Option<Info>,
    pub revision: u64,
    cache: VecDeque<Cached>,
    job: Option<Job>,
    preparation: Option<Preparation>,
    reset_job: Option<Job>,
    scene: Option<Scene>,
    metadata_job: Option<(u64, crate::loading::Task<RecordMetadata>)>,
    pictures_job: Option<(u64, crate::loading::Task<Option<Image>>)>,
    retired_images: Vec<Handle<Image>>,
    /// Roster and AI settings the baseline is shown for; set by the menu.
    pub pace: Option<crate::track_baseline::Pace>,
    baseline_job: Option<(u64, crate::loading::Task<crate::track_baseline::Baseline>)>,
}

#[derive(Resource, Clone, Default)]
struct GpuReady(Arc<AtomicU32>);

pub struct PreviewPlugin;
impl Plugin for PreviewPlugin {
    fn build(&self, app: &mut App) {
        let ready = GpuReady::default();
        app.insert_resource(ready.clone())
            .insert_resource(DirectionalLightShadowMap { size: 2048 })
            .insert_resource(GlobalAmbientLight {
                color: Color::WHITE,
                brightness: 1800.,
                ..default()
            });
        app.sub_app_mut(RenderApp)
            .insert_resource(ready)
            .add_systems(Render, pipeline_readiness.in_set(RenderSystems::Cleanup));
    }
}

fn view_ready(world: &World, frames: u32) -> bool {
    frames >= 12 && world.resource::<GpuReady>().0.load(Ordering::Relaxed) >= 3
}

fn pipeline_readiness(cache: Res<PipelineCache>, ready: Res<GpuReady>) {
    if cache.waiting_pipelines().next().is_some() {
        ready.0.store(0, Ordering::Relaxed);
    } else {
        ready.0.fetch_add(1, Ordering::Relaxed);
    }
}

fn fingerprint(path: &Path, config: &Config) -> u64 {
    // Source paths, sizes and modification times invalidate session thumbnails.
    // This includes inferred palettes and the native build identity.
    let mut files = vec![path.to_path_buf()];
    files.extend(config.palette.iter().cloned());
    if config.terrain_reconstruction {
        files.push(reverserally_engine::terrain_materials::directory(
            &config.root,
        ));
        files.push(config.root.join("assets/terrain"));
        if let Ok(executable) = reverserally_engine::paths::executable_directory() {
            files.push(executable.join("assets/terrain"));
        }
    }
    for parent in path.ancestors().skip(1).take(4) {
        files.push(parent.join("palettes/RR/ReverseRally.pal"));
    }
    if let Ok(executable) = reverserally_engine::paths::executable_directory() {
        files.push(executable.join("assets/palettes/RR/ReverseRally.pal"));
    }

    let mut hash = std::collections::hash_map::DefaultHasher::new();
    config.no_scenery.hash(&mut hash);
    config.force_object_style.hash(&mut hash);
    config.no_trees.hash(&mut hash);
    config.no_bushes.hash(&mut hash);
    config.shadow_mode.hash(&mut hash);
    config.terrain_filter.hash(&mut hash);
    config.terrain_reconstruction.hash(&mut hash);
    config.outside_world.hash(&mut hash);
    config.no_boundary_wall.hash(&mut hash);
    config.scenery_cache.hash(&mut hash);
    crate::BUILD_VERSION.hash(&mut hash);
    for file in files {
        file.hash(&mut hash);
        // A cache key only: an unreadable stamp keys the preview without it.
        if let Ok(meta) = file.metadata() {
            meta.len().hash(&mut hash);
            meta.modified().ok().hash(&mut hash);
        }
    }
    hash.finish()
}

impl State {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            ..default()
        }
    }
    pub fn show(&mut self, path: PathBuf, name: String, error: Option<String>, reverse: bool) {
        let key = fingerprint(&path, &self.config);
        let mut info = Info {
            gr2: false,
            name,
            path,
            key,
            author: String::new(),
            description: None,
            description_open: false,
            lap_length_meters: None,
            records: Records::default(),
            reverse,
            record_notice: String::new(),
            course_sha256: String::new(),
            source_sha256: String::new(),
            resetting: false,
            notice: String::new(),
            image: None,
            record_car_image: None,
            baseline: Default::default(),
            status: error.clone().unwrap_or_else(|| "Loading preview...".into()),
            requested: error.is_none(),
        };
        if error.is_none()
            && let Some(i) = self.cache.iter().position(|c| c.key == key)
        {
            let cached = self.cache.remove(i).unwrap();
            info.author.clone_from(&cached.author);
            info.lap_length_meters = Some(cached.lap_length_meters);
            if !reverse {
                info.records.clone_from(&cached.records);
                info.course_sha256.clone_from(&cached.course_sha256);
            }
            info.source_sha256.clone_from(&cached.source_sha256);
            info.image = Some(cached.image.clone());
            info.status.clear();
            info.requested = false;
            self.cache.push_back(cached);
        }
        self.retire_record_images();
        self.metadata_job = None;
        self.pictures_job = None;
        self.info = Some(info);
        self.baseline_job = None;
        if error.is_none() {
            self.load_record_metadata();
            self.load_baseline();
        }
        self.revision += 1;
    }

    /// Read the course's Dynamic baseline on a worker.
    fn load_baseline(&mut self) {
        let (Some(info), Some(pace)) = (&mut self.info, self.pace.clone()) else {
            return;
        };
        info.baseline = crate::track_baseline::Baseline::immediate(&pace);
        if !info.baseline.adaptive {
            return;
        }
        let (track, reverse) = (info.path.clone(), info.reverse);
        let (style, data) = (self.config.force_object_style, self.config.root.clone());
        match crate::loading::Task::spawn(move || {
            crate::track_baseline::read(&track, reverse, style, &data, &pace)
        }) {
            Ok(task) => self.baseline_job = Some((info.key, task)),
            Err(error) => info.baseline = crate::track_baseline::Baseline::failed(&error),
        }
    }

    fn poll_baseline(&mut self) {
        let Some(result) = self.baseline_job.as_ref().and_then(|(_, task)| task.poll()) else {
            return;
        };
        let (key, _) = self.baseline_job.take().unwrap();
        let Some(info) = self.info.as_mut().filter(|_| self.pace.is_some()) else {
            return;
        };
        if info.key != key {
            return;
        }
        info.baseline =
            result.unwrap_or_else(|error| crate::track_baseline::Baseline::failed(&error));
        self.revision += 1;
    }

    fn load_record_metadata(&mut self) {
        self.pictures_job = None;
        self.retire_record_images();
        let info = self.info.as_mut().unwrap();
        let track = info.path.clone();
        let reverse = info.reverse;
        let style = self.config.force_object_style;
        let database = self
            .config
            .root
            .join(reverserally_engine::lap_database::FILE_NAME);
        info.record_notice = "Loading records...".into();
        match crate::loading::Task::spawn(move || {
            RecordMetadata::read(&track, reverse, &database, style)
        }) {
            Ok(task) => self.metadata_job = Some((info.key, task)),
            Err(error) => info.record_notice = format!("Track records unavailable: {error:#}"),
        }
    }

    fn poll_record_metadata(&mut self) {
        let Some(result) = self.metadata_job.as_ref().and_then(|(_, task)| task.poll()) else {
            return;
        };
        let (key, _) = self.metadata_job.take().unwrap();
        let Some(info) = &mut self.info else {
            return;
        };
        if info.key != key {
            return;
        }
        match result {
            Ok(metadata)
                if info.course_sha256.is_empty()
                    || info.course_sha256 == metadata.course_sha256 =>
            {
                info.author = metadata.author;
                info.gr2 = metadata.gr2;
                info.description = Some(metadata.description);
                info.lap_length_meters = Some(metadata.lap_length_meters);
                info.records = metadata.records;
                info.course_sha256 = metadata.course_sha256;
                info.source_sha256 = metadata.source_sha256;
                info.record_notice.clear();
                if !info.reverse
                    && let Some(cached) = self.cache.iter_mut().find(|c| c.key == key)
                {
                    cached.records.clone_from(&info.records);
                    cached.source_sha256.clone_from(&info.source_sha256);
                }
                self.refresh_record_pictures();
            }
            Ok(_) => {
                info.records = Records::default();
                info.record_notice = "Track changed; reopen Track info to reload records".into()
            }
            Err(error) => {
                info.records = Records::default();
                info.record_notice = format!("Track records unavailable: {error:#}");
            }
        }
        self.revision += 1;
    }

    fn refresh_record_pictures(&mut self) {
        self.pictures_job = None;
        self.retire_record_images();
        let Some(info) = &self.info else {
            return;
        };
        let Some(record) = info.track_record().cloned() else {
            return;
        };
        let track = info.path.clone();
        let palette = self.config.palette.clone();
        let root = self.config.root.clone();
        if let Ok(task) = crate::loading::Task::spawn(move || {
            Ok(crate::record_preview::load_record_preview(
                &record,
                &track,
                palette.as_deref(),
                Some(&root),
            )
            .inspect_err(|error| {
                // Records without a car simply show none.
                if record.car_definition.is_some() || record.car_mesh.is_some() {
                    eprintln!("No record car picture for {}: {error:#}", track.display());
                }
            })
            .ok())
        }) {
            self.pictures_job = Some((info.key, task));
        }
    }

    fn poll_records(&mut self, images: Option<&mut Assets<Image>>) {
        self.poll_record_metadata();
        self.poll_baseline();
        let Some(result) = self.pictures_job.as_ref().and_then(|(_, task)| task.poll()) else {
            return;
        };
        let (key, _) = self.pictures_job.take().unwrap();
        if let Some(info) = &mut self.info
            && info.key == key
        {
            match result {
                Ok(picture) => {
                    if let Some(images) = images {
                        if let Some(old) = info.record_car_image.take() {
                            images.remove(old.id());
                        }
                        info.record_car_image = picture.map(|image| images.add(image));
                    }
                }
                Err(error) => info.record_notice = format!("Record picture unavailable: {error:#}"),
            }
            self.revision += 1;
        }
    }
    pub fn close(&mut self) {
        if self.reset_job.is_some() {
            return;
        }
        self.retire_record_images();
        self.info = None;
        self.metadata_job = None;
        self.pictures_job = None;
        // A running calibration finishes and stores its laps unobserved.
        self.baseline_job = None;
        self.revision += 1;
    }

    fn retire_record_images(&mut self) {
        if let Some(info) = &mut self.info {
            self.retired_images.extend(info.record_car_image.take());
        }
    }

    fn fail(&mut self, key: u64, error: String) {
        if let Some(info) = &mut self.info
            && info.key == key
        {
            info.status = format!("Preview unavailable: {error}");
            info.requested = false;
            info.image = None;
            self.revision += 1;
        }
    }

    fn launch(&mut self) -> Result<()> {
        let info = self.info.as_ref().unwrap();
        self.job = Some(spawn_job(
            &self.config,
            "preview",
            info.key,
            serde_json::json!({
                "track": info.path, "palette": self.config.palette,
                "data_directory": self.config.root,
                "force_object_style": self.config.force_object_style,
                "no_scenery": self.config.no_scenery,
                "scenery_cache": self.config.scenery_cache,
            }),
        )?);
        Ok(())
    }

    pub fn reset_records(&mut self) {
        let Some(info) = &mut self.info else {
            return;
        };
        if !info.can_reset() || self.reset_job.is_some() {
            return;
        }
        match spawn_job(
            &self.config,
            "records",
            info.key,
            serde_json::json!({
                "track": info.path, "expected_sha256": info.source_sha256,
            }),
        ) {
            Ok(job) => {
                info.resetting = true;
                info.notice = "Resetting records...".into();
                self.reset_job = Some(job);
            }
            Err(error) => info.notice = format!("Reset failed: {error:#}"),
        }
        self.revision += 1;
    }

    fn finish_reset(&mut self, key: u64, result: Result<ResetPayload>) {
        let Some(info) = &mut self.info else {
            return;
        };
        if info.key != key {
            return;
        }
        info.resetting = false;
        match result {
            Ok(result) => {
                self.retired_images.extend(info.record_car_image.take());
                self.cache.retain(|cached| cached.key != key);
                info.key = fingerprint(&info.path, &self.config);
                info.records = result.records;
                info.source_sha256 = result.source_sha256;
                info.notice = "Records reset.".into();
                if let Some(image) = &info.image {
                    self.cache.push_back(Cached {
                        key: info.key,
                        author: info.author.clone(),
                        lap_length_meters: info.lap_length_meters.unwrap_or(0),
                        records: info.records.clone(),
                        course_sha256: info.course_sha256.clone(),
                        source_sha256: info.source_sha256.clone(),
                        image: image.clone(),
                    });
                }
            }
            Err(error) => info.notice = format!("Reset failed: {error:#}"),
        }
        self.load_record_metadata();
        self.revision += 1;
    }
}

fn spawn_job(
    config: &Config,
    module: &str,
    key: u64,
    request_data: serde_json::Value,
) -> Result<Job> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let directory = config
        .root
        .join(format!("output/previews/{module}-{stamp}"));
    fs::create_dir_all(&directory)?;
    let request = directory.join("request.json");
    fs::write(&request, serde_json::to_vec(&request_data)?)?;
    let output = directory.join("result.json");
    let error = directory.join("import.log");
    let mut command = Command::new(std::env::current_exe()?);
    command
        .current_dir(&config.root)
        .args(["--asset-helper", module])
        .arg("--helper-request")
        .arg(&request)
        .arg("--helper-output")
        .arg(&output)
        .stdout(Stdio::null())
        .stderr(Stdio::from(fs::File::create(&error)?));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    Ok(Job {
        child: command.spawn().context("Cannot start track helper")?,
        key,
        started: Instant::now(),
        output,
        error,
    })
}

#[derive(Deserialize)]
struct ResetPayload {
    records: Records,
    source_sha256: String,
}

#[derive(Deserialize)]
struct Payload {
    author: String,
    lap_length_meters: u32,
    source_sha256: String,
    records: Records,
    course_sha256: String,
    #[serde(deserialize_with = "crate::track::deserialize_view")]
    track: crate::track::Asset,
}

struct Preparation {
    task: crate::loading::Task<(
        Payload,
        crate::graphics::Settings,
        crate::track::PreparedSurface,
    )>,
    key: u64,
    requested: Instant,
    report: PathBuf,
}

fn preview_graphics(world: &World, config: &Config) -> crate::graphics::Settings {
    world
        .get_resource::<crate::options_state::Editor>()
        .and_then(|editor| editor.effective.as_ref())
        .map(|args| args.graphics_settings())
        .unwrap_or_else(|| crate::graphics::Settings {
            trees: !config.no_trees,
            bushes: !config.no_bushes,
            outside_world: config.outside_world,
            boundary_wall: !config.no_boundary_wall,
            ..crate::graphics::Settings::from_options(
                config
                    .terrain_filter
                    .unwrap_or(crate::graphics::TerrainFilter::Classic),
                config.terrain_reconstruction,
                config.shadow_mode,
                crate::graphics::Antialiasing::Msaa4,
                2048,
                4,
            )
        })
}

/// Exclusive access lets us reuse the unchanged driving scene builder and own
/// the scene entities it creates, including nested start-marker meshes. Shared
/// resources also have entities in Bevy; they never belong to preview cleanup.
fn spawn_scene(
    world: &mut World,
    payload: Payload,
    graphics: crate::graphics::Settings,
    terrain: Option<crate::track::PreparedSurface>,
    key: u64,
    requested: Instant,
    report: PathBuf,
) -> Result<Scene> {
    let imported = Instant::now();
    let (entities, image) =
        spawn_view(world, &payload.track, graphics, terrain, Framing::Thumbnail)?;
    Ok(Scene {
        entities,
        key,
        author: payload.author,
        lap_length_meters: payload.lap_length_meters,
        source_sha256: payload.source_sha256,
        records: payload.records,
        course_sha256: payload.course_sha256,
        image,
        frames: 0,
        started: Instant::now(),
        requested,
        imported,
        report,
    })
}

enum Framing {
    Thumbnail,
    #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
    TrackCamera {
        size: u32,
    },
}

fn spawn_view(
    world: &mut World,
    track: &crate::track::Asset,
    graphics: crate::graphics::Settings,
    terrain: Option<crate::track::PreparedSurface>,
    framing: Framing,
) -> Result<(Vec<Entity>, Handle<Image>)> {
    track.validate()?;
    let existing: HashSet<_> = world.query::<Entity>().iter(world).collect();
    let mut system = SystemState::<(
        Commands,
        ResMut<Assets<Mesh>>,
        ResMut<Assets<StandardMaterial>>,
        ResMut<Assets<Image>>,
        ResMut<Assets<crate::ground_material::GroundMaterial>>,
    )>::new(world);
    {
        let (mut commands, mut meshes, mut materials, mut images, mut grounds) =
            system.get_mut(world)?;
        crate::track::spawn(
            &mut commands,
            crate::track::TrackAssets {
                meshes: &mut meshes,
                materials: &mut materials,
                images: &mut images,
                grounds: &mut grounds,
            },
            track,
            &graphics,
            crate::track::GroundSource {
                prepared: terrain,
                ..Default::default()
            },
        );
    }
    system.apply(world);
    let mut entities: Vec<_> = world
        .query_filtered::<Entity, Without<IsResource>>()
        .iter(world)
        .filter(|e| !existing.contains(e))
        .collect();
    for entity in &entities {
        world.entity_mut(*entity).insert(RenderLayers::layer(1));
    }
    let bounds = track.bounds();
    let (transform, projection, width, height, background) = match framing {
        #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
        Framing::TrackCamera { size } => {
            use reverserally_visual::track_camera::TrackCameraFrame as _;
            let height = (size * 9 + 8) / 16;
            let (transform, projection) = track.camera().frame(size as f32 / height as f32, 1.);
            (transform, projection, size, height, Color::NONE)
        }
        Framing::Thumbnail => {
            let transform = thumbnail_camera(bounds, track.view_rotation);
            let projection = Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::FixedVertical {
                    viewport_height: fitted_span(bounds, &transform),
                },
                ..OrthographicProjection::default_3d()
            });
            (transform, projection, 512, 512, PAPER)
        }
    };
    let image = world
        .resource_mut::<Assets<Image>>()
        .add(Image::new_target_texture(
            width,
            height,
            TextureFormat::Rgba8UnormSrgb,
            None,
        ));
    entities.push(
        world
            .spawn((
                Camera3d::default(),
                bevy::camera::RenderTarget::Image(image.clone().into()),
                Camera {
                    order: -1,
                    clear_color: background.into(),
                    ..default()
                },
                projection,
                transform,
                Tonemapping::AcesFitted,
                Msaa::Sample4,
                ShadowFilteringMethod::Gaussian,
                RenderLayers::layer(1),
            ))
            .id(),
    );
    entities.push(
        world
            .spawn((
                DirectionalLight {
                    illuminance: 10000.,
                    color: Color::WHITE,
                    shadow_maps_enabled: graphics.shadow_mode == crate::graphics::ShadowMode::Full,
                    shadow_normal_bias: 1.8,
                    shadow_depth_bias: 0.05,
                    ..default()
                },
                Transform::from_xyz(30., 60., 20.).looking_at(Vec3::ZERO, Vec3::Y),
                bounds.shadows(&transform),
                RenderLayers::layer(1),
            ))
            .id(),
    );
    world.resource::<GpuReady>().0.store(0, Ordering::Relaxed);
    Ok((entities, image))
}

fn thumbnail_camera(bounds: crate::graphics::scene::Bounds, rotation: i16) -> Transform {
    let center = (bounds.0 + bounds.1) * 0.5;
    let radius = ((bounds.1 - bounds.0).length() * 0.5).max(1.);
    let (sin, cos) = f32::from(rotation).to_radians().sin_cos();
    // Same renderer-space yaw as the authored race camera, with a fixed tilt.
    let direction = Vec3::new(sin, 1.5, cos).normalize();
    Transform::from_translation(center + direction * radius * 3.).looking_at(center, Vec3::Y)
}

fn fitted_span(bounds: crate::graphics::scene::Bounds, camera: &Transform) -> f32 {
    let center = (bounds.0 + bounds.1) * 0.5;
    let mut half_span = 1.0_f32;
    for x in [bounds.0.x, bounds.1.x] {
        for y in [bounds.0.y, bounds.1.y] {
            for z in [bounds.0.z, bounds.1.z] {
                let point = camera.rotation.inverse() * (Vec3::new(x, y, z) - center);
                half_span = half_span.max(point.x.abs()).max(point.y.abs());
            }
        }
    }
    half_span * 2.12
}

fn clear_scene(world: &mut World, scene: &Scene) {
    for entity in &scene.entities {
        world.despawn(*entity);
    }
}

pub fn tick(world: &mut World) {
    world.resource_scope(|world, mut state: Mut<State>| {
        if let Some(mut images) = world.get_resource_mut::<Assets<Image>>() {
            for image in state.retired_images.drain(..) { images.remove(image.id()); }
        }
        state.poll_records(world.get_resource_mut::<Assets<Image>>().as_deref_mut());
        if let Some(mut job) = state.reset_job.take() {
            match job.child.try_wait() {
                Ok(None) if job.started.elapsed() < Duration::from_secs(30) => {
                    state.reset_job = Some(job);
                }
                result => {
                    let payload = (|| -> Result<ResetPayload> {
                        let status = result?.context("Reset timed out; reopen Track info to check records")?;
                        ensure!(status.success(), "{}", fs::read_to_string(&job.error)
                            .unwrap_or_else(|_| "Reset helper failed".into()).trim());
                        ensure!(fs::metadata(&job.output)?.len() <= 65536, "Reset result exceeds size limit");
                        Ok(serde_json::from_slice(&fs::read(&job.output)?)?)
                    })();
                    state.finish_reset(job.key, payload);
                }
            }
        }
        if let Some(mut scene) = state.scene.take() {
            scene.frames += 1;
            let ready = view_ready(world, scene.frames);
            let wanted = state
                .info
                .as_ref()
                .is_some_and(|info| info.key == scene.key);
            if ready {
                let report = serde_json::json!({
                    "import_seconds":scene.imported.duration_since(scene.requested).as_secs_f64(),
                    "scene_build_seconds":scene.started.duration_since(scene.imported).as_secs_f64(),
                    "render_seconds":scene.started.elapsed().as_secs_f64(),
                    "total_seconds":scene.requested.elapsed().as_secs_f64(),
                    "frames":scene.frames,
                });
                // Diagnostics live beside the unique import request, never in assets.
                if let Err(error) = fs::write(&scene.report, report.to_string()) {
                    eprintln!("Cannot write preview timing {}: {error}", scene.report.display());
                }
                state.cache.push_back(Cached {
                    key: scene.key,
                    author: scene.author.clone(),
                    lap_length_meters: scene.lap_length_meters,
                    source_sha256: scene.source_sha256.clone(),
                    records: scene.records.clone(),
                    course_sha256: scene.course_sha256.clone(),
                    image: scene.image.clone(),
                });
                while state.cache.len() > CACHE_SIZE {
                    state.cache.pop_front();
                }
                if wanted && let Some(info) = &mut state.info {
                    info.image = Some(scene.image.clone());
                    info.author.clone_from(&scene.author);
                    info.lap_length_meters = Some(scene.lap_length_meters);
                    // Record metadata is loaded independently, and selects the direction.
                    info.source_sha256.clone_from(&scene.source_sha256);
                    info.status.clear();
                    info.requested = false;
                    state.revision += 1;
                }
                clear_scene(world, &scene);
            } else if !wanted || scene.started.elapsed() > Duration::from_secs(30) {
                clear_scene(world, &scene);
                if wanted {
                    state.fail(scene.key, "Rendering timed out".into());
                }
            } else {
                state.scene = Some(scene);
            }
        }
        if let Some(mut job) = state.job.take() {
            let result = job.child.try_wait();
            match result {
                Ok(None) if job.started.elapsed() < Duration::from_secs(45) => {
                    state.job = Some(job)
                }
                result => {
                    let wanted = state
                        .info
                        .as_ref()
                        .is_some_and(|info| info.key == job.key && info.requested);
                    if wanted {
                        let graphics = preview_graphics(world, &state.config);
                        let source = job.output.clone();
                        let terrain_data = state.config.root.clone();
                        let result = (|| -> Result<_> {
                            let status = result?.context("Import timed out")?;
                            ensure!(status.success(), "{}", fs::read_to_string(&job.error).unwrap_or_else(|_| "Visual importer failed".into()).trim());
                            crate::loading::Task::spawn(move || {
                                let mut payload: Payload = reverserally_engine::assets::visual::read_preview(&source)?;
                                payload.track.validate()?;
                                payload.track.prepare_preview_material()?;
                                payload.track.prepare_terrain(graphics.terrain_filter, graphics.terrain_reconstruction, &terrain_data, None)?;
                                if let Some(scenery) = payload.track.scenery.as_mut() {
                                    scenery.prepare(graphics);
                                }
                                if graphics.outside_world {
                                    let views = crate::surroundings::views(&payload.track, None);
                                    let prepared = crate::surroundings::prepare(&payload.track, &graphics, &views)?;
                                    payload.track.surroundings = Some(Box::new(prepared));
                                }
                                let terrain = crate::track::prepare_surface(&payload.track, &graphics,
                                    payload.track.preview_material.as_deref().unwrap(), None);
                                Ok((payload, graphics, terrain))
                            })
                        })();
                        match result {
                            Ok(task) => {
                                state.preparation = Some(Preparation {task, key: job.key, requested: job.started, report:job.output.with_file_name("timing.json")});
                                if let Some(info) = &mut state.info { info.status = "Preparing foliage...".into(); }
                            }
                            Err(error) => state.fail(job.key, format!("{error:#}")),
                        }
                    }
                    // Drop reaps the native helper or kills it on timeout.
                    // Geometry generation has independent object/primitive bounds.
                }
            }
        }
        if let Some(result) = state.preparation.as_ref().and_then(|p| p.task.poll()) {
            let prepared = state.preparation.take().unwrap();
            if state.info.as_ref().is_some_and(|info| info.key == prepared.key && info.requested) {
                match result.and_then(|(payload, graphics, terrain)| {
                    let info = state.info.as_ref().unwrap();
                    ensure!(info.source_sha256.is_empty() || info.source_sha256 == payload.source_sha256,
                        "Track changed; reopen Track info to reload the preview");
                    spawn_scene(world, payload, graphics, Some(terrain), prepared.key, prepared.requested, prepared.report)
                }) {
                    Ok(scene) => {
                        if let Some(info) = &mut state.info {
                            info.author.clone_from(&scene.author);
                            info.lap_length_meters = Some(scene.lap_length_meters);
                            info.status = "Rendering preview...".into();
                        }
                        state.scene = Some(scene);
                        state.revision += 1;
                    }
                    Err(error) => state.fail(prepared.key, format!("{error:#}")),
                }
            }
        }
        if state.job.is_none()
            && state.preparation.is_none()
            && state.scene.is_none()
            && let Some(info) = &state.info
            && info.requested
        {
            let key = info.key;
            if let Err(error) = state.launch() {
                state.fail(key, format!("{error:#}"));
            }
        }
        // The idle menu renders at 10 Hz. Do not turn the thumbnail's GPU-ready
        // frame guard into a one-second wait: run normally during preparation,
        // then return to the low-power menu cadence once the image is frozen.
        let busy = state.job.is_some() || state.preparation.is_some() || state.scene.is_some() || state.reset_job.is_some();
        if let Some(mut settings) = world.get_resource_mut::<WinitSettings>() {
            let desired = crate::menu_shared::menu_updates(busy);
            if settings.focused_mode != desired.focused_mode || settings.unfocused_mode != desired.unfocused_mode {
                *settings = desired;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const GR1_COURSE: &str = "tracks/RR/kaward.trk";

    fn load_payload(track: &str) -> Payload {
        let assets = std::path::PathBuf::from(env!("GAME_ROOT")).join("assets");
        serde_json::from_value(
            reverserally_engine::assets::visual::preview(&serde_json::json!({
                "track": assets.join(track),
                "palette": assets.join("palettes/RR/ReverseRally.pal"),
            }))
            .unwrap(),
        )
        .unwrap()
    }

    fn prepare_payload(track: &str, graphics: crate::graphics::Settings) -> Payload {
        let mut payload = load_payload(track);
        payload.track.prepare_preview_material().unwrap();
        payload
            .track
            .prepare_terrain(
                graphics.terrain_filter,
                graphics.terrain_reconstruction,
                &std::path::PathBuf::from(env!("GAME_ROOT")),
                None,
            )
            .unwrap();
        if let Some(scenery) = &mut payload.track.scenery {
            scenery.prepare(graphics);
        }
        payload
    }

    #[test]
    fn preview_cleanup_preserves_resources_on_completion_close_timeout_and_replacement() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<crate::ground_material::GroundMaterial>>();
        world.init_resource::<GpuReady>();
        world.init_resource::<State>();
        let menu_entity = world.spawn(Name::new("Unrelated menu entity")).id();
        let graphics = crate::graphics::Settings::from_options(
            crate::graphics::TerrainFilter::Classic,
            false,
            crate::graphics::ShadowMode::Simple,
            crate::graphics::Antialiasing::Msaa4,
            2048,
            4,
        );
        for mode in ["complete", "close", "timeout", "replace"] {
            world.resource_mut::<State>().show(
                "test.trk".into(),
                "Course".into(),
                Some("Direct scene fixture".into()),
                false,
            );
            let key = world.resource::<State>().info.as_ref().unwrap().key;
            let mut scene = world.resource_scope(|world, _: Mut<State>| {
                let payload = prepare_payload(GR1_COURSE, graphics);
                let terrain = crate::track::prepare_surface(
                    &payload.track,
                    &graphics,
                    payload.track.preview_material.as_deref().unwrap(),
                    None,
                );
                spawn_scene(
                    world,
                    payload,
                    graphics,
                    Some(terrain),
                    key,
                    Instant::now(),
                    PathBuf::new(),
                )
                .unwrap()
            });
            let scene_entities = scene.entities.clone();
            let resources: Vec<_> = world
                .query_filtered::<Entity, With<IsResource>>()
                .iter(&world)
                .collect();
            assert!(world.contains_resource::<crate::car_lighting::Cache>());
            match mode {
                "complete" => {
                    scene.frames = 12;
                    world.resource::<GpuReady>().0.store(3, Ordering::Relaxed);
                }
                "close" => world.resource_mut::<State>().close(),
                "timeout" => {
                    scene.started = Instant::now()
                        .checked_sub(Duration::from_secs(31))
                        .expect("the monotonic clock has run longer than the preview timeout")
                }
                "replace" => world.resource_mut::<State>().show(
                    "different.trk".into(),
                    "Different".into(),
                    Some("No helper".into()),
                    false,
                ),
                _ => unreachable!(),
            }
            world.resource_mut::<State>().scene = Some(scene);
            tick(&mut world);
            // Resource destruction queues internal removal commands. Flush them
            // too, so the original stale-entity panic cannot escape this check.
            world.flush();
            assert!(world.resource::<State>().scene.is_none());
            assert!(world.contains_resource::<crate::car_lighting::Cache>());
            assert!(
                resources
                    .iter()
                    .all(|&entity| world.get_entity(entity).is_ok()),
                "{mode}"
            );
            assert!(
                scene_entities
                    .iter()
                    .all(|&entity| world.get_entity(entity).is_err()),
                "{mode}"
            );
            assert!(world.get_entity(menu_entity).is_ok());
        }
    }

    #[test]
    fn changing_track_contents_invalidates_thumbnail() {
        let file = std::env::temp_dir().join(format!(
            "reverserally-preview-{}.trk",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::write(&file, b"initial").unwrap();
        let key = fingerprint(&file, &Config::default());
        fs::write(&file, b"different contents").unwrap();
        assert_ne!(key, fingerprint(&file, &Config::default()));
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn closing_or_replacing_modal_ignores_old_errors_and_reuses_cache() {
        let mut state = State::default();
        state.show("a.trk".into(), "A".into(), None, false);
        let a = state.info.as_ref().unwrap().key;
        state.close();
        state.fail(a, "late failure".into());
        assert!(state.info.is_none());
        state.show(
            "b.trk".into(),
            "B".into(),
            Some("Unsupported format".into()),
            false,
        );
        state.fail(a, "late failure".into());
        assert_eq!(state.info.as_ref().unwrap().status, "Unsupported format");
        assert!(!state.info.as_ref().unwrap().requested);
        state.cache.push_back(Cached {
            key: a,
            author: "Author".into(),
            lap_length_meters: 279,
            source_sha256: "source-hash".into(),
            course_sha256: "course-hash".into(),
            records: Records {
                available: true,
                slots: std::array::from_fn(|i| {
                    (i < 2).then(|| LapRecord {
                        driver: "Driver".into(),
                        centiseconds: 960,
                        date: None,
                        car_name: None,
                        car_definition: None,
                        car_mesh: None,
                        colors: None,
                        helmet_color: None,
                    })
                }),
            },
            image: Handle::default(),
        });
        state.show("a.trk".into(), "A".into(), None, false);
        let info = state.info.as_ref().unwrap();
        assert!(info.image.is_some());
        assert!(!info.requested);
        assert_eq!(info.author, "Author");
        assert_eq!(info.lap_length_meters, Some(279));
        assert!(info.records.available);
        assert_eq!(
            info.records.slots[0].as_ref().unwrap().time_text(),
            "0:09.60"
        );
        assert_eq!(info.records.slots[0], info.records.slots[1]);
        assert!(info.records.slots[6].is_none());
        assert!(info.can_reset());
        state.info.as_mut().unwrap().resetting = true;
        assert!(!state.info.as_ref().unwrap().can_reset());
        state.finish_reset(a, Err(anyhow::anyhow!("write failed")));
        let info = state.info.as_ref().unwrap();
        assert!(info.can_reset());
        assert!(info.notice.contains("write failed"));
        assert!(info.image.is_some());
        state.finish_reset(
            a,
            Ok(ResetPayload {
                records: Records {
                    available: true,
                    ..default()
                },
                source_sha256: "reset-hash".into(),
            }),
        );
        assert!(!state.info.as_ref().unwrap().can_reset());
        state.close();
        state.show("a.trk".into(), "A".into(), None, false);
        let info = state.info.as_ref().unwrap();
        assert!(info.image.is_some());
        assert_eq!(info.source_sha256, "reset-hash");
        assert_eq!(info.lap_length_meters, Some(279));
        assert!(info.records.slots.iter().all(Option::is_none));
        state.show("c.trk".into(), "C".into(), None, false);
        assert_eq!(state.info.as_ref().unwrap().records, Records::default());
        assert_eq!(state.info.as_ref().unwrap().lap_length_meters, None);
    }

    #[test]
    fn track_info_reads_the_track_factor_and_never_probes() {
        use crate::track_baseline::{Baseline, Pace};
        use reverserally_engine::{
            ai_skills::{BaselineMode, Mode},
            lap_database, settings,
        };
        let root = std::env::temp_dir().join(reverserally_engine::profiles::new_id());
        fs::create_dir_all(&root).unwrap();
        let assets = std::path::PathBuf::from(env!("GAME_ROOT")).join("assets");
        let (track, pack) = (
            assets.join("tracks/RR/kaward.trk"),
            assets.join("cars/RR/ReverseRally.car"),
        );
        let index = reverserally_engine::assets::car::decode_pack(&fs::read(&pack).unwrap())
            .unwrap()
            .iter()
            .position(|car| car.name.trim() == "Marshal")
            .unwrap();
        let database = root.join(lap_database::FILE_NAME);
        let mut state = State::new(Config {
            root: root.clone(),
            ..default()
        });
        let settle = |state: &mut State| {
            let deadline = Instant::now() + Duration::from_secs(120);
            while state.baseline_job.is_some() {
                assert!(Instant::now() < deadline);
                state.poll_records(None);
                std::thread::sleep(Duration::from_millis(2));
            }
            state.info.as_ref().unwrap().baseline.clone()
        };
        let driver = Some(("player".to_owned(), pack.clone(), index));
        let game = settings::Game::default();
        // Nothing to look up: no worker, and nothing to calibrate.
        for (game, driver, value, detail) in [
            (
                settings::Game {
                    ai_skill_mode: Mode::Fixed,
                    ..game.clone()
                },
                driver.clone(),
                "Fixed",
                "Profile skills",
            ),
            (
                settings::Game {
                    ai_dynamic_baseline_mode: BaselineMode::Manual,
                    ai_dynamic_baseline: 83,
                    ..game.clone()
                },
                driver.clone(),
                "83",
                "Manual",
            ),
            (game.clone(), None, "100", "Auto needs a player profile"),
        ] {
            state.pace = Some(Pace { game, driver });
            state.show(track.clone(), "kaward".into(), None, false);
            assert!(state.baseline_job.is_none());
            let info = state.info.as_ref().unwrap();
            assert_eq!(
                (info.baseline.value.as_str(), info.baseline.detail.as_str()),
                (value, detail)
            );
            assert!(!info.can_recalibrate());
        }
        // Without a roster context the modal shows no baseline at all.
        state.pace = None;
        state.show(track.clone(), "kaward".into(), None, false);
        assert_eq!(state.info.as_ref().unwrap().baseline, Baseline::default());

        state.pace = Some(Pace {
            game: game.clone(),
            driver: driver.clone(),
        });
        state.show(track.clone(), "kaward".into(), None, false);
        let pending = &state.info.as_ref().unwrap().baseline;
        assert_eq!((pending.value.as_str(), pending.adaptive), ("...", true));
        let baseline = settle(&mut state);
        assert_eq!(
            (baseline.value.as_str(), baseline.detail.as_str()),
            ("+0 +/-16", "No history, uncalibrated")
        );
        // Opening Track info only reads: no lap storage, no probe.
        assert!(!database.exists());
        assert!(state.info.as_ref().unwrap().can_recalibrate());

        // A probe stored by a session's load calibrates the course.
        let course =
            reverserally_engine::assets::track::Track::decode(&fs::read(&track).unwrap()).unwrap();
        let car = reverserally_engine::assets::car::decode_pack(&fs::read(&pack).unwrap())
            .unwrap()
            .remove(index);
        reverserally_engine::ai_probe::ensure(
            &database,
            "kaward",
            reverserally_engine::release::stamp(reverserally_engine::session::PHYSICS),
            reverserally_engine::ai_probe::Request {
                track: &course,
                car: &car,
                car_sha256: &reverserally_engine::assets::sha256(&car.definition.raw),
                planning: game.gr2_ai_planning,
                wave_time: game.extended_grid_wave_time.fixed().unwrap_or_default(),
                can_wet: false,
            },
        )
        .unwrap();
        state.show(track.clone(), "kaward".into(), None, false);
        let baseline = settle(&mut state);
        // A probed course shows its factor as lap time in this car.
        assert!(
            baseline.value.starts_with("+0.00 +/-")
                && baseline.value.len() == "+0.00 +/-0.00".len(),
            "{baseline:?}"
        );
        assert_eq!(baseline.detail, "No history, calibrated");
        // The reverse direction is another course.
        state.show(track.clone(), "kaward".into(), None, true);
        assert_eq!(settle(&mut state).detail, "No history, uncalibrated");
        // A result for a closed or replaced modal is dropped.
        state.show(track.clone(), "kaward".into(), None, false);
        state.close();
        assert!(state.info.is_none() && state.baseline_job.is_none());
        let _ = fs::remove_dir_all(root);
    }
}
