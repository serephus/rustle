use anyhow::{Context, Result, bail};
use serde_json::json;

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

    let response = match agent.post(&url).send_json(payload) {
        Ok(response) => response,
        Err(ureq::Error::Status(code, _)) => {
            bail!("Telegram API rejected the message with HTTP {code}");
        }
        Err(ureq::Error::Transport(error)) => {
            bail!("could not reach the Telegram API ({})", error.kind());
        }
    };

    let body = response.into_string().unwrap_or_default();
    let body: serde_json::Value = serde_json::from_str(&body).unwrap_or(serde_json::Value::Null);

    if body.get("ok").and_then(serde_json::Value::as_bool) == Some(true) {
        return Ok(());
    }

    let description = body
        .get("description")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("unknown error");

    bail!("Telegram API did not accept the message: {description}");
}

#[cfg(test)]
mod tests {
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
}
