//! Talking to an OpenAI-compatible LLM server (Ollama, LM Studio and others).

use serde::Deserialize;
use std::time::Duration;

/// How long to wait for the server before giving up.
const TIMEOUT: Duration = Duration::from_secs(5);
/// Endpoint listing the models a server offers, relative to its base URL.
const MODELS_PATH: &str = "/v1/models";

#[derive(Deserialize)]
struct ModelList {
    data: Vec<ModelEntry>,
}

#[derive(Deserialize)]
struct ModelEntry {
    id: String,
}

/// Lists the model ids served at `base_url` (a URL without `/v1`), sorted alphabetically.
///
/// # Errors
///
/// Returns why it failed if the server cannot be reached, answers with an error status, or the
/// response is not an OpenAI-style model list.
pub fn list_models(base_url: &str) -> Result<Vec<String>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();
    let list: ModelList = agent
        .get(format!("{base_url}{MODELS_PATH}"))
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_json()
        .map_err(|e| e.to_string())?;
    let mut ids: Vec<String> = list.data.into_iter().map(|m| m.id).collect();
    ids.sort();
    Ok(ids)
}
