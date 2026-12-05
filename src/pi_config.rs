//! Reading and writing the Pi agent's `models.json` and `settings.json`.

use serde_json::{Value, json};

/// Name of the single provider pide configures.
pub const PROVIDER: &str = "local";
/// Path the OpenAI-compatible API lives under on the server.
pub const API_PATH: &str = "/v1";

/// What a previous run saved: the server, the models it made available and the default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    /// Server URL without the [`API_PATH`] suffix, as the container sees it, e.g.
    /// `http://host.docker.internal:11434`.
    pub base_url: String,
    pub models: Vec<String>,
    pub model: Option<String>,
}

/// Reads the saved provider's server URL and models, and the default model.
///
/// The provider is `settings.json`'s `defaultProvider`, or [`PROVIDER`] when `settings_json` is
/// missing or does not name one. Returns `None` unless `models.json` is valid JSON and that
/// provider has a `baseUrl`; models and the default are simply empty when absent.
#[must_use]
pub fn parse(models_json: &str, settings_json: Option<&str>) -> Option<Saved> {
    let models: Value = serde_json::from_str(models_json).ok()?;
    let settings: Option<Value> = settings_json.and_then(|s| serde_json::from_str(s).ok());
    let setting = |key: &str| {
        settings
            .as_ref()
            .and_then(|s| s.get(key))
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    let provider = setting("defaultProvider").unwrap_or_else(|| PROVIDER.to_string());
    let entry = models.get("providers")?.get(&provider)?;
    let base_url = entry.get("baseUrl")?.as_str()?.trim_end_matches('/');
    let ids = entry
        .get("models")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|m| m.get("id").and_then(Value::as_str))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    Some(Saved {
        base_url: base_url
            .strip_suffix(API_PATH)
            .unwrap_or(base_url)
            .to_string(),
        models: ids,
        model: setting("defaultModel"),
    })
}

/// Renders `models.json` with one OpenAI-compatible provider serving `models` from `base_url`.
#[must_use]
pub fn render_models(base_url: &str, models: &[String]) -> String {
    let models: Vec<Value> = models
        .iter()
        .map(|model| {
            json!({
                "id": model,
                "name": model,
                "cost": { "input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0 }
            })
        })
        .collect();
    let value = json!({
        "$schema": "https://pi.dev/schemas/models.schema.json",
        "providers": {
            PROVIDER: {
                "baseUrl": format!("{base_url}{API_PATH}"),
                "api": "openai-completions",
                "apiKey": PROVIDER,
                "compat": { "supportsDeveloperRole": false },
                "models": models
            }
        }
    });
    pretty(&value)
}

/// Renders `settings.json` making [`PROVIDER`] and `model` the defaults.
#[must_use]
pub fn render_settings(model: &str) -> String {
    let value = json!({
        "$schema": "https://pi.dev/schemas/settings.schema.json",
        "defaultProvider": PROVIDER,
        "defaultModel": model
    });
    pretty(&value)
}

fn pretty(value: &Value) -> String {
    // Serialising a `Value` cannot fail.
    let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(ids: &[&str]) -> Vec<String> {
        ids.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn rendered_files_parse_back() {
        let models = render_models(
            "http://host.docker.internal:11434",
            &names(&["llama3", "qwen3:8b"]),
        );
        let settings = render_settings("qwen3:8b");

        assert_eq!(
            parse(&models, Some(&settings)),
            Some(Saved {
                base_url: "http://host.docker.internal:11434".into(),
                models: names(&["llama3", "qwen3:8b"]),
                model: Some("qwen3:8b".into()),
            })
        );
    }

    #[test]
    fn rendered_models_use_the_v1_api_and_list_every_model() {
        let models: Value =
            serde_json::from_str(&render_models("http://h:1", &names(&["a", "b"]))).unwrap();
        let provider = &models["providers"]["local"];

        assert_eq!(provider["baseUrl"], "http://h:1/v1");
        assert_eq!(provider["compat"]["supportsDeveloperRole"], false);
        assert_eq!(provider["models"][0]["id"], "a");
        assert_eq!(provider["models"][1]["id"], "b");
        assert_eq!(provider["models"][1]["cost"]["input"], 0);
    }

    #[test]
    fn parse_without_settings_uses_the_pide_provider_and_no_default() {
        let models = render_models("http://h:1", &names(&["a"]));

        assert_eq!(
            parse(&models, None),
            Some(Saved {
                base_url: "http://h:1".into(),
                models: names(&["a"]),
                model: None,
            })
        );
        assert_eq!(parse(&models, Some("not json")).unwrap().model, None);
    }

    #[test]
    fn parse_keeps_the_server_when_models_are_missing() {
        let models = r#"{"providers":{"local":{"baseUrl":"http://h:1/v1"}}}"#;

        let saved = parse(models, None).unwrap();

        assert_eq!(saved.base_url, "http://h:1");
        assert!(saved.models.is_empty());
    }

    #[test]
    fn parse_rejects_a_missing_provider_or_server_and_bad_json() {
        assert_eq!(parse("{}", None), None);
        assert_eq!(parse(r#"{"providers":{"local":{}}}"#, None), None);
        assert_eq!(
            parse(
                &render_models("http://h:1", &names(&["a"])),
                Some(r#"{"defaultProvider":"other"}"#)
            ),
            None
        );
        assert_eq!(parse("not json", None), None);
    }
}
