use serde_json::{Value, json};
use std::path::PathBuf;

pub(crate) fn directory() -> PathBuf {
    std::path::PathBuf::from(env!("GAME_ROOT")).join("schemas")
}

/// Every object schema that lists properties and does not say otherwise
/// refuses the rest.
fn strict(schema: &mut Value) {
    match schema {
        Value::Object(map) => {
            if map.get("type") == Some(&json!("object"))
                && map.contains_key("properties")
                && !map.contains_key("additionalProperties")
            {
                map.insert("additionalProperties".into(), Value::Bool(false));
            }
            map.values_mut().for_each(strict);
        }
        Value::Array(items) => items.iter_mut().for_each(strict),
        _ => {}
    }
}

pub(crate) fn validate(name: &str, value: &Value, strictly: bool) -> Result<(), String> {
    let mut compiler = boon::Compiler::new();
    for entry in std::fs::read_dir(directory()).unwrap() {
        let path = entry.unwrap().path();
        let mut schema: Value = serde_json::from_slice(&std::fs::read(&path).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        if strictly {
            strict(&mut schema);
        }
        let file = path.file_name().unwrap().to_str().unwrap();
        compiler
            .add_resource(&format!("file:///rr-schemas/{file}"), schema)
            .unwrap();
    }
    let mut schemas = boon::Schemas::new();
    let index = compiler
        .compile(&format!("file:///rr-schemas/{name}"), &mut schemas)
        .unwrap_or_else(|e| panic!("{name}: {e:#}"));
    schemas.validate(value, index).map_err(|e| format!("{e:#}"))
}

/// Panic unless `value` matches the strict copy of `schemas/<name>`.
pub fn assert_valid(name: &str, value: &Value) {
    if let Err(error) = validate(name, value, true) {
        panic!("{name}: {error}\n{value:#}");
    }
}
