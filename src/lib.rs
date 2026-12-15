//! An in-memory URL shortener.

use std::collections::HashMap;

pub mod web;

/// Maps short tokens to the URLs they stand for.
///
/// Tokens are assigned from a counter, so each call to [`Shortener::shorten`]
/// returns a new token, even for a URL that was shortened before.
#[derive(Debug, Default)]
pub struct Shortener {
    last_id: u64,
    urls: HashMap<String, String>,
}

impl Shortener {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores `url` and returns the token that expands to it.
    pub fn shorten(&mut self, url: &str) -> String {
        self.last_id += 1;
        let token = Self::tokenize(self.last_id);
        self.urls.insert(token.clone(), url.to_owned());
        token
    }

    /// Returns the URL for `token`, or `None` if no URL has that token.
    pub fn expand(&self, token: &str) -> Option<&str> {
        self.urls.get(token).map(String::as_str)
    }

    fn tokenize(id: u64) -> String {
        id.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shorten_and_expand() {
        let mut shortener = Shortener::new();

        let token = shortener.shorten("justincampbell.me");

        assert_eq!(shortener.expand(&token), Some("justincampbell.me"));
    }

    #[test]
    fn same_url_gets_a_new_token_each_time() {
        let mut shortener = Shortener::new();

        let first = shortener.shorten("justincampbell.me");
        let second = shortener.shorten("justincampbell.me");

        assert_ne!(first, second);
        assert_eq!(shortener.expand(&first), Some("justincampbell.me"));
        assert_eq!(shortener.expand(&second), Some("justincampbell.me"));
    }

    #[test]
    fn tokens_count_up_from_one() {
        let mut shortener = Shortener::new();

        assert_eq!(shortener.shorten("a"), "1");
        assert_eq!(shortener.shorten("b"), "2");
    }

    #[test]
    fn unknown_token_expands_to_none() {
        let shortener = Shortener::new();

        assert_eq!(shortener.expand("nope"), None);
    }
}
