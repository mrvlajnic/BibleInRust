# `bible-wasm`

WebAssembly bindings for the [`bible`](../..) crate. This crate turns the embedded King James Version text, the boolean search engine, and the concordance into a single `wasm32-unknown-unknown` module with a tiny JSON-over-linear-memory ABI.

The friendly JavaScript wrapper and prebuilt module live in [`wasm/`](../../wasm/README.md). This crate is intentionally `publish = false`; the Rust library is built and tested as part of the repository workspace.

## Why no `wasm-bindgen`?

The JavaScript API is a small set of JSON-shaped calls, so the binding needs only three exported functions and no generated glue. That keeps the JavaScript wrapper dependency-free (plain ES modules) and the build to a single command:

```sh
rustup target add wasm32-unknown-unknown
cargo build -p bible-wasm --target wasm32-unknown-unknown --release
```

The resulting module is `target/wasm32-unknown-unknown/release/bible_wasm.wasm`. The repository-root helper copies it into the JavaScript package:

```sh
python tools/build_wasm.py
```

`serde`, `serde_json`, and their transitive dependencies are used only by this binding crate. The core `bible` crate remains dependency-free.

## Crate layout

| File | Role |
|---|---|
| `src/lib.rs` | Crate documentation and module wiring |
| `src/abi.rs` | `wasm32`-only `#[no_mangle] extern "C"` exports and memory ownership |
| `src/api.rs` | JSON protocol, request decoding, response encoding, and native unit tests |

`src/api.rs` is ordinary Rust, so the entire protocol is tested with `cargo test -p bible-wasm` on the host as well as compiled into the WebAssembly module. The ABI layer is compiled only for `wasm32` targets and checked in CI with `cargo clippy -p bible-wasm --target wasm32-unknown-unknown`.

## Raw WebAssembly ABI

The module has no imports. Its exports are:

| Export | Signature | Purpose |
|---|---|---|
| `memory` | WebAssembly linear memory | Holds request and response bytes |
| `bible_alloc` | `(len: usize) -> *mut u8` | Reserves `len` bytes for a UTF-8 JSON request |
| `bible_call` | `(ptr: *mut u8, len: usize) -> u64` | Consumes the request and returns a packed response pointer/length |
| `bible_free` | `(ptr: *mut u8, len: usize)` | Releases a response buffer returned by `bible_call` |

`bible_call` returns a WebAssembly `i64`, which JavaScript receives as a `BigInt`:

- low 32 bits: response pointer in linear memory
- high 32 bits: response length in bytes

The caller owns the request buffer created with `bible_alloc` and transfers ownership to `bible_call`, which frees it. The response buffer returned by `bible_call` must be copied out and released with `bible_free(ptr, len)`. Always re-read `memory.buffer` after a call because memory can grow.

A minimal raw call looks like this:

```js
const { instance } = await WebAssembly.instantiate(wasmBytes, {});
const { memory, bible_alloc, bible_call, bible_free } = instance.exports;

const encoder = new TextEncoder();
const input = encoder.encode(JSON.stringify({ op: 'verse', book: 'John', chapter: 3, verse: 16 }));

const ptr = bible_alloc(input.length);
new Uint8Array(memory.buffer, ptr, input.length).set(input);

const packed = bible_call(ptr, input.length);
const outPtr = Number(packed & 0xffffffffn);
const outLen = Number(packed >> 32n);
const output = new Uint8Array(memory.buffer, outPtr, outLen).slice();
bible_free(outPtr, outLen);

const response = JSON.parse(new TextDecoder().decode(output));
// { ok: true, data: { reference: "John 3:16", ... } }
```

Most users should use `wasm/index.js` instead of calling this ABI directly.

## JSON protocol

Every request is a JSON object with a string `op` field. Every response is a JSON object with an `ok` boolean:

```json
{ "ok": true, "data": { } }
```

```json
{ "ok": false, "error": { "code": "invalidQuery", "message": "operator AND at byte 6 is missing an operand" } }
```

All request and response field names use `camelCase` (except operation-specific single-word fields, which are already lowercase). Unknown fields are rejected with `badRequest`. Requests are parsed with `serde_json` with a default recursion limit (128 levels).

### Operations

| `op` | Request fields | `data` on success |
|---|---|---|
| `info` | none | Translation metadata and corpus totals |
| `books` | none | Array of 66 book records in canonical order |
| `verse` | `book`, `chapter`, `verse` | One verse with reference, book id/name, chapter, verse, text |
| `chapter` | `book`, `chapter` | Chapter metadata and an ordered array of `{ verse, text }` |
| `search` | `query`, optional `options` | `{ totalMatches, offset, limit, matches }` |
| `concordance` | `word`, optional `options` | `{ word, totalOccurrences, verseCount, entries }` |

