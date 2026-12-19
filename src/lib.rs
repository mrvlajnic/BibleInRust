//! The complete King James Version (KJV) Bible as typed, dependency-free Rust data.
//!
//! This crate contains all 66 books, 1,189 chapters, and 31,102 verses of the
//! King James Version. Every verse is a `&'static str` stored in Rust source
//! files under `src/data/`, so the text is compiled into the library and needs
//! no files, network, or runtime parsing.
//!
//! # Quick start
//!
//! ```
//! use bible::{BookId, Testament};
//!
//! let john = BookId::John.book();
//! assert_eq!(john.testament(), Testament::New);
//! assert_eq!(john.chapter_count(), 21);
//! assert_eq!(
//!     john.verse(3, 16),
//!     Some(
//!         "For God so loved the world, that he gave his only begotten Son, \
//!          that whosoever believeth in him should not perish, but have everlasting life."
//!     )
//! );
//! ```
//!
//! Chapter and verse numbers in methods are **1-based**, matching how Bible
//! references are written. Slice indices such as `chapters()[0]` remain
//! zero-based as usual in Rust.
//!
//! # Text
//!
//! The text is the standardized 1769 King James Version from the
//! public-domain eBible.org USFM edition. Inline markup (Strong's numbers,
//! footnotes, cross-references, pilcrows) and non-verse headings have been
//! removed. Words printed in italics in the KJV (supplied English words such
//! as "was" in Genesis 1:2) are included as ordinary text. The original
//! typography is otherwise preserved, including curly apostrophes (`’`), the
//! em dash (`—`), and the ligatures `Æ`/`æ`. See `README.md` for full
//! provenance details.
//!
//! # Search and concordance
//!
//! The crate also includes a dependency-free search engine and concordance:
//!
//! - [`search`] evaluates boolean queries with whole-word terms, quoted
//!   phrases, trailing `*` prefix wildcards, `AND` / `OR` / `NOT`,
//!   parentheses, and implicit `AND`. Results arrive in canonical order with
//!   ready-to-use highlight spans and can be filtered by book or testament and
//!   paginated with `offset` / `limit`. See [`SearchOptions`] and
//!   [`QueryError`].
//! - [`concordance`] and [`concordance_with`] list every individual occurrence
//!   of a single word across the Bible, grouped by verse, with total verse
//!   and occurrence counts.
//! - [`Reference`] is a validated verse locator that sorts in canonical order
//!   and displays as a citation such as `John 3:16`.
//!
//! ```
//! use bible::{concordance_with, search, BookId, ConcordanceOptions, SearchOptions};
//!
//! let results = search("\"in the beginning\"", &SearchOptions::new()).unwrap();
//! assert_eq!(results.matches()[0].reference().to_string(), "Genesis 1:1");
//!
//! let lords = concordance_with(
//!     "LORD",
//!     &ConcordanceOptions::new().book(BookId::Psalms),
//! )
//! .unwrap();
//! assert!(lords.total_occurrences() >= lords.verse_count());
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod concordance;
mod data;
mod filter;
mod reference;
mod search;
mod text;

use std::fmt;

pub use concordance::{
    concordance, concordance_with, Concordance, ConcordanceEntry, ConcordanceError,
    ConcordanceOptions,
};
pub use reference::Reference;
pub use search::{
    search, Highlight, QueryError, SearchMatch, SearchOptions, SearchResults, MAX_QUERY_LEN,
    MAX_QUERY_NESTING, MAX_QUERY_TOKENS,
};

/// A single verse of Scripture.
pub type Verse = &'static str;

/// A chapter: a non-empty slice of verses in order.
pub type Chapter = &'static [Verse];

/// The number of books in the Bible.
pub const BOOK_COUNT: usize = 66;

/// The number of chapters in the Bible.
pub const CHAPTER_COUNT: usize = 1_189;

/// The number of verses in the Bible.
pub const VERSE_COUNT: usize = 31_102;

/// The testament a book belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Testament {
    /// The Old Testament: 39 books, Genesis through Malachi.
    Old,
    /// The New Testament: 27 books, Matthew through Revelation.
    New,
}

