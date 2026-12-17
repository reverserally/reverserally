//! Egui controls a script clicks by label. The editor draws with egui, which
//! lists each labelled control and where it is for accessibility tools; a
//! click is a real pointer press and release at the control's centre, so a
//! dialog or another control drawn over it takes the click as it would a
//! mouse's.
use bevy::prelude::*;
use bevy_egui::{EguiContext, EguiOutput, egui, input::EguiInputEvent};
use egui::accesskit;

/// Have every egui context list its controls in its output, as for a screen
/// reader. Only a script run asks for the lists.
pub(super) fn enable(world: &mut World) {
    for mut context in world.query::<&mut EguiContext>().iter_mut(world) {
        context.get_mut().enable_accesskit();
    }
}

/// A clickable control the last egui pass drew.
#[derive(Clone, Debug)]
pub(super) struct Control {
    pub(super) context: Entity,
    pub(super) label: String,
    pub(super) enabled: bool,
    pub(super) center: egui::Pos2,
}

/// The labelled controls that take clicks, top to bottom, then left to right.
pub(super) fn on_screen(world: &World) -> Vec<Control> {
    let Some(mut outputs) = world.try_query::<(Entity, &EguiOutput)>() else {
        return Vec::new();
    };
    let mut controls: Vec<_> = outputs
        .iter(world)
        .flat_map(|(context, output)| {
            let nodes = output.platform_output.accesskit_update.iter();
            nodes.flat_map(move |update| {
                update.nodes.iter().filter_map(move |(_, node)| {
                    let label = node.label().or_else(|| node.value())?.trim();
                    let bounds = node.bounds()?;
                    (node.supports_action(accesskit::Action::Click) && !label.is_empty()).then(
                        || Control {
                            context,
                            label: label.to_owned(),
                            enabled: !node.is_disabled(),
                            center: egui::pos2(
                                ((bounds.x0 + bounds.x1) / 2.) as f32,
                                ((bounds.y0 + bounds.y1) / 2.) as f32,
                            ),
                        },
                    )
                })
            })
        })
        .collect();
    controls.sort_by(|a, b| {
        (a.center.y, a.center.x)
            .partial_cmp(&(b.center.y, b.center.x))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    controls
}

/// The labels of the enabled controls on screen, for a failure to list.
pub(super) fn labels(controls: &[Control]) -> String {
    let labels: Vec<_> = controls
        .iter()
        .filter(|control| control.enabled)
        .map(|control| format!("{:?}", control.label))
        .collect();
    if labels.is_empty() {
        "none".into()
    } else {
        labels.join(", ")
    }
}

/// The one enabled control labelled `label`.
pub(super) fn find(world: &World, label: &str) -> Result<Control, String> {
    let controls = on_screen(world);
    let matches: Vec<_> = controls.iter().filter(|c| c.label == label).collect();
    let enabled: Vec<_> = matches.iter().filter(|c| c.enabled).collect();
    match (enabled.as_slice(), matches.is_empty()) {
        ([control], _) => Ok((**control).clone()),
        ([], true) => Err(format!(
            "no control is labelled {label:?}; on screen: {}",
            labels(&controls)
        )),
        ([], false) => Err(format!("{label:?} is disabled")),
        (several, _) => Err(format!(
            "{} enabled controls are labelled {label:?}, at {}",
            several.len(),
            several
                .iter()
                .map(|c| format!("({:.0}, {:.0})", c.center.x, c.center.y))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// Press and release the primary button over `control` within one frame.
pub(super) fn press(world: &mut World, control: &Control) {
    let pos = control.center;
    for event in [
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    ] {
        world.write_message(EguiInputEvent {
            context: control.context,
            event,
        });
    }
}

/// The labels of the controls `context`'s last pass reported clicked.
pub(super) fn clicked(world: &World, context: Entity) -> Vec<String> {
    world
        .get::<EguiOutput>(context)
        .map(|output| {
            output
                .platform_output
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::output::OutputEvent::Clicked(info) => {
                        Some(info.label.clone().unwrap_or_default())
                    }
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Move the pointer off the window once the click is seen, so hover
/// highlights and tooltips do not stay in later screenshots.
pub(super) fn leave(world: &mut World, context: Entity) {
    world.write_message(EguiInputEvent {
        context,
        event: egui::Event::PointerGone,
    });
}
