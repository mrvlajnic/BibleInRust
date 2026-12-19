# bible-in-rust-wasm

The complete King James Version Bible, boolean search, and concordance in a single WebAssembly module with a zero-dependency JavaScript wrapper. Works in Node.js 18+ and modern browsers.

- **66 books, 1,189 chapters, 31,102 verses** compiled into one `.wasm` file
- **Synchronous calls after load**: no server, no database, no network requests at query time
- **No npm runtime dependencies**
- **TypeScript declarations** in `index.d.ts`
- **Prebuilt binary** at `bible_wasm_bg.wasm` (about 4.6 MB uncompressed)

## Quick start (Node.js)

```js
import { Bible } from './index.js';
// When installed/packed as a package: import { Bible } from 'bible-in-rust-wasm';

const bible = await Bible.load(); // reads sibling bible_wasm_bg.wasm from disk

console.log(bible.info().verses); // 31102
console.log(bible.chapter('John', 3).verseCount); // 36

const verse = bible.verse('John', 3, 16);
console.log(verse.reference); // "John 3:16"
console.log(verse.text);

const page = bible.search('faith AND love', { limit: 4, offset: 2 });
console.log(page.totalMatches); // 16
console.log(page.matches[0].reference); // "Galatians 5:22"

const match = page.matches[0];
console.log(match.highlights.map(({ start, end }) => match.text.slice(start, end)));
// ["love", "faith"]

const love = bible.concordance('love');
console.log(love.verseCount, love.totalOccurrences); // 280 310
```

## Quick start (browser)

Serve the package directory over HTTP (including `bible_wasm_bg.wasm`) and import `index.js`:

```html
<script type="module">
  import { Bible } from './wasm/index.js';

  const bible = await Bible.load(); // fetches the sibling .wasm file

  const results = bible.search('"in the beginning"', { limit: 3 });
  console.log(results.totalMatches); // 17
  console.log(results.matches[0].reference); // "Genesis 1:1"
</script>
```

Bundlers that recognize `new URL('./bible_wasm_bg.wasm', import.meta.url)` will emit the `.wasm` asset automatically. If your setup needs explicit control, pass bytes or a URL:

```js
const bible = await Bible.load({ bytes: wasmBytes }); // ArrayBuffer or TypedArray view
const other = await Bible.load({ url: new URL('./bible_wasm_bg.wasm', import.meta.url) });
```

## API

`Bible.load(options?)` returns a `Promise<Bible>`. `loadBible(options?)` is an alias. Once loaded, every method is synchronous and returns plain JSON-compatible data.

| Method | Returns | Description |
|---|---|---|
| `info()` | `Info` | Translation metadata and corpus totals |
| `books()` | `BookInfo[]` | All 66 books in canonical order with ids, names, abbreviations, testaments, and counts |
| `verse(book, chapter, verse)` | `VerseResult` | One verse by 1-based chapter and verse numbers |
| `chapter(book, chapter)` | `ChapterResult` | Every verse of a chapter in order |
| `search(query, options?)` | `SearchResults` | Boolean full-text search with highlights |
| `concordance(word, options?)` | `ConcordanceResult` | Every occurrence of one word, grouped by verse |
| `dispose()` | `void` | Marks the instance disposed; further calls throw |

### `info()`

```json
{
  "name": "King James Version",
  "abbreviation": "KJV",
  "edition": "1769 standardized text",
  "books": 66,
  "oldTestamentBooks": 39,
  "newTestamentBooks": 27,
  "chapters": 1189,
  "verses": 31102,
  "apiVersion": "0.2.0"
}
```

### Book arguments

Methods that take a `book` accept any of the following, case-insensitively:

| Form | Examples |
|---|---|
| Canonical id (same as `BookInfo.id`) | `"Genesis"`, `"FirstJohn"`, `"SongOfSolomon"` |
| Full display name | `"1 John"`, `"Song of Solomon"` |
| Abbreviation | `"Gen"`, `"1 Cor"`, `"Ps"` |
| Kebab slug | `"first-john"`, `"song-of-solomon"` |
| Compact name (no spaces) | `"1john"`, `"1corinthians"` |
| Zero-based canonical index | `42` for John, `0` for Genesis, `65` for Revelation |

