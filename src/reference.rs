//! Validated verse references.

use std::fmt;

use crate::{BookId, Verse};

/// A validated locator for one verse: a book, a 1-based chapter, and a 1-based
/// verse number.
///
/// A `Reference` can only be constructed through [`Reference::new`], which
/// verifies the coordinates against the embedded Bible, so every `Reference`
/// value is guaranteed to point at an existing verse. References sort in
/// canonical Bible order (book, then chapter, then verse) and display as
/// human-readable citations such as `John 3:16` or `1 Corinthians 13:4`.
///
/// ```
/// use bible::{BookId, Reference};
///
/// let reference = Reference::new(BookId::John, 3, 16).unwrap();
/// assert_eq!(reference.to_string(), "John 3:16");
/// assert_eq!(reference.text(), "For God so loved the world, that he gave his only begotten Son, that whosoever believeth in him should not perish, but have everlasting life.");
///
/// assert!(Reference::new(BookId::John, 3, 37).is_none()); // John 3 has 36 verses
/// assert!(Reference::new(BookId::John, 0, 1).is_none()); // chapters and verses are 1-based
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Reference {
    book: BookId,
    chapter: u8,
    verse: u8,
}

impl Reference {
    /// Creates a reference if the book, chapter, and verse exist.
    ///
    /// Returns `None` when `chapter` or `verse` is `0` or beyond the end of
    /// the book.
    pub fn new(book: BookId, chapter: u8, verse: u8) -> Option<Self> {
        book.verse(chapter, verse)?;
        Some(Self {
            book,
            chapter,
            verse,
        })
    }

    /// Returns the book that contains this verse.
    pub const fn book(self) -> BookId {
        self.book
    }

    /// Returns the 1-based chapter number.
    pub const fn chapter(self) -> u8 {
        self.chapter
    }

    /// Returns the 1-based verse number within the chapter.
    pub const fn verse(self) -> u8 {
        self.verse
    }

    /// Returns the text of this verse.
    ///
    /// This never fails because a `Reference` is validated when constructed.
    pub fn text(self) -> Verse {
        self.book
            .verse(self.chapter, self.verse)
            .expect("a Reference always contains validated coordinates")
    }
}

impl fmt::Display for Reference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}:{}", self.book.name(), self.chapter, self.verse)
    }
}
