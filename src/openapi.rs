use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

#[derive(Debug, Deserialize)]
struct OpenApiDocument {
    paths: HashMap<String, HashMap<String, Value>>,

    #[serde(default)]
    components: OpenApiComponents,
}

#[derive(Debug, Default, Deserialize)]
struct OpenApiComponents {
    #[serde(default)]
    schemas: HashMap<String, OpenApiSchema>,
}

#[derive(Debug, Deserialize)]
struct OpenApiOperation {
    #[serde(default)]
    responses: HashMap<String, OpenApiResponse>,

    #[serde(default, rename = "requestBody")]
    request_body: Option<OpenApiRequestBody>,

    #[serde(default)]
    parameters: Vec<OpenApiParameter>,
}

#[derive(Debug, Deserialize)]
struct OpenApiParameter {
    name: String,

    #[serde(rename = "in")]
    location: String,

    #[serde(default)]
    required: bool,

    schema: Option<OpenApiSchema>,
}

#[derive(Debug, Deserialize)]
struct OpenApiRequestBody {
    #[serde(default, rename = "required")]
    _required: bool,

    #[serde(default)]
    content: HashMap<String, OpenApiMediaType>,
}

#[derive(Debug, Deserialize)]
struct OpenApiResponse {
    #[allow(dead_code)]
    description: Option<String>,

    #[serde(default)]
    content: HashMap<String, OpenApiMediaType>,
}

#[derive(Debug, Deserialize)]
struct OpenApiMediaType {
    schema: Option<OpenApiSchema>,
}

#[derive(Debug, Clone, Deserialize)]
struct OpenApiSchema {
    #[serde(rename = "$ref")]
    ref_path: Option<String>,

    #[serde(rename = "type")]
    schema_type: Option<String>,

    #[serde(default)]
    properties: HashMap<String, OpenApiSchema>,

    #[serde(default)]
    required: Vec<String>,

    items: Option<Box<OpenApiSchema>>,

    #[serde(rename = "enum")]
    enum_values: Option<Vec<Value>>,

    example: Option<Value>,

    default: Option<Value>,

    format: Option<String>,
}

#[derive(Debug, serde::Serialize)]
struct MynahqConfig {
    server: MynahqServer,
    routes: Vec<MynahqRoute>,
}

#[derive(Debug, serde::Serialize)]
struct MynahqServer {
    host: String,
    port: u16,
    cors: bool,
}

#[derive(Debug, serde::Serialize)]
struct MynahqRoute {
    method: String,
    path: String,

    #[serde(skip_serializing_if = "HashMap::is_empty")]
    body: HashMap<String, String>,

    #[serde(skip_serializing_if = "HashMap::is_empty")]
    headers: HashMap<String, String>,

    #[serde(skip_serializing_if = "HashMap::is_empty")]
    query: HashMap<String, String>,

    response: MynahqResponse,
}

#[derive(Debug, serde::Serialize)]
struct MynahqResponse {
    status: u16,
    body: Value,
}

#[derive(Debug, Clone)]
pub struct ImportOptions {
    pub base_path: String,
    pub port: u16,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            base_path: String::new(),
            port: 3000,
        }
    }
}

// pub fn import_openapi(input_path: &str, output_path: &str) -> Result<()> {

// pub fn import_openapi(input_path: &str, output_path: &str) -> Result<()> {
//     import_openapi_with_options(input_path, output_path, ImportOptions::default())
// }

