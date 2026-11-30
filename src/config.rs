use std::env;
use std::fs;

use anyhow::{Context, Result, bail};

const DEFAULT_LIMIT: usize = 10;
const DEFAULT_API_BASE: &str = "https://api.telegram.org";
const DEFAULT_TRENDING_URL: &str = "https://github.com/trending?l=rust&since=daily";

#[derive(Debug, Clone)]
pub struct Config {
    pub bot_token: String,
    pub chat_id: String,
    pub limit: usize,
    pub api_base: String,
    pub trending_url: String,
    pub proxy: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let bot_token = read_secret("TELEGRAM_BOT_TOKEN", "TELEGRAM_BOT_TOKEN_FILE")?;
        let chat_id = env::var("TELEGRAM_CHAT_ID")
            .context("TELEGRAM_CHAT_ID must be set to the target chat id")?;

        if chat_id.trim().is_empty() {
            bail!("TELEGRAM_CHAT_ID must not be empty");
        }

        let limit = match non_empty_env("RUSTLE_LIMIT") {
            Some(value) => value
                .parse::<usize>()
                .context("RUSTLE_LIMIT must be a positive integer")?,
            None => DEFAULT_LIMIT,
        };

        if limit == 0 {
            bail!("RUSTLE_LIMIT must be greater than zero");
        }

        Ok(Self {
            bot_token,
            chat_id,
            limit,
            api_base: non_empty_env("RUSTLE_TELEGRAM_API_BASE")
                .unwrap_or_else(|| DEFAULT_API_BASE.to_string()),
            trending_url: non_empty_env("RUSTLE_TRENDING_URL")
                .unwrap_or_else(|| DEFAULT_TRENDING_URL.to_string()),
            proxy: read_optional_secret("RUSTLE_TELEGRAM_PROXY", "RUSTLE_TELEGRAM_PROXY_FILE")?,
        })
    }
}

fn non_empty_env(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn read_secret(value_key: &str, file_key: &str) -> Result<String> {
    read_optional_secret(value_key, file_key)?
        .with_context(|| format!("set {value_key} or {file_key} to the Telegram bot token"))
}

fn read_optional_secret(value_key: &str, file_key: &str) -> Result<Option<String>> {
    if let Some(value) = non_empty_env(value_key) {
        return Ok(Some(value));
    }

    let Some(path) = non_empty_env(file_key) else {
        return Ok(None);
    };

    let value = fs::read_to_string(&path)
        .with_context(|| format!("reading {file_key} at {path}"))?
        .trim()
        .to_string();

    if value.is_empty() {
        bail!("{file_key} at {path} is empty");
    }

    Ok(Some(value))
}
