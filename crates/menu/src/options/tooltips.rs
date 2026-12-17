//! Transient settings help, shown on hover or with I. Never edits settings.
use super::*;

const HOVER_DELAY: Duration = Duration::from_millis(700);

/// Covers a settings row to read hover without taking its controls' clicks.
#[derive(Component, Clone, Copy)]
pub struct Target(pub usize);

#[derive(Component)]
pub struct Panel;

pub fn region(commands: &mut Commands, row: Entity, index: usize) {
    commands.spawn((
        Target(index),
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(100),
            height: percent(100),
            ..default()
        },
        Interaction::None,
        bevy::ui::FocusPolicy::Pass,
        ZIndex(1),
        ChildOf(row),
    ));
}

pub fn dismiss(editor: &mut Editor) -> bool {
    let state = &mut editor.tooltip;
    state.keyboard = false;
    state.suppressed = true;
    state.visible.take().is_some()
}

pub fn toggle(editor: &mut Editor) {
    if editor.tooltip.visible == Some(editor.row) {
        dismiss(editor);
    } else if editor.row_visible(editor.row) {
        editor.tooltip.visible = Some(editor.row);
        editor.tooltip.keyboard = true;
    }
}

fn available(editor: &Editor) -> bool {
    editor.open
        && !editor.android_app()
        && editor.edit.is_none()
        && editor.confirm_keybind_defaults.is_none()
        && !editor.asset_picker_open
}

pub fn tick(
    mut editor: ResMut<Editor>,
    window: Single<&Window>,
    time: Option<Res<Time<Real>>>,
    targets: Query<(&Target, &Interaction)>,
) {
    if !window.focused || !available(&editor) {
        if editor.tooltip.visible.is_some() || editor.tooltip.hover.is_some() {
            dismiss(&mut editor);
            editor.tooltip.hover = None;
        }
        return;
    }
    let now = time.as_ref().map_or(Duration::ZERO, |t| t.elapsed());
    let pointer = window.cursor_position();
    let moved = editor.tooltip.pointer != pointer;
    editor.tooltip.pointer = pointer;
    if editor.tooltip.keyboard {
        if !moved {
            return;
        }
        dismiss(&mut editor);
    }
    let target = targets
        .iter()
        .find(|(_, interaction)| **interaction != Interaction::None);
    let hovered = target.map(|(target, _)| target.0);
    if editor.tooltip.hover.map(|(row, _)| row) != hovered {
        dismiss(&mut editor);
        editor.tooltip.hover = hovered.map(|row| (row, now));
        editor.tooltip.suppressed = false;
    }
    if target.is_some_and(|(_, interaction)| *interaction == Interaction::Pressed) {
        dismiss(&mut editor);
    }
    let state = &editor.tooltip;
    if !state.suppressed
        && state.visible.is_none()
        && let Some((row, since)) = state.hover
        && now.saturating_sub(since) >= HOVER_DELAY
    {
        editor.tooltip.visible = Some(row);
    }
}

/// Opens below rows in the upper half of the window and above lower ones,
/// growing away from the nearer side edge.
pub fn paint(
    mut commands: Commands,
    editor: Res<Editor>,
    window: Single<&Window>,
    targets: Query<(Entity, &Target, &ComputedNode, &UiGlobalTransform)>,
    panels: Query<Entity, With<Panel>>,
    mut previous: Local<Option<(usize, Entity)>>,
) {
    let wanted = editor.tooltip.visible.and_then(|row| {
        targets
            .iter()
            .find(|(_, target, ..)| target.0 == row)
            .map(|(entity, ..)| (row, entity))
    });
    if *previous == wanted && panels.iter().next().is_some() == wanted.is_some() {
        return;
    }
    *previous = wanted;
    for panel in &panels {
        commands.entity(panel).despawn();
    }
    let Some((row, entity)) = wanted else {
        return;
    };
    let (_, _, node, transform) = targets.get(entity).unwrap();
    let center = transform.affine().translation;
    let below = node.size().y == 0. || center.y < window.physical_height() as f32 / 2.;
    let right = center.x > window.physical_width() as f32 / 2.;
    let field = editor.fields()[row];
    let help = editor.help_for(field);
    let panel = crate::menu::tooltips::panel(
        &mut commands,
        entity,
        Node {
            top: if below { percent(100) } else { Val::Auto },
            bottom: if below { Val::Auto } else { percent(100) },
            left: if right { Val::Auto } else { px(0) },
            right: if right { px(0) } else { Val::Auto },
            margin: UiRect::vertical(px(6)),
            ..default()
        },
        field.name,
        &help,
    );
    commands.entity(panel).insert((Panel, GlobalZIndex(103)));
}
