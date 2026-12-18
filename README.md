# Bible in Rust

[![CI](https://github.com/mrvlajnic/BibleInRust/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/mrvlajnic/BibleInRust/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

The complete King James Version (KJV) Bible as typed, dependency-free Rust data — the Bible itself, not an application.

| | |
|---|---|
| Books | **66** (39 Old Testament + 27 New Testament) |
| Chapters | **1,189** |
| Verses | **31,102** |
| Text size | 4,107,435 characters |
| Representation | Static Rust string literals in `src/data/*.rs` |
| Runtime dependencies | **None** |

Every verse is a `&'static str` compiled directly into the `bible` library. There are no runtime data files, no parser, and no network access: `cargo build` produces a crate containing the whole Bible.

## Project layout

| Path | Purpose |
|---|---|
| `src/lib.rs` | Public API, book metadata, typed lookups |
| `src/data/<book>.rs` | Generated Rust source: 66 books of chapters and verses |
| `src/data/mod.rs` | Generated index of the 66 book modules |
| `tests/bible.rs` | Canonical counts, exact verses, bounds, and text-integrity tests |
| `tools/generate.py` | Deterministic USFM → Rust generator |
| `source/eng-kjv_usfm.zip` | Verified upstream eBible.org USFM archive |
| `source/eng-kjv_copyright.html` | Upstream copyright and public-domain notice |
| `source/README.md` | Provenance, license, and conversion notes |
| `.github/workflows/ci.yml` | CI: regeneration check, formatting, Clippy, tests |

## Usage

Add the crate as a path dependency, or use it directly from this repository:

```toml
[dependencies]
bible = { path = "path/to/BibleInRust" }
```

```rust
use bible::{verse, BookId, Testament, BIBLE};

fn main() {
    let john = BookId::John.book();
    assert_eq!(john.name(), "John");
    assert_eq!(john.abbreviation(), "John");
    assert_eq!(john.testament(), Testament::New);
    assert_eq!(john.chapter_count(), 21);

    assert_eq!(
        john.verse(3, 16),
        Some(
            "For God so loved the world, that he gave his only begotten Son, \
             that whosoever believeth in him should not perish, but have everlasting life."
        )
    );
    assert_eq!(verse(BookId::John, 11, 35), Some("Jesus wept."));

    // BIBLE holds all 66 books in canonical order.
    let psalms = &BIBLE[BookId::Psalms as usize];
    assert_eq!(psalms.chapter_count(), 150);
    assert_eq!(psalms.verse(23, 1), Some("The LORD is my shepherd; I shall not want."));
}
```

### API

Chapter and verse arguments are **1-based**, matching how Bible references are written. Slice indices such as `chapters()[0]` are zero-based as usual in Rust. All lookups return `None` for `0` or any out-of-range number.

```rust
pub const BOOK_COUNT: usize = 66;
pub const CHAPTER_COUNT: usize = 1_189;
pub const VERSE_COUNT: usize = 31_102;

pub type Verse = &'static str;
pub type Chapter = &'static [Verse];

pub static BIBLE: [Book; 66];

pub const fn books() -> &'static [Book; 66];
pub const fn book(id: BookId) -> &'static Book;
pub fn chapter(id: BookId, chapter: u8) -> Option<Chapter>;
pub fn verse(id: BookId, chapter: u8, verse: u8) -> Option<Verse>;
```

- **`BookId`** — enum of the 66 books in canonical order, with explicit `#[repr(u8)]` discriminants. `BookId::ALL` is the canonical list. Methods: `index()`, `name()`, `abbreviation()`, `testament()`, `book()`, `chapter(ch)`, `verse(ch, v)`. Implements `Display`.
- **`Testament`** — `Old` or `New`, with `name()` and `Display`.
- **`Book`** — a small `Copy` record. Methods: `id()`, `name()`, `abbreviation()`, `testament()`, `chapters()`, `chapter_count()`, `verse_count()`, `chapter(ch)`, `verse(ch, v)`, `verses()`.
- **`BIBLE`** — all 66 `Book` values, indexable by `BookId as usize`.

Examples:

```rust
use bible::{chapter, BookId};

let psalm_117 = chapter(BookId::Psalms, 117).unwrap();
assert_eq!(psalm_117.len(), 2); // shortest chapter by verse count
assert_eq!(psalm_117[0], "O praise the LORD, all ye nations: praise him, all ye people.");

for book in bible::books() {
    println!("{}: {} chapters", book.name(), book.chapter_count());
}
```

## The text

### Source and license

The text comes from the **King James Version + Apocrypha** USFM archive published by [eBible.org](https://ebible.org/eng-kjv/), courtesy of the [CrossWire Bible Society](https://crosswire.org/):

- URL: <https://ebible.org/Scriptures/eng-kjv_usfm.zip>
- Downloaded: 2026-12-18
- Archive SHA-256: `2d88d0a00a0af0862457416c15656f617cfa64fe4c52b68cd8c4127302385508`
- Upstream description: *"The King James Version or Authorized Version of the Holy Bible, using the standardized text of 1769"* (source files dated 2026-11-15)
- Status: **Public domain** outside the United Kingdom. (In the UK, letters patent restrict printing/importing; see `source/eng-kjv_copyright.html`.)

Only the **66 protocanonical books** are included; the Apocrypha/deuterocanonical books present in the archive are intentionally omitted. The included text has the standard KJV structure: 66 books, 1,189 chapters, and 31,102 verses.

### Conversion rules

`tools/generate.py` converts the USFM files with these rules:

1. Keeps only the 66 protocanonical books, in canonical Protestant order.
2. Keeps every verse's words exactly as found in the source; supplied words that the KJV prints in italics (for example "was" in Genesis 1:2) are included as plain text.
3. Removes non-verse material: Strong's-number tags, footnotes, cross-references, paragraph pilcrows (`¶`), book headers, and unnumbered headings — the 116 Psalm title lines (`\d`), Psalm 119's 22 Hebrew letter headings, and the 14 epistle subscriptions (`\s1`, such as "Written to the Romans from Corinthus…").
4. Removes inline USFM markup while retaining its text, collapses whitespace, and removes markup-induced spaces before punctuation.
5. Preserves the source's typography: curly apostrophes (`’`, U+2019), the em dash (`—`, U+2014), the ligatures `Æ`/`æ`, and the bracketed `[but]` in 1 John 2:23.
6. Performs no spellings modernization and no other textual edits.

### Verification

The generator refuses to run unless the archive hash, every book's chapter count and verse count, and the final text digest all match the recorded values. The test suite additionally checks:

- all 66 book names, abbreviations, testaments, chapter counts, and verse counts;
- every chapter is non-empty and every verse is reachable through every lookup path;
- canonical ordering (Malachi is Old Testament book 39, Matthew is New Testament book 1, book 66 is Revelation);
- exact text of representative verses, including Genesis 1:1, Genesis 6:5, Exodus 32:32, Psalm 23:1, Psalm 119:176, Isaiah 7:14, John 3:16, John 11:35, 1 John 2:23, and Revelation 22:21;
- out-of-range and zero lookups return `None`;
- 66 books, 1,189 chapters, 31,102 verses, 4,107,435 characters;
- text cleanliness (no empty verses, control characters, leftover markup, double spaces, or punctuation-spacing artifacts);
- the shortest verse (John 11:35, 11 characters) and longest verse (Esther 8:9, 528 characters).

Integrity fingerprints:

- Text SHA-256 over records `"{book_index}|{chapter}|{verse}|{text}\n"`:
  `6f8e5f1242606d6d20ef559a0a47f7c5a338ad671a5ea1c370da95c5c9a87f6d`
- FNV-1a 64-bit over the same byte stream: `0x51cac7c6088b66c4`

During construction, verse boundaries and totals were also cross-checked against two independent KJV datasets (`thiagobodruk/bible` and `aruljohn/Bible-kjv`); all 66 book chapter counts, all 1,189 chapter verse counts, and the 31,102 total matched exactly.

## Regenerating and testing

The generated Rust files and the compiled crate are self-contained; you only need Python and Rust to regenerate or test the crate.

```sh
python tools/generate.py
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

`tools/generate.py` requires only the Python 3 standard library and reads `source/eng-kjv_usfm.zip`. GitHub Actions runs the same checks on every push to `main` and every pull request.

## Contributing

Issues and pull requests are welcome. Do not edit `src/data/*.rs` by hand: change `tools/generate.py` (or the documented upstream source) and regenerate. Before opening a pull request, run the commands under [Regenerating and testing](#regenerating-and-testing).

## License

- The Rust code, tests, and generator in this repository are released under the MIT License; see `LICENSE`.
- The King James Version text is in the public domain outside the United Kingdom; see `source/README.md` and `source/eng-kjv_copyright.html` for upstream notices. The MIT License does not claim ownership of the Scripture text.
