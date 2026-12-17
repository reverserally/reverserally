#[cfg(test)]
mod tests {
    use crate::assets::visual;
    use crate::session::Launch;
    use std::collections::BTreeMap;
    use visual::Payload;

    /// LAN welcomes, checkpoints and replays carry launches in the recording
    /// value encoding, including GR1 moving-object styles by object index.
    #[test]
    fn launches_with_gr1_moving_styles_cross_the_typed_encoding() {
        let presentation = crate::lan::Presentation {
            launch: Launch {
                metadata: crate::session::metadata::test_metadata(),
                visuals: BTreeMap::new(),
                track: visual::TrackView {
                    gr1_moving_styles: [(6, 1), (12, 2)].into(),
                    ..Default::default()
                },
                controls: None,
            },
            payload: Payload::default(),
        };
        let bytes = crate::recording::encode_typed(&presentation).unwrap();
        assert_eq!(
            crate::recording::decode_typed::<crate::lan::Presentation>(&bytes).unwrap(),
            presentation
        );
    }
}
