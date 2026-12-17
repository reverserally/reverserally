//! Read-only recursive palette discovery. Earlier roots own duplicate relative paths.
use super::{display_path, visual::Palette};
use anyhow::Result;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
}

pub fn discover(roots: &[PathBuf], explicit: Option<&Path>) -> Result<Vec<Entry>> {
    fn walk(
        root: &Path,
        dir: &Path,
        seen: &mut HashSet<PathBuf>,
        entries: &mut Vec<Entry>,
    ) -> Result<()> {
        let mut files = fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
        files.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        for file in files {
            let kind = file.file_type()?;
            let path = file.path();
            if kind.is_dir() {
                walk(root, &path, seen, entries)?;
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("pal"))
            {
                let relative = path.strip_prefix(root)?;
                if seen.insert(PathBuf::from(display_path(relative).to_lowercase())) {
                    entries.push(Entry {
                        name: display_path(relative),
                        path: fs::canonicalize(&path)?,
                    });
                }
            }
        }
        Ok(())
    }
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for root in roots.iter().filter(|r| r.is_dir()) {
        walk(root, root, &mut seen, &mut entries)?;
    }
    if let Some(path) = explicit {
        // Overlapping roots must not list one canonical file twice.
        let path = std::path::absolute(path)?;
        let path = fs::canonicalize(&path).unwrap_or(path);
        if !entries.iter().any(|e| e.path == path) {
            entries.push(Entry {
                name: display_path(&path),
                path,
            });
        }
    }
    let mut files = HashSet::new();
    entries.retain(|entry| files.insert(entry.path.clone()));
    entries.sort_by_key(|e| e.name.to_lowercase());
    Ok(entries)
}

pub fn resolve(selected: Option<&Path>, roots: &[PathBuf], base: &Path) -> Option<PathBuf> {
    selected
        .map(|p| crate::settings::relative(p, base))
        .or_else(|| {
            roots
                .iter()
                .map(|r| r.join("RR/ReverseRally.pal"))
                .chain(
                    crate::paths::executable_directory()
                        .ok()
                        .map(|r| r.join("assets/palettes/RR/ReverseRally.pal")),
                )
                .find(|p| p.is_file())
        })
}

pub fn load(path: &Path) -> Result<Palette> {
    Palette::load(
        Some(
            path.to_str()
                .ok_or_else(|| anyhow::anyhow!("Palette path is not UTF-8"))?,
        ),
        &[],
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn rr_default_matches_editable_source_and_preserves_material_ramps() {
        let bytes = include_bytes!("../../../../assets/palettes/RR/ReverseRally.pal");
        let colors = crate::assets::car::decode_palette(bytes).unwrap();
        assert_eq!(bytes.len(), 1048);
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 1040);
        assert_eq!(u32::from_le_bytes(bytes[16..20].try_into().unwrap()), 1028);
        assert!(bytes[24..].as_chunks::<4>().0.iter().all(|c| c[3] == 0));
        let source: Vec<_> = include_str!("../../../../assets/palettes/RR/rr-default.gpl")
            .lines()
            .skip(4)
            .enumerate()
            .map(|(index, line)| {
                let fields: Vec<_> = line.split_whitespace().collect();
                assert_eq!(fields.len(), 4);
                assert_eq!(fields[3].parse::<usize>().unwrap(), index);
                std::array::from_fn::<_, 3, _>(|c| fields[c].parse::<u8>().unwrap())
            })
            .collect();
        assert_eq!(colors, source);
        for (first, last) in [
            (0, 29),
            (30, 44),
            (45, 59),
            (60, 74),
            (75, 89),
            (90, 104),
            (105, 109),
            (110, 114),
            (115, 119),
            (120, 125),
            (248, 255),
        ] {
            assert!(
                colors[first..=last]
                    .windows(2)
                    .all(|pair| { (0..3).all(|c| pair[0][c] <= pair[1][c]) && pair[0] != pair[1] })
            );
        }
        assert_eq!(colors[0], [0, 0, 0]);
        // Muted ground keeps GR1 tracks close to the original tone: yellow-green
        // grass and beige sand with HSV saturation at most 0.6 and 0.35, and
        // near-neutral road greys.
        let saturation = |c: [u8; 3]| {
            let max = f32::from(c[0].max(c[1]).max(c[2]));
            (max - f32::from(c[0].min(c[1]).min(c[2]))) / max
        };
        let grass = colors[37];
        assert!(grass[1] > grass[0] && grass[0] > grass[2]);
        assert!(saturation(grass) <= 0.6);
        let sand = colors[82];
        assert!(sand[0] > sand[1] && sand[1] > sand[2]);
        assert!(saturation(sand) <= 0.35);
        assert!(colors[12..=29].iter().all(|grey| saturation(*grey) <= 0.06));
        let water = colors[122];
        assert!(water[2] > water[1] && water[1] > water[0]);
        // Hay speckles 152..=154 (visual_mesh::speckle_ramp): a straw-yellow
        // ramp, darkest first, that the 155 water tint does not continue.
        let hay = &colors[152..=154];
        assert!(hay.iter().all(|c| c[0] > c[1] && c[1] > c[2]));
        assert!(
            hay.windows(2)
                .all(|pair| (0..3).all(|c| pair[0][c] < pair[1][c]))
        );
        assert!(colors[155][2] > colors[155][0]);
    }
}
