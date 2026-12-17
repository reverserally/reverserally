//! Desktop folder actions only change the pending text. Apply owns the setting.
use super::*;
use bevy::{ecs::system::NonSendMarker, window::PrimaryWindow};
use reverserally_core::file_dialog::{FileDialog, Kind as DialogKind};
use std::path::Path;

#[derive(Resource)]
pub(super) struct Picker(FileDialog<&'static str>);

fn interactive(editor: &Editor) -> bool {
    !editor.android_app()
        && editor
            .effective
            .as_ref()
            .is_some_and(|args| !args.automated())
}

fn path_field(field: Field) -> Option<Field> {
    if field.pointer == DATA_MODE.pointer {
        Some(CUSTOM_DATA_FOLDER)
    } else {
        matches!(field.kind, Kind::Path).then_some(field)
    }
}

fn resolve(editor: &Editor, field: Field, path: &Path) -> Result<PathBuf> {
    let path = if field.pointer == CUSTOM_DATA_FOLDER.pointer {
        settings::relative(path, &paths::executable_directory()?)
    } else {
        let base = editor
            .path
            .as_deref()
            .and_then(Path::parent)
            .unwrap_or(Path::new("."));
        settings::relative(path, base)
    };
    Ok(std::path::absolute(path)?)
}

fn folder(editor: &Editor, field: Field) -> Result<PathBuf> {
    let args = editor.effective.as_ref().context("No active settings")?;
    match field.pointer {
        "/data/mode" => args.data_dir.clone().context("No active data folder"),
        "/data/custom_path" => resolve(
            editor,
            field,
            editor
                .draft
                .data
                .custom_path
                .as_deref()
                .context("No custom data folder")?,
        ),
        "/assets/root" => match editor.draft.assets.root.as_deref() {
            Some(path) => resolve(editor, field, path),
            None => Ok(std::path::absolute(
                args.asset_root
                    .as_deref()
                    .context("No active assets folder")?,
            )?),
        },
        _ => anyhow::bail!("Select a folder first"),
    }
}

pub(super) fn open(editor: &mut Editor, row: usize) {
    if !interactive(editor) || !editor.row_visible(row) {
        return;
    }
    editor.row = row;
    let result = folder(editor, editor.field()).and_then(|path| {
        ensure!(path.is_dir(), "Folder not found: {}", path.display());
        #[cfg(windows)]
        let program = "explorer.exe";
        #[cfg(target_os = "macos")]
        let program = "open";
        #[cfg(not(any(windows, target_os = "macos")))]
        let program = "xdg-open";
        // Pass a directory as one argument, never as shell input.
        let mut child = std::process::Command::new(program)
            .arg(&path)
            .spawn()
            .with_context(|| format!("Open {}", path.display()))?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    });
    editor.status = result
        .err()
        .map_or_else(String::new, |error| format!("{error:#}"));
}

pub(super) fn browse(commands: &mut Commands, editor: &Editor) {
    if !interactive(editor) {
        return;
    }
    let Some(edit) = editor
        .edit
        .as_ref()
        .filter(|edit| matches!(edit.field.kind, Kind::Path))
    else {
        return;
    };
    let field = edit.field;
    let text = edit.text.trim().to_owned();
    let mut dialog = rfd::AsyncFileDialog::new().set_title(field.name);
    let start = if text.is_empty() {
        folder(editor, editor.field())
    } else {
        resolve(editor, field, Path::new(&text))
    };
    if let Ok(path) = start
        && path.is_dir()
    {
        dialog = dialog.set_directory(path);
    }
    let mut picker = Picker(FileDialog::Idle);
    picker.0.request(field.pointer, DialogKind::Folder, dialog);
    commands.insert_resource(picker);
}

pub(super) fn poll(
    mut commands: Commands,
    mut picker: ResMut<Picker>,
    mut editor: ResMut<Editor>,
    window: Single<Entity, With<PrimaryWindow>>,
    _main_thread: NonSendMarker,
) {
    if let Some((pointer, path)) = picker.0.poll(*window)
        && editor.open
        && editor
            .edit
            .as_ref()
            .is_some_and(|edit| edit.field.pointer == pointer)
    {
        set_path(
            &mut editor,
            path.to_str()
                .context("Folder name cannot be stored as text"),
        );
        editor.revision += 1;
    }
    if !picker.0.busy() {
        commands.remove_resource::<Picker>();
    }
}

fn set_path(editor: &mut Editor, path: Result<&str>) {
    let Some(edit) = editor
        .edit
        .as_mut()
        .filter(|edit| matches!(edit.field.kind, Kind::Path))
    else {
        return;
    };
    let result = path.and_then(|path| {
        ensure!(
            !path.is_empty() && !path.chars().any(char::is_control),
            "Choose a single folder path"
        );
        ensure!(path.len() <= MAX_EDIT_BYTES, "Folder path is too long");
        edit.text = path.to_owned();
        edit.select_all = false;
        Ok(())
    });
    editor.status = result
        .err()
        .map_or_else(String::new, |error| format!("{error:#}"));
}

pub(super) fn paste(editor: &mut Editor) -> bool {
    paste_from(editor, reverserally_core::clipboard::get_text)
}

fn paste_from(editor: &mut Editor, read: impl FnOnce() -> Result<String>) -> bool {
    if !interactive(editor) {
        return false;
    }
    // A keyboard paste can start directly on the selected folder row.
    if let Some(edit) = &editor.edit {
        if !matches!(edit.field.kind, Kind::Path) {
            return false;
        }
    } else if let Some(field) = path_field(editor.field()) {
        editor.begin_text_edit(field);
    } else {
        return false;
    }
    let text = read();
    set_path(
        editor,
        text.as_deref()
            .map_err(|_| anyhow::anyhow!("Copy a folder path first"))
            .map(unquote),
    );
    true
}

fn unquote(text: &str) -> &str {
    // Explorer's Copy as path includes double quotes, even for one folder.
    let text = text.trim();
    text.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(text)
}

pub(super) fn paste_shortcut(editor: &mut Editor, keys: &ButtonInput<KeyCode>) -> bool {
    let modifier = if cfg!(target_os = "macos") {
        [KeyCode::SuperLeft, KeyCode::SuperRight]
    } else {
        [KeyCode::ControlLeft, KeyCode::ControlRight]
    };
    keys.any_pressed(modifier) && keys.just_pressed(KeyCode::KeyV) && paste(editor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn editor(pointer: &str) -> Editor {
        let mut args = Args::parse_from(["game"]);
        args.data_dir = Some(std::env::temp_dir().join("active data"));
        args.asset_root = Some(std::env::temp_dir().join("active assets"));
        let mut editor = Editor {
            open: true,
            effective: Some(args),
            path: Some(std::env::temp_dir().join("settings/settings.json")),
            ..default()
        };
        qa_select(&mut editor, pointer);
        editor
    }

    #[test]
    fn paste_replaces_one_path_and_rejects_bad_input_without_losing_text() {
        let mut editor = editor("/assets/root");
        let path = r"C:\Rally cars\Jyväskylä";
        let text = format!("\"{path}\"\r\n");
        assert!(paste_from(&mut editor, || Ok(text)));
        assert_eq!(editor.edit.as_ref().unwrap().text, path);
        assert!(editor.pending.is_empty());
        for invalid in ["", "one\ntwo", "bad\0path", &"x".repeat(MAX_EDIT_BYTES + 1)] {
            paste_from(&mut editor, || Ok(invalid.into()));
            assert!(!editor.status.is_empty());
            assert_eq!(editor.edit.as_ref().unwrap().text, path);
        }
        paste_from(&mut editor, || Ok("my collection".into()));
        editor.save_edit();
        assert_eq!(editor.draft.assets.root, Some("my collection".into()));
        assert!(editor.status.is_empty());
    }

    #[test]
    fn paste_only_reads_the_clipboard_for_interactive_folder_edits() {
        let mut editor = editor("/sound/volume");
        assert!(!paste_from(&mut editor, || unreachable!()));
        qa_select(&mut editor, DATA_MODE.pointer);
        editor.effective.as_mut().unwrap().ui_script = Some("script.json".into());
        assert!(!paste_from(&mut editor, || unreachable!()));
        assert!(editor.edit.is_none());
        editor.effective.as_mut().unwrap().ui_script = None;
        assert!(paste_from(&mut editor, || Ok("saves".into())));
        assert_eq!(
            editor.edit.as_ref().unwrap().field.pointer,
            CUSTOM_DATA_FOLDER.pointer
        );
        assert!(editor.pending.is_empty());
        editor.save_edit();
        assert_eq!(editor.draft.data.mode, paths::DataMode::Custom);
        assert_eq!(editor.draft.data.custom_path, Some("saves".into()));
    }

    #[test]
    fn open_targets_respect_running_roots_and_the_two_relative_path_bases() {
        let mut editor = editor("/assets/root");
        let assets = editor.field();
        assert_eq!(
            folder(&editor, assets).unwrap(),
            std::env::temp_dir().join("active assets")
        );
        editor.draft.assets.root = Some("extra".into());
        assert_eq!(
            folder(&editor, assets).unwrap(),
            std::env::temp_dir().join("settings/extra")
        );
        editor.draft.data.custom_path = Some("saves".into());
        assert_eq!(
            folder(&editor, CUSTOM_DATA_FOLDER).unwrap(),
            paths::executable_directory().unwrap().join("saves")
        );
        assert_eq!(
            folder(&editor, DATA_MODE).unwrap(),
            std::env::temp_dir().join("active data")
        );
    }

    #[test]
    fn browse_stages_custom_data_or_assets_until_apply_and_cancel_preserves_text() {
        fn press(app: &mut App, matches: impl Fn(&Action) -> bool) {
            let world = app.world_mut();
            let mut query = world.query::<(&Action, &mut Interaction)>();
            let (_, mut interaction) = query
                .iter_mut(world)
                .find(|(action, _)| matches(action))
                .unwrap();
            *interaction = Interaction::Pressed;
            app.update();
        }

        for pointer in ["/data/mode", "/assets/root"] {
            let mut app = App::new();
            let editor = editor(pointer);
            let row = editor.row;
            let target = path_field(editor.field()).unwrap();
            app.insert_resource(editor)
                .add_systems(Update, (buttons, paint, paint_modal).chain());
            app.world_mut().spawn((Window::default(), PrimaryWindow));
            app.update();
            let world = app.world_mut();
            let mut actions = world.query::<&Action>();
            assert!(
                actions
                    .iter(world)
                    .any(|a| matches!(a, Action::OpenFolder(i) if *i == row))
            );
            assert!(
                !actions
                    .iter(world)
                    .any(|a| matches!(a, Action::Browse | Action::Paste))
            );
            // From Global, the next data mode is Custom.
            press(&mut app, |a| matches!(a, Action::Edit(i) if *i == row));
            assert!(
                actions
                    .iter(app.world())
                    .any(|a| matches!(a, Action::Paste))
            );
            press(&mut app, |a| matches!(a, Action::Browse));
            assert!(
                matches!(app.world().resource::<Picker>().0, FileDialog::Queued(p, DialogKind::Folder, _) if p == target.pointer)
            );
            app.add_systems(
                Update,
                poll.after(buttons).run_if(resource_exists::<Picker>),
            );
            let path = std::env::temp_dir().join("Chosen folder");
            for choice in [Some(path.clone()), None] {
                app.insert_resource(Picker(FileDialog::Showing(
                    target.pointer,
                    std::sync::Mutex::new(Box::pin(std::future::ready(
                        choice.map(rfd::FileHandle::from),
                    ))),
                )));
                app.update();
                assert!(!app.world().contains_resource::<Picker>());
                let editor = app.world().resource::<Editor>();
                assert_eq!(editor.edit.as_ref().unwrap().text, path.to_str().unwrap());
                assert!(editor.pending.is_empty());
            }
            let mut editor = app.world_mut().resource_mut::<Editor>();
            editor.save_edit();
            assert_eq!(editor.value(target), json!(path));
            assert_eq!(
                editor.draft.data.mode == paths::DataMode::Custom,
                pointer == "/data/mode"
            );
        }
    }
}
