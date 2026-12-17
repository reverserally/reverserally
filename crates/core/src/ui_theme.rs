//! The look of everything drawn over a race except the Classic strip, taken
//! from the original game's briefing and results: dark see-through glass,
//! white Fira Mono with a hard shadow, yellow badges and keys, square corners
//! and flat fills.
use bevy::prelude::*;

/// The briefing and results panel's glass, shared by every in-race panel.
pub const GLASS: Color = Color::srgba(0.05, 0.06, 0.065, 0.84);
/// The glass's colour, opaque, for cards and labels that overlap each other:
/// linear blending lets text on the one behind show through even 97% cover.
pub const SOLID: Color = Color::srgb(0.05, 0.06, 0.065);
pub const TEXT: [u8; 3] = [244, 244, 242];
/// Secondary text on glass: headings, labels and separators.
pub const MUTED: [u8; 3] = [166, 174, 179];
/// The original game's highlight: badges, keys and notice titles.
pub const YELLOW: [u8; 3] = [255, 235, 25];
/// Text on yellow.
pub const ON_YELLOW: [u8; 3] = [20, 20, 20];
/// Rules between panel sections. Linear blending makes faint white read
/// stronger over dark glass than its alpha suggests.
pub const RULE: Color = Color::srgba(1., 1., 1., 0.06);
/// Alternate rows: the glass a shade darker.
pub const ZEBRA: Color = Color::srgba(0., 0., 0., 0.3);
/// The in-race type scale, in logical pixels before a panel's own scale.
/// Every glass panel takes its text sizes from these five steps.
///
/// Column headings, meter letters, pill labels and tags.
pub const FONT_LABEL: f32 = 9.;
/// Secondary values: percentages, records, lap counts and statistics.
pub const FONT_SMALL: f32 = 11.;
/// Row content: positions, names and lap times, panel titles and controls.
pub const FONT_BODY: f32 = 13.;
/// Notices, a car card's name and running time, and the frame rate.
pub const FONT_LARGE: f32 = 15.;
/// Notice titles.
pub const FONT_TITLE: f32 = 20.;
/// The hard one-pixel shadow that keeps small text legible over the track.
/// Text on yellow goes without.
pub const SHADOW: TextShadow = TextShadow {
    offset: Vec2::splat(1.),
    color: Color::srgba(0., 0., 0., 0.9),
};

/// Text on a yellow badge, moved so its capitals and digits sit in the middle
/// of the badge. Centring the text's box isn't enough: Bevy's text layout
/// rounds a line's ascent and descent separately and floors its leading, and
/// hinting snaps caps to whole pixels, so the ink lands up to two and a half
/// physical pixels off the middle, by an amount that changes with size and
/// scale. The offset is measured from the glyphs the last layout drew.
///
/// The badge must centre the text between equal top and bottom padding: the
/// text's place before its offset is worked out from the unrounded sizes of
/// the two, never read back from the rounded layout.
#[derive(Component)]
pub struct BadgeText;

/// Text moved onto another text's baseline, such as a label beside its larger
/// value in a row that centres each: centred boxes leave their baselines up
/// to a pixel apart. The other text may itself follow a third.
///
/// The label's parent must centre it vertically without vertical padding or
/// border: like a badge's text, its place before its offset is worked out from
/// unrounded sizes, never read back from the rounded layout.
#[derive(Component)]
pub struct SharedBaseline(pub Entity);

pub fn configure(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (centre_badge_text, share_baselines).before(bevy::ui::UiSystems::Layout),
    );
}