impl Testament {
    /// Returns the testament's conventional name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Old => "Old Testament",
            Self::New => "New Testament",
        }
    }
}

impl fmt::Display for Testament {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The 66 books of the Bible, in canonical order.
///
/// Each variant's discriminant is its zero-based canonical index, so
/// `BookId::John as usize` is `42` and [`BIBLE`] can be indexed directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum BookId {
    /// Genesis
    Genesis = 0,
    /// Exodus
    Exodus = 1,
    /// Leviticus
    Leviticus = 2,
    /// Numbers
    Numbers = 3,
    /// Deuteronomy
    Deuteronomy = 4,
    /// Joshua
    Joshua = 5,
    /// Judges
    Judges = 6,
    /// Ruth
    Ruth = 7,
    /// 1 Samuel
    FirstSamuel = 8,
    /// 2 Samuel
    SecondSamuel = 9,
    /// 1 Kings
    FirstKings = 10,
    /// 2 Kings
    SecondKings = 11,
    /// 1 Chronicles
    FirstChronicles = 12,
    /// 2 Chronicles
    SecondChronicles = 13,
    /// Ezra
    Ezra = 14,
    /// Nehemiah
    Nehemiah = 15,
    /// Esther
    Esther = 16,
    /// Job
    Job = 17,
    /// Psalms
    Psalms = 18,
    /// Proverbs
    Proverbs = 19,
    /// Ecclesiastes
    Ecclesiastes = 20,
    /// Song of Solomon
    SongOfSolomon = 21,
    /// Isaiah
    Isaiah = 22,
    /// Jeremiah
    Jeremiah = 23,
    /// Lamentations
    Lamentations = 24,
    /// Ezekiel
    Ezekiel = 25,
    /// Daniel
    Daniel = 26,
    /// Hosea
    Hosea = 27,
    /// Joel
    Joel = 28,
    /// Amos
    Amos = 29,
    /// Obadiah
    Obadiah = 30,
    /// Jonah
    Jonah = 31,
    /// Micah
    Micah = 32,
    /// Nahum
    Nahum = 33,
    /// Habakkuk
    Habakkuk = 34,
    /// Zephaniah
    Zephaniah = 35,
    /// Haggai
    Haggai = 36,
    /// Zechariah
    Zechariah = 37,
    /// Malachi
    Malachi = 38,
    /// Matthew
    Matthew = 39,
    /// Mark
    Mark = 40,
    /// Luke
    Luke = 41,
    /// John
    John = 42,
    /// Acts
    Acts = 43,
    /// Romans
    Romans = 44,
    /// 1 Corinthians
    FirstCorinthians = 45,
    /// 2 Corinthians
    SecondCorinthians = 46,
    /// Galatians
    Galatians = 47,
    /// Ephesians
    Ephesians = 48,
    /// Philippians
    Philippians = 49,
    /// Colossians
    Colossians = 50,
    /// 1 Thessalonians
    FirstThessalonians = 51,
    /// 2 Thessalonians
    SecondThessalonians = 52,
    /// 1 Timothy
    FirstTimothy = 53,
    /// 2 Timothy
    SecondTimothy = 54,
    /// Titus
    Titus = 55,
    /// Philemon
    Philemon = 56,
    /// Hebrews
    Hebrews = 57,
    /// James
    James = 58,
    /// 1 Peter
    FirstPeter = 59,
    /// 2 Peter
    SecondPeter = 60,
    /// 1 John
    FirstJohn = 61,
    /// 2 John
    SecondJohn = 62,
    /// 3 John
    ThirdJohn = 63,
    /// Jude
    Jude = 64,
    /// Revelation
    Revelation = 65,
}

