use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;

pub fn render_value(
    value: &Value,
    params: &HashMap<String, String>,
    query: &HashMap<String, String>,
    body: Option<&Value>,
) -> Value {
    match value {
        Value::String(s) => Value::String(render_string(s, params, query, body)),

        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|v| render_value(v, params, query, body))
                .collect(),
        ),

        Value::Object(map) => {
            let rendered = map
                .iter()
                .map(|(k, v)| (k.clone(), render_value(v, params, query, body)))
                .collect();

            Value::Object(rendered)
        }

        _ => value.clone(),
    }
}

fn render_string(
    input: &str,
    params: &HashMap<String, String>,
    query: &HashMap<String, String>,
    body: Option<&Value>,
) -> String {
    let re = Regex::new(r"\{\{\s*(params|query|body)\.([a-zA-Z0-9_-]+)\s*\}\}").unwrap();

    re.replace_all(input, |caps: &regex::Captures| {
        let source = &caps[1];
        let key = &caps[2];

        match source {
            "params" => params.get(key).cloned().unwrap_or_default(),
            "query" => query.get(key).cloned().unwrap_or_default(),
            "body" => get_body_value(body, key).unwrap_or_default(),
            _ => String::new(),
        }
    })
    .to_string()
}

fn get_body_value(body: Option<&Value>, key: &str) -> Option<String> {
    let Some(Value::Object(map)) = body else {
        return None;
    };

    let value = map.get(key)?;

    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null => None,
        _ => Some(value.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_params() {
        let mut params = HashMap::new();
        params.insert("id".to_string(), "42".to_string());
        assert_eq!(
            render_string("User {{params.id}}", &params, &HashMap::new(), None),
            "User 42"
        );
    }
}
