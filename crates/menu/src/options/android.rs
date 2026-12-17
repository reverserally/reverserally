//! Touch presentation of the shared editor; no separate preference schema.
use super::*;

/// Desktop camera effects and keybinds are unavailable on touch screens.
pub const TABS: &[usize] = &[0, 1, 2, 3, 4, 5, 6, 7];

pub fn step_asset(editor: &mut Editor, delta: i32) -> Result<()> {
    editor.refresh_assets()?;
    if editor.asset_choices.is_empty() {
        anyhow::bail!("Import a palette or a complete sound pack through Add assets first");
    }
    let field = editor.field();
    let value = editor.value(field);
    let base = editor
        .path
        .as_ref()
        .and_then(|p| p.parent())
        .unwrap_or(std::path::Path::new("."));
    let selected = value.as_str().and_then(|p| {
        settings::relative(std::path::Path::new(p), base)
            .canonicalize()
            .ok()
    });
    let current = selected
        .as_ref()
        .and_then(|p| editor.asset_choices.iter().position(|e| e.path == *p))
        .map_or(0, |i| i + 1);
    let next = (current as i32 + delta).rem_euclid(editor.asset_choices.len() as i32 + 1) as usize;
    editor.choose_asset(next);
    Ok(())
}

pub fn allows_action(editor: &Editor, action: Action) -> bool {
    match action {
        Action::Tab(tab) => TABS.contains(&tab),
        Action::Row(row) | Action::Adjust(row, _) => editor.row_visible(row),
        Action::Close => true,
        Action::Benchmark(_) => super::TABS[editor.tab].0 == "Graphics",
        _ => false,
    }
}

#[derive(Component)]
pub struct Page;
type PaintState = (bool, usize, u32, u32, u32, Vec<usize>);

