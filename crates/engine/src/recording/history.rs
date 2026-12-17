//! Append-only typed race evidence, separate from the bounded per-tick world image.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GateEvent {
    pub tick: u64,
    /// One-based gate index; the final gate is the finish line.
    pub gate: usize,
    pub completed_laps: u32,
    pub crossing_fraction: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PlayerGateEvent {
    pub player: String,
    #[serde(flatten)]
    pub event: GateEvent,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Driver {
    pub start_tick: u64,
    pub lap_ticks: Vec<u64>,
    pub events: Vec<GateEvent>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct History {
    pub ids: Vec<String>,
    pub drivers: Vec<Driver>,
    pub events: Vec<PlayerGateEvent>,
}

pub(super) fn decode_events(bytes: &[u8]) -> Result<Vec<PlayerGateEvent>> {
    Ok(typed::decode::<Option<Vec<PlayerGateEvent>>>(bytes)?.unwrap_or_default())
}

impl History {
    pub fn from_header(header: &Value) -> Result<Self> {
        let history = match header.get("race_history") {
            Some(value) => Self::deserialize(value)?,
            None => Self::default(),
        };
        ensure!(
            history.ids.len() == history.drivers.len(),
            "Race history roster differs"
        );
        ensure!(
            history.ids.len() <= crate::physics::world::MAX_DRIVERS,
            "Race history roster too large"
        );
        Ok(history)
    }

    pub fn append(&mut self, events: &[PlayerGateEvent]) -> Result<()> {
        for event in events {
            let slot = self
                .ids
                .iter()
                .position(|id| *id == event.player)
                .context("Unknown race journal driver")?;
            let driver = &mut self.drivers[slot];
            let gate = &event.event;
            let tick = gate.tick;
            let laps = gate.completed_laps as usize;
            ensure!(
                laps == driver.lap_ticks.len() || laps == driver.lap_ticks.len() + 1,
                "Nonconsecutive race journal lap"
            );
            ensure!(
                tick >= driver.start_tick
                    && driver.events.last().is_none_or(|last| last.tick <= tick),
                "Nonconsecutive race journal event"
            );
            if laps > driver.lap_ticks.len() {
                let previous = driver
                    .events
                    .iter()
                    .rev()
                    .find(|e| e.completed_laps as usize == laps - 1 && e.gate == gate.gate)
                    .map_or(driver.start_tick, |e| e.tick);
                driver.lap_ticks.push(
                    tick.checked_sub(previous)
                        .context("Invalid lap journal clock")?,
                );
            }
            driver.events.push(gate.clone());
            self.events.push(event.clone());
        }
        Ok(())
    }

    pub fn undo(&mut self, events: &[PlayerGateEvent]) -> Result<()> {
        for event in events.iter().rev() {
            ensure!(
                self.events.last() == Some(event),
                "Race journal reverse differs"
            );
            let slot = self
                .ids
                .iter()
                .position(|id| *id == event.player)
                .context("Unknown race journal driver")?;
            let driver = &mut self.drivers[slot];
            let removed = driver.events.pop().context("Missing reverse race event")?;
            let laps = removed.completed_laps;
            let previous = driver.events.last().map_or(0, |e| e.completed_laps);
            if previous < laps {
                driver.lap_ticks.pop().context("Missing reverse lap time")?;
            }
            self.events.pop();
        }
        Ok(())
    }
}

pub(super) fn keyframe(initial: &[u8], image: &[u8], history: &History) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    blob(&mut out, &delta(initial, image)?)?;
    blob(&mut out, &encode_typed(history)?)?;
    Ok(out)
}

pub(super) fn restore(initial: &[u8], data: &[u8]) -> Result<(Vec<u8>, History)> {
    let mut c = Cursor::new(data);
    let patch = slice(&mut c)?;
    let history = typed::decode(slice(&mut c)?)?;
    ensure!(c.position() == data.len() as u64, "Trailing keyframe data");
    let mut image = initial.to_vec();
    apply(&mut image, patch)?;
    Ok((image, history))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journal_survives_keyframe_seeks_reverse_export_and_prefix_branching() {
        let root = std::env::temp_dir().join(format!(
            "rrr-journal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join("source.rrr");
        let history = History {
            ids: vec!["driver".into()],
            drivers: vec![Driver::default()],
            events: vec![],
        };
        let header = json!({"compatibility":COMPATIBILITY,"observation_schema":5,"schema":{"fields":[["/test","raw"]],"constants":[]},"race_history":history});
        let mut writer = Writer::new(&path, header, vec![0]).unwrap();
        let mut states = vec![history];
        for tick in 1..=1100 {
            let events = if tick % 100 == 0 {
                json!([{"player":"driver","tick":tick,
                "gate":if tick % 200 == 0 {2} else {1},"completed_laps":tick/200,"crossing_fraction":0.5}])
            } else {
                json!([])
            };
            let mut history = states.last().unwrap().clone();
            history
                .append(&serde_json::from_value::<Vec<PlayerGateEvent>>(events.clone()).unwrap())
                .unwrap();
            if tick % 200 == 0 {
                let reference = serde_json::to_value(&history).unwrap();
                let bytes = encode_typed(&history).unwrap();
                assert_eq!(bytes, encode_value(&reference).unwrap());
                assert_eq!(typed::decode::<History>(&bytes).unwrap(), history);
            }
            states.push(history);
            writer
                .push_blocking(tick, vec![tick as u8], json!({"race":events}))
                .unwrap();
        }
        writer.finish("completed").unwrap();
        let mut reader = Reader::open_verified(&path).unwrap();
        for tick in [1100, 1099, 1000, 999, 501, 500, 499, 0, 550, 551] {
            reader.seek(tick).unwrap();
            assert_eq!(reader.history, states[tick as usize], "tick {tick}");
        }
        let exported = root.join("exported.rrr");
        reader.save(&exported).unwrap().recv().unwrap().unwrap();
        let mut exported = Reader::open_verified(&exported).unwrap();
        exported.seek(1100).unwrap();
        assert_eq!(exported.history, states[1100]);
        reader.seek(550).unwrap();
        let prefix = Prefix::open(&path, 550, reader.image.clone()).unwrap();
        let branched = root.join("branch.rrr");
        let mut branch = Writer::from_prefix(&branched, prefix, false).unwrap();
        let event = json!([{"player":"driver","tick":551,"gate":2,"completed_laps":3,"crossing_fraction":0.25}]);
        branch
            .push_blocking(551, vec![99], json!({"race":event}))
            .unwrap();
        branch.finish("completed").unwrap();
        let mut branch = Reader::open_verified(&branched).unwrap();
        branch.seek(551).unwrap();
        let mut expected = states[550].clone();
        expected
            .append(&serde_json::from_value::<Vec<PlayerGateEvent>>(event.clone()).unwrap())
            .unwrap();
        assert_eq!(branch.history, expected);
        branch.seek(550).unwrap();
        assert_eq!(branch.history, states[550]);
        drop((reader, exported, branch));
        fs::remove_dir_all(root).unwrap();
    }
}
