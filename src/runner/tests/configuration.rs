use super::*;

fn schema() -> Value {
    json!({"type":"object","additionalProperties":false,"required":["api_key"],"properties":{
        "api_key":{"type":"string","title":"API Key","writeOnly":true,"minLength":1,"pattern":"\\S"},
        "language":{"type":"string","default":"zh-CN","enum":["zh-CN","en-US"]},
        "cache":{"type":"object","default":{},"additionalProperties":false,"properties":{"enabled":{"type":"boolean","default":true},"ttl":{"type":"integer","minimum":0,"maximum":300,"default":30}}},
        "channels":{"type":"array","default":[{}],"maxItems":2,"items":{"type":"object","additionalProperties":false,"properties":{"enabled":{"type":"boolean","default":false}}}}
    }})
}

fn source(schema: Option<Value>) -> String {
    let declaration = schema
        .map(|s| format!("export const config_schema={s};"))
        .unwrap_or_default();
    format!(
        r#"{declaration}
        export const manifest={{id:'fixture',name:'Fixture',version:'1',category:'video',domains:['example.com']}};
        export function search(ctx){{return [{{id:'1',media_type:'movie',title:JSON.stringify({{language:ctx.config.language,cache:ctx.config.cache,channels:ctx.config.channels}}),overview:String(ctx.config.api_key?.length||0),homepage:'https://example.com/1'}}]}}
        export function details(){{return {{id:'1',media_type:'movie',title:'Details',homepage:'https://example.com/1'}}}}
    "#
    )
}

fn configured(schema: Option<Value>, config: Value) -> Result<Value> {
    let source = source(schema);
    let manifest = inspect(&source, Duration::from_millis(500))?;
    run(
        &Script { source, manifest },
        "search",
        json!({"config":config}),
        Duration::from_secs(1),
    )
}

#[test]
fn declaration_is_discoverable_and_defaults_apply_without_overwriting_explicit_values() {
    let manifest = inspect(&source(Some(schema())), Duration::from_millis(500)).unwrap();
    assert_eq!(
        manifest.config_schema.as_ref().unwrap()["properties"]["api_key"]["writeOnly"],
        true
    );
    assert!(
        !serde_json::to_string(&manifest)
            .unwrap()
            .contains("fixture-private-key")
    );
    let result = configured(Some(schema()), json!({"api_key":"fixture-private-key"})).unwrap();
    let actual: Value = serde_json::from_str(result[0]["title"].as_str().unwrap()).unwrap();
    assert_eq!(
        actual,
        json!({"language":"zh-CN","cache":{"enabled":true,"ttl":30},"channels":[{"enabled":false}]})
    );
    let result = configured(Some(schema()), json!({"api_key":"fixture-private-key","language":"en-US","cache":{"enabled":false,"ttl":0},"channels":[]})).unwrap();
    let actual: Value = serde_json::from_str(result[0]["title"].as_str().unwrap()).unwrap();
    assert_eq!(
        actual,
        json!({"language":"en-US","cache":{"enabled":false,"ttl":0},"channels":[]})
    );
}

#[test]
fn required_types_patterns_enums_ranges_and_unknown_fields_are_validated_without_values_in_errors()
{
    for invalid in [
        json!({}),
        json!({"api_key":""}),
        json!({"api_key":"   "}),
        json!({"api_key":123}),
        json!({"api_key":"key","language":"PRIVATE-SUPPLIED-VALUE"}),
        json!({"api_key":"key","cache":{"ttl":-1}}),
        json!({"api_key":"key","cache":{"ttl":301}}),
        json!({"api_key":"key","cache":{"ttl":2.5}}),
        json!({"api_key":"key","cache":{"enabled":"false"}}),
        json!({"api_key":"key","channels":[{},{},{}]}),
        json!({"api_key":"key","unexpected":"PRIVATE-SUPPLIED-VALUE"}),
        json!({"api_key":"a".repeat(33000)}),
        Value::Null,
        json!([]),
    ] {
        let error = configured(Some(schema()), invalid).unwrap_err();
        let message = format!("{error:#}");
        assert!(!message.contains("PRIVATE-SUPPLIED-VALUE"));
    }
}

#[test]
fn invalid_declarations_and_external_references_are_rejected_on_inspection() {
    for invalid in [
        json!({"type":"string"}),
        json!({"type":"object","properties":{"key":{"type":"unsupported"}}}),
        json!({"type":"object","properties":{},"required":["not_declared"]}),
        json!({"type":"object","properties":{"key":{"type":"string","default":42}}}),
        json!({"type":"object","properties":{"key":{"type":"string","pattern":"["}}}),
        json!({"type":"object","properties":{"key":{"type":"string","writeOnly":"yes"}}}),
        json!({"type":"object","properties":{"__proto__":{"type":"string"}}}),
        json!({"type":"object","properties":{},"$ref":"https://example.com/schema.json"}),
    ] {
        assert!(
            inspect(&source(Some(invalid.clone())), Duration::from_millis(500)).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn scripts_without_a_schema_accept_empty_configuration_only() {
    assert!(configured(None, json!({})).is_ok());
    assert!(configured(None, json!({"api_key":"undeclared"})).is_err());
}
