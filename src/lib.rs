pub mod config;
pub mod report;
pub mod telegram;
pub mod trending;

use anyhow::Result;

const TELEGRAM_MAX_CHARS: usize = 4000;

pub fn run() -> Result<()> {
    let config = config::Config::from_env()?;
    let repos = trending::fetch(&config.trending_url, config.limit)?;
    let date = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let message = report::render_markdown_v2(&repos, &date);

    for chunk in report::chunk_message(&message, TELEGRAM_MAX_CHARS) {
        telegram::send_message(
            &config.api_base,
            &config.bot_token,
            &config.chat_id,
            &chunk,
            config.proxy.as_deref(),
        )?;
    }

    println!("Sent report with {} repositories.", repos.len());
    Ok(())
}