### `book` argument

`book` may be a JSON integer or string:

- integer: zero-based canonical index, `0` (Genesis) through `65` (Revelation)
- canonical id: the `id` field from `books()`, such as `"Genesis"`, `"FirstJohn"`, `"SongOfSolomon"`
- full display name: `"1 John"`, `"Song of Solomon"`
- abbreviation: `"Gen"`, `"1 Cor"`, `"Ps"`
- kebab-case slug: `"first-john"`, `"song-of-solomon"`
- compact name without spaces: `"1john"`, `"1corinthians"`

Strings are trimmed and matched case-insensitively. Unknown names produce `unknownBook`.

### `search` options

```json
{
  "op": "search",
  "query": "\"in the beginning\"",
  "options": {
    "books": ["Genesis", "John"],
    "testament": "new",
    "caseSensitive": false,
    "limit": 10,
    "offset": 0
  }
}
```

| Option | Type | Default | Meaning |
|---|---|---|---|
| `books` | array of book arguments | all books | Restrict to a union of books; `[]` also allows all books |
| `testament` | string | none | `"old"`/`"new"` (also accepts `"OT"`/`"NT"` and `"Old Testament"`/`"New Testament"`, case-insensitively) |
| `caseSensitive` | boolean | `false` | Match letter case exactly |
| `limit` | non-negative integer or `null` | no limit | Maximum matches to return in `matches` |
| `offset` | non-negative integer | `0` | Matches to skip before collecting `matches`; skipped matches still count in `totalMatches` |

Query syntax matches the Rust API: whole words, `"quoted phrases"`, trailing `*` prefix wildcards, uppercase `AND`/`OR`/`NOT`, parentheses, and implicit `AND`. Limits: 4,096 UTF-8 bytes, 256 lexical tokens, and 64 levels of parentheses.

A search success payload looks like:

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

### `concordance` options

```json
{
  "op": "concordance",
  "word": "love",
  "options": {
    "books": ["John"],
    "testament": "new",
    "caseSensitive": false
  }
}
```

`word` must be a single word (letters or digits optionally joined by internal apostrophes). Surrounding whitespace is trimmed; curved apostrophes count as ASCII `'`. Each entry contains `reference`, `book`, `bookName`, `chapter`, `verse`, `text`, `highlights`, and `occurrences`.

### Highlight offsets

Highlight offsets returned by the JSON protocol are **UTF-16 code-unit offsets** into the entry's `text`, not UTF-8 bytes, so JavaScript callers can pass them directly to `String.prototype.slice`. The protocol layer converts the Rust engine's byte ranges with `str::encode_utf16()`.

### Error codes

| Code | Meaning |
|---|---|
| `badRequest` | Malformed JSON, missing/non-string `op`, wrong field types, unknown fields, invalid options, invalid `testament`, or non-object request |
| `unknownOp` | `op` is not one of `info`, `books`, `verse`, `chapter`, `search`, `concordance` |
| `unknownBook` | A book name, abbreviation, slug, or index does not identify one of the 66 books |
| `outOfRange` | A chapter or verse does not exist (including zero, values above 255, or past the end of a book) |
| `invalidQuery` | The search query is empty, malformed, or exceeds a query limit |
| `invalidWord` | The concordance input is empty or is not a single word |
| `internal` | Response serialization failed; not expected in normal operation |

### Common request mistakes

- `{"op":"info","extra":1}` → `badRequest` (`info` and `books` accept no fields)
- `{"op":"search","query":"love","options":{"lmit":1}}` → `badRequest` (typo in option name)
- `{"op":"search","query":"love","options":{"case_sensitive":true}}` → `badRequest` (field is `caseSensitive`)
- `{"op":"search","query":"love","options":{"limit":-1}}` → `badRequest` (must be a non-negative integer)
- `{"op":"verse","book":"John","chapter":3,"verse":37}` → `outOfRange` (John 3 has 36 verses)

## Tests

`cargo test -p bible-wasm` runs native unit tests covering every operation, all option paths, error codes, UTF-16 offset conversion, and malformed input. The JavaScript wrapper is additionally tested over the compiled `.wasm` by `npm --prefix wasm test`.

## License

MIT for the code; the King James Version text is public domain outside the United Kingdom. See the repository root `LICENSE`, `source/README.md`, and `source/eng-kjv_copyright.html`.
