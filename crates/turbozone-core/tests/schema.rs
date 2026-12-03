//! Guards the editor-facing schema against a Schemars annotation pitfall.
//!
//! Size fields override their schema with `with = "Option<[i32; 2]>"` to
//! express element ranges. That override must keep optional sizes nullable and
//! out of `required`; otherwise editors flag valid configs that omit a bound.

use turbozone_core::*;

use schemars::Schema;
use schemars::generate::SchemaSettings;
use serde_json::json;

/// Derives the editor-facing schema with the same input-oriented settings as
/// generation.
fn config_schema() -> Schema {
    SchemaSettings::draft2020_12()
        .for_deserialize()
        .into_generator()
        .into_root_schema_for::<Config>()
}

/// Guards against making sizes required when annotating their array elements.
#[test]
fn optional_size_arrays_remain_nullable_and_not_required() {
    let schema = config_schema();
    for (definition, fields) in [
        ("ResizeSelector", ["default", "min", "max"].as_slice()),
        ("WindowFilter", ["min", "max"].as_slice()),
    ] {
        let object = &schema.as_value()["$defs"][definition];
        for field in fields {
            let types = object["properties"][field]["type"].as_array().unwrap();
            assert!(
                types.contains(&json!("array"))
                    && types.contains(&json!("null")));
            assert!(
                !object["required"]
                    .as_array()
                    .is_some_and(|required| required.contains(&json!(field)))
            );
        }
    }
}