pub fn paint(
    mut commands: Commands,
    mut editor: ResMut<Editor>,
    window: Single<&Window>,
    scale: Option<Res<UiScale>>,
    old: Query<Entity, With<Page>>,
    mut previous: Local<Option<PaintState>>,
    session: Option<NonSend<reverserally_core::simulation::Simulation>>,
) {
    use reverserally_core::touch_ui::{self as skin, Tone, Ui};
    let scale = scale.map_or(1., |s| s.0);
    let open = editor.open && editor.android_app();
    let visible: Vec<_> = editor.visible_rows();
    let state = (
        open,
        editor.tab,
        window.width().to_bits(),
        window.height().to_bits(),
        scale.to_bits(),
        visible.clone(),
    );
    if previous.as_ref() == Some(&state) {
        return;
    }
    *previous = Some(state);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    if !open {
        return;
    }
    if !visible.contains(&editor.row) {
        editor.row = visible.first().copied().unwrap_or(0);
    }
    let root = commands
        .spawn((
            Page,
            GlobalZIndex(100),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
        ))
        .id();
    let area = crate::menu::touch::usable_rect(&window);
    let canvas = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(area.min.x / scale),
                top: px(area.min.y / scale),
                width: px(area.width() / scale),
                height: px(area.height() / scale),
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    let mut ui = Ui::new(&mut commands, scale);
    let (body, footer) = ui.screen(canvas, "Settings", "", Some(Action::Close));
    let categories = ui.row(body, 4.);
    for &tab in TABS {
        let entity = ui.button(
            categories,
            super::TABS[tab].0,
            Some(Action::Tab(tab)),
            if editor.tab == tab {
                Tone::Selected
            } else {
                Tone::Quiet
            },
        );
        ui.grow(entity);
        let padding = UiRect::axes(ui.p(6.), ui.p(10.));
        ui.commands
            .entity(entity)
            .entry::<Node>()
            .and_modify(move |mut node| node.padding = padding);
    }
    let content = ui.column(body, 10.);
    crate::menu::touch::scroll(ui.commands, content, &format!("settings-{}", editor.tab));
    ui.commands
        .entity(body)
        .remove::<ScrollPosition>()
        .entry::<Node>()
        .and_modify(|mut node| node.overflow = Overflow::clip());
    ui.commands
        .entity(content)
        .insert(ScrollPosition::default())
        .entry::<Node>()
        .and_modify(|mut node| {
            node.flex_grow = 1.;
            node.min_height = px(0);
            node.overflow = Overflow::scroll_y();
        });
    for index in visible {
        let field = editor.fields()[index];
        if field.pointer == "/effects/hud_corner" {
            ui.text(content, "Modern leaderboard", 21., skin::TEXT);
        }
        let card = ui.card(content);
        let row = ui.row(card, 12.);
        let labels = ui.column(row, 3.);
        ui.grow(labels);
        ui.text(labels, field.name, 21., skin::TEXT);
        ui.note(labels, field.help);
        ui.button(row, "-", Some(Action::Adjust(index, -1)), Tone::Secondary);
        let value = value_label(field, &editor.value(field));
        if field.slider_range().is_some() {
            let slider = ui
                .commands
                .spawn((
                    Button,
                    skin::DragControl,
                    Slider(index),
                    RelativeCursorPosition::default(),
                    Node {
                        width: ui.p(160.),
                        height: ui.p(48.),
                        border_radius: BorderRadius::all(ui.p(8.)),
                        overflow: Overflow::clip(),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        flex_shrink: 0.,
                        ..default()
                    },
                    BackgroundColor(skin::RAISED),
                    ChildOf(row),
                ))
                .id();
            ui.commands.spawn((
                SliderFill(index),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(Color::srgb_u8(38, 96, 99)),
                ChildOf(slider),
            ));
            let caption = ui.text(slider, value, 20., skin::TEXT);
            ui.commands.entity(caption).insert(Binding::Value(index));
        } else {
            let button = ui.button(row, "", Some(Action::Adjust(index, 1)), Tone::Secondary);
            let caption = ui.text(button, value, 20., skin::TEXT);
            ui.commands.entity(caption).insert(Binding::Value(index));
        }
        ui.button(row, "+", Some(Action::Adjust(index, 1)), Tone::Secondary);
    }
    // As on desktop, from the menus only: it starts its own race.
    if super::TABS[editor.tab].0 == "Graphics" && session.is_none() {
        let card = ui.card(content);
        let row = ui.row(card, 12.);
        let labels = ui.column(row, 3.);
        ui.grow(labels);
        ui.text(labels, "Benchmark", 21., skin::TEXT);
        ui.note(
            labels,
            "Races the selected track with AI in the first driver's car and reports frame times.",
        );
        for cars in [6, 24] {
            let label = format!("{cars} AI");
            ui.button(row, &label, Some(Action::Benchmark(cars)), Tone::Secondary);
        }
    }
    let status = ui.text(footer, &editor.status, 16., skin::MUTED);
    ui.grow(status);
    ui.commands.entity(status).insert(Binding::Status);
    ui.button(footer, "Done", Some(Action::Close), Tone::Primary);
}

#[cfg(all(test, feature = "android-spike"))]
mod tests {
    use super::*;
    use bevy::input::touch::{TouchInput, TouchPhase, touch_screen_input_system};

    fn editor() -> (reverserally_core::android::tests::Fixture, Editor) {
        let fixture = reverserally_core::android::tests::Fixture::new();
        let args = reverserally_core::android::app_configuration(fixture.0.clone()).unwrap();
        let mut editor = Editor::new(&args).unwrap();
        editor.show();
        (fixture, editor)
    }

    fn press(app: &mut App, action: Action) {
        let entity = app
            .world_mut()
            .spawn((action, Interaction::Pressed, BackgroundColor(INK)))
            .id();
        app.update();
        app.world_mut().despawn(entity);
    }

