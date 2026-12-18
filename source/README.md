# Source provenance

`eng-kjv_usfm.zip` is the unmodified upstream archive used to generate `src/data/*.rs`.

| Field | Value |
|---|---|
| Edition | King James Version + Apocrypha (USFM) |
| Publisher | [eBible.org](https://ebible.org/eng-kjv/) |
| Courtesy of | [CrossWire Bible Society](https://crosswire.org/) and eBible.org |
| Download URL | <https://ebible.org/Scriptures/eng-kjv_usfm.zip> |
| Downloaded (UTC) | 2026-12-18 |
| Archive size | 2,771,067 bytes |
| Archive SHA-256 | `2d88d0a00a0af0862457416c15656f617cfa64fe4c52b68cd8c4127302385508` |
| Upstream source date | 2026-11-15 (per `copr.htm` inside the archive) |
| Upstream archive generated | 2026-12-08 (per `copr.htm` inside the archive) |

From the archive's `copr.htm` (also saved verbatim as `eng-kjv_copyright.html`):

> The King James Version or Authorized Version of the Holy Bible, using the standardized text of 1769, with Apocrypha/Deuterocanon

> This free text of the King James Version of the Holy Bible is brought to you courtesy of the Crosswire Bible Society and eBible.org.

> You may copy the King James Version of the Holy Bible freely. If you find a typo that is not just an archaic spelling, please report it.

The same notice explains the copyright status: the text is public domain outside the United Kingdom; in the UK, letters patent restrict printing/importing. This repository does not provide legal advice; consult the upstream notice for details.

## Scope

The archive contains 80 book files: the 66 protocanonical books plus 14 Apocrypha/deuterocanonical books, along with a preface. This project includes **only the 66 protocanonical books** (Genesis through Revelation, in canonical order). The Apocrypha, preface, and front matter are not part of the generated Rust data.

## Conversion summary

`tools/generate.py` reads the archive, verifies its SHA-256, and parses each of the 66 books:

- removes footnotes (`\f ... \f*`), cross-references (`\x ... \x*`), and Strong's-number attributes (`|strong="..."`);
- strips inline character markers (`\w`, `\add`, `\nd`, `\wj`, `\tl`) while retaining the text inside them;
- removes paragraph pilcrows (`¶`);
- omits non-verse lines: book headers (`\h`, `\toc*`, `\mt*`, `\id`), the 116 unnumbered Psalm titles (`\d`), Psalm 119's 22 Hebrew letter headings (`\s1`), and the 14 epistle subscriptions (`\s1`, such as "Written to the Romans from Corinthus…");
- appends continuation lines (`\p`, `\q1`, etc.) to their verse;
- collapses whitespace and removes spaces before punctuation (for example `,` and `;`).

The verse text is otherwise untouched. Italic supplied words from the KJV (`\add`) are included as plain text; there is no italics markup in the generated data. The source's curly apostrophes (U+2019), em dash (U+2014), `Æ`/`æ`, and `[but]` in 1 John 2:23 are preserved.

## Verification fingerprints

- Parsed text: 66 books, 1,189 chapters, 31,102 verses, 4,107,435 characters.
- SHA-256 over the UTF-8 records `"{book_index}|{chapter}|{verse}|{text}\n"` (book index 0–65, chapter/verse 1-based):
  `6f8e5f1242606d6d20ef559a0a47f7c5a338ad671a5ea1c370da95c5c9a87f6d`
- FNV-1a 64-bit over the same records: `0x51cac7c6088b66c4`
- Every book's chapter and verse count is pinned in `tools/generate.py` and checked by `tests/bible.rs`.

## Upstream license statement

The archive's `copr.htm` states that the KJV text is public domain outside the UK and may be copied freely. `eng-kjv_copyright.html` is a verbatim copy of that file. The archive does not contain a separate license file for the USFM markup; the MIT license in this repository covers the original Rust code, tests, and generator, not the Scripture text.
