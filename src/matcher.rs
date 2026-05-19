use crate::config::{MatcherValue, RouteConfig};
use axum::http::{HeaderMap, Method};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct MatchResult<'a> {
    pub route: &'a RouteConfig,
    pub params: HashMap<String, String>,
}

pub fn find_match<'a>(
    routes: &'a [RouteConfig],
    method: &Method,
    path: &str,
    query: &HashMap<String, String>,
    headers: &HeaderMap,
    body: Option<&Value>,
) -> Option<MatchResult<'a>> {
    // Exact paths first, then param paths.
    routes
        .iter()
        .filter(|r| r.method.eq_ignore_ascii_case(method.as_str()))
        .filter_map(|route| match_path(&route.path, path).map(|params| (route, params)))
        .filter(|(route, _)| match_map(&route.query, query))
        .filter(|(route, _)| match_headers(&route.headers, headers))
        .filter(|(route, _)| match_body(&route.body, body))
        .map(|(route, params)| MatchResult { route, params })
        .min_by_key(|m| route_specificity_score(&m.route.path))
}

fn route_specificity_score(pattern: &str) -> usize {
    // Lower is better. Param routes are less specific than exact routes.
    pattern.split('/').filter(|s| s.starts_with(':')).count()
}

fn match_path(pattern: &str, actual: &str) -> Option<HashMap<String, String>> {
    if pattern == actual {
        return Some(HashMap::new());
    }

    let p: Vec<&str> = pattern.trim_matches('/').split('/').collect();
    let a: Vec<&str> = actual.trim_matches('/').split('/').collect();

    if p.len() != a.len() {
        return None;
    }

    let mut params = HashMap::new();
    for (pp, aa) in p.iter().zip(a.iter()) {
        if pp.starts_with(':') {
            params.insert(pp.trim_start_matches(':').to_string(), (*aa).to_string());
        } else if pp != aa {
            return None;
        }
    }
    Some(params)
}

fn match_map(expected: &HashMap<String, MatcherValue>, actual: &HashMap<String, String>) -> bool {
    expected.iter().all(|(key, matcher)| {
        let Some(actual_value) = actual.get(key) else {
            return false;
        };
        match matcher {
            MatcherValue::Required(s) if s == "required" => true,
            MatcherValue::Required(s) => actual_value == s,
            MatcherValue::Exact(Value::String(s)) => actual_value == s,
            MatcherValue::Exact(v) => actual_value == &v.to_string(),
        }
    })
}

fn match_headers(expected: &HashMap<String, MatcherValue>, headers: &HeaderMap) -> bool {
    expected.iter().all(|(key, matcher)| {
        let Some(value) = headers.get(key) else {
            return false;
        };
        let Ok(actual_value) = value.to_str() else {
            return false;
        };
        match matcher {
            MatcherValue::Required(s) if s == "required" => true,
            MatcherValue::Required(s) => actual_value == s,
            MatcherValue::Exact(Value::String(s)) => actual_value == s,
            MatcherValue::Exact(v) => actual_value == *v,
        }
    })
}

fn match_body(expected: &HashMap<String, MatcherValue>, body: Option<&Value>) -> bool {
    if expected.is_empty() {
        return true;
    }

    let Some(Value::Object(body_map)) = body else {
        return false;
    };

    expected.iter().all(|(key, matcher)| {
        let Some(actual_value) = body_map.get(key) else {
            return false;
        };

        match matcher {
            MatcherValue::Required(s) if s == "required" => !actual_value.is_null(),

            MatcherValue::Required(s) => actual_value
                .as_str()
                .map(|actual| actual == s)
                // .unwrap_or_else(|| actual_value.to_string() == *s),
                .unwrap_or_else(|| actual_value.as_str().map(|v| v == s).unwrap_or(false)),

            MatcherValue::Exact(expected_value) => actual_value == expected_value,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_path_params() {
        let result = match_path("/users/:id", "/users/42").unwrap();
        assert_eq!(result.get("id"), Some(&"42".to_string()));
    }

    #[test]
    fn rejects_different_shape() {
        assert!(match_path("/users/:id", "/users/42/posts").is_none());
    }
}