    #[test]
    fn imported_palette_and_sound_pack_choices_save_reopen_and_stay_private() {
        let (fixture, mut editor) = editor();
        for (tab, pointer) in [(1, "/graphics/palette"), (3, "/sound/pack")] {
            editor.tab = tab;
            editor.row = editor
                .fields()
                .iter()
                .position(|f| f.pointer == pointer)
                .unwrap();
            editor.adjust(1);
            assert!(!editor.asset_picker_open);
            assert!(editor.pending.contains(pointer));
            editor.save();
            editor.wait_for_save();
            assert!(editor.pending.is_empty(), "{}", editor.status);
        }
        let args = reverserally_core::android::app_configuration(fixture.0.clone()).unwrap();
        assert!(
            args.palette
                .as_ref()
                .unwrap()
                .starts_with(fixture.0.join("assets/palettes").canonicalize().unwrap())
        );
        assert!(
            args.sounds_dir
                .starts_with(fixture.0.join("assets/sounds").canonicalize().unwrap())
        );
        assert!(args.additional_sounds_dirs.is_empty());
        let outside = fixture.0.join("outside.pal");
        std::fs::copy(args.palette.as_ref().unwrap(), &outside).unwrap();
        let saved = std::fs::read(editor.path.as_ref().unwrap()).unwrap();
        assert!(
            editor
                .set_value("/graphics/palette", json!(outside))
                .is_err()
        );
        let incomplete = fixture.0.join("assets/sounds/Incomplete");
        std::fs::create_dir(&incomplete).unwrap();
        assert!(editor.set_value("/sound/pack", json!(incomplete)).is_err());
        assert_eq!(std::fs::read(editor.path.as_ref().unwrap()).unwrap(), saved);
    }

    #[test]
    fn mobile_settings_guard_dispatch_and_preserve_private_offline_policy_on_save() {
        let (fixture, mut editor) = editor();
        let path = editor.path.clone().unwrap();
        // Supported offline preferences survive edits to unrelated settings.
        settings::save_fields(
            &path,
            &[
                ("/game/rewind", json!(true)),
                ("/replay/auto_save", json!(true)),
            ],
        )
        .unwrap();
        editor.show();
        let before = std::fs::read(&path).unwrap();
        for (pointer, value) in [
            ("/window/mode", json!("fullscreen")),
            ("/graphics/terrain_reconstruction", json!(true)),
            ("/assets/root", json!("elsewhere")),
        ] {
            assert!(editor.set_value(pointer, value).is_err());
        }
        assert!(editor.pending.is_empty());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let mut app = App::new();
        app.insert_resource(editor)
            .add_systems(Update, super::super::buttons);
        app.world_mut().spawn(Window {
            focused: true,
            ..default()
        });
        for action in [Action::Tab(8), Action::Edit(0)] {
            press(&mut app, action);
        }
        assert_eq!(app.world().resource::<Editor>().tab, TABS[0]);
        assert!(app.world().resource::<Editor>().pending.is_empty());
        // Benchmarks start from the Graphics page, as on desktop.
        press(&mut app, Action::Tab(3));
        press(&mut app, Action::Benchmark(24));
        assert!(app.world().resource::<Editor>().benchmark_request.is_none());
        press(&mut app, Action::Tab(0));
        press(&mut app, Action::Benchmark(24));
        assert_eq!(
            app.world_mut()
                .resource_mut::<Editor>()
                .benchmark_request
                .take(),
            Some(24)
        );
        press(&mut app, Action::Tab(3));
        let volume = app
            .world()
            .resource::<Editor>()
            .fields()
            .iter()
            .position(|f| f.pointer == "/sound/volume")
            .unwrap();
        press(&mut app, Action::Adjust(volume, -1));
        let draft = app.world().resource::<Editor>().draft.sound.volume;
        app.world_mut().resource_mut::<Editor>().save();
        app.world_mut().resource_mut::<Editor>().wait_for_save();
        let editor = app.world().resource::<Editor>();
        assert!(editor.pending.is_empty());
        let effective = editor.effective.as_ref().unwrap();
        assert!(effective.android_app);
        assert_eq!(effective.sound_volume, draft);
        assert_eq!(effective.data_dir.as_ref(), Some(&fixture.0));
        assert_eq!(
            effective.asset_root.as_ref(),
            Some(&fixture.0.join("assets"))
        );
        assert_eq!(effective.data_location_file, None);
        assert!(effective.preferences.game.rewind && effective.preferences.replay.auto_save);
        assert!(!editor.remembers_window());
        let saved = settings::read(&path).unwrap();
        assert!(saved.game.rewind && saved.replay.auto_save);
        assert_eq!(saved.sound.volume, draft);
        let args = reverserally_core::android::app_configuration(fixture.0.clone()).unwrap();
        assert_eq!(args.sound_volume, draft);
        assert!(args.preferences.game.rewind && args.preferences.replay.auto_save);
        press(&mut app, Action::Adjust(volume, -1));
        press(&mut app, Action::Close);
        app.world_mut().resource_mut::<Editor>().wait_for_save();
        assert!(!app.world().resource::<Editor>().open);
        assert_eq!(settings::read(&path).unwrap().sound.volume, draft - 1);
    }

