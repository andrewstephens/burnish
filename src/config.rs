use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Deserialize, Serialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum ApiBackend {
    Anthropic,
    #[serde(alias = "openai")]
    OpenAi,
}

impl std::fmt::Display for ApiBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiBackend::Anthropic => write!(f, "Anthropic"),
            ApiBackend::OpenAi => write!(f, "OpenAI"),
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub delimiter: String,
    pub api: ApiBackend,
    pub model: String,
    pub api_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_url: Option<String>,
    pub batch_size: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            delimiter: "-".to_string(),
            api: ApiBackend::Anthropic,
            model: "claude-sonnet-4-20250514".to_string(),
            api_key: String::new(),
            api_url: None,
            batch_size: 20,
        }
    }
}

fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("burnish").join("config.toml"))
}

pub fn load_config() -> Result<Config> {
    let mut config = match config_path() {
        Some(path) if path.exists() => {
            let contents = std::fs::read_to_string(&path)?;
            toml::from_str(&contents)?
        }
        _ => Config::default(),
    };

    if config.api_key.is_empty() {
        let env_key = match config.api {
            ApiBackend::Anthropic => "ANTHROPIC_API_KEY",
            ApiBackend::OpenAi => "OPENAI_API_KEY",
        };
        if let Ok(key) = std::env::var(env_key) {
            config.api_key = key;
        }
    }

    Ok(config)
}

pub async fn init_config() -> Result<()> {
    let path = config_path().context("Could not determine config directory")?;

    if path.exists() {
        let overwrite = inquire::Confirm::new("Config file already exists. Overwrite?")
            .with_default(false)
            .prompt()?;
        if !overwrite {
            println!("Aborted.");
            return Ok(());
        }
    }

    let api = inquire::Select::new("LLM backend:", vec!["Anthropic", "OpenAI"]).prompt()?;
    let api = match api {
        "OpenAI" => ApiBackend::OpenAi,
        _ => ApiBackend::Anthropic,
    };

    let api_key = inquire::Password::new("API key:")
        .without_confirmation()
        .prompt()?;

    let api_url = if matches!(api, ApiBackend::OpenAi) {
        let url = inquire::Text::new("API base URL (leave blank for api.openai.com):")
            .with_default("")
            .prompt()?;
        if url.is_empty() { None } else { Some(url) }
    } else {
        None
    };

    let default_model = match api {
        ApiBackend::Anthropic => "claude-sonnet-4-20250514",
        ApiBackend::OpenAi => "gpt-4o",
    };

    let model = match fetch_models(&api, &api_key, api_url.as_deref()).await {
        Ok(models) if !models.is_empty() => {
            let mut options = models;
            if !options.contains(&default_model.to_string()) {
                options.insert(0, default_model.to_string());
            }
            inquire::Select::new("Model:", options).prompt()?
        }
        Ok(_) => {
            eprintln!("No models returned from API, enter manually.");
            inquire::Text::new("Model name:")
                .with_default(default_model)
                .prompt()?
        }
        Err(e) => {
            eprintln!("Could not fetch models: {e}. Enter manually.");
            inquire::Text::new("Model name:")
                .with_default(default_model)
                .prompt()?
        }
    };

    let delimiter = inquire::Text::new("Word delimiter:")
        .with_default("-")
        .prompt()?;

    let config = Config {
        delimiter,
        api,
        model,
        api_key,
        api_url,
        batch_size: 20,
    };

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let toml_str = toml::to_string_pretty(&config)?;
    std::fs::write(&path, &toml_str)?;

    // Restrict config file to owner-only since it contains the API key
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }

    println!("Config written to {}", path.display());

    Ok(())
}

async fn fetch_models(
    api: &ApiBackend,
    api_key: &str,
    api_url: Option<&str>,
) -> Result<Vec<String>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()?;

    let json: serde_json::Value = match api {
        ApiBackend::Anthropic => {
            client
                .get("https://api.anthropic.com/v1/models")
                .header("x-api-key", api_key)
                .header("anthropic-version", "2023-06-01")
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?
        }
        ApiBackend::OpenAi => {
            let base = api_url.unwrap_or("https://api.openai.com");
            let url = format!("{}/v1/models", base.trim_end_matches('/'));
            client
                .get(&url)
                .header("Authorization", format!("Bearer {}", api_key))
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?
        }
    };

    let mut models: Vec<String> = json["data"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m["id"].as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    models.sort();
    Ok(models)
}
