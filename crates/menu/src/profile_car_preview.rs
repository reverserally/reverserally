//! Read-only model loading for profile drafts and the car selector. No native session is created.
use super::*;
use reverserally_core::graphics::WheelOverride;
use reverserally_engine::assets::{car, records::read_bounded, visual};
use reverserally_engine::settings::CarStyleChoice;
use std::path::Path;
use std::thread::{self, JoinHandle};

#[derive(Clone, PartialEq, Eq)]
struct Key {
    path: PathBuf,
    index: u32,
    palette: Option<PathBuf>,
    data_directory: Option<PathBuf>,
    hd_options: CarStyleChoice,
}
pub struct Source {
    pub car: car::Car,
    pub palette: visual::Palette,
}
pub fn load_embedded_preview(
    definition: &[u8],
    track: &std::path::Path,
    palette: Option<&std::path::Path>,
    data_directory: Option<&std::path::Path>,
) -> Result<Image> {
    load_painted_embedded_preview(
        definition,
        track,
        palette,
        data_directory,
        visual::Livery {
            primary: reverserally_engine::profiles::default_primary(),
            secondary: reverserally_engine::profiles::default_secondary(),
            helmet: None,
        },
    )
}

pub fn load_record_preview(
    record: &reverserally_core::preview::LapRecord,
    track: &std::path::Path,
    palette: Option<&std::path::Path>,
    data_directory: Option<&std::path::Path>,
) -> Result<Image> {
    if let Some(definition) = record.car_definition.as_deref() {
        let Some(livery) = record_livery(record) else {
            return load_embedded_preview(definition, track, palette, data_directory);
        };
        return load_painted_embedded_preview(definition, track, palette, data_directory, livery);
    }
    let palette = visual::Palette::load_in_directory(
        palette.and_then(|p| p.to_str()),
        &[track],
        data_directory,
    )?;
    reverserally_core::car::Asset::record_mesh_preview(record, palette)
}

fn load_painted_embedded_preview(
    definition: &[u8],
    track: &std::path::Path,
    palette: Option<&std::path::Path>,
    data_directory: Option<&std::path::Path>,
    livery: visual::Livery,
) -> Result<Image> {
    let palette = visual::Palette::load_in_directory(
        palette.and_then(|p| p.to_str()),
        &[track],
        data_directory,
    )?;
    let player = reverserally_engine::session::Driver {
        definition: definition.to_vec(),
        car_index: 0,
        primary_color: Some(livery.primary),
        secondary_color: Some(livery.secondary),
        helmet_color: livery.helmet,
        ..Default::default()
    };
    let asset =
        reverserally_core::car::Asset::from(visual::car(&player, &palette, "record-preview")?);
    asset.validate_ghost()?;
    Ok(asset.preview_image())
}
/// A record's paint, when it kept one.
fn record_livery(record: &reverserally_core::preview::LapRecord) -> Option<visual::Livery> {
    record.colors.map(|[primary, secondary]| visual::Livery {
        primary,
        secondary,
        helmet: record.helmet_color,
    })
}

