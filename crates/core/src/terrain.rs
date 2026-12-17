//! CPU mirror of native session-owned materials. Never used as a physics input.
#[cfg(test)]
use anyhow::Context;
use anyhow::{Result, ensure};
#[cfg(test)]
use serde_json::Value;

pub struct Terrain {
    pub cells: Vec<u8>,
    pub revision: u64,
    generation: u64,
    tick: u64,
    // Last changed revision per 256-cell span. Independent consumers can skip
    // unchanged spans even after several simulation ticks or a replay seek.
    dirty: Vec<u64>,
    // The network pages `cells` mirrors; only pages not shared with the next
    // image need comparing.
    pages: Option<reverserally_engine::physics::paged::Paged<u8>>,
}

impl Terrain {
    #[cfg(any(feature = "graphics", test))]
    pub fn changed_indices(&self, since: u64, previous: &[u8]) -> Vec<usize> {
        assert_eq!(previous.len(), self.cells.len());
        self.dirty
            .iter()
            .enumerate()
            .filter(|&(_, &revision)| revision > since)
            .flat_map(|(block, _)| {
                let start = block * 256;
                (start..(start + 256).min(self.cells.len()))
                    .filter(|&i| self.cells[i] != previous[i])
            })
            .collect()
    }
    pub fn recorded(
        &mut self,
        material: reverserally_engine::recording::Material,
        tick: u64,
    ) -> Result<()> {
        use reverserally_engine::recording::Material;
        match material {
            Material::Full(cells) => {
                ensure!(
                    cells.len() == self.cells.len(),
                    "Recorded terrain dimensions changed"
                );
                ensure!(
                    reverserally_engine::terrain_data::valid_surface_len(cells.len())
                        && cells.iter().all(|&c| c < 48),
                    "Invalid recorded terrain"
                );
                if self.cells != cells {
                    self.cells = cells;
                    self.revision += 1;
                    self.dirty.fill(self.revision);
                }
                self.pages = None;
            }
            Material::Pages(cells) => {
                ensure!(
                    cells.len() == self.cells.len(),
                    "Recorded terrain dimensions changed"
                );
                let previous = self.pages.take().unwrap_or_default();
                for (_, page) in cells.unshared_pages(&previous) {
                    ensure!(page.iter().all(|&c| c < 48), "Invalid recorded terrain");
                }
                let revision = self.revision + 1;
                let mut changed = false;
                for (start, page) in cells.unshared_pages(&previous) {
                    let target = &mut self.cells[start..start + page.len()];
                    for (block, (old, new)) in
                        target.chunks_mut(256).zip(page.chunks(256)).enumerate()
                    {
                        if old != new {
                            old.copy_from_slice(new);
                            self.dirty[start / 256 + block] = revision;
                            changed = true;
                        }
                    }
                }
                self.revision += u64::from(changed);
                self.pages = Some(cells);
            }
            Material::Delta { from_tick, changes } => {
                ensure!(
                    from_tick == self.tick && tick.abs_diff(from_tick) == 1,
                    "Discontinuous recorded terrain"
                );
                let mut previous = None;
                for &(index, value) in &changes {
                    ensure!(
                        index < self.cells.len()
                            && value < 48
                            && previous.is_none_or(|old| old < index),
                        "Invalid recorded terrain change"
                    );
                    previous = Some(index);
                }
                let mut changed = false;
                for (index, value) in changes {
                    changed |= self.cells[index] != value;
                    if self.cells[index] != value {
                        self.dirty[index / 256] = self.revision + 1;
                    }
                    self.cells[index] = value;
                }
                self.revision += u64::from(changed);
                self.pages = None;
            }
        }
        self.tick = tick;
        Ok(())
    }
    #[cfg(test)]
    pub fn full(value: &Value, generation: u64) -> Result<Self> {
        Self::tags(value, generation, 0)?;
        ensure!(
            value.get("changes").is_none() && value.get("from_tick").is_none(),
            "Invalid full terrain packet"
        );
        let cells: Vec<u8> = serde_json::from_value(value["full"].clone())?;
        Self::from_cells(cells, generation)
    }
    pub fn from_cells(cells: Vec<u8>, generation: u64) -> Result<Self> {
        ensure!(
            reverserally_engine::terrain_data::valid_surface_len(cells.len())
                && cells.iter().all(|&v| v < 48),
            "Invalid terrain map"
        );
        Ok(Self {
            dirty: vec![1; cells.len().div_ceil(256)],
            cells,
            revision: 1,
            generation,
            tick: 0,
            pages: None,
        })
    }