impl BookId {
    /// All 66 book identifiers in canonical order.
    pub const ALL: [Self; BOOK_COUNT] = [
        Self::Genesis,
        Self::Exodus,
        Self::Leviticus,
        Self::Numbers,
        Self::Deuteronomy,
        Self::Joshua,
        Self::Judges,
        Self::Ruth,
        Self::FirstSamuel,
        Self::SecondSamuel,
        Self::FirstKings,
        Self::SecondKings,
        Self::FirstChronicles,
        Self::SecondChronicles,
        Self::Ezra,
        Self::Nehemiah,
        Self::Esther,
        Self::Job,
        Self::Psalms,
        Self::Proverbs,
        Self::Ecclesiastes,
        Self::SongOfSolomon,
        Self::Isaiah,
        Self::Jeremiah,
        Self::Lamentations,
        Self::Ezekiel,
        Self::Daniel,
        Self::Hosea,
        Self::Joel,
        Self::Amos,
        Self::Obadiah,
        Self::Jonah,
        Self::Micah,
        Self::Nahum,
        Self::Habakkuk,
        Self::Zephaniah,
        Self::Haggai,
        Self::Zechariah,
        Self::Malachi,
        Self::Matthew,
        Self::Mark,
        Self::Luke,
        Self::John,
        Self::Acts,
        Self::Romans,
        Self::FirstCorinthians,
        Self::SecondCorinthians,
        Self::Galatians,
        Self::Ephesians,
        Self::Philippians,
        Self::Colossians,
        Self::FirstThessalonians,
        Self::SecondThessalonians,
        Self::FirstTimothy,
        Self::SecondTimothy,
        Self::Titus,
        Self::Philemon,
        Self::Hebrews,
        Self::James,
        Self::FirstPeter,
        Self::SecondPeter,
        Self::FirstJohn,
        Self::SecondJohn,
        Self::ThirdJohn,
        Self::Jude,
        Self::Revelation,
    ];

    /// Returns the zero-based position of the book in canonical order.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Returns the full display name, for example `"1 Corinthians"`.
    pub const fn name(self) -> &'static str {
        BOOK_META[self.index()].1
    }

    /// Returns the conventional abbreviation, for example `"1 Cor"`.
    pub const fn abbreviation(self) -> &'static str {
        BOOK_META[self.index()].2
    }

    /// Returns the testament that contains this book.
    pub const fn testament(self) -> Testament {
        if self.index() < 39 {
            Testament::Old
        } else {
            Testament::New
        }
    }

    /// Returns the complete record for this book.
    pub const fn book(self) -> &'static Book {
        &BIBLE[self.index()]
    }

    /// Looks up a chapter by its 1-based number.
    pub fn chapter(self, chapter: u8) -> Option<Chapter> {
        self.book().chapter(chapter)
    }

    /// Looks up a verse by its 1-based chapter and verse numbers.
    pub fn verse(self, chapter: u8, verse: u8) -> Option<Verse> {
        self.book().verse(chapter, verse)
    }
}

impl fmt::Display for BookId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A book of the Bible: identity, metadata, and its chapter text.
///
/// A `Book` is a small `Copy` value holding static references; the text
/// itself lives in the compiled binary.
#[derive(Debug, Clone, Copy)]
pub struct Book {
    id: BookId,
    name: &'static str,
    abbreviation: &'static str,
    testament: Testament,
    chapters: &'static [Chapter],
}

impl Book {
    /// Returns the book's canonical identifier.
    pub const fn id(&self) -> BookId {
        self.id
    }

    /// Returns the book's full display name, for example `"Song of Solomon"`.
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// Returns the book's conventional abbreviation, for example `"Song"`.
    pub const fn abbreviation(&self) -> &'static str {
        self.abbreviation
    }

    /// Returns the testament that contains this book.
    pub const fn testament(&self) -> Testament {
        self.testament
    }

    /// Returns all chapters in order. Chapter 1 is at slice index 0.
    pub const fn chapters(&self) -> &'static [Chapter] {
        self.chapters
    }

    /// Returns the number of chapters in this book.
    pub const fn chapter_count(&self) -> usize {
        self.chapters.len()
    }

    /// Returns the total number of verses in this book.
    pub fn verse_count(&self) -> usize {
        self.chapters.iter().map(|chapter| chapter.len()).sum()
    }

    /// Looks up a chapter by its 1-based number.
    ///
    /// Returns `None` for chapter 0 or for any number beyond the end of the
    /// book.
    pub fn chapter(&self, chapter: u8) -> Option<Chapter> {
        let index = usize::from(chapter).checked_sub(1)?;
        self.chapters.get(index).copied()
    }

    /// Looks up a verse by its 1-based chapter and verse numbers.
    ///
    /// Returns `None` if either number is 0 or out of range.
    pub fn verse(&self, chapter: u8, verse: u8) -> Option<Verse> {
        let chapter = self.chapter(chapter)?;
        let index = usize::from(verse).checked_sub(1)?;
        chapter.get(index).copied()
    }

    /// Iterates over every verse in the book in canonical order.
    pub fn verses(&self) -> impl Iterator<Item = Verse> + '_ {
        self.chapters
            .iter()
            .flat_map(|chapter| chapter.iter().copied())
    }
}