impl Source {
    fn load(
        path: &Path,
        index: u32,
        palette: Option<&Path>,
        data_directory: Option<&Path>,
    ) -> Result<Self> {
        let pack = car::decode_pack(&read_bounded(path, 16 * 1024 * 1024)?)?;
        let car = pack
            .get(index as usize)
            .context("Selected car is no longer in this pack")?
            .clone();
        car.validate_visual()?;
        let palette = visual::Palette::load_in_directory(
            palette.and_then(Path::to_str),
            &[path],
            data_directory,
        )?;
        Ok(Self { car, palette })
    }
    pub fn image(
        &self,
        index: u32,
        colors: visual::Livery,
        choice: CarStyleChoice,
    ) -> Result<Image> {
        let mut asset = self.asset(index, colors)?;
        asset.apply_choice(choice);
        Ok(asset.preview_image())
    }
    fn notice(&self, (hd_cars, wheels_override, hd_head, _): CarStyleChoice) -> String {
        let mut notice = if let Some(warning) = &self.car.hd_warning {
            format!("Using legacy model. {warning}")
        } else if let Some(model) = self.car.hd.as_ref().filter(|_| hd_cars) {
            let wheels = wheels_override.resolve(model.effective_wheel_style(true));
            let head = model.effective_head_style(hd_head);
            use reverserally_engine::assets::car_hd::{HeadStyle, WheelStyle};
            format!(
                "HD model: {} triangles\nWheels: {} | Head: {}",
                model
                    .parts
                    .iter()
                    .filter(|p| p.enabled(wheels == WheelStyle::Custom, head == HeadStyle::Custom))
                    .count(),
                match wheels {
                    WheelStyle::Custom => "Custom",
                    WheelStyle::Cylinder => "Cylinder",
                    WheelStyle::Sphere => "Sphere",
                },
                if head == HeadStyle::Custom {
                    "Custom"
                } else {
                    "Sphere"
                }
            )
        } else {
            String::new()
        };
        if (!hd_cars || self.car.hd.is_none()) && wheels_override != WheelOverride::Off {
            if !notice.is_empty() {
                notice.push('\n');
            }
            format!(
                "{notice}Wheels: {}",
                if wheels_override == WheelOverride::Cylinder {
                    "Cylinder"
                } else {
                    "Sphere"
                }
            )
        } else {
            notice
        }
    }
    fn asset(&self, index: u32, colors: visual::Livery) -> Result<reverserally_core::car::Asset> {
        reverserally_core::car::Asset::from_definition(&self.car, &self.palette, index, colors)
    }
}

#[derive(Resource, Default)]
pub struct State {
    key: Option<Key>,
    job: Option<(Key, JoinHandle<Result<Source>>)>,
    source: Option<Source>,
    error: String,
    colors: Option<visual::Livery>,
    image: Option<Handle<Image>>,
    overview: Overview,
    roster: RosterPreviews,
}

#[derive(Clone, PartialEq, Eq)]
struct RosterCar {
    profile: usize,
    path: PathBuf,
    index: u32,
    colors: visual::Livery,
}

#[derive(Clone, PartialEq, Eq)]
struct RosterRequest {
    revision: u64,
    palette: Option<PathBuf>,
    data_directory: Option<PathBuf>,
    cars: Vec<RosterCar>,
}

type RosterImages = Vec<(usize, Image)>;

#[derive(Default)]
struct RosterPreviews {
    request: Option<RosterRequest>,
    job: Option<(
        RosterRequest,
        reverserally_core::loading::Task<RosterImages>,
    )>,
    settled: bool,
}

