# Bible in Rust

[![CI](https://github.com/mrvlajnic/BibleInRust/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/mrvlajnic/BibleInRust/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

The complete King James Version (KJV) Bible as typed, dependency-free Rust data — with a built-in boolean search engine, word concordance, validated verse references, and a ready-to-use WebAssembly/JavaScript package. It is a library and data project, not an application.

| | |
|---|---|
| Books | **66** (39 Old Testament + 27 New Testament) |
| Chapters | **1,189** |
| Verses | **31,102** |
| Text size | 4,107,435 characters |
| Representation | Static Rust string literals in `src/data/*.rs` |
| Core crate dependencies | **None** |
| Search | Boolean queries, phrases, `*` prefixes, filters, pagination, highlights |
| Concordance | Per-verse occurrences, verse counts, and occurrence totals |
| WebAssembly | Prebuilt `wasm/bible_wasm_bg.wasm` plus a zero-dependency JS wrapper |
| JavaScript runtime dependencies | **None** |

Every verse is a `&'static str` compiled directly into the `bible` library. There are no runtime data files, no parser, and no network access: `cargo build` produces a crate containing the whole Bible and its search engine. The Cargo workspace contains two crates: `bible` (the text, search, and concordance, with zero dependencies) and `bible-wasm` (JSON bindings used to build the WebAssembly module). The JavaScript package lives in `wasm/`.

## Project layout

| Path | Purpose |
|---|---|
| `src/lib.rs` | Core public API, book metadata, typed lookups |
| `src/data/<book>.rs` | Generated Rust source: 66 books of chapters and verses |
| `src/search.rs` | Query parser, evaluator, highlights, options, errors |
| `src/concordance.rs` | Word concordance with per-verse occurrence spans |
| `src/reference.rs` | Validated `Reference` type with canonical ordering and `Display` |
| `src/text.rs`, `src/filter.rs` | Shared tokenizer and book/testament filters |
| `tests/` | Rust test suites: `bible.rs`, `search.rs`, `concordance.rs`, `reference.rs` |
| `crates/bible-wasm/` | `wasm32` JSON ABI crate, protocol, and native protocol tests |
| `wasm/` | JavaScript wrapper, TypeScript types, README, Node tests, prebuilt `.wasm` |
| `tools/generate.py` | Deterministic USFM → Rust generator |
| `tools/build_wasm.py` | Builds the release WebAssembly module and copies it into `wasm/` |
| `source/eng-kjv_usfm.zip` | Verified upstream eBible.org USFM archive |
| `source/eng-kjv_copyright.html` | Upstream copyright and public-domain notice |
| `source/README.md` | Provenance, license, and conversion notes |
| `.github/workflows/ci.yml` | CI: regeneration, formatting, Clippy, Rust tests, wasm build, JS tests |

## Rust usage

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

### Lookup API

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
- **`Reference`** — a validated verse locator. `Reference::new(book, chapter, verse)` returns `None` for coordinates that do not exist. Methods: `book()`, `chapter()`, `verse()`, `text()`. References sort in canonical Bible order and display as citations such as `John 3:16`.

## Search

`search(query, &SearchOptions)` is a stateless boolean search engine over all 31,102 verses. It tokenizes the embedded text on the fly, so there is no index to build, persist, or load.

### Query syntax

| Syntax | Meaning | Example |
|---|---|---|
| `word` | Whole-word match, case-insensitive by default; ignores punctuation; internal apostrophes join a word and `’` equals `'` | `love`, `LORD's` |
| `prefix*` | Trailing `*` matches any word starting with `prefix` | `lov*` matches love, loved, lovest, loveth |
| `"several words"` | Consecutive words in order, ignoring case and punctuation between them; supports `\"` and `\\` escapes | `"in the beginning"` |
| `AND` | Both operands match; uppercase only | `faith AND love` |
| `OR` | Either operand matches; uppercase only | `faith OR hope` |
| `NOT` | Negates the following expression; binds tighter than `AND` | `faith AND NOT doubt` |
| `( ... )` | Grouping and precedence override | `(faith OR hope) AND charity` |
| adjacent expressions | Implicit `AND` | `faith love` means `faith AND love` |

Operators are recognized only in **uppercase**, so lowercase `and`, `or`, and `not` search for those English words. Precedence is `NOT` > `AND` (including implicit `AND`) > `OR`. Queries are limited to 4,096 UTF-8 bytes, 256 lexical tokens, and 64 levels of parentheses.

### Search options and results

```rust
use bible::{search, SearchOptions, Testament};

let results = search(
    "(faith OR hope) AND charity",
    &SearchOptions::new().testament(Testament::New),
)
.unwrap();

assert_eq!(results.total_matches(), 11);
let first = &results.matches()[0];
assert_eq!(first.reference().to_string(), "1 Corinthians 13:2");

let highlighted: Vec<&str> = first
    .highlights()
    .iter()
    .filter_map(|highlight| highlight.get(first.text()))
    .collect();
assert_eq!(highlighted, ["faith", "charity"]);

let page = search(
    "faith AND love",
    &SearchOptions::new()
        .testament(Testament::New)
        .offset(2)
        .limit(4),
)
.unwrap();
assert_eq!(page.total_matches(), 16);
assert_eq!(page.len(), 4);
assert_eq!(page.matches()[0].reference().to_string(), "Galatians 5:22");
```

- **`SearchOptions`** — public fields and chainable builders: `book(BookId)` / `books(iter)` (union of books; empty means all), `testament(Testament)`, `case_sensitive(bool)`, `limit(usize)`, `offset(usize)`. The default searches the whole Bible with no limit.
- **`SearchResults`** — `total_matches()` is the unpaginated hit count; `matches()` returns the requested page in canonical order; `len()`, `is_empty()`, `into_matches()`, and `IntoIterator` (owned and by reference) are provided.
- **`SearchMatch`** — `reference()`, `text()`, and `highlights()`. Each `Highlight` is a byte range (`start()`, `end()`, `len()`, `is_empty()`) into the verse text; `Highlight::get(text)` safely returns the matched slice.
- **Highlight rules** — spans cover positive terms and phrases that actually occur in the verse, sorted and merged when they overlap. Purely negative queries such as `NOT love` have no positive terms and therefore return empty highlights.
- **`QueryError`** — returned for empty, malformed, or over-limit queries, with byte positions and human-readable `Display` messages.

The test suite pins independently computed counts for representative queries, for example: `love` = 280 verses; `lov*` = 471; `"in the beginning"` = 17; `faith AND love` = 16; `(faith OR hope) AND charity` = 11; `NOT christ` = 30,580; case-sensitive `LORD` = 5,486 and `Lord` = 1,077; and `LORD's` = 131 case-insensitively.

## Concordance

`concordance(word)` counts every individual occurrence of one word across the whole Bible, grouped by verse in canonical order. A concordance word is a single token — letters or digits optionally joined by internal apostrophes — with no wildcards, quotes, or boolean operators. `concordance_with(word, &ConcordanceOptions)` adds book/testament filters and case sensitivity.

```rust
use bible::{concordance, concordance_with, ConcordanceOptions, Testament};

let love = concordance("love").unwrap();
assert_eq!(love.word(), "love");
assert_eq!(love.verse_count(), 280);
assert_eq!(love.total_occurrences(), 310);

let luke = love
    .entries()
    .iter()
    .find(|entry| entry.reference().to_string() == "Luke 6:32")
    .unwrap();
assert_eq!(luke.occurrences(), 4);
assert_eq!(
    luke.highlights()
        .iter()
        .map(|highlight| highlight.get(luke.text()).unwrap())
        .collect::<Vec<_>>(),
    ["love", "love", "love", "love"]
);

let upper_lord = concordance_with(
    "LORD",
    &ConcordanceOptions::new()
        .case_sensitive(true)
        .testament(Testament::New),
)
.unwrap();
assert_eq!(upper_lord.total_occurrences(), 5);
assert_eq!(upper_lord.word(), "LORD");
```

- **`ConcordanceOptions`** — public fields and builders: `book(BookId)` / `books(iter)`, `testament(Testament)`, and `case_sensitive(bool)`.
- **`Concordance`** — `word()` (normalized headword), `entries()`, `verse_count()`, `total_occurrences()`, `is_empty()`, `into_entries()`, and `IntoIterator` (owned and by reference).
- **`ConcordanceEntry`** — one per matching verse: `reference()`, `text()`, `highlights()` (one byte-range span per occurrence in reading order), and `occurrences()`.
- **`ConcordanceError`** — `Empty` for blank input or `InvalidWord { word }` when the input is not a single word.

Known counts pinned by the tests include `love` = 310 occurrences in 280 verses, `the` = 63,919 in 24,091 verses, case-sensitive `LORD` = 6,456 in 5,486 verses, `Lord` = 1,140 in 1,077 verses, `lord` case-insensitively = 7,830 in 6,667 verses, and `lord's` = 134 in 131 verses.

## JavaScript / WebAssembly package

The `wasm/` directory is a zero-dependency ES module package (`bible-in-rust-wasm`, version 0.2.0) backed by the prebuilt `wasm/bible_wasm_bg.wasm`. It exposes the full Bible, lookup, search, and concordance to Node.js 18+ and modern browsers.

```js
import { Bible } from './wasm/index.js';

const bible = await Bible.load();

console.log(bible.info().verses); // 31102
console.log(bible.verse('John', 3, 16).text);

const page = bible.search('faith AND love', {
  limit: 4,
  offset: 2,
  testament: 'new',
});
console.log(page.totalMatches); // 16
console.log(page.matches[0].reference); // "Galatians 5:22"

// Highlight offsets are UTF-16 code units, ready for String.prototype.slice.
const match = page.matches[0];
const highlighted = match.highlights.map(({ start, end }) => match.text.slice(start, end));
console.log(highlighted); // ["love", "faith"]

const love = bible.concordance('love');
console.log(love.verseCount, love.totalOccurrences); // 280 310
```

- **`Bible.load(options?)`** — in Node.js, reads the sibling `.wasm` from disk; in browsers, fetches it. Pass `{ bytes }` to supply WebAssembly bytes directly or `{ url }` to fetch from a custom URL. `loadBible()` is a convenience alias.
- **Methods (synchronous after load):** `info()`, `books()`, `verse(book, chapter, verse)`, `chapter(book, chapter)`, `search(query, options?)`, `concordance(word, options?)`, and `dispose()`.
- **Book arguments** — accept a canonical id (`"FirstJohn"`), full name (`"1 John"`), abbreviation (`"1 Cor"`), kebab slug (`"first-john"`), compact name (`"1john"`), or 0-based index (`42`), case-insensitively.
- **Highlights** — JavaScript search and concordance results use UTF-16 code-unit offsets, so `text.slice(highlight.start, highlight.end)` works directly even when the verse contains curly apostrophes or other multi-byte characters.
- **Errors** — thrown as `BibleError` with a stable `code`: `badRequest`, `unknownOp`, `unknownBook`, `outOfRange`, `invalidQuery`, `invalidWord`, or `internal`.

See [`wasm/README.md`](wasm/README.md) for the full JavaScript API and [`crates/bible-wasm/README.md`](crates/bible-wasm/README.md) for the raw WebAssembly ABI and JSON protocol.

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

The generator refuses to run unless the archive hash, every book's chapter count and verse count, and the final text digest all match the recorded values. The Rust test suite checks all of the following:

- all 66 book names, abbreviations, testaments, chapter counts, and verse counts;
- every chapter is non-empty and every verse is reachable through every lookup path;
- canonical ordering (Malachi is Old Testament book 39, Matthew is New Testament book 1, book 66 is Revelation);
- exact text of representative verses, including Genesis 1:1, Genesis 6:5, Exodus 32:32, Psalm 23:1, Psalm 119:176, Isaiah 7:14, John 3:16, John 11:35, 1 John 2:23, and Revelation 22:21;
- out-of-range and zero lookups return `None` or an error as appropriate;
- 66 books, 1,189 chapters, 31,102 verses, 4,107,435 characters;
- text cleanliness (no empty verses, control characters, leftover markup, double spaces, or punctuation-spacing artifacts);
- the shortest verse (John 11:35, 11 characters) and longest verse (Esther 8:9, 528 characters);
- search semantics: words, case sensitivity, phrases, prefix wildcards, boolean precedence, negation, implicit `AND`, book/testament filters, pagination, highlights, all syntax-error variants, and the three safety limits;
- concordance semantics: exact occurrences, repeated words within a verse, byte spans, case sensitivity, apostrophe normalization, filters, and invalid words;
- validated references: every verse, canonical ordering, bounds, and display format;
- the WebAssembly JSON protocol (native Rust tests) and the JavaScript wrapper over the actual `.wasm` binary (Node tests).

Integrity fingerprints:

- Text SHA-256 over records `"{book_index}|{chapter}|{verse}|{text}\n"`:
  `6f8e5f1242606d6d20ef559a0a47f7c5a338ad671a5ea1c370da95c5c9a87f6d`
- FNV-1a 64-bit over the same byte stream: `0x51cac7c6088b66c4`

During construction, verse boundaries and totals were also cross-checked against two independent KJV datasets (`thiagobodruk/bible` and `aruljohn/Bible-kjv`); all 66 book chapter counts, all 1,189 chapter verse counts, and the 31,102 total matched exactly. Expected search and concordance counts in the test suites were computed independently from the parsed source text.

## Regenerating and testing

The generated Rust files, the prebuilt WebAssembly module, and the compiled crates are self-contained. Python 3.10+, a recent stable Rust toolchain, the `wasm32-unknown-unknown` target, and Node.js 18+ are needed to regenerate and run every check.

```sh
# Regenerate the Rust Bible text and verify all pinned counts and hashes.
python tools/generate.py

# Rust checks (workspace: bible + bible-wasm).
rustup target add wasm32-unknown-unknown
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p bible-wasm --target wasm32-unknown-unknown -- -D warnings
cargo test --workspace --all-targets
cargo test --workspace --doc

# Rebuild the WebAssembly module and test the JavaScript package.
python tools/build_wasm.py
npm --prefix wasm test
```

`tools/generate.py` and `tools/build_wasm.py` use only the Python 3 standard library; the JavaScript package has no npm dependencies. GitHub Actions runs the same checks on every push to `main` and every pull request, and also verifies that regenerating `src/data/*.rs` produces no diff.

## Contributing

Issues and pull requests are welcome. Do not edit `src/data/*.rs` by hand: change `tools/generate.py` (or the documented upstream source) and regenerate. Rebuild `wasm/bible_wasm_bg.wasm` with `python tools/build_wasm.py` whenever the Rust library changes. Before opening a pull request, run the commands under [Regenerating and testing](#regenerating-and-testing).

## License

- The Rust code, tests, JavaScript wrapper, and generators in this repository are released under the MIT License; see `LICENSE`.
- The King James Version text is in the public domain outside the United Kingdom; see `source/README.md` and `source/eng-kjv_copyright.html` for upstream notices. The MIT License does not claim ownership of the Scripture text.
