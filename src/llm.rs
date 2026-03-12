use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;

use crate::config::{ApiBackend, Config};
use crate::scanner::Candidate;

#[derive(Debug, Serialize, Deserialize)]
pub struct RenameSuggestion {
    pub original: String,
    pub renamed: String,
}

fn build_client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .build()
        .context("Failed to build HTTP client")
}

pub async fn get_rename_suggestions(
    config: &Config,
    candidates: &[Candidate],
) -> Result<Vec<RenameSuggestion>> {
    let client = build_client()?;
    let filenames: Vec<&str> = candidates.iter().map(|c| c.filename.as_str()).collect();
    let user_msg = serde_json::to_string(&filenames)?;

    let system_prompt = format!(
        r#"You are a file renaming assistant. You will receive a JSON array of filenames.
For each filename, split concatenated words and join them with the delimiter "{}".
Preserve the file extension exactly. Use lowercase for all words unless a word is a proper noun or well-known acronym.
Return ONLY a JSON array of objects with "original" and "renamed" fields. No other text.
Example with delimiter "-": input ["pythonfordummies.pdf"] -> [{{"original":"pythonfordummies.pdf","renamed":"python-for-dummies.pdf"}}]"#,
        config.delimiter
    );

    let response = match config.api {
        ApiBackend::Anthropic => call_anthropic(&client, config, &system_prompt, &user_msg).await?,
        ApiBackend::OpenAi => call_openai(&client, config, &system_prompt, &user_msg).await?,
    };

    parse_suggestions(&response)
}

async fn call_anthropic(
    client: &reqwest::Client,
    config: &Config,
    system: &str,
    user_msg: &str,
) -> Result<String> {
    let body = json!({
        "model": config.model,
        "max_tokens": 4096,
        "system": system,
        "messages": [{"role": "user", "content": user_msg}]
    });

    let resp = client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", &config.api_key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .json(&body)
        .send()
        .await
        .context("Failed to connect to Anthropic API")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Anthropic API returned {status}: {body}");
    }

    let json: serde_json::Value = resp.json().await?;
    json["content"][0]["text"]
        .as_str()
        .map(|s| s.to_string())
        .context("Unexpected Anthropic response format")
}

async fn call_openai(
    client: &reqwest::Client,
    config: &Config,
    system: &str,
    user_msg: &str,
) -> Result<String> {
    let base_url = config
        .api_url
        .as_deref()
        .unwrap_or("https://api.openai.com");
    let url = format!("{}/v1/chat/completions", base_url.trim_end_matches('/'));

    let body = json!({
        "model": config.model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user_msg}
        ]
    });

    let resp = client
        .post(&url)
        .header("Authorization", format!("Bearer {}", config.api_key))
        .header("content-type", "application/json")
        .json(&body)
        .send()
        .await
        .context("Failed to connect to OpenAI API")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("OpenAI API returned {status}: {body}");
    }

    let json: serde_json::Value = resp.json().await?;
    json["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.to_string())
        .context("Unexpected OpenAI response format")
}

fn parse_suggestions(response: &str) -> Result<Vec<RenameSuggestion>> {
    if let Ok(suggestions) = serde_json::from_str::<Vec<RenameSuggestion>>(response) {
        return Ok(suggestions);
    }

    // Fallback: extract JSON array from response (handles markdown fences)
    if let Some(start) = response.find('[')
        && let Some(end) = response.rfind(']')
    {
        let json_str = &response[start..=end];
        if let Ok(suggestions) = serde_json::from_str::<Vec<RenameSuggestion>>(json_str) {
            return Ok(suggestions);
        }
    }

    anyhow::bail!("Failed to parse LLM response as JSON:\n{response}")
}