/// Book identity, name, abbreviation, and testament in canonical order.
const BOOK_META: [(BookId, &str, &str, Testament); BOOK_COUNT] = [
    (BookId::Genesis, "Genesis", "Gen", Testament::Old),
    (BookId::Exodus, "Exodus", "Exod", Testament::Old),
    (BookId::Leviticus, "Leviticus", "Lev", Testament::Old),
    (BookId::Numbers, "Numbers", "Num", Testament::Old),
    (BookId::Deuteronomy, "Deuteronomy", "Deut", Testament::Old),
    (BookId::Joshua, "Joshua", "Josh", Testament::Old),
    (BookId::Judges, "Judges", "Judg", Testament::Old),
    (BookId::Ruth, "Ruth", "Ruth", Testament::Old),
    (BookId::FirstSamuel, "1 Samuel", "1 Sam", Testament::Old),
    (BookId::SecondSamuel, "2 Samuel", "2 Sam", Testament::Old),
    (BookId::FirstKings, "1 Kings", "1 Kgs", Testament::Old),
    (BookId::SecondKings, "2 Kings", "2 Kgs", Testament::Old),
    (
        BookId::FirstChronicles,
        "1 Chronicles",
        "1 Chr",
        Testament::Old,
    ),
    (
        BookId::SecondChronicles,
        "2 Chronicles",
        "2 Chr",
        Testament::Old,
    ),
    (BookId::Ezra, "Ezra", "Ezra", Testament::Old),
    (BookId::Nehemiah, "Nehemiah", "Neh", Testament::Old),
    (BookId::Esther, "Esther", "Esth", Testament::Old),
    (BookId::Job, "Job", "Job", Testament::Old),
    (BookId::Psalms, "Psalms", "Ps", Testament::Old),
    (BookId::Proverbs, "Proverbs", "Prov", Testament::Old),
    (BookId::Ecclesiastes, "Ecclesiastes", "Eccl", Testament::Old),
    (
        BookId::SongOfSolomon,
        "Song of Solomon",
        "Song",
        Testament::Old,
    ),
    (BookId::Isaiah, "Isaiah", "Isa", Testament::Old),
    (BookId::Jeremiah, "Jeremiah", "Jer", Testament::Old),
    (BookId::Lamentations, "Lamentations", "Lam", Testament::Old),
    (BookId::Ezekiel, "Ezekiel", "Ezek", Testament::Old),
    (BookId::Daniel, "Daniel", "Dan", Testament::Old),
    (BookId::Hosea, "Hosea", "Hos", Testament::Old),
    (BookId::Joel, "Joel", "Joel", Testament::Old),
    (BookId::Amos, "Amos", "Amos", Testament::Old),
    (BookId::Obadiah, "Obadiah", "Obad", Testament::Old),
    (BookId::Jonah, "Jonah", "Jonah", Testament::Old),
    (BookId::Micah, "Micah", "Mic", Testament::Old),
    (BookId::Nahum, "Nahum", "Nah", Testament::Old),
    (BookId::Habakkuk, "Habakkuk", "Hab", Testament::Old),
    (BookId::Zephaniah, "Zephaniah", "Zeph", Testament::Old),
    (BookId::Haggai, "Haggai", "Hag", Testament::Old),
    (BookId::Zechariah, "Zechariah", "Zech", Testament::Old),
    (BookId::Malachi, "Malachi", "Mal", Testament::Old),
    (BookId::Matthew, "Matthew", "Matt", Testament::New),
    (BookId::Mark, "Mark", "Mark", Testament::New),
    (BookId::Luke, "Luke", "Luke", Testament::New),
    (BookId::John, "John", "John", Testament::New),
    (BookId::Acts, "Acts", "Acts", Testament::New),
    (BookId::Romans, "Romans", "Rom", Testament::New),
    (
        BookId::FirstCorinthians,
        "1 Corinthians",
        "1 Cor",
        Testament::New,
    ),
    (
        BookId::SecondCorinthians,
        "2 Corinthians",
        "2 Cor",
        Testament::New,
    ),
    (BookId::Galatians, "Galatians", "Gal", Testament::New),
    (BookId::Ephesians, "Ephesians", "Eph", Testament::New),
    (BookId::Philippians, "Philippians", "Phil", Testament::New),
    (BookId::Colossians, "Colossians", "Col", Testament::New),
    (
        BookId::FirstThessalonians,
        "1 Thessalonians",
        "1 Thess",
        Testament::New,
    ),
    (
        BookId::SecondThessalonians,
        "2 Thessalonians",
        "2 Thess",
        Testament::New,
    ),
    (BookId::FirstTimothy, "1 Timothy", "1 Tim", Testament::New),
    (BookId::SecondTimothy, "2 Timothy", "2 Tim", Testament::New),
    (BookId::Titus, "Titus", "Titus", Testament::New),
    (BookId::Philemon, "Philemon", "Phlm", Testament::New),
    (BookId::Hebrews, "Hebrews", "Heb", Testament::New),
    (BookId::James, "James", "Jas", Testament::New),
    (BookId::FirstPeter, "1 Peter", "1 Pet", Testament::New),
    (BookId::SecondPeter, "2 Peter", "2 Pet", Testament::New),
    (BookId::FirstJohn, "1 John", "1 John", Testament::New),
    (BookId::SecondJohn, "2 John", "2 John", Testament::New),
    (BookId::ThirdJohn, "3 John", "3 John", Testament::New),
    (BookId::Jude, "Jude", "Jude", Testament::New),
    (BookId::Revelation, "Revelation", "Rev", Testament::New),
];

