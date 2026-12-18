use super::*;
use reverserally_core::{touch_ui, ui_font};

enum Span {
    Plain(&'static str),
    Name(&'static str),
    Title(&'static str),
}
use Span::{Name, Plain, Title};

const SECTIONS: &[(&str, &[&[Span]])] = &[
    (
        "GeneRally",
        &[&[
            Plain("All credit goes to "),
            Name("Hannu and Jukka Räbinä"),
            Plain(" for creating GeneRally, the game that inspired ReverseRally. Thank you to "),
            Name("James Burgess and Markku Hyrkäs"),
            Plain(" for continuing its development."),
        ]],
    ),
    (
        "Community cars",
        &[&[
            Name("Aeon"),
            Plain(" created the 25 cars in the "),
            Title("Aeon Battle"),
            Plain(", "),
            Title("Aeon Cars"),
            Plain(" and "),
            Title("Aeon Rally Cars"),
            Plain(" packs."),
        ]],
    ),
    (
        "Community tracks",
        &[
            &[
                Name("Aeon"),
                Plain(" created the 20 track layouts in the "),
                Title("Advance Series"),
                Plain("."),
            ],
            &[
                Name("Crowella"),
                Plain(" (@crowellafornia) created "),
                Title("Al-Mahayda-RR"),
                Plain("."),
            ],
            &[
                Name("Jeffrey"),
                Plain(" (@jefcam) created "),
                Title("Aragon"),
                Plain(", "),
                Title("Cadwell Park"),
                Plain(", "),
                Title("Mandalika"),
                Plain(", "),
                Title("Sokol"),
                Plain(" and "),
                Title("Termas"),
                Plain("."),
            ],
            &[
                Name("Kaward"),
                Plain(" (@kaward88) created "),
                Title("Kaward circuit"),
                Plain("."),
            ],
        ],
    ),
];

fn sections(commands: &mut Commands, parent: Entity, unit: f32, heading: Color, ink: Color) {
    for &(title, paragraphs) in SECTIONS {
        let block = commands
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_shrink: 0.,
                    row_gap: px(7. * unit),
                    ..default()
                },
                ChildOf(parent),
            ))
            .id();
        commands.spawn((
            Text::new(title),
            TextFont {
                font: ui_font::LABEL.into(),
                font_size: FontSize::Px(26. * unit),
                ..default()
            },
            TextColor(heading),
            ChildOf(block),
        ));
        for &paragraph in paragraphs {
            let text = commands.spawn((Text::default(), ChildOf(block))).id();
            for span in paragraph {
                let (words, face) = match *span {
                    Plain(words) => (words, ui_font::BARLOW_REGULAR),
                    Name(words) => (words, ui_font::LABEL),
                    Title(words) => (words, ui_font::BARLOW_ITALIC),
                };
                commands.spawn((
                    TextSpan::new(words),
                    TextFont {
                        font: face.into(),
                        font_size: FontSize::Px(23. * unit),
                        ..default()
                    },
                    TextColor(ink),
                    ChildOf(text),
                ));
            }
        }
    }
}

pub fn draw(commands: &mut Commands, root: Entity) {
    let panel = modals::dismissible_panel(commands, root, Action::CloseInfo);
    label(commands, panel, "Credits", 32., 20., 25., RED);
    line(commands, panel, 32., 63., 740.);
    let body = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(83),
                left: px(32),
                right: px(32),
                flex_direction: FlexDirection::Column,
                row_gap: px(24),
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    sections(commands, body, 1., BLUE, INK);
    button(
        commands,
        panel,
        "Close",
        [654., 545., 118., 40.],
        Some(Action::CloseInfo),
        false,
        false,
    );
}

pub fn draw_touch(ui: &mut touch_ui::Ui, root: Entity) {
    let (body, footer) = ui.screen(root, "Credits", "", Some(Action::CloseInfo));
    touch::scroll(ui.commands, body, "credits");
    sections(ui.commands, body, ui.unit, touch_ui::ACCENT, touch_ui::TEXT);
    ui.button(
        footer,
        "Done",
        Some(Action::CloseInfo),
        touch_ui::Tone::Primary,
    );
}
