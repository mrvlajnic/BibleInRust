//! JSON request/response protocol for the WebAssembly bindings.
//!
//! This module is pure Rust and is unit-tested on the host as well as compiled
//! into the WebAssembly module, so the protocol and the wasm build cannot
//! drift apart.

use bible::{
    chapter, concordance_with, search, verse, BookId, ConcordanceOptions, Highlight, SearchMatch,
    SearchOptions, Testament, Verse, BOOK_COUNT, CHAPTER_COUNT, VERSE_COUNT,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

type Fields = Map<String, Value>;

#[derive(Debug)]
struct ApiError {
    code: &'static str,
    message: String,
}

impl ApiError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    fn bad_request(message: impl Into<String>) -> Self {
        Self::new("badRequest", message)
    }

    fn internal(message: impl Into<String>) -> Self {
        Self::new("internal", message)
    }
}

#[derive(Serialize)]
struct SuccessResponse<T: Serialize> {
    ok: bool,
    data: T,
}

#[derive(Serialize)]
struct ErrorResponse<'a> {
    ok: bool,
    error: ErrorBody<'a>,
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    code: &'a str,
    message: &'a str,
}

fn encode_success(value: &Value) -> String {
    match serde_json::to_string(&SuccessResponse {
        ok: true,
        data: value,
    }) {
        Ok(json) => json,
        Err(error) => encode_error(&ApiError::internal(format!(
            "failed to serialize response: {error}"
        ))),
    }
}

fn encode_error(error: &ApiError) -> String {
    serde_json::to_string(&ErrorResponse {
        ok: false,
        error: ErrorBody {
            code: error.code,
            message: &error.message,
        },
    })
    .unwrap_or_else(|_| {
        String::from(
            r#"{"ok":false,"error":{"code":"internal","message":"failed to encode error response"}}"#,
        )
    })
}

/// Handles one JSON request and returns one JSON response.
///
/// The response always has an `"ok"` boolean. Success responses carry
/// `"data"`, while failures carry `"error": { "code", "message" }`.
pub(crate) fn call_json(input: &str) -> String {
    let value: Value = match serde_json::from_str(input) {
        Ok(value) => value,
        Err(error) => {
            return encode_error(&ApiError::bad_request(format!(
                "invalid JSON request: {error}"
            )));
        }
    };

    let Value::Object(mut fields) = value else {
        return encode_error(&ApiError::bad_request(
            "request must be a JSON object with a string `op` field",
        ));
    };

    let Some(op_value) = fields.remove("op") else {
        return encode_error(&ApiError::bad_request("request is missing the `op` field"));
    };
    let Some(op) = op_value.as_str() else {
        return encode_error(&ApiError::bad_request(
            "request field `op` must be a string",
        ));
    };

    let result = match op {
        "info" => handle_info(fields),
        "books" => handle_books(fields),
        "verse" => handle_verse(fields),
        "chapter" => handle_chapter(fields),
        "search" => handle_search(fields),
        "concordance" => handle_concordance(fields),
        other => Err(ApiError::new(
            "unknownOp",
            format!(
                "unknown operation `{other}`; expected one of: books, chapter, concordance, info, search, verse"
            ),
        )),
    };

    match result {
        Ok(value) => encode_success(&value),
        Err(error) => encode_error(&error),
    }
}

fn ensure_no_fields(fields: &Fields, op: &str) -> Result<(), ApiError> {
    if fields.is_empty() {
        Ok(())
    } else {
        Err(ApiError::bad_request(format!(
            "operation `{op}` does not accept any fields"
        )))
    }
}

fn decode<T: DeserializeOwned>(fields: Fields) -> Result<T, ApiError> {
    serde_json::from_value(Value::Object(fields))
        .map_err(|error| ApiError::bad_request(format!("invalid request: {error}")))
}

fn to_value<T: Serialize>(value: T) -> Result<Value, ApiError> {
    serde_json::to_value(value)
        .map_err(|error| ApiError::internal(format!("failed to serialize response: {error}")))
}

