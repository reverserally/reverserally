//! Author preferences, independent of handling and player display overrides.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WheelStyle {
    #[default]
    Sphere,
    Cylinder,
    Custom,
}

/// Largest authored HD wheel radius or width, in car units.
pub const MAX_WHEEL_RADIUS: f32 = 100.;

/// A drawn size of an HD car's wheels (radius or width), independent of the
/// SD record and of physics. `All` is one value for every wheel; `Each`
/// follows the SD record's wheel order, where `None` keeps that wheel's default.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum WheelValues {
    All(f32),
    Each([Option<f32>; 4]),
}

/// Drawn wheel radius; a missing wheel keeps its SD radius.
pub type WheelRadius = WheelValues;
/// Drawn width of standard cylinder wheels; a missing wheel is as wide as its
/// drawn radius.
pub type WheelWidth = WheelValues;

impl WheelValues {
    /// The value for record wheel `wheel`, if it has one.
    pub fn get(self, wheel: usize) -> Option<f32> {
        match self {
            Self::All(r) => Some(r),
            Self::Each(each) => each.get(wheel).copied().flatten(),
        }
    }
    pub fn each(self) -> [Option<f32>; 4] {
        std::array::from_fn(|i| self.get(i))
    }
    /// Per-wheel values, or none when every wheel keeps its default.
    pub fn from_each(each: [Option<f32>; 4]) -> Option<Self> {
        each.iter().any(Option::is_some).then_some(Self::Each(each))
    }
    /// `what` names the setting in the error, such as "HD wheel radius".
    pub fn validate(self, what: &str) -> Result<()> {
        let valid = |r: f32| r > 0. && r <= MAX_WHEEL_RADIUS;
        ensure!(
            match self {
                Self::All(r) => valid(r),
                Self::Each(each) =>
                    each.iter().any(Option::is_some) && each.iter().flatten().all(|&r| valid(r)),
            },
            "Invalid {what}"
        );
        Ok(())
    }
}

/// How the game draws the rim on a standard cylinder wheel's outer face.
/// Builds reject styles they do not know.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RimStyle {
    /// No rim: the plain tyre. Lets a manifest cancel a GLB's rim.
    #[default]
    None,
    /// A flat disc in the rim colour, centred on the outer face.
    Disc,
}

/// Rim size, as a fraction of the drawn radius, when a style omits it.
pub const DEFAULT_RIM_SIZE: f32 = 0.6;
/// Rim palette entry when a style omits it: the driver's secondary colour.
pub const DEFAULT_RIM_COLOR: u8 = 4;

/// A rim on the outer face of every standard cylinder wheel. Authored as
/// `{"style":"disc","size":0.6,"color":4,"hole":0.2}`, where size and colour
/// default to [DEFAULT_RIM_SIZE] and [DEFAULT_RIM_COLOR] and the hole is
/// optional; reading fills in the defaults, so a stored model carries the
/// resolved values.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WheelRim {
    pub style: RimStyle,
    /// Fraction of the drawn radius, above 0 and at most 1. At 1 the whole
    /// outer face takes the rim colour.
    #[serde(default = "default_rim_size")]
    pub size: f32,
    /// Palette entry, painted as HD palette paint is: entries 0..7 follow the
    /// driver's colours, 4 being the secondary colour itself.
    #[serde(default = "default_rim_color")]
    pub color: u8,
    /// A hole in the middle of the disc, as a fraction of the drawn radius,
    /// above 0 and below [Self::size]. The tyre face shows through it. Being
    /// round, it needs no wheel rotation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hole: Option<f32>,
}

fn default_rim_size() -> f32 {
    DEFAULT_RIM_SIZE
}
fn default_rim_color() -> u8 {
    DEFAULT_RIM_COLOR
}

impl Default for WheelRim {
    fn default() -> Self {
        Self {
            style: RimStyle::Disc,
            size: DEFAULT_RIM_SIZE,
            color: DEFAULT_RIM_COLOR,
            hole: None,
        }
    }
}

