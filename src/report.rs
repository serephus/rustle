use crate::trending::Repo;

pub fn render_markdown_v2(repos: &[Repo], date: &str) -> String {
    let mut out = String::new();

    out.push_str("*Rust trending on GitHub*\n");
    out.push('_');
    out.push_str(&escape_markdown_v2(date));
    out.push_str(" · daily_");

    if repos.is_empty() {
        out.push_str("\n\n_No Rust repositories were trending today\\._");
        return out;
    }

    for (index, repo) in repos.iter().enumerate() {
        out.push_str(&format!(
            "\n\n*{}\\. [{}]({})*",
            index + 1,
            escape_markdown_v2(&repo.name),
            escape_url(&repo.url)
        ));

        if let Some(description) = &repo.description {
            out.push('\n');
            out.push('_');
            out.push_str(&escape_markdown_v2(description));
            out.push('_');
        }

        let mut stats = Vec::new();
        if let Some(stars) = repo.stars {
            stats.push(format!("Stars: {}", format_number(stars)));
        }
        if let Some(forks) = repo.forks {
            stats.push(format!("Forks: {}", format_number(forks)));
        }
        if let Some(today) = repo.stars_today {
            stats.push(format!("{} stars today", format_number(today)));
        }

        if !stats.is_empty() {
            out.push('\n');
            out.push_str(&stats.join(" · "));
        }
    }

    out
}

pub fn chunk_message(text: &str, max_chars: usize) -> Vec<String> {
    if max_chars == 0 {
        return vec![text.to_string()];
    }

    let mut chunks = Vec::new();
    let mut current = String::new();

    for block in text.split("\n\n") {
        let separator = if current.is_empty() { "" } else { "\n\n" };
        let projected = current.chars().count() + separator.chars().count() + block.chars().count();

        if projected <= max_chars {
            current.push_str(separator);
            current.push_str(block);
            continue;
        }

        if !current.is_empty() {
            chunks.push(std::mem::take(&mut current));
        }

        if block.chars().count() <= max_chars {
            current = block.to_string();
            continue;
        }

        let mut remainder = block;
        while remainder.chars().count() > max_chars {
            let split_at = remainder
                .char_indices()
                .nth(max_chars)
                .map(|(index, _)| index)
                .unwrap_or(remainder.len());
            chunks.push(remainder[..split_at].to_string());
            remainder = &remainder[split_at..];
        }
        current = remainder.to_string();
    }

    if !current.is_empty() {
        chunks.push(current);
    }

    if chunks.is_empty() {
        chunks.push(String::new());
    }

    chunks
}

pub fn escape_markdown_v2(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());

    for character in text.chars() {
        if matches!(
            character,
            '_' | '*'
                | '['
                | ']'
                | '('
                | ')'
                | '~'
                | '`'
                | '>'
                | '#'
                | '+'
                | '-'
                | '='
                | '|'
                | '{'
                | '}'
                | '.'
                | '!'
                | '\\'
        ) {
            escaped.push('\\');
        }
        escaped.push(character);
    }

    escaped
}

fn escape_url(url: &str) -> String {
    url.replace('\\', "\\\\").replace(')', "\\)")
}

fn format_number(value: u64) -> String {
    let digits = value.to_string();
    let mut formatted = String::with_capacity(digits.len() + digits.len() / 3);

    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            formatted.push(',');
        }
        formatted.push(digit);
    }

    formatted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> Repo {
        Repo {
            name: "tokio-rs/tokio".to_string(),
            url: "https://github.com/tokio-rs/tokio".to_string(),
            description: Some("An async runtime for Rust.".to_string()),
            language: Some("Rust".to_string()),
            stars: Some(32_456),
            forks: Some(2_987),
            stars_today: Some(123),
        }
    }

    #[test]
    fn escapes_markdown_v2_special_characters() {
        assert_eq!(escape_markdown_v2("a_b*c[d]"), "a\\_b\\*c\\[d\\]");
        assert_eq!(escape_markdown_v2("1. hello!"), "1\\. hello\\!");
        assert_eq!(escape_markdown_v2("path\\to"), "path\\\\to");
    }

    #[test]
    fn escapes_url_only_where_required() {
        assert_eq!(
            escape_url("https://github.com/a/b_c"),
            "https://github.com/a/b_c"
        );
        assert_eq!(escape_url("https://x/a)b"), "https://x/a\\)b");
    }

    #[test]
    fn formats_numbers_with_thousands_separators() {
        assert_eq!(format_number(0), "0");
        assert_eq!(format_number(999), "999");
        assert_eq!(format_number(1_000), "1,000");
        assert_eq!(format_number(1_234_567), "1,234,567");
    }

    #[test]
    fn renders_repository_report() {
        let report = render_markdown_v2(&[repo()], "2026-11-30");

        assert!(report.starts_with("*Rust trending on GitHub*\n_2026\\-11\\-30 · daily_"));
        assert!(report.contains("*1\\. [tokio\\-rs/tokio](https://github.com/tokio-rs/tokio)*"));
        assert!(report.contains("_An async runtime for Rust\\._"));
        assert!(report.contains("Stars: 32,456 · Forks: 2,987 · 123 stars today"));
    }

    #[test]
    fn renders_empty_report() {
        let report = render_markdown_v2(&[], "2026-11-30");
        assert!(report.contains("No Rust repositories were trending today\\."));
    }

    #[test]
    fn keeps_short_message_in_a_single_chunk() {
        let chunks = chunk_message("first\n\nsecond", 100);
        assert_eq!(chunks, vec!["first\n\nsecond".to_string()]);
    }

    #[test]
    fn splits_long_messages_on_block_boundaries() {
        let text = "aaaa\n\nbbbb\n\ncccc";
        let chunks = chunk_message(text, 11);

        assert_eq!(chunks, vec!["aaaa\n\nbbbb".to_string(), "cccc".to_string()]);
        assert!(chunks.iter().all(|chunk| chunk.chars().count() <= 11));
    }

    #[test]
    fn hard_splits_blocks_that_exceed_the_limit() {
        let chunks = chunk_message("abcdefghij", 4);
        assert_eq!(
            chunks,
            vec!["abcd".to_string(), "efgh".to_string(), "ij".to_string()]
        );
    }
}