fn share_baselines(
    shared: Query<(Entity, &SharedBaseline)>,
    mut texts: Query<(
        &mut Node,
        &ComputedNode,
        &UiGlobalTransform,
        &bevy::text::TextLayoutInfo,
        &ChildOf,
    )>,
    parents: Query<(&ComputedNode, &UiGlobalTransform)>,
) {
    // Every target is read before any text moves, so a chain settles a frame
    // later instead of depending on iteration order.
    let moves: Vec<_> = shared
        .iter()
        .filter_map(|(entity, &SharedBaseline(target))| {
            let (_, computed, _, layout, parent) = texts.get(entity).ok()?;
            let (_, target, target_transform, target_layout, _) = texts.get(target).ok()?;
            let (box_node, box_transform) = parents.get(parent.parent()).ok()?;
            let [_, baseline] = ink(&layout.glyphs)?;
            let [_, target_baseline] = ink(&target_layout.glyphs)?;
            // Hidden text has no layout to follow.
            if computed.size.y <= 0. || target.size.y <= 0. || box_node.size.y <= 0. {
                return None;
            }
            // The target's baseline where it is drawn now, offset included.
            let target_baseline = target_transform.affine().translation.y
                + target.content_box().min.y
                + target_baseline;
            // Layout rounds the label's top within its box, so the offset puts
            // it on the whole pixel that meets that baseline from its
            // unrounded, centred place. Read back from the last layout
            // instead, a place on a half pixel rounds either way with float
            // noise and the label jumps two pixels every frame.
            let box_top = box_transform.affine().translation.y - box_node.size.y / 2.;
            let goal = (target_baseline - baseline).round() - box_top;
            let natural = (box_node.unrounded_size.y - computed.unrounded_size.y) / 2.;
            Some((entity, px((goal - natural) * computed.inverse_scale_factor)))
        })
        .collect();
    for (entity, top) in moves {
        if let Ok((mut node, ..)) = texts.get_mut(entity)
            && node.top != top
        {
            node.top = top;
        }
    }
}

fn centre_badge_text(
    mut texts: Query<
        (
            &mut Node,
            &ComputedNode,
            &bevy::text::TextLayoutInfo,
            &ChildOf,
        ),
        With<BadgeText>,
    >,
    badges: Query<&ComputedNode, Without<BadgeText>>,
) {
    for (mut node, computed, layout, parent) in &mut texts {
        let (Some(ink), Ok(badge)) = (ink(&layout.glyphs), badges.get(parent.parent())) else {
            continue;
        };
        // Hidden text has no layout to centre.
        if computed.size.y <= 0. || badge.size.y <= 0. {
            continue;
        }
        // Where the text's top lands in the badge: whole pixels below the top
        // of the yellow fill, which rounding can leave a pixel off the content
        // box's middle.
        let goal = badge_drop(ink, badge.size.y / 2.);
        // Layout rounds the text's top within the badge, so the offset puts it
        // on that whole pixel from its unrounded, centred place. Read back
        // from the last layout instead, a place on a half pixel rounds either
        // way with float noise and the text jumps two pixels every frame.
        let natural = (badge.unrounded_size.y - computed.unrounded_size.y) / 2.;
        let top = px((goal - natural) * computed.inverse_scale_factor);
        if node.top != top {
            node.top = top;
        }
    }
}

/// The top of a line's tallest capitals or digits and its baseline, relative
/// to the text's content box. Glyphs that reach below the baseline, such as
/// slashes and descenders, are left out of the top so they can't raise the
/// middle; text made only of them falls back to all glyphs.
fn ink(glyphs: &[bevy::text::PositionedGlyph]) -> Option<[f32; 2]> {
    let mut baseline = None;
    let mut top = f32::INFINITY;
    let mut upright = f32::INFINITY;
    for glyph in glyphs.iter().filter(|glyph| glyph.line_index == 0) {
        let size = glyph.atlas_info.rect.size();
        if size.y <= 0. {
            continue;
        }
        let glyph_top = glyph.position.y - size.y / 2.;
        // The bitmap's offset is its left edge and its top above the baseline.
        let base = *baseline.get_or_insert(glyph_top - glyph.atlas_info.offset.y);
        top = top.min(glyph_top);
        if glyph_top + size.y <= base + 0.01 {
            upright = upright.min(glyph_top);
        }
    }
    let baseline = baseline?;
    Some([if upright.is_finite() { upright } else { top }, baseline])
}