    #[cfg(test)]
    pub fn tags(value: &Value, generation: u64, tick: u64) -> Result<()> {
        ensure!(
            value["schema"] == "combined-material-v2",
            "Unknown terrain schema"
        );
        ensure!(
            value["generation"].as_u64() == Some(generation)
                && value["tick"].as_u64() == Some(tick),
            "Stale terrain packet"
        );
        Ok(())
    }

    #[cfg(test)]
    pub fn apply(&mut self, value: &Value, tick: u64) -> Result<()> {
        Self::tags(value, self.generation, tick)?;
        ensure!(
            tick > self.tick
                && value["from_tick"].as_u64() == Some(self.tick)
                && value.get("full").is_none(),
            "Discontinuous terrain packet"
        );
        let changes: Vec<[u64; 3]> = serde_json::from_value(
            value
                .get("changes")
                .context("Missing terrain changes")?
                .clone(),
        )?;
        let mut last = self.tick + 1;
        // Validate the complete packet before mutating the mirror.
        for &[at, index, material] in &changes {
            ensure!(
                at >= last && at <= tick && index < self.cells.len() as u64 && material < 48,
                "Invalid terrain change"
            );
            last = at;
        }
        if !changes.is_empty() {
            for [_, index, material] in changes {
                self.dirty[index as usize / 256] = self.revision + 1;
                self.cells[index as usize] = material as u8;
            }
            self.revision += 1;
            self.pages = None;
        }
        self.tick = tick;
        Ok(())
    }

