//! Word concordance: every occurrence of one word with references and counts.
//!
//! A concordance differs from [`search`](crate::search) in two ways: it accepts
//! exactly one word (no phrases, boolean operators, or wildcards), and it
//! reports every individual occurrence in a verse, not just whether the verse
//! matches. Results are grouped by verse in canonical order.

use std::fmt;
use std::slice;

use crate::filter::allowed_books;
use crate::search::Highlight;
use crate::text::tokenize;
use crate::{BookId, Reference, Testament, Verse};

/// Options controlling [`concordance_with`].
///
/// The default searches the whole Bible and ignores letter case.
///
/// ```
/// use bible::{BookId, ConcordanceOptions};
///
/// let options = ConcordanceOptions::new().book(BookId::Psalms);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConcordanceOptions {
    /// Restrict results to these books. An empty list means all books.
    pub books: Vec<BookId>,
    /// Restrict results to this testament, if set.
    pub testament: Option<Testament>,
    /// Match letter case exactly when `true`. Defaults to `false`.
    pub case_sensitive: bool,
}

impl ConcordanceOptions {
    /// Returns options that search the whole Bible case-insensitively.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one book to the book filter (duplicates are ignored).
    pub fn book(mut self, book: BookId) -> Self {
        if !self.books.contains(&book) {
            self.books.push(book);
        }
        self
    }

    /// Replaces the book filter with the given books.
    pub fn books<I: IntoIterator<Item = BookId>>(mut self, books: I) -> Self {
        self.books.clear();
        for book in books {
            if !self.books.contains(&book) {
                self.books.push(book);
            }
        }
        self
    }

    /// Restricts results to one testament.
    pub fn testament(mut self, testament: Testament) -> Self {
        self.testament = Some(testament);
        self
    }

    /// Enables or disables case-sensitive matching.
    pub fn case_sensitive(mut self, case_sensitive: bool) -> Self {
        self.case_sensitive = case_sensitive;
        self
    }
}

/// Every occurrence of the concordance word within one verse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConcordanceEntry {
    reference: Reference,
    text: Verse,
    highlights: Vec<Highlight>,
}

impl ConcordanceEntry {
    /// Returns the validated reference for this verse.
    pub const fn reference(&self) -> Reference {
        self.reference
    }

    /// Returns the complete verse text.
    pub const fn text(&self) -> Verse {
        self.text
    }

    /// Returns the byte ranges of each occurrence of the word in this verse,
    /// in reading order.
    pub fn highlights(&self) -> &[Highlight] {
        &self.highlights
    }

    /// Returns how many times the word occurs in this verse.
    pub fn occurrences(&self) -> usize {
        self.highlights.len()
    }
}

/// The complete result of a concordance lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Concordance {
    word: String,
    entries: Vec<ConcordanceEntry>,
    total_occurrences: usize,
}

impl Concordance {
    /// Returns the normalized headword that was looked up: lowercased unless
    /// case-sensitive lookup was requested, with curved apostrophes converted
    /// to ASCII `'`.
    pub fn word(&self) -> &str {
        &self.word
    }

    /// Returns one entry per verse containing the word, in canonical order.
    pub fn entries(&self) -> &[ConcordanceEntry] {
        &self.entries
    }

    /// Returns the number of verses containing the word
    /// (`entries().len()`).
    pub fn verse_count(&self) -> usize {
        self.entries.len()
    }

    /// Returns the total number of individual occurrences across all verses.
    /// A verse in which the word appears three times contributes three.
    pub const fn total_occurrences(&self) -> usize {
        self.total_occurrences
    }

    /// Returns `true` when no occurrence was found.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Consumes the concordance and returns its entries.
    pub fn into_entries(self) -> Vec<ConcordanceEntry> {
        self.entries
    }
}

impl<'a> IntoIterator for &'a Concordance {
    type Item = &'a ConcordanceEntry;
    type IntoIter = slice::Iter<'a, ConcordanceEntry>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.iter()
    }
}

impl IntoIterator for Concordance {
    type Item = ConcordanceEntry;
    type IntoIter = std::vec::IntoIter<ConcordanceEntry>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

/// An error returned by [`concordance`] or [`concordance_with`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConcordanceError {
    /// The supplied word is empty or only whitespace.
    Empty,
    /// The supplied value is not a single word. Punctuation, wildcards,
    /// whitespace, and multiple words are rejected.
    InvalidWord {
        /// The rejected input.
        word: String,
    },
}

