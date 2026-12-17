/// The ticks between a completed lap's timing lines, from the gate events up
/// to its finish crossing: the finish line's sector last. Empty unless the
/// lap crossed every line in order, as a lap that started midway did not.
pub fn sectors(
    events: &[crate::race::GateEvent],
    gates: usize,
    completed: Option<u32>,
    duration: u64,
) -> Vec<u64> {
    let finish = events
        .iter()
        .rposition(|e| e.gate == gates && completed.is_none_or(|laps| e.completed_laps == laps));
    let Some((end, start)) =
        finish.and_then(|end| Some((end, events[end].tick.checked_sub(duration)?)))
    else {
        return Vec::new();
    };
    if end + 1 < gates {
        return Vec::new();
    }
    let lines = &events[end + 1 - gates..=end];
    let mut previous = start;
    let mut ticks = Vec::with_capacity(gates);
    for (index, line) in lines.iter().enumerate() {
        if line.gate != index + 1 || line.tick < previous {
            return Vec::new();
        }
        ticks.push(line.tick - previous);
        previous = line.tick;
    }
    ticks
}