    #[test]
    fn gr1_terrain_saves_and_reaches_the_next_session() {
        let (fixture, mut editor) = editor();
        editor
            .set_value("/graphics/terrain_filter", json!("textured"))
            .unwrap();
        editor.save();
        editor.wait_for_save();
        assert!(editor.pending.is_empty(), "{}", editor.status);
        let args = reverserally_core::android::app_configuration(fixture.0.clone()).unwrap();
        assert_eq!(
            args.terrain_filter,
            reverserally_core::graphics::TerrainFilter::Textured
        );
        assert!(!args.terrain_reconstruction);
    }

    #[test]
    fn touch_slider_keeps_its_entity_and_stops_after_focus_loss() {
        let (_fixture, mut editor) = editor();
        editor.tab = 3;
        editor.row = 1;
        let mut app = App::new();
        app.insert_resource(editor)
            .insert_resource(UiScale(0.5))
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Touches>()
            .add_message::<TouchInput>()
            .add_message::<bevy::window::AppLifecycle>()
            .add_systems(PreUpdate, touch_screen_input_system)
            .add_systems(Update, super::super::sliders)
            .add_systems(PostUpdate, (paint, super::super::refresh).chain());
        let window = app
            .world_mut()
            .spawn(Window {
                focused: true,
                resolution: (873, 393).into(),
                ..default()
            })
            .id();
        app.update();
        let slider = app
            .world_mut()
            .query::<(Entity, &Slider)>()
            .iter(app.world())
            .find_map(|(entity, slider)| (slider.0 == 1).then_some(entity))
            .unwrap();
        *app.world_mut()
            .get_mut::<RelativeCursorPosition>(slider)
            .unwrap() = RelativeCursorPosition {
            cursor_over: true,
            normalized: Some(Vec2::new(0.25, 0.)),
        };
        *app.world_mut().get_mut::<Interaction>(slider).unwrap() = Interaction::Pressed;
        let touch = |app: &mut App, phase| {
            app.world_mut().write_message(TouchInput {
                phase,
                position: Vec2::new(500., 150.),
                window,
                force: None,
                id: 7,
            });
            app.update();
        };
        touch(&mut app, TouchPhase::Started);
        assert_eq!(app.world().resource::<Editor>().draft.sound.volume, 75);
        assert!(
            app.world().get_entity(slider).is_ok(),
            "editing must not replace a held slider"
        );
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        touch(&mut app, TouchPhase::Moved);
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        app.world_mut()
            .get_mut::<RelativeCursorPosition>(slider)
            .unwrap()
            .normalized = Some(Vec2::new(-0.25, 0.));
        touch(&mut app, TouchPhase::Moved);
        assert_eq!(app.world().resource::<Editor>().draft.sound.volume, 75);
        touch(&mut app, TouchPhase::Ended);
        touch(&mut app, TouchPhase::Started);
        assert_eq!(app.world().resource::<Editor>().draft.sound.volume, 25);
        app.world_mut()
            .write_message(bevy::window::AppLifecycle::Suspended);
        app.update();
        app.world_mut()
            .get_mut::<RelativeCursorPosition>(slider)
            .unwrap()
            .normalized = Some(Vec2::ZERO);
        touch(&mut app, TouchPhase::Moved);
        assert_eq!(app.world().resource::<Editor>().draft.sound.volume, 25);
        // Counter-scaled controls retain at least 48 logical pixels.
        for (node, _, _) in app
            .world_mut()
            .query::<(&Node, &Button, &Interaction)>()
            .iter(app.world())
        {
            assert!(
                matches!(node.height, Val::Px(height) if height * 0.5 >= 48.)
                    || matches!(node.min_height, Val::Px(height) if height * 0.5 >= 48.)
            );
        }
    }
}
