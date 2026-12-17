//! Track-file record updates; SQLite retains lap and ghost history.
use serde::{Deserialize, Serialize};

/// One record: its time, holder and, where known, the car.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub driver: String,
    pub centiseconds: u64,
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub car_name: Option<String>,
    /// The car record that set it.
    #[serde(
        rename = "car_definition_hex",
        default,
        with = "crate::assets::hex_text::option"
    )]
    pub car_definition: Option<Vec<u8>>,
    /// The SD mesh lap history kept of that car, in `visual::Mesh`
    /// encoding. SQLite records carry it in place of the car record, so their
    /// car draws whatever the installed packs hold.
    #[serde(
        rename = "car_mesh_hex",
        default,
        skip_serializing_if = "Option::is_none",
        with = "crate::assets::hex_text::option"
    )]
    pub car_mesh: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colors: Option<[[u8; 3]; 2]>,
    /// The driver's helmet paint, when it differs from the secondary colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helmet_color: Option<[u8; 3]>,
}

/// A track's seven record slots, fastest first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Records {
    /// Whether the track has a record table at all.
    pub available: bool,
    pub slots: [Option<Record>; 7],
}

impl Records {
    pub fn best(&self) -> Option<&Record> {
        self.slots[0].as_ref()
    }
    /// The table of a track without records.
    pub fn unavailable() -> Self {
        Self::default()
    }
}

/// Gregorian date from the same UTC clock used for recording timestamps.
pub fn date(unix_seconds: u64) -> String {
    let days = (unix_seconds / 86400) as i64 + 719468;
    let era = days / 146097;
    let day = days - era * 146097;
    let year = (day - day / 1460 + day / 36524 - day / 146096) / 365;
    let ordinal = day - (365 * year + year / 4 - year / 100);
    let month = (5 * ordinal + 2) / 153;
    let date = ordinal - (153 * month + 2) / 5 + 1;
    let month = month + if month < 10 { 3 } else { -9 };
    let year = year + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{date:02}")
}