/// Placeholder used only while assembling [`BIBLE`] in a `const` context.
const EMPTY_BOOK: Book = Book {
    id: BookId::Genesis,
    name: "",
    abbreviation: "",
    testament: Testament::Old,
    chapters: &[],
};

const fn build_bible() -> [Book; BOOK_COUNT] {
    let mut books = [EMPTY_BOOK; BOOK_COUNT];
    let mut index = 0;
    while index < BOOK_COUNT {
        let (id, name, abbreviation, testament) = BOOK_META[index];
        books[index] = Book {
            id,
            name,
            abbreviation,
            testament,
            chapters: data::BOOKS[index],
        };
        index += 1;
    }
    books
}

/// The complete Bible: all 66 books in canonical order.
///
/// You can index this array directly with a [`BookId`] cast to `usize`
/// (`BIBLE[BookId::John as usize]`) or call [`book`].
pub static BIBLE: [Book; BOOK_COUNT] = build_bible();

/// Returns all 66 books in canonical order.
pub const fn books() -> &'static [Book; BOOK_COUNT] {
    &BIBLE
}

/// Returns the book with the given identifier.
pub const fn book(id: BookId) -> &'static Book {
    id.book()
}

/// Looks up a chapter by book and 1-based chapter number.
pub fn chapter(id: BookId, chapter: u8) -> Option<Chapter> {
    id.chapter(chapter)
}

/// Looks up a verse by book and 1-based chapter and verse numbers.
///
/// ```
/// use bible::{BookId, verse};
///
/// assert_eq!(verse(BookId::John, 11, 35), Some("Jesus wept."));
/// assert_eq!(verse(BookId::Genesis, 1, 32), None);
/// ```
pub fn verse(id: BookId, chapter: u8, verse: u8) -> Option<Verse> {
    id.verse(chapter, verse)
}