impl fmt::Display for ConcordanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("concordance word must not be empty"),
            Self::InvalidWord { word } => {
                write!(f, "`{word}` is not a single word")
            }
        }
    }
}

impl std::error::Error for ConcordanceError {}

fn normalize_word(word: &str, case_sensitive: bool) -> Result<String, ConcordanceError> {
    let trimmed = word.trim();
    if trimmed.is_empty() {
        return Err(ConcordanceError::Empty);
    }

    let tokens = tokenize(trimmed, case_sensitive);
    match tokens.as_slice() {
        [token] if token.start == 0 && token.end == trimmed.len() => {
            Ok(token.text.clone().into_owned())
        }
        _ => Err(ConcordanceError::InvalidWord {
            word: word.to_string(),
        }),
    }
}

/// Lists every occurrence of one word in the whole Bible, case-insensitively.
///
/// The word must be a single token: letters or digits optionally joined by
/// internal apostrophes. Curved apostrophes are treated like ASCII `'`, so
/// `LORD’s` and `LORD's` are equivalent. Surrounding whitespace is ignored.
///
/// Results are grouped by verse in canonical order, and each entry records
/// the byte range of every occurrence in that verse. Use
/// [`concordance_with`] to filter by book or testament or to match case
/// exactly.
///
/// # Errors
///
/// Returns [`ConcordanceError::Empty`] for empty input and
/// [`ConcordanceError::InvalidWord`] when the input is not one word (for
/// example `love*`, `"in the beginning"`, or `love, hope`).
///
/// # Examples
///
/// ```
/// use bible::{concordance, BookId};
///
/// let result = concordance("Jesus").unwrap();
/// assert_eq!(result.word(), "jesus");
/// assert_eq!(
///     result.entries()[0].reference().to_string(),
///     "Matthew 1:1"
/// );
/// assert!(result.total_occurrences() >= result.verse_count());
/// for entry in &result {
///     assert_eq!(entry.highlights().len(), entry.occurrences());
///     for highlight in entry.highlights() {
///         let matched = highlight.get(entry.text()).unwrap();
///         assert_eq!(matched.to_lowercase(), "jesus");
///     }
/// }
/// ```
pub fn concordance(word: &str) -> Result<Concordance, ConcordanceError> {
    concordance_with(word, &ConcordanceOptions::new())
}

/// Lists every occurrence of one word, with book/testament and case options.
///
/// See [`concordance`] for the accepted word format and result ordering.
///
/// # Errors
///
/// Returns [`ConcordanceError::Empty`] for empty input and
/// [`ConcordanceError::InvalidWord`] when the input is not one word.
///
/// # Examples
///
/// ```
/// use bible::{concordance_with, BookId, ConcordanceOptions};
///
/// let options = ConcordanceOptions::new()
///     .book(BookId::Psalms)
///     .case_sensitive(true);
/// let result = concordance_with("LORD", &options).unwrap();
/// assert_eq!(result.word(), "LORD");
/// assert!(result.entries().iter().all(|entry| {
///     entry.highlights().iter().all(|h| h.get(entry.text()) == Some("LORD"))
/// }));
/// ```
pub fn concordance_with(
    word: &str,
    options: &ConcordanceOptions,
) -> Result<Concordance, ConcordanceError> {
    let needle = normalize_word(word, options.case_sensitive)?;
    let allowed = allowed_books(&options.books, options.testament);

    let mut entries = Vec::new();
    let mut total_occurrences = 0usize;

    for id in BookId::ALL {
        if !allowed[id.index()] {
            continue;
        }

        let book = id.book();
        for (chapter_index, chapter_text) in book.chapters().iter().enumerate() {
            let Ok(chapter_number) = u8::try_from(chapter_index + 1) else {
                continue;
            };

            for (verse_index, &verse_text) in chapter_text.iter().enumerate() {
                let tokens = tokenize(verse_text, options.case_sensitive);
                let highlights: Vec<Highlight> = tokens
                    .iter()
                    .filter(|token| token.text.as_ref() == needle.as_str())
                    .map(|token| Highlight::from_span(token.start, token.end))
                    .collect();

                if highlights.is_empty() {
                    continue;
                }

                let Ok(verse_number) = u8::try_from(verse_index + 1) else {
                    continue;
                };
                let Some(reference) = Reference::new(id, chapter_number, verse_number) else {
                    continue;
                };

                total_occurrences += highlights.len();
                entries.push(ConcordanceEntry {
                    reference,
                    text: verse_text,
                    highlights,
                });
            }
        }
    }

    Ok(Concordance {
        word: needle,
        entries,
        total_occurrences,
    })
}
