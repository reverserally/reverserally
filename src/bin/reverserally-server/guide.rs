//! Build the same offline guide for the launcher and the portable folder.
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, html};
use std::{env, fs, path::PathBuf};

pub fn generate() {
    let source = format!(
        "{}\n\n{}\n\n## Quick Race source\n\n````html\n{}\n````\n\n\
         ## Default settings\n\n````json\n{}\n````\n\n## Example SQL\n\n````sql\n{}\n````",
        include_str!("../../../docs/ADDONS.md"),
        include_str!("../../../docs/RESULTS.md"),
        include_str!("../../../resources/quick-race/index.html"),
        include_str!("../../../settings/default-settings.json"),
        include_str!("../../../docs/results-example.sql"),
    );
    let mut body = String::new();
    let mut skip_link = false;
    let events = Parser::new_ext(&source, Options::ENABLE_TABLES)
        .into_offset_iter()
        .filter_map(|(mut event, range)| {
            match &mut event {
                Event::Start(Tag::Heading { id, .. }) => {
                    let heading = source[range].trim_start_matches('#').trim();
                    *id = Some(heading.to_ascii_lowercase().replace(' ', "-").into());
                }
                Event::Start(Tag::Link { dest_url, .. }) => {
                    let (file, anchor) = dest_url.split_once('#').unwrap_or((dest_url, ""));
                    *dest_url = match file {
                        "" | "ADDONS.md" | "RESULTS.md" if !anchor.is_empty() => {
                            format!("#{anchor}").into()
                        }
                        "RESULTS.md" => "#official-race-results-for-add-ons".into(),
                        "../resources/quick-race/index.html" => "#quick-race-source".into(),
                        "../settings/default-settings.json" => "#default-settings".into(),
                        "results-example.sql" => "#example-sql".into(),
                        // Keep the text of links into manuals outside the package.
                        _ => {
                            skip_link = true;
                            return None;
                        }
                    };
                }
                Event::End(TagEnd::Link) if skip_link => {
                    skip_link = false;
                    return None;
                }
                Event::Html(text) | Event::InlineHtml(text) => {
                    return Some(Event::Text(text.clone()));
                }
                _ => {}
            }
            Some(event)
        });
    html::push_html(&mut body, events);
    let guide = include_str!("guide.html")
        .replace("/* shared styles */", include_str!("add-ons.css"))
        .replace("<!-- content -->", &body);
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("add-ons.html");
    fs::write(output, guide).expect("Write offline add-on guide");
}
