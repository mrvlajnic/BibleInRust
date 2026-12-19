//! Shared word tokenization for search and concordance.
//!
//! A token is a run of Unicode alphanumeric characters, optionally joined by
//! internal apostrophes. Punctuation and whitespace separate tokens.

use std::borrow::Cow;

/// A word token located in the original UTF-8 text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token<'a> {
    /// Matching form of the token: smart apostrophes become ASCII `'`, and the
    /// token is lowercased unless tokenization is case-sensitive.
    pub(crate) text: Cow<'a, str>,
    /// Byte offset of the token's first character in the original input.
    pub(crate) start: usize,
    /// Byte offset one past the token's last character in the original input.
    pub(crate) end: usize,
}

fn is_smart_apostrophe(c: char) -> bool {
    matches!(c, '\u{2018}' | '\u{2019}')
}

fn is_apostrophe(c: char) -> bool {
    c == '\'' || is_smart_apostrophe(c)
}

fn normalize(raw: &str, case_sensitive: bool) -> Cow<'_, str> {
    let has_smart_apostrophe = raw.chars().any(is_smart_apostrophe);

    if case_sensitive {
        if has_smart_apostrophe {
            Cow::Owned(
                raw.chars()
                    .map(|c| if is_smart_apostrophe(c) { '\'' } else { c })
                    .collect(),
            )
        } else {
            Cow::Borrowed(raw)
        }
    } else if !has_smart_apostrophe
        && raw.is_ascii()
        && !raw.bytes().any(|b| b.is_ascii_uppercase())
    {
        Cow::Borrowed(raw)
    } else {
        let mut normalized = String::with_capacity(raw.len());
        for c in raw.chars() {
            if is_smart_apostrophe(c) {
                normalized.push('\'');
            } else {
                normalized.extend(c.to_lowercase());
            }
        }
        Cow::Owned(normalized)
    }
}

/// Splits `input` into word tokens with their byte ranges in the original text.
///
/// Apostrophes count as part of a word only when they sit between two
/// alphanumeric characters, so `"LORD’s"` is one token while `'hello'` is the
/// token `hello`. When `case_sensitive` is false, tokens are lowercased and
/// curved apostrophes are normalized to ASCII `'`.
pub(crate) fn tokenize(input: &str, case_sensitive: bool) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut chars = input.char_indices().peekable();

    while let Some(&(start, first)) = chars.peek() {
        if !first.is_alphanumeric() {
            chars.next();
            continue;
        }

        chars.next();
        let mut end = start + first.len_utf8();

        while let Some(&(index, c)) = chars.peek() {
            if c.is_alphanumeric() {
                end = index + c.len_utf8();
                chars.next();
            } else if is_apostrophe(c) {
                let mut lookahead = chars.clone();
                lookahead.next();

                if lookahead
                    .peek()
                    .is_some_and(|&(_, after)| after.is_alphanumeric())
                {
                    chars.next(); // Consume the apostrophe.
                    if let Some((after_index, after)) = chars.next() {
                        end = after_index + after.len_utf8();
                    }
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        let raw = &input[start..end];
        tokens.push(Token {
            text: normalize(raw, case_sensitive),
            start,
            end,
        });
    }

    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_ranges_point_back_to_the_original_text() {
        let text = "In the beginning, God created the heaven and the earth.";
        let tokens = tokenize(text, false);
        let words: Vec<&str> = tokens.iter().map(|t| t.text.as_ref()).collect();
        assert_eq!(
            words,
            [
                "in",
                "the",
                "beginning",
                "god",
                "created",
                "the",
                "heaven",
                "and",
                "the",
                "earth"
            ]
        );
        let raw_words = [
            "In",
            "the",
            "beginning",
            "God",
            "created",
            "the",
            "heaven",
            "and",
            "the",
            "earth",
        ];
        for (token, raw) in tokens.iter().zip(raw_words) {
            assert_eq!(&text[token.start..token.end], raw);
            assert_eq!(token.text, raw.to_ascii_lowercase());
        }
        assert_eq!(&text[tokens[2].start..tokens[2].end], "beginning");
    }

    #[test]
    fn punctuation_splits_words() {
        let tokens = tokenize("Tubal-cain, an instructer: (is it not?)", false);
        let words: Vec<&str> = tokens.iter().map(|t| t.text.as_ref()).collect();
        assert_eq!(
            words,
            ["tubal", "cain", "an", "instructer", "is", "it", "not"]
        );
    }

    #[test]
    fn internal_apostrophes_stay_in_the_token() {
        let tokens = tokenize("The LORD’s doing, and God's; 'hello'", false);
        let words: Vec<&str> = tokens.iter().map(|t| t.text.as_ref()).collect();
        assert_eq!(words, ["the", "lord's", "doing", "and", "god's", "hello"]);
        assert_eq!(tokens[1].text, "lord's");
        assert_eq!(tokens[4].text, "god's");
    }

    #[test]
    fn apostrophes_at_token_edges_are_separators() {
        let tokens = tokenize("'hello' rock 'n' roll ''", false);
        let words: Vec<&str> = tokens.iter().map(|t| t.text.as_ref()).collect();
        assert_eq!(words, ["hello", "rock", "n", "roll"]);
    }

    #[test]
    fn case_sensitive_mode_preserves_case_but_normalizes_smart_apostrophes() {
        let tokens = tokenize("LORD’s Lord LORD", true);
        let words: Vec<&str> = tokens.iter().map(|t| t.text.as_ref()).collect();
        assert_eq!(words, ["LORD's", "Lord", "LORD"]);
    }

    #[test]
    fn unicode_tokens_are_lowercased_and_located_correctly() {
        let text = "Ægypt’s æ";
        let tokens = tokenize(text, false);
        let words: Vec<&str> = tokens.iter().map(|t| t.text.as_ref()).collect();
        assert_eq!(words, ["ægypt's", "æ"]);
        let raw_words = ["Ægypt’s", "æ"];
        for (token, raw) in tokens.iter().zip(raw_words) {
            assert_eq!(&text[token.start..token.end], raw);
        }
        assert_eq!(tokens[0].text, "ægypt's");
        assert_eq!(tokens[1].text, "æ");
        assert_eq!(tokens[0].start, 0);
        assert_eq!(tokens[1].start, text.find(' ').unwrap() + 1);
    }
}