/// Whole physical pixels to move text down so the ink between `ink`'s top and
/// baseline centres on `middle`. An odd leftover pixel goes below the ink,
/// which reads as centred.
fn badge_drop([top, baseline]: [f32; 2], middle: f32) -> f32 {
    let low = (top + baseline) / 2. - middle;
    // The small margin keeps a tie from flipping on float noise.
    (-low - 0.5 - 0.01).ceil()
}

pub const fn rgb([r, g, b]: [u8; 3]) -> Color {
    Color::srgb_u8(r, g, b)
}

/// Prompt text: words, and key names shown as chips.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part<'a> {
    Text(&'a str),
    Key(&'a str),
}

/// The top-centre column every notice joins, so notices shown together stack
/// instead of overlapping. Hidden notices leave it with `Display::None`.
#[derive(Component)]
pub struct NoticeStack;

/// A notice's plain message, as read aloud: the title, then the line.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct Notice(pub String);

impl Notice {
    fn new(title: Option<&str>, line: &[Part]) -> Self {
        let line = line
            .iter()
            .map(|part| match *part {
                Part::Text(text) | Part::Key(text) => text,
            })
            .collect::<Vec<_>>()
            .join(" ");
        Self(
            title
                .into_iter()
                .chain((!line.is_empty()).then_some(line.as_str()))
                .collect::<Vec<_>>()
                .join(". "),
        )
    }
}

/// A glass box for prompts: an optional yellow title over one line of words
/// and key chips, each its own node so a narrow window wraps the line.
pub fn notice(
    commands: &mut Commands,
    parent: Entity,
    title: Option<&str>,
    line: &[Part],
) -> Entity {
    let panel = commands
        .spawn((
            Notice::new(title, line),
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                max_width: percent(90),
                // A title alone keeps the body's bottom margin.
                padding: UiRect::bottom(px(if line.is_empty() { 8 } else { 0 })),
                ..default()
            },
            BackgroundColor(GLASS),
            ChildOf(parent),
        ))
        .id();
    if let Some(title) = title {
        commands.spawn((
            Text::new(title.to_uppercase()),
            TextFont {
                font_size: FontSize::Px(FONT_TITLE),
                ..default()
            },
            TextColor(rgb(YELLOW)),
            SHADOW,
            TextLayout::no_wrap(),
            Node {
                margin: UiRect::new(px(20), px(20), px(8), px(0)),
                ..default()
            },
            ChildOf(panel),
        ));
    }
    if line.is_empty() {
        return panel;
    }
    let body = commands
        .spawn((
            Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(FONT_LARGE * 0.5),
                row_gap: px(4),
                padding: UiRect::axes(px(18), px(10)),
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    for part in line {
        let words = match *part {
            // A key name on yellow, like the results screen's buttons, a step
            // smaller than the words around it.
            Part::Key(key) => {
                commands
                    .spawn((
                        Node {
                            padding: UiRect::axes(px(5), px(0)),
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(rgb(YELLOW)),
                        ChildOf(body),
                    ))
                    .with_child((
                        Text::new(key),
                        TextFont {
                            font_size: FontSize::Px(FONT_BODY),
                            ..default()
                        },
                        TextColor(rgb(ON_YELLOW)),
                        TextLayout::no_wrap(),
                        BadgeText,
                    ));
                continue;
            }
            Part::Text(words) => words,
        };
        for word in words.split_whitespace() {
            commands.spawn((
                Text::new(word),
                TextFont {
                    font_size: FontSize::Px(FONT_LARGE),
                    ..default()
                },
                TextColor(rgb(TEXT)),
                SHADOW,
                TextLayout::no_wrap(),
                ChildOf(body),
            ));
        }
    }
    panel
}