impl RosterPreviews {
    fn tick(&mut self, menu: &mut Menu, images: &mut Assets<Image>) {
        // Touch setup lists the roster on its own Drivers tab.
        let shown = if menu.android_app() {
            menu.screen == setup::Screen::Race
                && menu.setup_component == setup::ComponentFocus::Drivers
        } else {
            setup::integrated(menu) && menu.setup_component.tab() == setup::RaceTab::CarsTracks
        };
        let request = shown
            .then(|| RosterRequest {
                revision: menu.catalog_revision,
                palette: menu.preview_palette(),
                data_directory: menu.preferences.as_ref().and_then(|a| a.data_dir.clone()),
                cars: menu
                    .roster
                    .iter()
                    .skip(menu.roster_page() * ROSTER_ROWS)
                    .take(ROSTER_ROWS)
                    .filter_map(|&profile| {
                        let driver = menu.drivers.get(profile)?;
                        menu.catalog.cars.iter().find(|car| {
                            car.error.is_none()
                                && car.path == driver.car
                                && car.index == driver.car_index
                        })?;
                        Some(RosterCar {
                            profile,
                            path: driver.car.clone(),
                            index: driver.car_index,
                            colors: visual::Livery::of(driver),
                        })
                    })
                    .collect(),
            })
            .filter(|request| !request.cars.is_empty());
        if self.request != request {
            self.request = request;
            self.settled = false;
            if !menu.roster_car_images.is_empty() {
                menu.roster_car_images.clear();
                menu.dirty = true;
            }
        }
        if let Some((loaded, task)) = &self.job
            && let Some(result) = task.poll()
        {
            if Some(loaded) == self.request.as_ref() {
                self.settled = true;
                if let Ok(previews) = result {
                    menu.roster_car_images = previews
                        .into_iter()
                        .map(|(profile, image)| (profile, images.add(image)))
                        .collect();
                    menu.dirty = true;
                }
            }
            self.job = None;
        }
        if !self.settled
            && self.job.is_none()
            && let Some(request) = &self.request
        {
            let load = request.clone();
            let task = reverserally_core::loading::Task::spawn(move || {
                Ok(load
                    .cars
                    .into_iter()
                    .filter_map(|car| {
                        let asset = Source::load(
                            &car.path,
                            car.index,
                            load.palette.as_deref(),
                            load.data_directory.as_deref(),
                        )
                        .and_then(|source| source.asset(car.index, car.colors));
                        match asset {
                            Ok(asset) => {
                                Some((car.profile, asset.hud_icon_sized([60, 48]).image()))
                            }
                            Err(error) => {
                                eprintln!(
                                    "No roster car icon from {}: {error:#}",
                                    car.path.display()
                                );
                                None
                            }
                        }
                    })
                    .collect())
            });
            self.settled = task.is_err();
            self.job = task.ok().map(|task| (request.clone(), task));
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
struct OverviewKey {
    path: PathBuf,
    palette: Option<PathBuf>,
    data_directory: Option<PathBuf>,
    colors: visual::Livery,
}

type OverviewImages = Vec<(u32, Result<Image>)>;
#[derive(Default)]
struct Overview {
    key: Option<OverviewKey>,
    job: Option<(OverviewKey, JoinHandle<Result<OverviewImages>>)>,
    images: Vec<Handle<Image>>,
    ready: bool,
}

impl Overview {
    fn tick(&mut self, menu: &mut Menu, images: &mut Assets<Image>) {
        let request = if menu.modals.car_dropdown
            && !menu.modals.car_tier
            && menu.modals.profile_editor.is_none()
        {
            menu.car_files().get(menu.modals.car_file).and_then(|i| {
                menu.car_picker_driver().map(|driver| OverviewKey {
                    path: menu.picker_cars()[*i].path.clone(),
                    palette: menu.preview_palette(),
                    data_directory: menu.preferences.as_ref().and_then(|a| a.data_dir.clone()),
                    colors: visual::Livery::of(driver),
                })
            })
        } else {
            None
        };
        // Keep the current pack's thumbnails while visiting its car tier.
        if request.is_none() && menu.modals.car_dropdown && menu.modals.car_tier {
            return;
        }
        if self.key != request {
            self.key = request.clone();
            self.ready = false;
            for image in self.images.drain(..) {
                images.remove(image.id());
            }
            menu.modals.car_file_images.clear();
            menu.modals.car_file_notice = if request.is_some() {
                "Loading car previews…".into()
            } else {
                String::new()
            };
            menu.dirty = true;
        }
        let Some(key) = request else {
            return;
        };
        if self.job.as_ref().is_some_and(|(_, job)| job.is_finished()) {
            let (loaded, job) = self.job.take().unwrap();
            if loaded == key {
                self.ready = true;
                menu.modals.car_file_notice.clear();
                match job
                    .join()
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("Car preview worker stopped")))
                {
                    Ok(previews) => {
                        for (index, result) in previews {
                            let handle = match result {
                                Ok(image) => {
                                    let handle = images.add(image);
                                    self.images.push(handle.clone());
                                    Some(handle)
                                }
                                Err(_) => {
                                    menu.modals.car_file_notice =
                                        "Some previews unavailable.".into();
                                    None
                                }
                            };
                            menu.modals.car_file_images.push((index, handle));
                        }
                    }
                    Err(error) => {
                        menu.modals.car_file_notice = format!("Preview unavailable: {error:#}")
                    }
                }
                menu.dirty = true;
            }
        }
        if !self.ready && self.job.is_none() {
            let load = key.clone();
            self.job = Some((
                key,
                thread::spawn(move || {
                    let pack = car::decode_pack(&read_bounded(&load.path, 16 * 1024 * 1024)?)?;
                    let palette = visual::Palette::load_in_directory(
                        load.palette.as_ref().and_then(|p| p.to_str()),
                        &[&load.path],
                        load.data_directory.as_deref(),
                    )?;
                    Ok(pack
                        .into_iter()
                        .enumerate()
                        .map(|(index, car)| {
                            let source = Source {
                                car,
                                palette: palette.clone(),
                            };
                            let image = source.car.validate_visual().and_then(|_| {
                                source
                                    .asset(index as u32, load.colors)
                                    .map(|asset| asset.hud_icon().image())
                            });
                            (index as u32, image)
                        })
                        .collect())
                }),
            ));
        }
    }
}

pub fn tick(
    mut menu: ResMut<Menu>,
    mut state: ResMut<State>,
    images: Option<ResMut<Assets<Image>>>,
) {
    let Some(mut images) = images else { return };
    state.roster.tick(&mut menu, &mut images);
    state.overview.tick(&mut menu, &mut images);
    let palette = menu.preview_palette();
    let data_directory = menu.preferences.as_ref().and_then(|a| a.data_dir.clone());
    // The shown car's saved look wins over the graphics options.
    let defaults = menu.car_style_defaults();
    let styled =
        |car: &std::path::Path, index: u32| menu.car_setups.style(car, index).resolve(defaults);
    let request = if let Some(editor) = menu.modals.profile_editor.as_ref().filter(|e| !e.deleting)
    {
        Some((
            Key {
                path: editor.draft.car.clone(),
                index: editor.draft.car_index,
                palette,
                data_directory,
                hd_options: styled(&editor.draft.car, editor.draft.car_index),
            },
            visual::Livery::of(&editor.draft),
        ))
    } else if let Some(picker) = &menu.modals.driver_picker {
        picker
            .profile
            .and_then(|i| menu.drivers.get(i))
            .map(|driver| {
                (
                    Key {
                        path: driver.car.clone(),
                        index: driver.car_index,
                        palette,
                        data_directory,
                        hd_options: styled(&driver.car, driver.car_index),
                    },
                    visual::Livery::of(driver),
                )
            })
    } else if menu.modals.car_dropdown && menu.modals.car_tier {
        menu.car_picker_driver()
            .zip(menu.car.and_then(|i| menu.picker_cars().get(i)))
            .map(|(driver, car)| {
                (
                    Key {
                        path: car.path.clone(),
                        index: car.index,
                        palette,
                        data_directory,
                        hd_options: if menu.car_options_available() {
                            styled(&car.path, car.index)
                        } else {
                            defaults
                        },
                    },
                    visual::Livery::of(driver),
                )
            })
    } else {
        None
    };
    let Some((key, colors)) = request else {
        state.key = None;
        state.source = None;
        state.colors = None;
        let notice = if menu.modals.car_dropdown {
            "No cars available."
        } else {
            ""
        };
        if menu.modals.car_preview_image.is_some() || menu.modals.car_preview_notice != notice {
            menu.modals.car_preview_image = None;
            menu.modals.car_preview_notice = notice.into();
            menu.dirty = true;
        }
        return;
    };
    if state.key.as_ref() != Some(&key) {
        state.key = Some(key.clone());
        state.source = None;
        state.error.clear();
        state.colors = None;
    }
    if state.job.as_ref().is_some_and(|(_, j)| j.is_finished()) {
        let (loaded, job) = state.job.take().unwrap();
        if loaded == key {
            match job
                .join()
                .unwrap_or_else(|_| Err(anyhow::anyhow!("Car preview worker stopped")))
            {
                Ok(source) => state.source = Some(source),
                Err(e) => state.error = format!("Preview unavailable: {e:#}"),
            }
        }
    }
    if state.source.is_none() && state.job.is_none() && state.error.is_empty() {
        if key.path.as_os_str().is_empty() {
            state.error = "Choose a car to preview.".into();
        } else {
            let load = key.clone();
            state.job = Some((
                key.clone(),
                thread::spawn(move || {
                    Source::load(
                        &load.path,
                        load.index,
                        load.palette.as_deref(),
                        load.data_directory.as_deref(),
                    )
                }),
            ));
        }
    }
    if let Some(source) = &state.source
        && state.colors != Some(colors)
    {
        match source.image(key.index, colors, key.hd_options) {
            Ok(image) => {
                if let Some(handle) = &state.image
                    && let Some(mut existing) = images.get_mut(handle)
                {
                    *existing = image;
                } else {
                    state.image = Some(images.add(image));
                }
                state.colors = Some(colors);
            }
            Err(e) => state.error = format!("Preview unavailable: {e:#}"),
        }
    }
    let image = state.colors.and_then(|_| state.image.clone());
    let notice = if state.source.is_none() && state.error.is_empty() {
        "Loading car…".into()
    } else if state.error.is_empty() {
        state
            .source
            .as_ref()
            .map(|s| s.notice(key.hd_options))
            .unwrap_or_default()
    } else {
        state.error.clone()
    };
    if let Some(editor) = menu.modals.profile_editor.as_mut().filter(|e| !e.deleting) {
        if editor.preview_image != image || editor.preview_notice != notice {
            editor.preview_image = image;
            editor.preview_notice = notice;
            menu.dirty = true;
        }
    } else if menu.modals.car_preview_image != image || menu.modals.car_preview_notice != notice {
        menu.modals.car_preview_image = image;
        menu.modals.car_preview_notice = notice;
        menu.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverserally_engine::assets::car_hd::{Model, Paint};

    #[test]
    fn hd_preview_reports_enabled_disabled_missing_and_invalid_models() {
        let mut source = Source {
            car: car::decode_pack(
                &std::fs::read(
                    std::path::PathBuf::from(env!("GAME_ROOT"))
                        .join("assets/cars/RR/Aeon Cars.car"),
                )
                .unwrap(),
            )
            .unwrap()
            .remove(0),
            palette: visual::Palette {
                source: "test".into(),
                sha256: String::new(),
                colors: vec![[128; 3]; 256],
            },
        };
        let colors = visual::Livery::from([[255, 0, 0], [0, 255, 0]]);
        let legacy = source
            .image(0, colors, (true, WheelOverride::Off, true, true))
            .unwrap()
            .data;
        assert!(
            source
                .notice((true, WheelOverride::Off, true, true))
                .is_empty()
        );
        source.car.hd = Some(Model {
            texture: None,
            texcoords: vec![],
            textured: Default::default(),
            vertices: vec![[-1., 0., -1.], [1., 0., -1.], [0., 0., 1.]],
            normals: vec![[0., 1., 0.]; 3],
            indices: vec![0, 1, 2],
            paints: vec![Paint::Linear([0., 1., 0.])],
            parts: vec![reverserally_engine::assets::car_hd::Part::Body],
            lights: Default::default(),
            wheel_style: reverserally_engine::assets::car_hd::WheelStyle::Sphere,
            head_style: reverserally_engine::assets::car_hd::HeadStyle::Sphere,
            wheel_radius: None,
            wheel_width: None,
            wheel_rim: None,
        });
        assert_eq!(
            source.notice((true, WheelOverride::Off, true, true)),
            "HD model: 1 triangles\nWheels: Sphere | Head: Sphere"
        );
        assert_ne!(
            source
                .image(0, colors, (true, WheelOverride::Off, true, true))
                .unwrap()
                .data,
            legacy
        );
        assert_eq!(
            source
                .image(0, colors, (false, WheelOverride::Off, false, true))
                .unwrap()
                .data,
            legacy
        );
        assert!(
            source
                .notice((false, WheelOverride::Off, false, true))
                .is_empty()
        );
        source.car.hd = None;
        source.car.hd_warning = Some("HD payload checksum mismatch".into());
        assert!(
            source
                .notice((true, WheelOverride::Off, true, true))
                .contains("Using legacy model. HD payload checksum mismatch")
        );
        assert_eq!(
            source
                .image(0, colors, (true, WheelOverride::Off, true, true))
                .unwrap()
                .data,
            legacy
        );
    }
}