pub fn import_openapi_with_options(
    input_path: &str,
    output_path: &str,
    options: ImportOptions,
) -> Result<()> {
    let raw = std::fs::read_to_string(input_path)
        .with_context(|| format!("Failed to read OpenAPI file: {}", input_path))?;

    let document: OpenApiDocument = if input_path.ends_with(".json") {
        serde_json::from_str(&raw)
            .with_context(|| format!("Failed to parse OpenAPI JSON: {}", input_path))?
    } else {
        serde_yaml::from_str(&raw)
            .with_context(|| format!("Failed to parse OpenAPI YAML: {}", input_path))?
    };

    let mut routes = Vec::new();

    for (openapi_path, operations) in &document.paths {
        for (method, operation) in operations {
            let method_lower = method.to_lowercase();

            if !is_supported_http_method(&method_lower) {
                continue;
            }

            let operation: OpenApiOperation = serde_json::from_value(operation.clone())
                .with_context(|| {
                    format!(
                        "Failed to parse OpenAPI operation: {} {}",
                        method_uppercase(&method_lower),
                        openapi_path
                    )
                })?;

            let status = pick_success_status(&operation.responses).unwrap_or(200);
            // let mock_path = convert_openapi_path_to_mynahq_path(openapi_path);

            let mock_path = apply_base_path(
                &options.base_path,
                &convert_openapi_path_to_mynahq_path(openapi_path),
            );

            let body = operation
                .responses
                .get(&status.to_string())
                .and_then(|response| mock_body_from_response(response, &document.components))
                .unwrap_or_else(|| {
                    json!({
                        "message": format!(
                            "Mock response for {} {}",
                            method_uppercase(&method_lower),
                            mock_path
                        )
                    })
                });

            let request_body_matchers =
                mynahq_body_matchers_from_request_body(&operation, &document.components);

            let header_matchers = header_matchers_from_parameters(&operation);

            let query_matchers = query_matchers_from_parameters(&operation);

            routes.push(MynahqRoute {
                method: method_uppercase(&method_lower),
                path: mock_path,
                body: request_body_matchers,
                headers: header_matchers,
                query: query_matchers,
                response: MynahqResponse { status, body },
            });
        }
    }

    routes.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.method.cmp(&b.method)));

    let config = MynahqConfig {
        server: MynahqServer {
            host: "127.0.0.1".to_string(),
            port: options.port,
            cors: true,
        },
        routes,
    };

    let output =
        serde_yaml::to_string(&config).context("Failed to serialize generated Mynahq config")?;

    std::fs::write(output_path, output)
        .with_context(|| format!("Failed to write Mynahq config: {}", output_path))?;

    Ok(())
}

fn mock_body_from_response(
    response: &OpenApiResponse,
    components: &OpenApiComponents,
) -> Option<Value> {
    let json_media = response
        .content
        .get("application/json")
        .or_else(|| response.content.get("application/*+json"))?;

    let schema = json_media.schema.as_ref()?;

    Some(mock_value_from_schema(schema, components, 0))
}

fn mynahq_body_matchers_from_request_body(
    operation: &OpenApiOperation,
    components: &OpenApiComponents,
) -> HashMap<String, String> {
    let Some(request_body) = &operation.request_body else {
        return HashMap::new();
    };

    let Some(json_media) = request_body
        .content
        .get("application/json")
        .or_else(|| request_body.content.get("application/*+json"))
    else {
        return HashMap::new();
    };

    let Some(schema) = json_media.schema.as_ref() else {
        return HashMap::new();
    };

    let Some(resolved_schema) = resolve_schema(schema, components, 0) else {
        return HashMap::new();
    };

    required_body_fields_from_schema(resolved_schema)
        .into_iter()
        .map(|field| (field, "required".to_string()))
        .collect()
}

fn required_body_fields_from_schema(schema: &OpenApiSchema) -> Vec<String> {
    if !schema.required.is_empty() {
        return schema.required.clone();
    }

    // If OpenAPI schema has properties but no `required`, avoid forcing all fields.
    // This keeps generated mocks permissive by default.
    Vec::new()
}

fn resolve_schema<'a>(
    schema: &'a OpenApiSchema,
    components: &'a OpenApiComponents,
    depth: usize,
) -> Option<&'a OpenApiSchema> {
    if depth > 20 {
        return None;
    }

    if let Some(ref_path) = &schema.ref_path {
        let resolved = resolve_schema_ref(ref_path, components)?;
        return resolve_schema(resolved, components, depth + 1);
    }

    Some(schema)
}