impl WheelRim {
    pub fn validate(self) -> Result<()> {
        ensure!(
            self.size > 0. && self.size <= 1.,
            "Invalid HD rim size; use a fraction of the wheel radius above 0 and at most 1"
        );
        ensure!(
            self.hole.is_none_or(|h| h > 0. && h < self.size),
            "Invalid HD rim hole; use a fraction of the wheel radius above 0 and below the rim size"
        );
        Ok(())
    }
    /// The rim a model stores: none for [RimStyle::None].
    pub fn shown(self) -> Option<Self> {
        (self.style != RimStyle::None).then_some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::PART;
    use super::*;

    fn fixture() -> (Value, Vec<u8>, Entry, Vec<u8>) {
        let (legacy, entry) = super::super::tests::fixture();
        let bytes = super::super::tests::GLB;
        let n = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let mut doc: Value = serde_json::from_slice(&bytes[20..20 + n]).unwrap();
        super::super::tests::shorten(&mut doc);
        let body = doc["nodes"][0].clone();
        let mut wheels = body.clone();
        wheels["extras"] = serde_json::json!({"rr_part":"wheels"});
        let mut head = body.clone();
        head["extras"] = serde_json::json!({"rr_part":"head"});
        doc["nodes"] = serde_json::json!([
            {"children":[1,2,3],"extras":{"rr_wheel_style":"cylinder","rr_head_style":"sphere"}},
            body, wheels, head
        ]);
        doc["scenes"][0]["nodes"] = serde_json::json!([0]);
        (doc, bytes[28 + n..].to_vec(), entry, legacy)
    }

    fn encode(doc: &Value, bin: &[u8]) -> Vec<u8> {
        let mut json = serde_json::to_vec(doc).unwrap();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let mut bytes = b"glTF".to_vec();
        bytes.extend(2u32.to_le_bytes());
        bytes.extend(((28 + json.len() + bin.len()) as u32).to_le_bytes());
        bytes.extend((json.len() as u32).to_le_bytes());
        bytes.extend(b"JSON");
        bytes.extend(json);
        bytes.extend((bin.len() as u32).to_le_bytes());
        bytes.extend(b"BIN\0");
        bytes.extend(bin);
        bytes
    }

    #[test]
    fn glb_styles_load_from_pack_and_respect_player_overrides() {
        let (mut doc, bin, entry, legacy) = fixture();
        for wheels in [WheelStyle::Sphere, WheelStyle::Cylinder, WheelStyle::Custom] {
            for head in [HeadStyle::Sphere, HeadStyle::Custom] {
                doc["nodes"][0]["extras"]["rr_wheel_style"] = serde_json::to_value(wheels).unwrap();
                doc["nodes"][0]["extras"]["rr_head_style"] = serde_json::to_value(head).unwrap();
                let glb = encode(&doc, &bin);
                let metadata = Entry {
                    payload_length: glb.len(),
                    payload_sha256: sha256(&glb),
                    ..entry.clone()
                };
                let bytes = append(
                    &legacy,
                    &Manifest {
                        models: vec![metadata],
                    },
                    &glb,
                )
                .unwrap();
                let cars = crate::assets::car::decode_pack(&bytes).unwrap();
                let model = cars[0].hd.as_ref().unwrap();
                assert_eq!(model.indices.len() / 3, PART * 3); // Includes hidden source parts.
                for force_wheels in [false, true] {
                    for force_head in [false, true] {
                        let mut selected = model.clone();
                        selected.select_parts(!force_wheels, !force_head);
                        selected.validate().unwrap();
                        assert_eq!(
                            selected.wheel_style,
                            if force_wheels {
                                WheelStyle::Sphere
                            } else {
                                wheels
                            }
                        );
                        assert_eq!(
                            selected.head_style,
                            if force_head { HeadStyle::Sphere } else { head }
                        );
                        assert_eq!(
                            selected.parts.contains(&Part::Wheels),
                            !force_wheels && wheels == WheelStyle::Custom
                        );
                        assert_eq!(
                            selected.parts.contains(&Part::Head),
                            !force_head && head == HeadStyle::Custom
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn style_metadata_validation_overrides_and_missing_custom_parts() {
        let (mut doc, bin, mut entry, _) = fixture();
        entry.wheel_style = Some(WheelStyle::Sphere);
        entry.head_style = Some(HeadStyle::Custom);
        let model = decode_glb(&encode(&doc, &bin), &entry).unwrap();
        assert_eq!(model.wheel_style, WheelStyle::Sphere);
        assert_eq!(model.head_style, HeadStyle::Custom);
        doc["nodes"][0]["children"] = serde_json::json!([1]);
        entry.wheel_style = Some(WheelStyle::Custom);
        let mut fallback = decode_glb(&encode(&doc, &bin), &entry).unwrap();
        fallback.select_parts(true, true);
        assert_eq!(fallback.wheel_style, WheelStyle::Sphere);
        assert_eq!(fallback.head_style, HeadStyle::Sphere);
        assert_eq!(fallback.paints.len(), PART);

        doc["nodes"][1]["extras"]["rr_wheel_style"] = "sphere".into();
        assert!(
            decode_glb(&encode(&doc, &bin), &entry)
                .unwrap_err()
                .to_string()
                .contains("root")
        );
        doc["nodes"][1]["extras"] = serde_json::json!({});
        for invalid in [
            serde_json::json!("torus"),
            serde_json::json!(12),
            Value::Null,
        ] {
            doc["nodes"][0]["extras"]["rr_wheel_style"] = invalid;
            assert!(decode_glb(&encode(&doc, &bin), &entry).is_err());
        }
        doc["nodes"][0]["extras"]["rr_wheel_style"] = "cylinder".into();
        doc["nodes"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"extras":{"rr_wheel_style":"sphere"}}));
        doc["scenes"][0]["nodes"] = serde_json::json!([0, 4]);
        assert!(
            decode_glb(&encode(&doc, &bin), &entry)
                .unwrap_err()
                .to_string()
                .contains("Conflicting")
        );
        doc["nodes"][4]["extras"]["rr_wheel_style"] = "cylinder".into();
        assert!(decode_glb(&encode(&doc, &bin), &entry).is_ok());
        doc["nodes"][0]["extras"]["rr_wheel_radius"] = 0.51.into();
        assert_eq!(
            decode_glb(&encode(&doc, &bin), &entry)
                .unwrap()
                .wheel_radius,
            Some(WheelRadius::All(0.51))
        );
        for radius in [0., -0.1, 101.] {
            doc["nodes"][0]["extras"]["rr_wheel_radius"] = radius.into();
            assert!(decode_glb(&encode(&doc, &bin), &entry).is_err());
        }
    }

    #[test]
    fn wheel_radius_is_one_value_or_four_and_the_manifest_replaces_it() {
        let (mut doc, bin, mut entry, _) = fixture();
        let decode = |doc: &Value, entry: &Entry| decode_glb(&encode(doc, &bin), entry);
        let each = [Some(0.51), Some(0.51), Some(0.495), None];
        doc["nodes"][0]["extras"]["rr_wheel_radius"] = serde_json::json!([0.51, 0.51, 0.495, null]);
        let model = decode(&doc, &entry).unwrap();
        assert_eq!(model.wheel_radius, Some(WheelRadius::Each(each)));
        assert_eq!(
            (0..5).map(|i| model.wheel_radius(i)).collect::<Vec<_>>(),
            [Some(0.51), Some(0.51), Some(0.495), None, None]
        );
        // The stored model keeps the authored form, so released single
        // values keep their JSON and model identity.
        assert_eq!(
            serde_json::to_string(&model.wheel_radius).unwrap(),
            "[0.51,0.51,0.495,null]"
        );
        let mut single = model.clone();
        single.wheel_radius = Some(WheelRadius::All(0.51));
        let json = serde_json::to_value(&single).unwrap();
        assert!(json["wheel_radius"].is_number());
        assert_eq!(serde_json::from_value::<Model>(json).unwrap(), single);
        for invalid in [
            serde_json::json!([0.5, 0.5, 0.5]),
            serde_json::json!([0.5, 0.5, 0.5, 0.5, 0.5]),
            serde_json::json!([null, null, null, null]),
            serde_json::json!([0.5, 0., 0.5, 0.5]),
            serde_json::json!([0.5, 0.5, 101., 0.5]),
            serde_json::json!("0.5"),
            serde_json::json!({"all": 0.5}),
        ] {
            doc["nodes"][0]["extras"]["rr_wheel_radius"] = invalid.clone();
            assert!(decode(&doc, &entry).is_err(), "{invalid}");
        }

        // A manifest value replaces the GLB's as a whole, either form.
        doc["nodes"][0]["extras"]["rr_wheel_radius"] = 0.51.into();
        entry.wheel_radius = Some(WheelRadius::Each([None, None, Some(0.45), Some(0.45)]));
        let (model, source) = decode_glb_with_styles(&encode(&doc, &bin), &entry).unwrap();
        assert_eq!(model.wheel_radius, entry.wheel_radius);
        assert_eq!(source.wheel_radius, Some(WheelRadius::All(0.51)));
        let manifest: Entry = serde_json::from_value(serde_json::json!({
            "car_index":0,"appearance_sha256":"","payload_offset":0,"payload_length":0,
            "payload_sha256":"","wheel_radius":[null,null,0.45,0.45]}))
        .unwrap();
        assert_eq!(manifest.wheel_radius, entry.wheel_radius);
        entry.wheel_radius = Some(WheelRadius::All(0.));
        assert!(decode(&doc, &entry).is_err());
        doc["nodes"][0]["extras"]
            .as_object_mut()
            .unwrap()
            .remove("rr_wheel_radius");
        entry.wheel_radius = Some(WheelRadius::All(0.5));
        assert_eq!(
            decode(&doc, &entry).unwrap().wheel_radius,
            entry.wheel_radius
        );
    }

    #[test]
    fn wheel_width_and_rim_resolve_defaults_reject_unknowns_and_the_manifest_replaces_them() {
        use serde_json::json;
        let (mut doc, bin, mut entry, _) = fixture();
        let decode = |doc: &Value, entry: &Entry| decode_glb(&encode(doc, &bin), entry);
        // Unset, the stored model carries neither, so its JSON and identity
        // stay what earlier builds stored.
        let plain = decode(&doc, &entry).unwrap();
        assert_eq!((plain.wheel_width, plain.wheel_rim), (None, None));
        let json = serde_json::to_value(&plain).unwrap();
        assert!(json.get("wheel_width").is_none() && json.get("wheel_rim").is_none());

        // Width takes the radius's forms; null keeps a wheel at its drawn radius.
        fn extras(doc: &mut Value) -> &mut serde_json::Map<String, Value> {
            doc["nodes"][0]["extras"].as_object_mut().unwrap()
        }
        extras(&mut doc).insert("rr_wheel_width".into(), json!(0.3));
        assert_eq!(
            decode(&doc, &entry).unwrap().wheel_width,
            Some(WheelWidth::All(0.3))
        );
        extras(&mut doc).insert("rr_wheel_width".into(), json!([0.3, 0.3, null, 0.35]));
        let model = decode(&doc, &entry).unwrap();
        assert_eq!(
            (0..4).map(|i| model.wheel_width(i)).collect::<Vec<_>>(),
            [Some(0.3), Some(0.3), None, Some(0.35)]
        );
        for invalid in [
            json!(0.),
            json!(-0.2),
            json!(101.),
            json!([null, null, null, null]),
            json!([0.3, 0.3, 0.3]),
            json!("0.3"),
        ] {
            extras(&mut doc).insert("rr_wheel_width".into(), invalid.clone());
            assert!(decode(&doc, &entry).is_err(), "width {invalid}");
        }
        extras(&mut doc).remove("rr_wheel_width");

        // A rim names its style; size and colour default and are stored resolved.
        extras(&mut doc).insert("rr_wheel_rim".into(), json!({"style":"disc"}));
        let model = decode(&doc, &entry).unwrap();
        let resolved = WheelRim {
            style: RimStyle::Disc,
            size: DEFAULT_RIM_SIZE,
            color: DEFAULT_RIM_COLOR,
            hole: None,
        };
        assert_eq!(model.wheel_rim, Some(resolved));
        assert_eq!((DEFAULT_RIM_SIZE, DEFAULT_RIM_COLOR), (0.6, 4));
        assert_eq!(
            serde_json::to_value(&model).unwrap()["wheel_rim"],
            json!({"style":"disc","size":0.6f32,"color":4})
        );
        let round: Model = serde_json::from_value(serde_json::to_value(&model).unwrap()).unwrap();
        assert_eq!(round, model);
        extras(&mut doc).insert(
            "rr_wheel_rim".into(),
            json!({"style":"disc","size":1,"color":29}),
        );
        assert_eq!(
            decode(&doc, &entry).unwrap().wheel_rim,
            Some(WheelRim {
                size: 1.,
                color: 29,
                ..resolved
            })
        );
        // An optional hole, a fraction of the radius inside the rim.
        extras(&mut doc).insert("rr_wheel_rim".into(), json!({"style":"disc","hole":0.2}));
        let holed = decode(&doc, &entry).unwrap().wheel_rim.unwrap();
        assert_eq!(
            holed,
            WheelRim {
                hole: Some(0.2),
                ..resolved
            }
        );
        assert_eq!(
            serde_json::to_value(holed).unwrap(),
            json!({"style":"disc","size":0.6f32,"color":4,"hole":0.2f32})
        );
        // An explicit none is no rim.
        extras(&mut doc).insert("rr_wheel_rim".into(), json!({"style":"none","size":0.5}));
        assert_eq!(decode(&doc, &entry).unwrap().wheel_rim, None);
        for invalid in [
            json!({"style":"spokes"}),
            json!({"style":"Disc"}),
            json!({"size":0.5}),
            json!({"style":"disc","size":0}),
            json!({"style":"disc","size":-0.5}),
            json!({"style":"disc","size":1.01}),
            json!({"style":"disc","color":256}),
            json!({"style":"disc","color":-1}),
            json!({"style":"disc","hole":0}),
            json!({"style":"disc","hole":-0.1}),
            json!({"style":"disc","hole":0.6}),
            json!({"style":"disc","size":0.5,"hole":0.7}),
            json!({"style":"disc","size":1,"hole":1}),
            json!({"style":"disc","hole":"0.2"}),
            json!({"style":"disc","shape":"round"}),
            json!("disc"),
        ] {
            extras(&mut doc).insert("rr_wheel_rim".into(), invalid.clone());
            assert!(decode(&doc, &entry).is_err(), "rim {invalid}");
        }
        // Only scene roots may declare them.
        extras(&mut doc).remove("rr_wheel_rim");
        doc["nodes"][1]["extras"]["rr_wheel_rim"] = json!({"style":"disc"});
        assert!(decode(&doc, &entry).is_err());
        doc["nodes"][1]["extras"]
            .as_object_mut()
            .unwrap()
            .remove("rr_wheel_rim");

        // Manifest values replace the GLB's as a whole; style none removes a
        // GLB rim, while the source keeps what the GLB declared.
        extras(&mut doc).insert("rr_wheel_width".into(), json!(0.3));
        extras(&mut doc).insert(
            "rr_wheel_rim".into(),
            json!({"style":"disc","size":0.5,"color":7}),
        );
        let manifest: Entry = serde_json::from_value(json!({
            "car_index":0,"appearance_sha256":"","payload_offset":0,"payload_length":0,
            "payload_sha256":"","wheel_width":[null,null,0.25,0.25],
            "wheel_rim":{"style":"disc"}}))
        .unwrap();
        entry.wheel_width = manifest.wheel_width;
        entry.wheel_rim = manifest.wheel_rim;
        let (model, source) = decode_glb_with_styles(&encode(&doc, &bin), &entry).unwrap();
        assert_eq!(
            model.wheel_width,
            Some(WheelWidth::Each([None, None, Some(0.25), Some(0.25)]))
        );
        assert_eq!(model.wheel_rim, Some(resolved));
        assert_eq!(source.wheel_width, Some(WheelWidth::All(0.3)));
        assert_eq!(source.wheel_rim.unwrap().color, 7);
        entry.wheel_rim = Some(WheelRim {
            style: RimStyle::None,
            ..resolved
        });
        assert_eq!(decode(&doc, &entry).unwrap().wheel_rim, None);
        entry.wheel_rim = Some(WheelRim {
            size: 0.,
            ..resolved
        });
        assert!(decode(&doc, &entry).is_err());
        entry.wheel_rim = None;
        entry.wheel_width = Some(WheelWidth::All(0.));
        assert!(decode(&doc, &entry).is_err());
        assert!(
            serde_json::from_value::<Entry>(json!({
                "car_index":0,"appearance_sha256":"","payload_offset":0,"payload_length":0,
                "payload_sha256":"","wheel_rim":{"style":"spokes"}}))
            .is_err()
        );

        // A stored model never holds a rim without a style.
        let mut stored = plain.clone();
        stored.wheel_rim = Some(WheelRim {
            style: RimStyle::None,
            ..resolved
        });
        assert!(stored.validate().is_err());
        stored.wheel_rim = Some(resolved);
        stored.wheel_width = Some(WheelWidth::Each([None; 4]));
        assert!(stored.validate().is_err());
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HeadStyle {
    #[default]
    Sphere,
    Custom,
}

/// Only active scene roots may declare model-wide preferences. Multiple roots
/// can repeat a choice, but conflicting declarations are authoring errors.
pub(super) fn preferences(
    doc: &Value,
    roots: &[Value],
    seen: &BTreeSet<usize>,
) -> Result<Preferences> {
    let roots = roots.iter().map(number).collect::<Result<BTreeSet<_>>>()?;
    fn read<T: serde::de::DeserializeOwned + Copy + PartialEq>(
        doc: &Value,
        roots: &BTreeSet<usize>,
        seen: &BTreeSet<usize>,
        key: &str,
    ) -> Result<Option<T>> {
        let mut choice = None;
        for &i in seen {
            if let Some(value) = at(doc, "nodes", i)?["extras"].get(key) {
                ensure!(roots.contains(&i), "{key} must be on a scene root object");
                let value: T = serde_json::from_value(value.clone())
                    .with_context(|| format!("Invalid {key}"))?;
                ensure!(
                    choice.is_none_or(|c| c == value),
                    "Conflicting {key} values"
                );
                choice = Some(value);
            }
        }
        Ok(choice)
    }
    Ok(Preferences {
        wheels: read(doc, &roots, seen, "rr_wheel_style")?,
        head: read(doc, &roots, seen, "rr_head_style")?,
        wheel_radius: read(doc, &roots, seen, "rr_wheel_radius")?,
        wheel_width: read(doc, &roots, seen, "rr_wheel_width")?,
        wheel_rim: read(doc, &roots, seen, "rr_wheel_rim")?,
    })
}

/// A GLB's scene-root preferences, each unset unless declared.
pub(super) struct Preferences {
    pub wheels: Option<WheelStyle>,
    pub head: Option<HeadStyle>,
    pub wheel_radius: Option<WheelRadius>,
    pub wheel_width: Option<WheelWidth>,
    pub wheel_rim: Option<WheelRim>,
}