// ---------------------------------------------------------------------------
// Book identifiers and request decoding
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum BookArg {
    Index(u32),
    Name(String),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct VerseRequest {
    book: BookArg,
    chapter: u32,
    verse: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChapterRequest {
    book: BookArg,
    chapter: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchRequest {
    query: String,
    #[serde(default)]
    options: SearchOptionsRequest,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct SearchOptionsRequest {
    books: Option<Vec<BookArg>>,
    testament: Option<String>,
    case_sensitive: bool,
    limit: Option<usize>,
    offset: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConcordanceRequest {
    word: String,
    #[serde(default)]
    options: ConcordanceOptionsRequest,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct ConcordanceOptionsRequest {
    books: Option<Vec<BookArg>>,
    testament: Option<String>,
    case_sensitive: bool,
}

fn variant_name(id: BookId) -> String {
    format!("{id:?}")
}

fn testament_key(testament: Testament) -> &'static str {
    match testament {
        Testament::Old => "old",
        Testament::New => "new",
    }
}

fn pascal_to_kebab(name: &str) -> String {
    let mut slug = String::with_capacity(name.len() + 4);
    for (index, c) in name.char_indices() {
        if c.is_uppercase() && index > 0 {
            slug.push('-');
        }
        slug.extend(c.to_lowercase());
    }
    slug
}

fn book_matches(id: BookId, key: &str) -> bool {
    let variant = variant_name(id);
    variant.eq_ignore_ascii_case(key)
        || pascal_to_kebab(&variant).eq_ignore_ascii_case(key)
        || id.name().eq_ignore_ascii_case(key)
        || id.abbreviation().eq_ignore_ascii_case(key)
        || id.name().replace(' ', "").eq_ignore_ascii_case(key)
}

fn unknown_book(raw: &str) -> ApiError {
    ApiError::new(
        "unknownBook",
        format!(
            "unknown book `{raw}`; expected an id from books(), a full name, an abbreviation, or a 0-based index"
        ),
    )
}

fn resolve_book(arg: &BookArg) -> Result<BookId, ApiError> {
    match arg {
        BookArg::Index(index) => usize::try_from(*index)
            .ok()
            .and_then(|index| BookId::ALL.get(index).copied())
            .ok_or_else(|| {
                ApiError::new(
                    "unknownBook",
                    format!(
                        "book index {index} is out of range; expected 0..={}",
                        BOOK_COUNT - 1
                    ),
                )
            }),
        BookArg::Name(raw) => {
            let key = raw.trim().to_lowercase();
            if key.is_empty() {
                return Err(unknown_book(raw));
            }
            BookId::ALL
                .into_iter()
                .find(|&id| book_matches(id, &key))
                .ok_or_else(|| unknown_book(raw))
        }
    }
}

fn resolve_books(books: Option<Vec<BookArg>>) -> Result<Vec<BookId>, ApiError> {
    let Some(args) = books else {
        return Ok(Vec::new());
    };

    let mut resolved = Vec::with_capacity(args.len());
    for arg in &args {
        let id = resolve_book(arg)?;
        if !resolved.contains(&id) {
            resolved.push(id);
        }
    }
    Ok(resolved)
}

fn resolve_testament(value: Option<&str>) -> Result<Option<Testament>, ApiError> {
    let Some(raw) = value else {
        return Ok(None);
    };

    match raw.trim().to_ascii_lowercase().as_str() {
        "old" | "ot" | "old testament" => Ok(Some(Testament::Old)),
        "new" | "nt" | "new testament" => Ok(Some(Testament::New)),
        _ => Err(ApiError::bad_request(format!(
            "invalid testament `{raw}`; expected \"old\" or \"new\""
        ))),
    }
}

fn coordinate(value: u32) -> Option<u8> {
    u8::try_from(value).ok().filter(|&number| number > 0)
}

// ---------------------------------------------------------------------------
// Response types
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InfoResponse {
    name: &'static str,
    abbreviation: &'static str,
    edition: &'static str,
    books: usize,
    old_testament_books: usize,
    new_testament_books: usize,
    chapters: usize,
    verses: usize,
    api_version: &'static str,
}

fn info_response() -> InfoResponse {
    let old_testament_books = BookId::ALL
        .iter()
        .filter(|id| id.testament() == Testament::Old)
        .count();
    let new_testament_books = BookId::ALL
        .iter()
        .filter(|id| id.testament() == Testament::New)
        .count();

    InfoResponse {
        name: "King James Version",
        abbreviation: "KJV",
        edition: "1769 standardized text",
        books: BOOK_COUNT,
        old_testament_books,
        new_testament_books,
        chapters: CHAPTER_COUNT,
        verses: VERSE_COUNT,
        api_version: env!("CARGO_PKG_VERSION"),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BookInfo {
    id: String,
    name: &'static str,
    abbreviation: &'static str,
    testament: &'static str,
    chapters: usize,
    verses: usize,
    index: usize,
}

impl BookInfo {
    fn from_id(id: BookId) -> Self {
        let book = id.book();
        Self {
            id: variant_name(id),
            name: book.name(),
            abbreviation: book.abbreviation(),
            testament: testament_key(book.testament()),
            chapters: book.chapter_count(),
            verses: book.verse_count(),
            index: id.index(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VerseResponse {
    reference: String,
    book: String,
    book_name: &'static str,
    chapter: u8,
    verse: u8,
    text: Verse,
}

impl VerseResponse {
    fn new(id: BookId, chapter_number: u8, verse_number: u8, text: Verse) -> Self {
        Self {
            reference: format!("{} {chapter_number}:{verse_number}", id.name()),
            book: variant_name(id),
            book_name: id.name(),
            chapter: chapter_number,
            verse: verse_number,
            text,
        }
    }
}

#[derive(Serialize)]
struct ChapterVerseResponse {
    verse: u8,
    text: Verse,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChapterResponse {
    book: String,
    book_name: &'static str,
    chapter: u8,
    verse_count: usize,
    verses: Vec<ChapterVerseResponse>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
struct HighlightResponse {
    start: usize,
    end: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchMatchResponse {
    reference: String,
    book: String,
    book_name: &'static str,
    chapter: u8,
    verse: u8,
    text: Verse,
    highlights: Vec<HighlightResponse>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchResponse {
    total_matches: usize,
    offset: usize,
    limit: Option<usize>,
    matches: Vec<SearchMatchResponse>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConcordanceEntryResponse {
    reference: String,
    book: String,
    book_name: &'static str,
    chapter: u8,
    verse: u8,
    text: Verse,
    highlights: Vec<HighlightResponse>,
    occurrences: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConcordanceResponse {
    word: String,
    total_occurrences: usize,
    verse_count: usize,
    entries: Vec<ConcordanceEntryResponse>,
}

/// Converts a UTF-8 byte offset into a UTF-16 code-unit offset, which is what
/// JavaScript string indices use.
fn utf16_offset(text: &str, byte_offset: usize) -> usize {
    text.get(..byte_offset).map_or_else(
        || text.encode_utf16().count(),
        |prefix| prefix.encode_utf16().count(),
    )
}

fn highlight_response(text: &str, highlight: Highlight) -> HighlightResponse {
    HighlightResponse {
        start: utf16_offset(text, highlight.start()),
        end: utf16_offset(text, highlight.end()),
    }
}

fn search_match_response(matched: &SearchMatch) -> SearchMatchResponse {
    let reference = matched.reference();
    let text = matched.text();
    SearchMatchResponse {
        reference: reference.to_string(),
        book: variant_name(reference.book()),
        book_name: reference.book().name(),
        chapter: reference.chapter(),
        verse: reference.verse(),
        text,
        highlights: matched
            .highlights()
            .iter()
            .map(|highlight| highlight_response(text, *highlight))
            .collect(),
    }
}

// ---------------------------------------------------------------------------
// Operation handlers
// ---------------------------------------------------------------------------

fn handle_info(fields: Fields) -> Result<Value, ApiError> {
    ensure_no_fields(&fields, "info")?;
    to_value(info_response())
}

fn handle_books(fields: Fields) -> Result<Value, ApiError> {
    ensure_no_fields(&fields, "books")?;
    let books: Vec<BookInfo> = BookId::ALL.into_iter().map(BookInfo::from_id).collect();
    to_value(books)
}

fn chapter_out_of_range(id: BookId, chapter_number: u32) -> ApiError {
    ApiError::new(
        "outOfRange",
        format!(
            "{} {chapter_number} does not exist ({} has {} chapters)",
            id.name(),
            id.name(),
            id.book().chapter_count()
        ),
    )
}

fn verse_out_of_range(id: BookId, chapter_number: u32, verse_number: u32) -> ApiError {
    let detail = match u8::try_from(chapter_number) {
        Ok(chapter_u8) => match id.chapter(chapter_u8) {
            Some(verses) => format!("chapter {chapter_u8} has {} verses", verses.len()),
            None => format!("{} has {} chapters", id.name(), id.book().chapter_count()),
        },
        Err(_) => format!("{} has {} chapters", id.name(), id.book().chapter_count()),
    };

    ApiError::new(
        "outOfRange",
        format!(
            "{} {chapter_number}:{verse_number} does not exist ({detail})",
            id.name()
        ),
    )
}

fn handle_verse(fields: Fields) -> Result<Value, ApiError> {
    let request: VerseRequest = decode(fields)?;
    let id = resolve_book(&request.book)?;

    let (Some(chapter_number), Some(verse_number)) =
        (coordinate(request.chapter), coordinate(request.verse))
    else {
        return Err(verse_out_of_range(id, request.chapter, request.verse));
    };

    let Some(text) = verse(id, chapter_number, verse_number) else {
        return Err(verse_out_of_range(id, request.chapter, request.verse));
    };

    to_value(VerseResponse::new(id, chapter_number, verse_number, text))
}

fn handle_chapter(fields: Fields) -> Result<Value, ApiError> {
    let request: ChapterRequest = decode(fields)?;
    let id = resolve_book(&request.book)?;

    let Some(chapter_number) = coordinate(request.chapter) else {
        return Err(chapter_out_of_range(id, request.chapter));
    };
    let Some(chapter_text) = chapter(id, chapter_number) else {
        return Err(chapter_out_of_range(id, request.chapter));
    };

    let verses: Vec<ChapterVerseResponse> = chapter_text
        .iter()
        .zip(1u8..)
        .map(|(&text, verse_number)| ChapterVerseResponse {
            verse: verse_number,
            text,
        })
        .collect();

    to_value(ChapterResponse {
        book: variant_name(id),
        book_name: id.name(),
        chapter: chapter_number,
        verse_count: verses.len(),
        verses,
    })
}

fn handle_search(fields: Fields) -> Result<Value, ApiError> {
    let request: SearchRequest = decode(fields)?;
    let SearchOptionsRequest {
        books,
        testament,
        case_sensitive,
        limit,
        offset,
    } = request.options;

    let mut options = SearchOptions::new();
    options.books = resolve_books(books)?;
    options.testament = resolve_testament(testament.as_deref())?;
    options.case_sensitive = case_sensitive;
    options.limit = limit;
    options.offset = offset;

    let results = search(&request.query, &options)
        .map_err(|error| ApiError::new("invalidQuery", error.to_string()))?;

    let response = SearchResponse {
        total_matches: results.total_matches(),
        offset: options.offset,
        limit: options.limit,
        matches: results
            .matches()
            .iter()
            .map(search_match_response)
            .collect(),
    };
    to_value(response)
}

fn handle_concordance(fields: Fields) -> Result<Value, ApiError> {
    let request: ConcordanceRequest = decode(fields)?;
    let ConcordanceOptionsRequest {
        books,
        testament,
        case_sensitive,
    } = request.options;

    let mut options = ConcordanceOptions::new();
    options.books = resolve_books(books)?;
    options.testament = resolve_testament(testament.as_deref())?;
    options.case_sensitive = case_sensitive;

    let result = concordance_with(&request.word, &options)
        .map_err(|error| ApiError::new("invalidWord", error.to_string()))?;

    let entries = result
        .entries()
        .iter()
        .map(|entry| {
            let reference = entry.reference();
            let text = entry.text();
            ConcordanceEntryResponse {
                reference: reference.to_string(),
                book: variant_name(reference.book()),
                book_name: reference.book().name(),
                chapter: reference.chapter(),
                verse: reference.verse(),
                text,
                highlights: entry
                    .highlights()
                    .iter()
                    .map(|highlight| highlight_response(text, *highlight))
                    .collect(),
                occurrences: entry.occurrences(),
            }
        })
        .collect();

    to_value(ConcordanceResponse {
        word: result.word().to_string(),
        total_occurrences: result.total_occurrences(),
        verse_count: result.verse_count(),
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn call(request: Value) -> Value {
        call_text(&request.to_string())
    }

    fn call_text(input: &str) -> Value {
        let output = call_json(input);
        serde_json::from_str(&output).expect("response must be valid JSON")
    }

    fn expect_error(request: Value, expected_code: &str) {
        let response = call(request.clone());
        assert_eq!(response["ok"], false, "request: {request}");
        assert_eq!(
            response["error"]["code"], expected_code,
            "request: {request}; response: {response}"
        );
        let message = response["error"]["message"]
            .as_str()
            .expect("error message must be a string");
        assert!(!message.is_empty(), "error message must not be empty");
    }

    fn utf16_slice(text: &str, start: usize, end: usize) -> String {
        let units: Vec<u16> = text
            .encode_utf16()
            .skip(start)
            .take(end.saturating_sub(start))
            .collect();
        String::from_utf16(&units).expect("valid UTF-16 slice")
    }

    fn highlight_slices(item: &Value) -> Vec<String> {
        let text = item["text"].as_str().unwrap();
        item["highlights"]
            .as_array()
            .unwrap()
            .iter()
            .map(|highlight| {
                let start = highlight["start"].as_u64().unwrap() as usize;
                let end = highlight["end"].as_u64().unwrap() as usize;
                utf16_slice(text, start, end)
            })
            .collect()
    }

    #[test]
    fn info_and_books_expose_metadata() {
        let info = call(json!({"op": "info"}));
        assert_eq!(info["ok"], true);
        let data = &info["data"];
        assert_eq!(data["name"], "King James Version");
        assert_eq!(data["abbreviation"], "KJV");
        assert_eq!(data["edition"], "1769 standardized text");
        assert_eq!(data["books"], 66);
        assert_eq!(data["oldTestamentBooks"], 39);
        assert_eq!(data["newTestamentBooks"], 27);
        assert_eq!(data["chapters"], 1_189);
        assert_eq!(data["verses"], 31_102);
        assert_eq!(data["apiVersion"], env!("CARGO_PKG_VERSION"));

        let books = call(json!({"op": "books"}));
        let list = books["data"].as_array().unwrap();
        assert_eq!(list.len(), 66);
        assert_eq!(
            list[0],
            json!({
                "id": "Genesis",
                "name": "Genesis",
                "abbreviation": "Gen",
                "testament": "old",
                "chapters": 50,
                "verses": 1533,
                "index": 0
            })
        );
        assert_eq!(list[38]["id"], "Malachi");
        assert_eq!(list[38]["testament"], "old");
        assert_eq!(list[38]["index"], 38);
        assert_eq!(list[39]["id"], "Matthew");
        assert_eq!(list[39]["testament"], "new");
        assert_eq!(list[42]["id"], "John");
        assert_eq!(list[42]["chapters"], 21);
        assert_eq!(list[42]["verses"], 879);
        assert_eq!(list[61]["id"], "FirstJohn");
        assert_eq!(list[61]["name"], "1 John");
        assert_eq!(list[65]["id"], "Revelation");
        assert_eq!(list[65]["verses"], 404);
        assert_eq!(
            list.iter()
                .map(|b| b["verses"].as_u64().unwrap())
                .sum::<u64>(),
            31_102
        );
    }

    #[test]
    fn verse_lookup_accepts_ids_names_abbreviations_slugs_and_indexes() {
        let expected_john = json!({
            "reference": "John 3:16",
            "book": "John",
            "bookName": "John",
            "chapter": 3,
            "verse": 16,
            "text": "For God so loved the world, that he gave his only begotten Son, that whosoever believeth in him should not perish, but have everlasting life."
        });
        for book in [json!("John"), json!("john"), json!("  John  "), json!(42)] {
            let response = call(json!({"op": "verse", "book": book, "chapter": 3, "verse": 16}));
            assert_eq!(response["ok"], true, "{response}");
            assert_eq!(response["data"], expected_john);
        }

        let first_john = call(json!({"op": "verse", "book": "1 John", "chapter": 4, "verse": 8}));
        assert_eq!(first_john["data"]["book"], "FirstJohn");
        assert_eq!(first_john["data"]["bookName"], "1 John");
        assert_eq!(first_john["data"]["reference"], "1 John 4:8");
        assert_eq!(
            first_john["data"]["text"],
            "He that loveth not knoweth not God; for God is love."
        );

        for alias in [
            json!("FirstJohn"),
            json!("1 John"),
            json!("1john"),
            json!("first-john"),
            json!("FIRST-JOHN"),
            json!(61),
        ] {
            let response = call(json!({"op": "verse", "book": alias, "chapter": 4, "verse": 8}));
            assert_eq!(response["ok"], true, "{response}");
            assert_eq!(response["data"], first_john["data"]);
        }

        let corinthians = call(json!({"op": "verse", "book": "1 Cor", "chapter": 13, "verse": 4}));
        assert_eq!(corinthians["data"]["book"], "FirstCorinthians");
        assert_eq!(corinthians["data"]["bookName"], "1 Corinthians");
        assert_eq!(corinthians["data"]["reference"], "1 Corinthians 13:4");
        assert_eq!(
            corinthians["data"]["text"],
            "Charity suffereth long, and is kind; charity envieth not; charity vaunteth not itself, is not puffed up,"
        );

        let song =
            call(json!({"op": "verse", "book": "song-of-solomon", "chapter": 2, "verse": 1}));
        assert_eq!(song["data"]["book"], "SongOfSolomon");
        assert_eq!(song["data"]["bookName"], "Song of Solomon");
        assert_eq!(song["data"]["reference"], "Song of Solomon 2:1");

        let psalm = call(json!({"op": "verse", "book": "Ps", "chapter": 23, "verse": 1}));
        assert_eq!(psalm["data"]["book"], "Psalms");
        assert_eq!(psalm["data"]["reference"], "Psalms 23:1");
        assert_eq!(
            psalm["data"]["text"],
            "The LORD is my shepherd; I shall not want."
        );
    }

    #[test]
    fn chapter_lookup_returns_ordered_verses() {
        let response = call(json!({"op": "chapter", "book": "John", "chapter": 3}));
        assert_eq!(response["ok"], true);
        let data = &response["data"];
        assert_eq!(data["book"], "John");
        assert_eq!(data["bookName"], "John");
        assert_eq!(data["chapter"], 3);
        assert_eq!(data["verseCount"], 36);
        let verses = data["verses"].as_array().unwrap();
        assert_eq!(verses.len(), 36);
        assert_eq!(
            verses
                .iter()
                .map(|v| v["verse"].as_u64().unwrap())
                .collect::<Vec<_>>(),
            (1..=36).collect::<Vec<_>>()
        );
        assert_eq!(
            verses[0]["text"],
            "There was a man of the Pharisees, named Nicodemus, a ruler of the Jews:"
        );
        assert_eq!(
            verses[15]["text"],
            "For God so loved the world, that he gave his only begotten Son, that whosoever believeth in him should not perish, but have everlasting life."
        );
        assert_eq!(
            verses[35]["text"],
            "He that believeth on the Son hath everlasting life: and he that believeth not the Son shall not see life; but the wrath of God abideth on him."
        );

        let short = call(json!({"op": "chapter", "book": "2 John", "chapter": 1}));
        assert_eq!(short["data"]["book"], "SecondJohn");
        assert_eq!(short["data"]["bookName"], "2 John");
        assert_eq!(short["data"]["verseCount"], 13);
        assert_eq!(short["data"]["verses"].as_array().unwrap().len(), 13);
        assert_eq!(short["data"]["verses"][12]["verse"], 13);
    }

    #[test]
    fn search_endpoint_supports_options_pagination_and_highlight_offsets() {
        let page = call(json!({
            "op": "search",
            "query": "faith AND love",
            "options": {"limit": 4, "offset": 2}
        }));
        assert_eq!(page["ok"], true);
        let data = &page["data"];
        assert_eq!(data["totalMatches"], 16);
        assert_eq!(data["offset"], 2);
        assert_eq!(data["limit"], 4);
        let matches = data["matches"].as_array().unwrap();
        assert_eq!(matches.len(), 4);
        assert_eq!(
            matches
                .iter()
                .map(|m| m["reference"].as_str().unwrap())
                .collect::<Vec<_>>(),
            [
                "Galatians 5:22",
                "Ephesians 1:15",
                "Ephesians 3:17",
                "Ephesians 6:23"
            ]
        );
        assert_eq!(matches[0]["book"], "Galatians");
        assert_eq!(matches[0]["bookName"], "Galatians");
        assert_eq!(matches[0]["chapter"], 5);
        assert_eq!(matches[0]["verse"], 22);
        assert_eq!(highlight_slices(&matches[0]), ["love", "faith"]);

        let all = call(json!({"op": "search", "query": "\"Jesus wept\""}));
        let data = &all["data"];
        assert_eq!(data["totalMatches"], 1);
        assert_eq!(data["offset"], 0);
        assert_eq!(data["limit"], Value::Null);
        assert_eq!(data["matches"].as_array().unwrap().len(), 1);
        let single = &data["matches"][0];
        assert_eq!(single["reference"], "John 11:35");
        assert_eq!(single["text"], "Jesus wept.");
        assert_eq!(single["highlights"], json!([{"start": 0, "end": 10}]));
        assert_eq!(highlight_slices(single), ["Jesus wept"]);

        let filtered = call(json!({
            "op": "search",
            "query": "love",
            "options": {"books": ["John"], "testament": "new", "limit": 2}
        }));
        assert_eq!(filtered["data"]["totalMatches"], 19);
        assert_eq!(filtered["data"]["matches"].as_array().unwrap().len(), 2);
        assert_eq!(filtered["data"]["matches"][0]["reference"], "John 5:42");
        assert_eq!(filtered["data"]["matches"][0]["book"], "John");

        let empty = call(json!({
            "op": "search",
            "query": "love",
            "options": {"books": ["John"], "testament": "old"}
        }));
        assert_eq!(empty["ok"], true);
        assert_eq!(empty["data"]["totalMatches"], 0);
        assert_eq!(empty["data"]["matches"], json!([]));

        let case_sensitive = call(json!({
            "op": "search",
            "query": "LORD",
            "options": {"caseSensitive": true, "limit": 1}
        }));
        assert_eq!(case_sensitive["data"]["totalMatches"], 5_486);
        let first = &case_sensitive["data"]["matches"][0];
        assert_eq!(first["reference"], "Genesis 2:4");
        assert_eq!(highlight_slices(first), ["LORD"]);
    }

    #[test]
    fn highlight_offsets_are_utf16_code_units_not_utf8_bytes() {
        let response = call(json!({
            "op": "search",
            "query": "lord's",
            "options": {"limit": 1}
        }));
        let first = &response["data"]["matches"][0];
        assert_eq!(first["reference"], "Genesis 40:7");
        let text = first["text"].as_str().unwrap();
        assert!(text.contains("Pharaoh’s"), "text: {text}");

        let highlight = &first["highlights"][0];
        let start = highlight["start"].as_u64().unwrap() as usize;
        let end = highlight["end"].as_u64().unwrap() as usize;
        assert_eq!(utf16_slice(text, start, end), "lord’s");

        // The curly apostrophe in "Pharaoh’s" is 3 UTF-8 bytes but 1 UTF-16
        // code unit, so JS offsets are smaller than byte offsets here.
        let byte_start = text.find("lord’s").unwrap();
        assert!(byte_start > start);
        assert_eq!(byte_start - start, 2);
        assert_eq!(end - start, "lord’s".encode_utf16().count());
    }

    #[test]
    fn concordance_endpoint_returns_entries_and_filters() {
        let response = call(json!({"op": "concordance", "word": "love"}));
        assert_eq!(response["ok"], true);
        let data = &response["data"];
        assert_eq!(data["word"], "love");
        assert_eq!(data["totalOccurrences"], 310);
        assert_eq!(data["verseCount"], 280);
        let entries = data["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 280);
        assert_eq!(entries[0]["reference"], "Genesis 27:4");
        assert_eq!(entries[0]["book"], "Genesis");
        assert_eq!(entries[0]["bookName"], "Genesis");
        assert_eq!(entries[0]["occurrences"], 1);
        assert_eq!(highlight_slices(&entries[0]), ["love"]);

        let luke = entries
            .iter()
            .find(|entry| entry["reference"] == "Luke 6:32")
            .expect("Luke 6:32 entry");
        assert_eq!(luke["occurrences"], 4);
        assert_eq!(highlight_slices(luke), ["love", "love", "love", "love"]);

        let filtered = call(json!({
            "op": "concordance",
            "word": "LORD",
            "options": {"caseSensitive": true, "testament": "new"}
        }));
        assert_eq!(filtered["data"]["word"], "LORD");
        assert_eq!(filtered["data"]["totalOccurrences"], 5);
        assert_eq!(filtered["data"]["verseCount"], 5);
        assert_eq!(filtered["data"]["entries"].as_array().unwrap().len(), 5);
        assert_eq!(filtered["data"]["entries"][0]["reference"], "Matthew 22:44");
        assert_eq!(highlight_slices(&filtered["data"]["entries"][0]), ["LORD"]);

        let john = call(json!({
            "op": "concordance",
            "word": "love",
            "options": {"books": ["John"]}
        }));
        assert_eq!(john["data"]["totalOccurrences"], 22);
        assert_eq!(john["data"]["verseCount"], 19);
        assert_eq!(john["data"]["entries"][0]["reference"], "John 5:42");
    }

    #[test]
    fn request_errors_have_stable_codes_and_messages() {
        expect_error(json!({"op": "info", "extra": 1}), "badRequest");
        expect_error(json!({"op": "books", "x": 1}), "badRequest");
        expect_error(json!({"op": "unknown"}), "unknownOp");
        expect_error(json!({}), "badRequest");
        expect_error(json!({"op": 5}), "badRequest");

        expect_error(json!({"op": "search", "query": ""}), "invalidQuery");
        expect_error(
            json!({"op": "search", "query": "faith AND"}),
            "invalidQuery",
        );
        expect_error(json!({"op": "search", "query": 5}), "badRequest");
        expect_error(
            json!({"op": "search", "query": "love", "options": {"lmit": 1}}),
            "badRequest",
        );
        expect_error(
            json!({"op": "search", "query": "love", "options": {"testament": "middle"}}),
            "badRequest",
        );
        expect_error(
            json!({"op": "search", "query": "love", "options": {"books": ["Nope"]}}),
            "unknownBook",
        );
        expect_error(
            json!({"op": "search", "query": "love", "options": {"limit": -1}}),
            "badRequest",
        );
        expect_error(
            json!({"op": "search", "query": "LORD", "options": {"case_sensitive": true}}),
            "badRequest",
        );
        expect_error(
            json!({"op": "search", "query": "love", "options": {"books": "John"}}),
            "badRequest",
        );

        expect_error(json!({"op": "concordance", "word": "love*"}), "invalidWord");
        expect_error(json!({"op": "concordance", "word": ""}), "invalidWord");
        expect_error(
            json!({"op": "concordance", "word": "love", "options": {"limit": 3}}),
            "badRequest",
        );
        expect_error(
            json!({"op": "concordance", "word": "love", "options": {"books": [99]}}),
            "unknownBook",
        );
        expect_error(json!({"op": "concordance"}), "badRequest");

        expect_error(
            json!({"op": "verse", "book": "Nope", "chapter": 3, "verse": 16}),
            "unknownBook",
        );
        expect_error(
            json!({"op": "verse", "book": 66, "chapter": 1, "verse": 1}),
            "unknownBook",
        );
        expect_error(
            json!({"op": "verse", "book": -1, "chapter": 1, "verse": 1}),
            "badRequest",
        );
        expect_error(
            json!({"op": "verse", "book": "John", "chapter": 3, "verse": 16, "extra": true}),
            "badRequest",
        );
        expect_error(
            json!({"op": "verse", "book": "John", "chapter": 3}),
            "badRequest",
        );
        expect_error(
            json!({"op": "verse", "book": "John", "chapter": -1, "verse": 16}),
            "badRequest",
        );
        expect_error(
            json!({"op": "verse", "book": "John", "chapter": "3", "verse": 16}),
            "badRequest",
        );
        expect_error(
            json!({"op": "verse", "book": "John", "chapter": 3, "verse": 37}),
            "outOfRange",
        );
        expect_error(
            json!({"op": "verse", "book": "John", "chapter": 3, "verse": 0}),
            "outOfRange",
        );
        expect_error(
            json!({"op": "verse", "book": "John", "chapter": 22, "verse": 1}),
            "outOfRange",
        );
        expect_error(
            json!({"op": "verse", "book": "John", "chapter": 300, "verse": 1}),
            "outOfRange",
        );
        expect_error(
            json!({"op": "verse", "book": "John", "chapter": 1, "verse": 300}),
            "outOfRange",
        );
        expect_error(
            json!({"op": "chapter", "book": "John", "chapter": 22}),
            "outOfRange",
        );
        expect_error(
            json!({"op": "chapter", "book": "John", "chapter": 0}),
            "outOfRange",
        );
        expect_error(
            json!({"op": "chapter", "book": "Nope", "chapter": 1}),
            "unknownBook",
        );
    }

    #[test]
    fn malformed_json_and_non_objects_are_bad_requests() {
        for input in ["{", "", "[]", "null", "true", "42", "\"info\""] {
            let response = call_text(input);
            assert_eq!(response["ok"], false, "input: {input:?}");
            assert_eq!(response["error"]["code"], "badRequest", "input: {input:?}");
        }

        assert_eq!(
            call(json!({"op": "unknown", "x": "a"}))["error"]["code"],
            "unknownOp"
        );
    }
}