fn mock_value_from_schema(
    schema: &OpenApiSchema,
    components: &OpenApiComponents,
    depth: usize,
) -> Value {
    // Avoid infinite recursion in circular refs.
    if depth > 20 {
        return json!("mock");
    }

    if let Some(ref_path) = &schema.ref_path {
        if let Some(resolved_schema) = resolve_schema_ref(ref_path, components) {
            return mock_value_from_schema(resolved_schema, components, depth + 1);
        }

        return json!("unresolved_ref");
    }

    if let Some(example) = &schema.example {
        return example.clone();
    }

    if let Some(default) = &schema.default {
        return default.clone();
    }

    if let Some(enum_values) = &schema.enum_values {
        if let Some(first) = enum_values.first() {
            return first.clone();
        }
    }

    match schema.schema_type.as_deref() {
        Some("object") => {
            let mut map = Map::new();

            for (key, property_schema) in &schema.properties {
                map.insert(
                    key.clone(),
                    mock_value_from_schema(property_schema, components, depth + 1),
                );
            }

            Value::Object(map)
        }

        Some("array") => {
            let item = schema
                .items
                .as_deref()
                .map(|item_schema| mock_value_from_schema(item_schema, components, depth + 1))
                .unwrap_or_else(|| json!("item"));

            Value::Array(vec![item])
        }

        Some("string") => mock_string_value(schema.format.as_deref()),

        Some("integer") => json!(1),

        Some("number") => json!(1.0),

        Some("boolean") => json!(true),

        _ => {
            if !schema.properties.is_empty() {
                let mut map = Map::new();

                for (key, property_schema) in &schema.properties {
                    map.insert(
                        key.clone(),
                        mock_value_from_schema(property_schema, components, depth + 1),
                    );
                }

                Value::Object(map)
            } else {
                json!("mock")
            }
        }
    }
}

fn resolve_schema_ref<'a>(
    ref_path: &str,
    components: &'a OpenApiComponents,
) -> Option<&'a OpenApiSchema> {
    let prefix = "#/components/schemas/";

    if !ref_path.starts_with(prefix) {
        return None;
    }

    let schema_name = ref_path.trim_start_matches(prefix);

    components.schemas.get(schema_name)
}

fn mock_string_value(format: Option<&str>) -> Value {
    match format {
        Some("email") => json!("user@example.com"),
        Some("date") => json!("2026-01-01"),
        Some("date-time") => json!("2026-01-01T00:00:00Z"),
        Some("uuid") => json!("00000000-0000-0000-0000-000000000000"),
        Some("uri") | Some("url") => json!("https://example.com"),
        _ => json!("string"),
    }
}

fn pick_success_status(responses: &HashMap<String, OpenApiResponse>) -> Option<u16> {
    let preferred = ["200", "201", "202", "204"];

    for code in preferred {
        if responses.contains_key(code) {
            return code.parse::<u16>().ok();
        }
    }

    responses
        .keys()
        .filter_map(|code| code.parse::<u16>().ok())
        .find(|code| (200..300).contains(code))
}

fn convert_openapi_path_to_mynahq_path(path: &str) -> String {
    let mut result = String::new();
    let mut inside_param = false;
    let mut param = String::new();

    for ch in path.chars() {
        match ch {
            '{' => {
                inside_param = true;
                param.clear();
                result.push(':');
            }
            '}' => {
                inside_param = false;
                result.push_str(&param);
            }
            _ if inside_param => {
                param.push(ch);
            }
            _ => {
                result.push(ch);
            }
        }
    }

    result
}

fn method_uppercase(method: &str) -> String {
    method.to_uppercase()
}

fn is_supported_http_method(method: &str) -> bool {
    matches!(
        method,
        "get" | "post" | "put" | "patch" | "delete" | "options" | "head"
    )
}

fn apply_base_path(base_path: &str, path: &str) -> String {
    let base_path = base_path.trim();

    if base_path.is_empty() || base_path == "/" {
        return path.to_string();
    }

    let normalized_base = format!("/{}", base_path.trim_matches('/'));

    let normalized_path = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{}", path)
    };

    format!("{}{}", normalized_base, normalized_path)
}

fn header_matchers_from_parameters(operation: &OpenApiOperation) -> HashMap<String, String> {
    operation
        .parameters
        .iter()
        .filter(|param| param.location == "header" && param.required)
        .map(|param| {
            let value = matcher_value_from_schema(param.schema.as_ref())
                .unwrap_or_else(|| "required".to_string());

            (param.name.clone(), value)
        })
        .collect()
}

