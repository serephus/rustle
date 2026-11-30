use anyhow::{Context, Result};
use scraper::{Html, Selector};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    pub name: String,
    pub url: String,
    pub description: Option<String>,
    pub language: Option<String>,
    pub stars: Option<u64>,
    pub forks: Option<u64>,
    pub stars_today: Option<u64>,
}

pub fn fetch(url: &str, limit: usize) -> Result<Vec<Repo>> {
    let body = ureq::get(url)
        .set("User-Agent", "rustle (+https://github.com/serephus/rust)")
        .set("Accept", "text/html")
        .call()
        .context("requesting the GitHub trending page")?
        .into_string()
        .context("reading the GitHub trending page")?;

    Ok(parse(&body, limit))
}

pub fn parse(html: &str, limit: usize) -> Vec<Repo> {
    let document = Html::parse_document(html);

    let row_sel = selector("article.Box-row");
    let link_sel = selector("h2 a");
    let desc_sel = selector("p");
    let language_sel = selector("[itemprop='programmingLanguage']");
    let stars_sel = selector("a[href$='/stargazers']");
    let forks_sel = selector("a[href$='/forks']");
    let today_sel = selector("[class*='float-sm-right']");

    document
        .select(&row_sel)
        .filter_map(|row| {
            let link = row.select(&link_sel).next()?;
            let href = link.value().attr("href")?.trim();
            let name = href.trim_start_matches('/').trim().to_string();

            if name.is_empty() {
                return None;
            }

            let description = row
                .select(&desc_sel)
                .next()
                .map(|element| normalize_whitespace(&element.text().collect::<String>()))
                .filter(|text| !text.is_empty());

            let language = row
                .select(&language_sel)
                .next()
                .map(|element| normalize_whitespace(&element.text().collect::<String>()))
                .filter(|text| !text.is_empty());

            let stars = row
                .select(&stars_sel)
                .next()
                .and_then(|element| parse_number(&element.text().collect::<String>()));

            let forks = row
                .select(&forks_sel)
                .next()
                .and_then(|element| parse_number(&element.text().collect::<String>()));

            let stars_today = row.select(&today_sel).find_map(|element| {
                let text = element.text().collect::<String>();
                if text.to_ascii_lowercase().contains("stars today") {
                    parse_number(&text)
                } else {
                    None
                }
            });

            Some(Repo {
                url: format!("https://github.com/{name}"),
                name,
                description,
                language,
                stars,
                forks,
                stars_today,
            })
        })
        .take(limit)
        .collect()
}

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("hard-coded selector should be valid")
}

fn normalize_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn parse_number(text: &str) -> Option<u64> {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"
        <html><body>
          <article class="Box-row">
            <h2 class="h3 lh-condensed">
              <a href="/tokio-rs/tokio" data-hydro-click="x">
                <span class="text-normal">tokio-rs /</span> tokio
              </a>
            </h2>
            <p class="col-9 color-fg-muted my-1 pr-4">
              An async runtime for Rust.
            </p>
            <span itemprop="programmingLanguage">Rust</span>
            <a href="/tokio-rs/tokio/stargazers">32,456</a>
            <a href="/tokio-rs/tokio/forks">2,987</a>
            <span class="d-inline-block float-sm-right">
              <svg></svg> 123 stars today
            </span>
          </article>
          <article class="Box-row">
            <h2><a href="/serde-rs/serde">serde-rs / serde</a></h2>
            <p>Serialization framework for   Rust.</p>
            <a href="/serde-rs/serde/stargazers">9,100</a>
            <a href="/serde-rs/serde/forks">800</a>
            <span class="d-inline-block float-sm-right">45 stars today</span>
          </article>
        </body></html>
    "#;

    #[test]
    fn parses_repositories_from_trending_page() {
        let repos = parse(FIXTURE, 10);

        assert_eq!(repos.len(), 2);
        assert_eq!(repos[0].name, "tokio-rs/tokio");
        assert_eq!(repos[0].url, "https://github.com/tokio-rs/tokio");
        assert_eq!(
            repos[0].description.as_deref(),
            Some("An async runtime for Rust.")
        );
        assert_eq!(repos[0].language.as_deref(), Some("Rust"));
        assert_eq!(repos[0].stars, Some(32_456));
        assert_eq!(repos[0].forks, Some(2_987));
        assert_eq!(repos[0].stars_today, Some(123));

        assert_eq!(repos[1].name, "serde-rs/serde");
        assert_eq!(
            repos[1].description.as_deref(),
            Some("Serialization framework for Rust.")
        );
    }

    #[test]
    fn respects_limit() {
        let repos = parse(FIXTURE, 1);
        assert_eq!(repos.len(), 1);
        assert_eq!(repos[0].name, "tokio-rs/tokio");
    }

    #[test]
    fn skips_articles_without_a_repo_link() {
        let html = r#"<article class="Box-row"><p>no link</p></article>"#;
        assert!(parse(html, 10).is_empty());
    }

    #[test]
    fn parses_numbers_with_separators() {
        assert_eq!(parse_number("1,234"), Some(1234));
        assert_eq!(parse_number("45 stars today"), Some(45));
        assert_eq!(parse_number("no digits"), None);
    }
}