### `verse()` and `chapter()`

```js
bible.verse('1 Cor', 13, 4);
// {
//   reference: "1 Corinthians 13:4",
//   book: "FirstCorinthians",
//   bookName: "1 Corinthians",
//   chapter: 13,
//   verse: 4,
//   text: "Charity suffereth long, and is kind; charity envieth not; ..."
// }

bible.chapter('2 John', 1);
// {
//   book: "SecondJohn",
//   bookName: "2 John",
//   chapter: 1,
//   verseCount: 13,
//   verses: [{ verse: 1, text: "..." }, ...]
// }
```

`book` is always the canonical id (`BookInfo.id`); `bookName` is the human-readable name. Chapters and verses are 1-based. Out-of-range coordinates throw a `BibleError` with code `"outOfRange"`.

### `search(query, options?)`

```js
const results = bible.search('(faith OR hope) AND charity', {
  books: ['1 Corinthians', 'Titus'],
  testament: 'new',
  caseSensitive: false,
  limit: 10,
  offset: 0,
});
```

Options (all optional):

| Option | Type | Meaning |
|---|---|---|
| `books` | `Array<string \| number>` | Restrict to a union of books. Omit for all books. |
| `testament` | `"old" \| "new"` | Restrict to one testament. Also accepts `"OT"`/`"NT"` and `"Old Testament"`/`"New Testament"`. |
| `caseSensitive` | `boolean` | Match letter case exactly. Default `false`. |
| `limit` | `number` | Maximum matches to return. Omit for all remaining matches. |
| `offset` | `number` | Number of matching verses to skip. Default `0`. |

Query syntax:

| Syntax | Meaning | Example |
|---|---|---|
| `word` | Whole-word match, case-insensitive by default; ignores punctuation; `’` equals `'` | `love`, `LORD's` |
| `prefix*` | Trailing `*` matches any word starting with `prefix` | `lov*` matches love, loved, lovest, loveth |
| `"several words"` | Consecutive words, ignoring case and punctuation between them; supports `\"` and `\\` | `"in the beginning"` |
| `AND` | Both operands match; uppercase only | `faith AND love` |
| `OR` | Either operand matches; uppercase only | `faith OR hope` |
| `NOT` | Negates the next expression; binds tighter than `AND` | `faith AND NOT doubt` |
| `( ... )` | Grouping and precedence override | `(faith OR hope) AND charity` |
| adjacent expressions | Implicit `AND` | `faith love` |

Operators are uppercase only, so lowercase `and`, `or`, and `not` search for those words. Precedence is `NOT` > `AND` (including implicit `AND`) > `OR`. Results are in canonical Bible order, not relevance order. Limits: 4,096 UTF-8 bytes, 256 lexical tokens, 64 levels of parentheses.

Result shape:

```json
{
  "totalMatches": 16,
  "offset": 2,
  "limit": 4,
  "matches": [
    {
      "reference": "Galatians 5:22",
      "book": "Galatians",
      "bookName": "Galatians",
      "chapter": 5,
      "verse": 22,
      "text": "But the fruit of the Spirit is love, ... goodness, faith,",
      "highlights": [{ "start": 30, "end": 34 }, { "start": 77, "end": 82 }]
    }
  ]
}
```

`totalMatches` is the full hit count before `offset` and `limit`. `limit` is `null` when omitted. Highlights cover positive query terms and phrases that occur in the verse, sorted and merged when they overlap; purely negative queries such as `NOT love` return `highlights: []`.

### `concordance(word, options?)`

```js
const result = bible.concordance('LORD', { caseSensitive: true, testament: 'new' });
// result.word === "LORD"
// result.totalOccurrences === 5
// result.verseCount === 5
// result.entries[0].reference === "Matthew 22:44"
```

`word` must be a single word: letters or digits optionally joined by internal apostrophes. Wildcards, quotes, punctuation, whitespace between words, and boolean operators are rejected with code `"invalidWord"`. Surrounding whitespace is ignored, and curved apostrophes are treated like ASCII `'` (`lord's` and `lord’s` are equivalent).