    pub fn apply_delta(
        &mut self,
        delta: &reverserally_engine::session::transport::TerrainDelta,
        tick: u64,
    ) -> Result<()> {
        delta.validate(self.generation, self.tick, tick)?;
        ensure!(
            delta
                .changes
                .iter()
                .all(|row| row[1] < self.cells.len() as u64),
            "Terrain change outside actual map"
        );
        if !delta.changes.is_empty() {
            for &[_, index, material] in &delta.changes {
                self.dirty[index as usize / 256] = self.revision + 1;
                self.cells[index as usize] = material as u8;
            }
            self.revision += 1;
            // `cells` no longer mirrors those pages: the next network pages
            // compare in full.
            self.pages = None;
        }
        self.tick = tick;
        Ok(())
    }
    #[cfg(any(feature = "graphics", test))]
    pub fn reset(&mut self, cells: Vec<u8>, generation: u64) -> Result<()> {
        ensure!(
            generation == self.generation + 1,
            "Discontinuous terrain reset"
        );
        let mut next = Self::from_cells(cells, generation)?;
        next.revision = self.revision + 1;
        next.dirty.fill(next.revision);
        *self = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dirty_spans_cover_batched_ticks_reverse_seek_and_reset() {
        use reverserally_engine::recording::Material;
        let full = serde_json::json!({"schema":"combined-material-v2","generation":0,"tick":0,"full":vec![2u8;2048*2048]});
        let mut terrain = super::Terrain::full(&full, 0).unwrap();
        let initial = terrain.cells.clone();
        let first_revision = terrain.revision;
        let end = initial.len() - 1;
        terrain
            .recorded(
                Material::Delta {
                    from_tick: 0,
                    changes: vec![(255, 3), (end, 4)],
                },
                1,
            )
            .unwrap();
        let intermediate = terrain.cells.clone();
        let second_revision = terrain.revision;
        terrain
            .recorded(
                Material::Delta {
                    from_tick: 1,
                    changes: vec![(255, 2), (256, 5)],
                },
                2,
            )
            .unwrap();
        assert_eq!(
            terrain.changed_indices(first_revision, &initial),
            [256, end]
        );
        assert_eq!(
            terrain.changed_indices(second_revision, &intermediate),
            [255, 256]
        );
        // Reversing a recorded delta updates the same journal; it isn't consumed
        // by the first renderer/observer that asks for changes.
        let newer = terrain.cells.clone();
        let revision = terrain.revision;
        terrain
            .recorded(
                Material::Delta {
                    from_tick: 2,
                    changes: vec![(255, 3), (256, 2)],
                },
                1,
            )
            .unwrap();
        assert_eq!(terrain.changed_indices(revision, &newer), [255, 256]);
        assert_eq!(terrain.changed_indices(revision, &newer), [255, 256]);
        let before_seek = terrain.cells.clone();
        let revision = terrain.revision;
        terrain
            .recorded(Material::Full(initial.clone()), 100)
            .unwrap();
        assert_eq!(terrain.changed_indices(revision, &before_seek), [255, end]);
        let mut reset = initial.clone();
        reset[end] = 7;
        let revision = terrain.revision;
        terrain.reset(reset, 1).unwrap();
        assert_eq!(terrain.changed_indices(revision, &initial), [end]);
    }
    use super::*;
    use serde_json::json;
    #[test]
    fn gr2_deltas_reach_the_last_cell_and_invalid_batches_leave_the_map_unchanged() {
        let full = json!({"schema":"combined-material-v2","generation":0,"tick":0,"full":vec![2u8;2048*2048]});
        let mut terrain = Terrain::full(&full, 0).unwrap();
        let mut delta = reverserally_engine::session::transport::TerrainDelta {
            schema: "combined-material-v2".into(),
            generation: 0,
            tick: 1,
            from_tick: 0,
            changes: vec![[1, 4194303, 7]],
        };
        terrain.apply_delta(&delta, 1).unwrap();
        assert_eq!(terrain.cells[4194303], 7);
        delta.from_tick = 1;
        delta.tick = 2;
        delta.changes = vec![[2, 0, 3], [2, 4194304, 4]];
        assert!(terrain.apply_delta(&delta, 2).is_err());
        assert_eq!(terrain.cells[0], 2);
        assert_eq!(terrain.cells[4194303], 7);
    }

    /// Cells a local delta wrote between two network images are corrected by
    /// the second, even in a page both images share.
    #[test]
    fn network_pages_after_a_local_delta_compare_every_page() {
        use reverserally_engine::{physics::paged::Paged, recording::Material};
        let mut terrain = Terrain::from_cells(vec![2; 512 * 512], 0).unwrap();
        let first: Paged<u8> = vec![2; 512 * 512].into();
        terrain.recorded(Material::Pages(first.clone()), 1).unwrap();
        let delta = reverserally_engine::session::transport::TerrainDelta {
            schema: "combined-material-v2".into(),
            generation: 0,
            tick: 2,
            from_tick: 1,
            changes: vec![[2, 10, 7]],
        };
        terrain.apply_delta(&delta, 2).unwrap();
        assert_eq!(terrain.cells[10], 7);
        let mut next = first.clone();
        next[5000] = 3;
        terrain.recorded(Material::Pages(next), 3).unwrap();
        assert_eq!((terrain.cells[10], terrain.cells[5000]), (2, 3));
    }

    #[test]
    fn recorded_material_updates_are_reversible_and_validate_before_mutation() {
        use reverserally_engine::recording::Material;
        let full =
            json!({"schema":"combined-material-v2","generation":0,"tick":0,"full":vec![8;512*512]});
        let mut terrain = Terrain::full(&full, 0).unwrap();
        let pointer = terrain.cells.as_ptr();
        terrain
            .recorded(
                Material::Delta {
                    from_tick: 0,
                    changes: vec![(0, 12), (262143, 47)],
                },
                1,
            )
            .unwrap();
        assert_eq!((terrain.cells[0], terrain.cells[262143]), (12, 47));
        assert_eq!(terrain.cells.as_ptr(), pointer);
        let revision = terrain.revision;
        for changes in [
            vec![(0, 2), (262144, 0)],
            vec![(0, 48)],
            vec![(1, 2), (0, 2)],
        ] {
            assert!(
                terrain
                    .recorded(
                        Material::Delta {
                            from_tick: 1,
                            changes
                        },
                        2
                    )
                    .is_err()
            );
            assert_eq!((terrain.cells[0], terrain.cells[262143]), (12, 47));
            assert_eq!(terrain.revision, revision);
        }
        terrain
            .recorded(
                Material::Delta {
                    from_tick: 1,
                    changes: vec![],
                },
                2,
            )
            .unwrap();
        assert_eq!(terrain.revision, revision);
        assert!(
            terrain
                .recorded(
                    Material::Delta {
                        from_tick: 0,
                        changes: vec![]
                    },
                    1
                )
                .is_err()
        );
        terrain
            .recorded(
                Material::Delta {
                    from_tick: 2,
                    changes: vec![(0, 8), (262143, 8)],
                },
                1,
            )
            .unwrap();
        assert_eq!(terrain.cells.as_ptr(), pointer);
        assert_eq!(terrain.cells, vec![8; 512 * 512]);
    }
    #[test]
    fn combined_materials_accept_all_native_classes_and_reject_stale_packets() {
        let full = json!({"schema":"combined-material-v2","tick":0,"generation":0,
            "full":vec![0;512*512]});
        let mut terrain = Terrain::full(&full, 0).unwrap();
        let update = json!({"schema":"combined-material-v2","tick":2,"from_tick":0,
            "generation":0,"changes":[[1,1,40],[2,2,47]]});
        terrain.apply(&update, 2).unwrap();
        assert_eq!((terrain.cells[1], terrain.cells[2]), (40, 47));
        let mut invalid = update.clone();
        invalid["tick"] = json!(3);
        invalid["from_tick"] = json!(2);
        invalid["changes"] = json!([[3, 3, 48]]);
        assert!(terrain.apply(&invalid, 3).is_err());
        assert_eq!(terrain.cells[3], 0);
        invalid["changes"] = json!([]);
        invalid["generation"] = json!(1);
        assert!(terrain.apply(&invalid, 3).is_err());
    }
    #[test]
    fn ordered_updates_reset_and_stale_generation() {
        let mut full = json!({"schema":"gravel-material512-v1","tick":0,"generation":0,"full":vec![8;512*512]});
        assert!(Terrain::full(&full, 0).is_err());
        full["schema"] = json!("combined-material-v2");
        let mut terrain = Terrain::full(&full, 0).unwrap();
        let delta = json!({"schema":"combined-material-v2","tick":3,"from_tick":0,"generation":0,
            "changes":[[1,513,9],[2,513,10],[3,1025,12]]});
        terrain.apply(&delta, 3).unwrap();
        assert_eq!((terrain.cells[513], terrain.cells[1025]), (10, 12));
        assert!(terrain.apply(&delta, 3).is_err());
        terrain.reset(vec![8; 512 * 512], 1).unwrap();
        assert_eq!(terrain.cells[513], 8);
        assert!(terrain.apply(&delta, 3).is_err());
        let mut invalid = delta.clone();
        invalid["generation"] = json!(1);
        invalid["changes"] = json!([[2, 513, 10], [1, 1025, 12]]);
        assert!(terrain.apply(&invalid, 3).is_err());
        assert_eq!(terrain.cells[513], 8);
        invalid["changes"] = json!([[1, 262144, 10]]);
        assert!(terrain.apply(&invalid, 3).is_err());
        invalid["changes"] = json!([[1, 513, 48]]);
        assert!(terrain.apply(&invalid, 3).is_err());
    }
}
