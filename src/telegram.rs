use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use serde_json::json;

const MAX_ATTEMPTS: u32 = 5;
const INITIAL_BACKOFF: Duration = Duration::from_millis(500);
const MAX_BACKOFF: Duration = Duration::from_secs(8);

pub fn send_message(
    api_base: &str,
    token: &str,
    chat_id: &str,
    text: &str,
    proxy: Option<&str>,
) -> Result<()> {
    let url = format!(
        "{}/bot{}/sendMessage",
        api_base.trim_end_matches('/'),
        token
    );

    let payload = json!({
        "chat_id": chat_id,
        "text": text,
        "parse_mode": "MarkdownV2",
        "disable_web_page_preview": true,
    });

    let mut agent = ureq::AgentBuilder::new();
    if let Some(proxy) = proxy {
        let proxy =
            ureq::Proxy::new(proxy).context("RUSTLE_TELEGRAM_PROXY is not a valid proxy URL")?;
        agent = agent.proxy(proxy);
    }
    let agent = agent.build();

    let mut backoff = INITIAL_BACKOFF;

    for attempt in 1..=MAX_ATTEMPTS {
        match send_once(&agent, &url, &payload) {
            Outcome::Sent => return Ok(()),
            Outcome::Fatal(error) => return Err(error),
            Outcome::Retryable(error) => {
                if attempt == MAX_ATTEMPTS {
                    return Err(error.context(format!("giving up after {MAX_ATTEMPTS} attempts")));
                }

                eprintln!(
                    "Telegram request failed ({error:#}); retrying in {backoff:?} \
                     (attempt {attempt}/{MAX_ATTEMPTS})"
                );
                thread::sleep(backoff);
                backoff = next_backoff(backoff);
            }
        }
    }

    unreachable!("loop always returns on the final attempt")
}

fn send_once(agent: &ureq::Agent, url: &str, payload: &serde_json::Value) -> Outcome {
    let response = match agent.post(url).send_json(payload) {
        Ok(response) => response,
        Err(ureq::Error::Status(code, _)) => {
            let message = format!("Telegram API rejected the message with HTTP {code}");
            let error = anyhow!(message);
            return if is_retryable_status(code) {
                Outcome::Retryable(error)
            } else {
                Outcome::Fatal(error)
            };
        }
        Err(ureq::Error::Transport(error)) => {
            return Outcome::Retryable(anyhow!(
                "could not reach the Telegram API ({})",
                error.kind()
            ));
        }
    };

    let body = match response.into_string() {
        Ok(body) => body,
        Err(error) => {
            return Outcome::Retryable(anyhow!(
                "reading the Telegram API response failed ({})",
                error.kind()
            ));
        }
    };

    let body: serde_json::Value = serde_json::from_str(&body).unwrap_or(serde_json::Value::Null);

    if body.get("ok").and_then(serde_json::Value::as_bool) == Some(true) {
        return Outcome::Sent;
    }

    let description = body
        .get("description")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("unknown error");

    Outcome::Fatal(anyhow!(
        "Telegram API did not accept the message: {description}"
    ))
}

fn is_retryable_status(code: u16) -> bool {
    code == 429 || (500..600).contains(&code)
}

fn next_backoff(current: Duration) -> Duration {
    (current * 2).min(MAX_BACKOFF)
}

enum Outcome {
    Sent,
    Retryable(anyhow::Error),
    Fatal(anyhow::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_expected_endpoint() {
        let api_base = "https://api.telegram.org/";
        let url = format!(
            "{}/bot{}/sendMessage",
            api_base.trim_end_matches('/'),
            "TOKEN"
        );
        assert_eq!(url, "https://api.telegram.org/botTOKEN/sendMessage");
    }

    #[test]
    fn retries_rate_limits_and_server_errors() {
        assert!(is_retryable_status(429));
        assert!(is_retryable_status(500));
        assert!(is_retryable_status(503));
        assert!(!is_retryable_status(400));
        assert!(!is_retryable_status(401));
    }

    #[test]
    fn backoff_doubles_up_to_the_cap() {
        assert_eq!(next_backoff(INITIAL_BACKOFF), Duration::from_secs(1));
        assert_eq!(next_backoff(Duration::from_secs(4)), MAX_BACKOFF);
        assert_eq!(next_backoff(MAX_BACKOFF), MAX_BACKOFF);
    }
}