Options:

| Option | Type | Meaning |
|---|---|---|
| `books` | `Array<string \| number>` | Restrict to a union of books. |
| `testament` | `"old" \| "new"` | Restrict to one testament. |
| `caseSensitive` | `boolean` | Match letter case exactly. Default `false`. |

Result shape:

```json
{
  "word": "love",
  "totalOccurrences": 310,
  "verseCount": 280,
  "entries": [
    {
      "reference": "Genesis 27:4",
      "book": "Genesis",
      "bookName": "Genesis",
      "chapter": 27,
      "verse": 4,
      "text": "And make me savoury meat, such as I love, ...",
      "highlights": [{ "start": 36, "end": 40 }],
      "occurrences": 1
    }
  ]
}
```

`totalOccurrences` counts every individual occurrence; a verse where the word appears four times contributes four. `occurrences` equals `highlights.length` for each entry.

## Highlight offsets

All `highlights` in JavaScript results are **UTF-16 code-unit offsets** into the result's `text`, which is exactly what `String.prototype.slice` uses:

```js
const match = bible.search("lord's", { limit: 1 }).matches[0];
const highlight = match.highlights[0];

match.text.slice(highlight.start, highlight.end); // "lord’s"
```

This differs from UTF-8 byte offsets when text before the match contains multi-byte characters such as the KJV's curly apostrophe (`’`). The WebAssembly layer converts the Rust engine's byte spans to UTF-16 offsets for you.

## Errors

Failed operations throw a `BibleError` with `name === "BibleError"`, a `code`, and a message:

```js
import { Bible, BibleError } from './index.js';

try {
  bible.search('faith AND');
} catch (error) {
  if (error instanceof BibleError) {
    console.error(error.code, error.message);
    // "invalidQuery" "operator AND at byte 6 is missing an operand"
  }
}
```

| Code | When it is thrown |
|---|---|
| `invalidQuery` | A search query is empty, over a limit, or syntactically invalid |
| `invalidWord` | A concordance word is empty or not a single word |
| `unknownBook` | A book argument does not match an id, name, abbreviation, slug, or index 0–65 |
| `outOfRange` | A chapter or verse number does not exist (including `0`) |
| `badRequest` | An option has the wrong type or an unknown option name, or `limit` is invalid |
| `unknownOp` | Only possible when calling the raw JSON protocol directly with an unsupported `op` |
| `internal` | Response encoding failed; should not occur in normal use |

Calling any method after `dispose()` throws a plain `Error` (`"This Bible instance has been disposed"`). Calling `Bible.load({ bytes })` with something other than an `ArrayBuffer` or view rejects with a `TypeError`.

## Package layout

| File | Purpose |
|---|---|
| `index.js` | ES module wrapper and loader |
| `index.d.ts` | TypeScript declarations |
| `bible_wasm_bg.wasm` | Prebuilt WebAssembly module (Bible text + tokenizer + search + concordance + JSON layer) |
| `test/bible.test.mjs` | Node test suite using `node:test` (no test dependencies) |
| `package.json` | Package metadata and `npm test` script |
| `LICENSE` | MIT license text included in the npm package |

## Building and testing

The `.wasm` file is produced from the workspace's `bible-wasm` crate:

```sh
rustup target add wasm32-unknown-unknown
python tools/build_wasm.py   # cargo build -p bible-wasm --target wasm32-unknown-unknown --release
npm --prefix wasm test       # node --test test/bible.test.mjs
```

Run `python tools/build_wasm.py` whenever the Rust library or `crates/bible-wasm` changes, then commit the rebuilt `wasm/bible_wasm_bg.wasm`. The raw ABI and JSON protocol are documented in `crates/bible-wasm/README.md`.

## License

The JavaScript wrapper and Rust crates are MIT licensed; the King James Version text is public domain outside the United Kingdom. See the repository root `LICENSE`, `source/README.md`, and `source/eng-kjv_copyright.html`.
