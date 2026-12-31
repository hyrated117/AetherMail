// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Safe conversion of user text into an FTS5 MATCH expression.

/// Maximum input bytes inspected by [`build_match_query`].
pub(crate) const MAX_QUERY_BYTES: usize = 512;

/// Maximum number of search terms kept in one MATCH expression.
pub(crate) const MAX_QUERY_TERMS: usize = 16;

/// Maximum offset accepted by paged search queries.
pub(crate) const MAX_SEARCH_OFFSET: usize = 10_000;

fn truncate_on_char_boundary(input: &str, max_bytes: usize) -> &str {
    if input.len() <= max_bytes {
        return input;
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    &input[..end]
}

/// Build a MATCH expression from literal search terms.
///
/// Each whitespace-separated term is quoted and joined with `AND`. This keeps
/// FTS5 operators and punctuation from becoming query syntax. Terms with no
/// letters or digits are ignored. An empty result means there is nothing to
/// search for. Oversized queries are bounded to [`MAX_QUERY_BYTES`] bytes on a
/// UTF-8 boundary and [`MAX_QUERY_TERMS`] terms so one request cannot make an
/// unbounded MATCH expression.
pub(crate) fn build_match_query(input: &str) -> Option<String> {
    let mut terms = Vec::new();
    let bounded = truncate_on_char_boundary(input, MAX_QUERY_BYTES);

    for raw in bounded.split_whitespace().take(MAX_QUERY_TERMS) {
        let escaped = raw.replace('"', "\"\"");
        if escaped.chars().any(char::is_alphanumeric) {
            terms.push(format!("\"{escaped}\""));
        }
    }

    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" AND "))
    }
}

#[cfg(test)]
mod tests {
    use super::build_match_query;

    #[test]
    fn empty_input_has_no_query() {
        assert_eq!(build_match_query("   "), None);
        assert_eq!(build_match_query("\" - *"), None);
    }

    #[test]
    fn terms_are_quoted_and_joined() {
        assert_eq!(
            build_match_query("invoice contract").as_deref(),
            Some("\"invoice\" AND \"contract\"")
        );
    }

    #[test]
    fn quotes_are_escaped() {
        assert_eq!(
            build_match_query("foo\"bar").as_deref(),
            Some("\"foo\"\"bar\"")
        );
    }

    #[test]
    fn oversized_queries_are_bounded() {
        let huge = "a".repeat(100_000);
        let built = build_match_query(&huge).expect("bounded term");
        assert!(built.len() <= super::MAX_QUERY_BYTES + 2);

        let terms = (0..1_000)
            .map(|index| format!("term{index}"))
            .collect::<Vec<_>>()
            .join(" ");
        let built = build_match_query(&terms).expect("bounded terms");
        assert_eq!(built.matches(" AND ").count() + 1, super::MAX_QUERY_TERMS);

        let unicode = "é".repeat(400);
        let built = build_match_query(&unicode).expect("unicode query");
        assert!(built.len() <= super::MAX_QUERY_BYTES + 2);
    }
}
