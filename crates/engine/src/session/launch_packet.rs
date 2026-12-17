//! A race's launch: what presentation needs beside the native observations.
use crate::assets::visual::{self, Payload};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// The captured session metadata, every participant's car presentation and
/// the track view. The launch's land and height maps, scenery and starting
/// terrain travel beside it as its payload.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Launch {
    pub metadata: super::Metadata,
    /// Car presentations by participant ID.
    pub visuals: BTreeMap<String, visual::Car>,
    pub track: visual::TrackView,
    /// A scenario's controls; only a live session's launch has them.
    #[serde(skip)]
    pub controls: Option<Vec<Value>>,
}

impl Launch {
    /// The participant's car presentation.
    pub fn visual(&self, id: &str) -> Result<&visual::Car> {
        self.visuals
            .get(id)
            .with_context(|| format!("Missing car presentation for {id}"))
    }

    /// The form replays store: the launch without scenario controls or
    /// interned HD models, its payload as one binary field of the track view.
    pub fn stored(&self, payload: &Payload) -> Result<Value> {
        let mut metadata = serde_json::to_value(&self.metadata)?;
        if let Some(metadata) = metadata.as_object_mut() {
            metadata.remove("scenario");
            // Replays keep which HD model each car drew, not the model.
            metadata.remove("hd_models");
        }
        let mut track = serde_json::to_value(&self.track)?;
        payload.embed(&mut track);
        Ok(serde_json::json!({
            "metadata": metadata,
            "visuals": self.visuals,
            "track": track,
        }))
    }

    /// A stored launch and its payload. Playback takes the initial
    /// observations from the recording's first keyframe.
    pub fn from_stored(mut value: Value) -> Result<(Self, Payload)> {
        let payload = Payload::take(value.get_mut("track").context("Missing launch track")?)?;
        let launch = Self {
            metadata: serde_json::from_value(value["metadata"].take())
                .context("Invalid launch session metadata")?,
            visuals: serde_json::from_value(value["visuals"].take())
                .context("Invalid launch car presentations")?,
            track: serde_json::from_value(value["track"].take())
                .context("Invalid launch track view")?,
            controls: None,
        };
        Ok((launch, payload))
    }
}
