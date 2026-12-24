/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::error::Error;
use url::Url;

pub(super) fn internal_html_url(html: &str) -> Result<Url, Box<dyn Error>> {
    // In data: URLs, '+' is literal, so encode spaces explicitly.
    let encoded = url::form_urlencoded::byte_serialize(html.as_bytes())
        .collect::<String>()
        .replace('+', "%20");
    Ok(Url::parse(&format!("data:text/html;charset=utf-8,{encoded}"))?)
}

pub(super) fn home_page_url() -> Result<Url, Box<dyn Error>> {
    internal_html_url(include_str!("start_page.html"))
}

pub(super) fn google_search_url(query: &str) -> Result<Url, Box<dyn Error>> {
    let query = query.trim();
    if query.is_empty() {
        return Err("digite uma pesquisa".into());
    }
    Ok(Url::parse_with_params(
        "https://www.google.com/search",
        &[("q", query)],
    )?)
}

pub(super) fn resolve_input(input: &str) -> Result<Url, Box<dyn Error>> {
    let input = input.trim();
    if input.is_empty() {
        return Err("digite uma URL ou pesquisa".into());
    }
    let looks_like_url = input.contains("://")
        || input.starts_with("localhost")
        || (!input.chars().any(char::is_whitespace) && input.contains('.'));
    if !looks_like_url {
        return google_search_url(input);
    }
    let value = if input.contains("://") {
        input.to_owned()
    } else {
        format!("https://{input}")
    };
    let url = Url::parse(&value)?;
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err("somente URLs HTTP/HTTPS são aceitas".into());
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phrase_becomes_encoded_google_search() {
        let url = resolve_input("  rust + servo grátis  ").unwrap();
        assert_eq!(
            url.as_str(),
            "https://www.google.com/search?q=rust+%2B+servo+gr%C3%A1tis"
        );
    }

    #[test]
    fn domain_becomes_https_url() {
        let url = resolve_input("servo.org/pt").unwrap();
        assert_eq!(url.as_str(), "https://servo.org/pt");
    }

    #[test]
    fn explicit_https_url_is_preserved() {
        let url = resolve_input("https://example.com/a?q=1").unwrap();
        assert_eq!(url.as_str(), "https://example.com/a?q=1");
    }

    #[test]
    fn non_web_scheme_is_rejected() {
        assert!(resolve_input("file:///private.txt").is_err());
    }

    #[test]
    fn home_is_local_and_searches_google() {
        let home = home_page_url().unwrap();
        assert_eq!(home.scheme(), "data");
        let page = include_str!("start_page.html");
        assert!(page.contains("action=\"https://www.google.com/search\""));
        assert!(page.contains("name=\"q\""));
        assert!(page.contains("autofocus"));
    }

    #[test]
    fn internal_page_preserves_plus_and_spaces() {
        let page = internal_html_url("<p>a + b</p>").unwrap();
        assert!(page.as_str().contains("%2B"));
        assert!(page.as_str().contains("%20"));
        assert!(!page.as_str().contains("<"));
    }

    #[test]
    fn forced_search_accepts_domain_like_terms() {
        let url = google_search_url("servo.org").unwrap();
        assert_eq!(url.as_str(), "https://www.google.com/search?q=servo.org");
    }
}