fn query_matchers_from_parameters(operation: &OpenApiOperation) -> HashMap<String, String> {
    operation
        .parameters
        .iter()
        .filter(|param| param.location == "query" && param.required)
        .map(|param| {
            let value = matcher_value_from_schema(param.schema.as_ref())
                .unwrap_or_else(|| "required".to_string());

            (param.name.clone(), value)
        })
        .collect()
}

fn matcher_value_from_schema(schema: Option<&OpenApiSchema>) -> Option<String> {
    let schema = schema?;

    if let Some(example) = &schema.example {
        return Some(value_to_string(example));
    }

    if let Some(default) = &schema.default {
        return Some(value_to_string(default));
    }

    if let Some(enum_values) = &schema.enum_values {
        if let Some(first) = enum_values.first() {
            return Some(value_to_string(first));
        }
    }

    None
}

fn value_to_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string_schema() -> OpenApiSchema {
        OpenApiSchema {
            ref_path: None,
            schema_type: Some("string".to_string()),
            properties: HashMap::new(),
            required: Vec::new(),
            items: None,
            enum_values: None,
            example: None,
            default: None,
            format: None,
        }
    }

    fn integer_schema() -> OpenApiSchema {
        OpenApiSchema {
            ref_path: None,
            schema_type: Some("integer".to_string()),
            properties: HashMap::new(),
            required: Vec::new(),
            items: None,
            enum_values: None,
            example: None,
            default: None,
            format: None,
        }
    }

    #[test]
    fn converts_openapi_path_params() {
        assert_eq!(
            convert_openapi_path_to_mynahq_path("/users/{id}/orders/{orderId}"),
            "/users/:id/orders/:orderId"
        );
    }

    #[test]
    fn resolves_component_schema_ref() {
        let user_schema = OpenApiSchema {
            ref_path: None,
            schema_type: Some("object".to_string()),
            properties: HashMap::from([
                ("id".to_string(), integer_schema()),
                (
                    "email".to_string(),
                    OpenApiSchema {
                        format: Some("email".to_string()),
                        ..string_schema()
                    },
                ),
            ]),
            required: vec!["id".to_string(), "email".to_string()],
            items: None,
            enum_values: None,
            example: None,
            default: None,
            format: None,
        };

        let components = OpenApiComponents {
            schemas: HashMap::from([("User".to_string(), user_schema)]),
        };

        let ref_schema = OpenApiSchema {
            ref_path: Some("#/components/schemas/User".to_string()),
            schema_type: None,
            properties: HashMap::new(),
            required: Vec::new(),
            items: None,
            enum_values: None,
            example: None,
            default: None,
            format: None,
        };

        assert_eq!(
            mock_value_from_schema(&ref_schema, &components, 0),
            json!({
                "id": 1,
                "email": "user@example.com"
            })
        );
    }

    #[test]
    fn extracts_required_body_fields_from_request_schema() {
        let create_user_schema = OpenApiSchema {
            ref_path: None,
            schema_type: Some("object".to_string()),
            properties: HashMap::from([
                ("name".to_string(), string_schema()),
                ("email".to_string(), string_schema()),
            ]),
            required: vec!["name".to_string(), "email".to_string()],
            items: None,
            enum_values: None,
            example: None,
            default: None,
            format: None,
        };

        let components = OpenApiComponents {
            schemas: HashMap::from([("CreateUserRequest".to_string(), create_user_schema)]),
        };

        let operation = OpenApiOperation {
            responses: HashMap::new(),
            request_body: Some(OpenApiRequestBody {
                _required: true,
                content: HashMap::from([(
                    "application/json".to_string(),
                    OpenApiMediaType {
                        schema: Some(OpenApiSchema {
                            ref_path: Some("#/components/schemas/CreateUserRequest".to_string()),
                            schema_type: None,
                            properties: HashMap::new(),
                            required: Vec::new(),
                            items: None,
                            enum_values: None,
                            example: None,
                            default: None,
                            format: None,
                        }),
                    },
                )]),
            }),
            parameters: Vec::new(),
        };

        let matchers = mynahq_body_matchers_from_request_body(&operation, &components);

        assert_eq!(matchers.get("name"), Some(&"required".to_string()));
        assert_eq!(matchers.get("email"), Some(&"required".to_string()));
    }

    #[test]
    fn picks_200_first() {
        let mut responses = HashMap::new();

        responses.insert(
            "404".to_string(),
            OpenApiResponse {
                description: None,
                content: HashMap::new(),
            },
        );

        responses.insert(
            "200".to_string(),
            OpenApiResponse {
                description: None,
                content: HashMap::new(),
            },
        );

        assert_eq!(pick_success_status(&responses), Some(200));
    }

    #[test]
    fn applies_base_path() {
        assert_eq!(apply_base_path("", "/users"), "/users");
        assert_eq!(apply_base_path("/", "/users"), "/users");
        assert_eq!(apply_base_path("/api/v1", "/users"), "/api/v1/users");
        assert_eq!(apply_base_path("api/v1", "/users"), "/api/v1/users");
        assert_eq!(apply_base_path("/api/v1/", "users"), "/api/v1/users");
    }

    #[test]
    fn extracts_required_header_parameters() {
        let operation = OpenApiOperation {
            responses: HashMap::new(),
            request_body: None,
            parameters: vec![
                OpenApiParameter {
                    name: "Authorization".to_string(),
                    location: "header".to_string(),
                    required: true,
                    schema: Some(OpenApiSchema {
                        ref_path: None,
                        schema_type: Some("string".to_string()),
                        properties: HashMap::new(),
                        required: Vec::new(),
                        items: None,
                        enum_values: None,
                        example: Some(serde_json::json!("active")),
                        default: None,
                        format: None,
                    }),
                },
                OpenApiParameter {
                    name: "X-Optional".to_string(),
                    location: "header".to_string(),
                    required: false,
                    schema: Some(OpenApiSchema {
                        ref_path: None,
                        schema_type: Some("string".to_string()),
                        properties: HashMap::new(),
                        required: Vec::new(),
                        items: None,
                        enum_values: None,
                        example: Some(serde_json::json!("active")),
                        default: None,
                        format: None,
                    }),
                },
                OpenApiParameter {
                    name: "id".to_string(),
                    location: "path".to_string(),
                    required: true,
                    schema: Some(OpenApiSchema {
                        ref_path: None,
                        schema_type: Some("string".to_string()),
                        properties: HashMap::new(),
                        required: Vec::new(),
                        items: None,
                        enum_values: None,
                        example: Some(serde_json::json!("active")),
                        default: None,
                        format: None,
                    }),
                },
            ],
        };

        let headers = header_matchers_from_parameters(&operation);

        assert_eq!(headers.get("Authorization"), Some(&"active".to_string()));
        assert!(!headers.contains_key("X-Optional"));
        assert!(!headers.contains_key("id"));
    }

    #[test]
    fn extracts_required_query_parameters() {
        let operation = OpenApiOperation {
            responses: HashMap::new(),
            request_body: None,
            parameters: vec![
                OpenApiParameter {
                    name: "status".to_string(),
                    location: "query".to_string(),
                    required: true,
                    schema: Some(OpenApiSchema {
                        ref_path: None,
                        schema_type: Some("string".to_string()),
                        properties: HashMap::new(),
                        required: Vec::new(),
                        items: None,
                        enum_values: None,
                        example: Some(serde_json::json!("active")),
                        default: None,
                        format: None,
                    }),
                },
                OpenApiParameter {
                    name: "page".to_string(),
                    location: "query".to_string(),
                    required: false,
                    schema: Some(OpenApiSchema {
                        ref_path: None,
                        schema_type: Some("string".to_string()),
                        properties: HashMap::new(),
                        required: Vec::new(),
                        items: None,
                        enum_values: None,
                        example: Some(serde_json::json!("active")),
                        default: None,
                        format: None,
                    }),
                },
                OpenApiParameter {
                    name: "Authorization".to_string(),
                    location: "header".to_string(),
                    required: true,
                    schema: Some(OpenApiSchema {
                        ref_path: None,
                        schema_type: Some("string".to_string()),
                        properties: HashMap::new(),
                        required: Vec::new(),
                        items: None,
                        enum_values: None,
                        example: Some(serde_json::json!("active")),
                        default: None,
                        format: None,
                    }),
                },
            ],
        };

        let query = query_matchers_from_parameters(&operation);

        assert_eq!(query.get("status"), Some(&"active".to_string()));
        assert!(!query.contains_key("page"));
        assert!(!query.contains_key("Authorization"));
    }
}
