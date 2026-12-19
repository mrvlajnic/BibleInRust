//! Boolean full-text search over the embedded Bible.
//!
//! Queries support whole-word terms, phrases in double quotes, trailing `*`
//! prefix wildcards, `AND`, `OR`, `NOT`, parentheses, and implicit `AND`
//! between adjacent expressions. Operators are uppercase only, so lowercase
//! `and` searches for the word "and".

use std::fmt;
use std::slice;

use crate::filter::allowed_books;
use crate::text::{tokenize, Token};
use crate::{BookId, Reference, Testament, Verse};

/// Maximum query length in UTF-8 bytes accepted by [`search`].
pub const MAX_QUERY_LEN: usize = 4096;

/// Maximum number of lexical tokens (terms, phrases, operators, and
/// parentheses) accepted in a query.
pub const MAX_QUERY_TOKENS: usize = 256;

/// Maximum nesting depth of parentheses accepted in a query.
pub const MAX_QUERY_NESTING: usize = 64;

/// Options controlling [`search`].
///
/// The default searches the whole Bible, ignores letter case, returns every
/// matching verse in canonical order, and computes highlight spans.
///
/// ```
/// use bible::{BookId, SearchOptions, Testament};
///
/// let options = SearchOptions::new()
///     .book(BookId::John)
///     .testament(Testament::New)
///     .limit(3);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchOptions {
    /// Restrict results to these books. An empty list means all books.
    pub books: Vec<BookId>,
    /// Restrict results to this testament, if set.
    pub testament: Option<Testament>,
    /// Match letter case exactly when `true`. Defaults to `false`.
    pub case_sensitive: bool,
    /// Maximum number of matches to collect after skipping [`Self::offset`].
    /// `None` collects every remaining match.
    pub limit: Option<usize>,
    /// Number of matching verses to skip before collecting matches. Defaults
    /// to `0`. Skipped matches still count toward
    /// [`SearchResults::total_matches`].
    pub offset: usize,
}

impl SearchOptions {
    /// Returns options that search the whole Bible with no limit.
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

    /// Sets the maximum number of matches returned.
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Sets the number of matching verses to skip.
    pub fn offset(mut self, offset: usize) -> Self {
        self.offset = offset;
        self
    }
}

/// A byte range in a verse that matched a positive part of the query.
///
/// `start` and `end` are UTF-8 byte offsets into the text of the
/// [`SearchMatch`] or [`ConcordanceEntry`](crate::ConcordanceEntry) that owns
/// the highlight. Use [`Highlight::get`] to slice the matched text safely.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Highlight {
    pub(crate) start: usize,
    pub(crate) end: usize,
}

impl Highlight {
    pub(crate) const fn from_span(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// Returns the starting byte offset, inclusive.
    pub const fn start(self) -> usize {
        self.start
    }

    /// Returns the ending byte offset, exclusive.
    pub const fn end(self) -> usize {
        self.end
    }

    /// Returns the length of the highlight in bytes.
    pub const fn len(self) -> usize {
        self.end - self.start
    }

    /// Returns `true` when the highlight covers no bytes.
    pub const fn is_empty(self) -> bool {
        self.start >= self.end
    }

    /// Returns the highlighted slice of `text`, or `None` if the range is not
    /// on UTF-8 character boundaries or is out of bounds.
    pub fn get(self, text: &str) -> Option<&str> {
        text.get(self.start..self.end)
    }
}

/// One matching verse returned by [`search`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatch {
    reference: Reference,
    text: Verse,
    highlights: Vec<Highlight>,
}

impl SearchMatch {
    /// Returns the validated reference for this verse.
    pub const fn reference(&self) -> Reference {
        self.reference
    }

    /// Returns the complete verse text.
    pub const fn text(&self) -> Verse {
        self.text
    }

    /// Returns sorted, non-overlapping byte ranges for the positive query
    /// terms and phrases that occur in this verse.
    ///
    /// Purely negative queries (`NOT love`) have no positive terms and
    /// therefore return an empty highlight list. Overlapping or repeated
    /// matches are merged.
    pub fn highlights(&self) -> &[Highlight] {
        &self.highlights
    }
}

/// The matches and total hit count returned by [`search`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchResults {
    matches: Vec<SearchMatch>,
    total_matches: usize,
}

impl SearchResults {
    /// Returns the matches collected for the requested page, in canonical
    /// order.
    pub fn matches(&self) -> &[SearchMatch] {
        &self.matches
    }

    /// Returns the total number of matching verses before `offset` and
    /// `limit` were applied.
    pub const fn total_matches(&self) -> usize {
        self.total_matches
    }

    /// Returns the number of matches in this page (`matches().len()`).
    pub fn len(&self) -> usize {
        self.matches.len()
    }

    /// Returns `true` when this page contains no matches.
    pub fn is_empty(&self) -> bool {
        self.matches.is_empty()
    }

    /// Consumes the results and returns the collected matches.
    pub fn into_matches(self) -> Vec<SearchMatch> {
        self.matches
    }
}

impl<'a> IntoIterator for &'a SearchResults {
    type Item = &'a SearchMatch;
    type IntoIter = slice::Iter<'a, SearchMatch>;

    fn into_iter(self) -> Self::IntoIter {
        self.matches.iter()
    }
}

impl IntoIterator for SearchResults {
    type Item = SearchMatch;
    type IntoIter = std::vec::IntoIter<SearchMatch>;

    fn into_iter(self) -> Self::IntoIter {
        self.matches.into_iter()
    }
}

/// An error produced while parsing a search query.
///
/// `position` values are zero-based UTF-8 byte offsets into the query string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryError {
    /// The query is empty or contains only whitespace.
    Empty,
    /// The query is longer than [`MAX_QUERY_LEN`] bytes.
    QueryTooLong {
        /// Actual query length in bytes.
        length: usize,
        /// Maximum accepted length in bytes.
        max: usize,
    },
    /// The query contains more than [`MAX_QUERY_TOKENS`] tokens.
    TooManyTokens {
        /// Number of tokens encountered before parsing stopped.
        count: usize,
        /// Maximum accepted token count.
        max: usize,
    },
    /// Parentheses are nested deeper than [`MAX_QUERY_NESTING`].
    NestingTooDeep {
        /// Maximum accepted nesting depth.
        max: usize,
    },
    /// A quoted phrase has no closing double quote.
    UnclosedPhrase {
        /// Byte offset of the opening quote.
        position: usize,
    },
    /// A quoted phrase contains no word characters.
    EmptyPhrase {
        /// Byte offset of the opening quote.
        position: usize,
    },
    /// A quoted phrase contains `*`. Wildcards are allowed only in bare terms.
    WildcardInPhrase {
        /// Byte offset of the opening quote.
        position: usize,
    },
    /// A bare term is not a single word (it may contain punctuation or
    /// multiple words).
    InvalidTerm {
        /// The offending term.
        term: String,
        /// Byte offset where the term starts.
        position: usize,
    },
    /// A bare term uses `*` anywhere other than a single trailing wildcard.
    InvalidWildcard {
        /// The offending term.
        term: String,
        /// Byte offset where the term starts.
        position: usize,
    },
    /// A `(` has no matching `)`.
    UnclosedGroup {
        /// Byte offset of the unmatched `(`.
        position: usize,
    },
    /// A `)` has no matching `(`.
    UnexpectedClosingParen {
        /// Byte offset of the unmatched `)`.
        position: usize,
    },
    /// A binary or unary operator has no operand.
    MissingOperand {
        /// The operator that is missing an operand.
        operator: &'static str,
        /// Byte offset of the operator.
        position: usize,
    },
    /// An operator or punctuation token appears where it cannot be used.
    UnexpectedToken {
        /// Description of the unexpected token.
        token: &'static str,
        /// Byte offset of the token.
        position: usize,
    },
    /// The query ended while an operand was expected.
    UnexpectedEnd {
        /// Byte offset of the end of the query.
        position: usize,
    },
}

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("query is empty"),
            Self::QueryTooLong { length, max } => {
                write!(f, "query is {length} bytes long; the maximum is {max}")
            }
            Self::TooManyTokens { count, max } => {
                write!(f, "query has more than {max} tokens (stopped at {count})")
            }
            Self::NestingTooDeep { max } => {
                write!(f, "query parentheses are nested deeper than {max} levels")
            }
            Self::UnclosedPhrase { position } => {
                write!(f, "unclosed quote at byte {position}")
            }
            Self::EmptyPhrase { position } => {
                write!(f, "empty quoted phrase at byte {position}")
            }
            Self::WildcardInPhrase { position } => {
                write!(
                    f,
                    "wildcards are not allowed inside a quoted phrase at byte {position}"
                )
            }
            Self::InvalidTerm { term, position } => {
                write!(
                    f,
                    "invalid term `{term}` at byte {position}: expected a single word, a quoted phrase, or parentheses"
                )
            }
            Self::InvalidWildcard { term, position } => {
                write!(
                    f,
                    "invalid wildcard term `{term}` at byte {position}: `*` is only allowed once at the end of a word"
                )
            }
            Self::UnclosedGroup { position } => {
                write!(f, "unclosed `(` at byte {position}")
            }
            Self::UnexpectedClosingParen { position } => {
                write!(f, "unmatched `)` at byte {position}")
            }
            Self::MissingOperand { operator, position } => {
                write!(
                    f,
                    "operator {operator} at byte {position} is missing an operand"
                )
            }
            Self::UnexpectedToken { token, position } => {
                write!(f, "unexpected {token} at byte {position}")
            }
            Self::UnexpectedEnd { position } => {
                write!(f, "query ended unexpectedly at byte {position}")
            }
        }
    }
}

impl std::error::Error for QueryError {}

#[derive(Debug, Clone)]
enum QueryToken {
    Term(Atom),
    And,
    Or,
    Not,
    LParen,
    RParen,
}

impl QueryToken {
    fn starts_expression(&self) -> bool {
        matches!(self, Self::Term(_) | Self::Not | Self::LParen)
    }
}

fn describe(kind: &QueryToken) -> &'static str {
    match kind {
        QueryToken::Term(_) => "term",
        QueryToken::And => "AND",
        QueryToken::Or => "OR",
        QueryToken::Not => "NOT",
        QueryToken::LParen => "(",
        QueryToken::RParen => ")",
    }
}

#[derive(Debug, Clone)]
struct SpannedToken {
    kind: QueryToken,
    position: usize,
}

#[derive(Debug, Clone)]
enum Atom {
    Term { value: String, prefix: bool },
    Phrase(Vec<String>),
}

impl Atom {
    fn matches(&self, tokens: &[Token<'_>]) -> bool {
        match self {
            Self::Term { value, prefix } => tokens.iter().any(|token| {
                if *prefix {
                    token.text.starts_with(value.as_str())
                } else {
                    token.text.as_ref() == value.as_str()
                }
            }),
            Self::Phrase(phrase) => {
                if phrase.is_empty() || phrase.len() > tokens.len() {
                    return false;
                }
                tokens.windows(phrase.len()).any(|window| {
                    window
                        .iter()
                        .zip(phrase)
                        .all(|(token, word)| token.text.as_ref() == word.as_str())
                })
            }
        }
    }

    fn add_highlights(&self, tokens: &[Token<'_>], out: &mut Vec<Highlight>) {
        match self {
            Self::Term { value, prefix } => {
                for token in tokens {
                    let matched = if *prefix {
                        token.text.starts_with(value.as_str())
                    } else {
                        token.text.as_ref() == value.as_str()
                    };
                    if matched {
                        out.push(Highlight::from_span(token.start, token.end));
                    }
                }
            }
            Self::Phrase(phrase) => {
                if phrase.is_empty() || phrase.len() > tokens.len() {
                    return;
                }
                for window in tokens.windows(phrase.len()) {
                    let matched = window
                        .iter()
                        .zip(phrase)
                        .all(|(token, word)| token.text.as_ref() == word.as_str());
                    if matched {
                        if let (Some(first), Some(last)) = (window.first(), window.last()) {
                            out.push(Highlight::from_span(first.start, last.end));
                        }
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
enum Node {
    Atom(Atom),
    Not(Box<Node>),
    And(Box<Node>, Box<Node>),
    Or(Box<Node>, Box<Node>),
}

fn parse_bare_atom(raw: &str, position: usize, case_sensitive: bool) -> Result<Atom, QueryError> {
    let (body, prefix) = match raw.strip_suffix('*') {
        Some(body) => (body, true),
        None => (raw, false),
    };

    if body.is_empty() || body.contains('*') {
        return Err(QueryError::InvalidWildcard {
            term: raw.to_string(),
            position,
        });
    }

    let tokens = tokenize(body, case_sensitive);
    let [token] = tokens.as_slice() else {
        return Err(QueryError::InvalidTerm {
            term: raw.to_string(),
            position,
        });
    };

    if token.start != 0 || token.end != body.len() {
        return Err(QueryError::InvalidTerm {
            term: raw.to_string(),
            position,
        });
    }

    Ok(Atom::Term {
        value: token.text.clone().into_owned(),
        prefix,
    })
}

fn lex(input: &str, case_sensitive: bool) -> Result<Vec<SpannedToken>, QueryError> {
    let mut tokens = Vec::new();
    let mut index = 0;

    while index < input.len() {
        let start = index;
        let Some(first) = input[start..].chars().next() else {
            break;
        };

        if first.is_whitespace() {
            index += first.len_utf8();
            continue;
        }

        match first {
            '(' => {
                index += 1;
                tokens.push(SpannedToken {
                    kind: QueryToken::LParen,
                    position: start,
                });
            }
            ')' => {
                index += 1;
                tokens.push(SpannedToken {
                    kind: QueryToken::RParen,
                    position: start,
                });
            }
            '"' => {
                index += 1;
                let mut raw = String::new();
                let mut closed = false;

                while index < input.len() {
                    let Some(c) = input[index..].chars().next() else {
                        break;
                    };
                    index += c.len_utf8();

                    if c == '\\' {
                        let Some(escaped) = input[index..].chars().next() else {
                            break;
                        };
                        index += escaped.len_utf8();
                        raw.push(escaped);
                    } else if c == '"' {
                        closed = true;
                        break;
                    } else {
                        raw.push(c);
                    }
                }

                if !closed {
                    return Err(QueryError::UnclosedPhrase { position: start });
                }
                if raw.contains('*') {
                    return Err(QueryError::WildcardInPhrase { position: start });
                }

                let words: Vec<String> = tokenize(&raw, case_sensitive)
                    .into_iter()
                    .map(|token| token.text.into_owned())
                    .collect();
                if words.is_empty() {
                    return Err(QueryError::EmptyPhrase { position: start });
                }

                tokens.push(SpannedToken {
                    kind: QueryToken::Term(Atom::Phrase(words)),
                    position: start,
                });
            }
            _ => {
                while index < input.len() {
                    let Some(c) = input[index..].chars().next() else {
                        break;
                    };
                    if c.is_whitespace() || matches!(c, '(' | ')' | '"') {
                        break;
                    }
                    index += c.len_utf8();
                }

                let raw = &input[start..index];
                let kind = match raw {
                    "AND" => QueryToken::And,
                    "OR" => QueryToken::Or,
                    "NOT" => QueryToken::Not,
                    _ => QueryToken::Term(parse_bare_atom(raw, start, case_sensitive)?),
                };
                tokens.push(SpannedToken {
                    kind,
                    position: start,
                });
            }
        }

        if tokens.len() > MAX_QUERY_TOKENS {
            return Err(QueryError::TooManyTokens {
                count: tokens.len(),
                max: MAX_QUERY_TOKENS,
            });
        }
    }

    Ok(tokens)
}

struct Parser {
    tokens: Vec<SpannedToken>,
    index: usize,
    depth: usize,
    end: usize,
}

impl Parser {
    fn peek(&self) -> Option<&SpannedToken> {
        self.tokens.get(self.index)
    }

    fn bump(&mut self) -> Option<SpannedToken> {
        let token = self.tokens.get(self.index).cloned();
        if token.is_some() {
            self.index += 1;
        }
        token
    }

    fn next_starts_expression(&self) -> bool {
        self.peek()
            .is_some_and(|token| token.kind.starts_expression())
    }

    fn parse_or(&mut self) -> Result<Node, QueryError> {
        let mut left = self.parse_and()?;

        loop {
            let is_or = matches!(self.peek().map(|token| &token.kind), Some(QueryToken::Or));
            if !is_or {
                break;
            }

            let position = self.bump().map_or(self.end, |token| token.position);
            if !self.next_starts_expression() {
                return Err(QueryError::MissingOperand {
                    operator: "OR",
                    position,
                });
            }
            let right = self.parse_and()?;
            left = Node::Or(Box::new(left), Box::new(right));
        }

        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Node, QueryError> {
        let mut left = self.parse_not()?;

        loop {
            let next = self.peek().cloned();
            match next {
                Some(SpannedToken {
                    kind: QueryToken::And,
                    ..
                }) => {
                    let position = self.bump().map_or(self.end, |token| token.position);
                    if !self.next_starts_expression() {
                        return Err(QueryError::MissingOperand {
                            operator: "AND",
                            position,
                        });
                    }
                    let right = self.parse_not()?;
                    left = Node::And(Box::new(left), Box::new(right));
                }
                Some(token) if token.kind.starts_expression() => {
                    // Adjacent expressions imply AND.
                    let right = self.parse_not()?;
                    left = Node::And(Box::new(left), Box::new(right));
                }
                _ => break,
            }
        }

        Ok(left)
    }

    fn parse_not(&mut self) -> Result<Node, QueryError> {
        let is_not = matches!(self.peek().map(|token| &token.kind), Some(QueryToken::Not));
        if is_not {
            let position = self.bump().map_or(self.end, |token| token.position);
            if !self.next_starts_expression() {
                return Err(QueryError::MissingOperand {
                    operator: "NOT",
                    position,
                });
            }
            let operand = self.parse_not()?;
            return Ok(Node::Not(Box::new(operand)));
        }

        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Node, QueryError> {
        match self.bump() {
            Some(SpannedToken {
                kind: QueryToken::Term(atom),
                ..
            }) => Ok(Node::Atom(atom)),
            Some(SpannedToken {
                kind: QueryToken::LParen,
                position,
            }) => {
                self.depth += 1;
                if self.depth > MAX_QUERY_NESTING {
                    return Err(QueryError::NestingTooDeep {
                        max: MAX_QUERY_NESTING,
                    });
                }

                if self.peek().is_none() {
                    return Err(QueryError::UnclosedGroup { position });
                }

                let inner = self.parse_or()?;
                match self.peek() {
                    Some(SpannedToken {
                        kind: QueryToken::RParen,
                        ..
                    }) => {
                        self.bump();
                        self.depth -= 1;
                        Ok(inner)
                    }
                    Some(token) => Err(QueryError::UnexpectedToken {
                        token: describe(&token.kind),
                        position: token.position,
                    }),
                    None => Err(QueryError::UnclosedGroup { position }),
                }
            }
            Some(SpannedToken {
                kind: QueryToken::RParen,
                position,
            }) => Err(QueryError::UnexpectedClosingParen { position }),
            Some(SpannedToken {
                kind: QueryToken::And,
                position,
            }) => Err(QueryError::UnexpectedToken {
                token: "AND",
                position,
            }),
            Some(SpannedToken {
                kind: QueryToken::Or,
                position,
            }) => Err(QueryError::UnexpectedToken {
                token: "OR",
                position,
            }),
            Some(SpannedToken {
                kind: QueryToken::Not,
                position,
            }) => Err(QueryError::UnexpectedToken {
                token: "NOT",
                position,
            }),
            None => Err(QueryError::UnexpectedEnd { position: self.end }),
        }
    }
}

fn parse_query(input: &str, case_sensitive: bool) -> Result<Node, QueryError> {
    if input.len() > MAX_QUERY_LEN {
        return Err(QueryError::QueryTooLong {
            length: input.len(),
            max: MAX_QUERY_LEN,
        });
    }

    let tokens = lex(input, case_sensitive)?;
    if tokens.is_empty() {
        return Err(QueryError::Empty);
    }

    let mut parser = Parser {
        tokens,
        index: 0,
        depth: 0,
        end: input.len(),
    };
    let node = parser.parse_or()?;

    if let Some(token) = parser.peek() {
        return Err(match &token.kind {
            QueryToken::RParen => QueryError::UnexpectedClosingParen {
                position: token.position,
            },
            kind => QueryError::UnexpectedToken {
                token: describe(kind),
                position: token.position,
            },
        });
    }

    Ok(node)
}

fn evaluate(node: &Node, tokens: &[Token<'_>]) -> bool {
    match node {
        Node::Atom(atom) => atom.matches(tokens),
        Node::Not(inner) => !evaluate(inner, tokens),
        Node::And(left, right) => evaluate(left, tokens) && evaluate(right, tokens),
        Node::Or(left, right) => evaluate(left, tokens) || evaluate(right, tokens),
    }
}

fn collect_positive_atoms<'a>(node: &'a Node, negated: bool, out: &mut Vec<&'a Atom>) {
    match node {
        Node::Atom(atom) => {
            if !negated {
                out.push(atom);
            }
        }
        Node::Not(inner) => collect_positive_atoms(inner, !negated, out),
        Node::And(left, right) | Node::Or(left, right) => {
            collect_positive_atoms(left, negated, out);
            collect_positive_atoms(right, negated, out);
        }
    }
}

fn merge_highlights(mut spans: Vec<Highlight>) -> Vec<Highlight> {
    if spans.len() < 2 {
        return spans;
    }

    spans.sort_unstable();
    let mut merged: Vec<Highlight> = Vec::with_capacity(spans.len());

    for span in spans {
        if let Some(last) = merged.last_mut() {
            if span.start <= last.end {
                if span.end > last.end {
                    last.end = span.end;
                }
                continue;
            }
        }
        merged.push(span);
    }

    merged
}

/// Searches the Bible for verses matching a boolean query.
///
/// # Query syntax
///
/// - **Words**: `love` matches the whole word `love` (not `loved` or `loveth`).
///   Matching is case-insensitive by default, ignores punctuation, treats
///   internal apostrophes as part of the word, and equates the KJV's curved
///   apostrophe (`’`) with ASCII `'`. Use [`SearchOptions::case_sensitive`] to
///   match case exactly.
/// - **Prefix wildcard**: `lov*` matches any word starting with `lov`, such
///   as `love`, `loved`, `lovest`, and `loveth`. A trailing `*` is the only
///   wildcard form.
/// - **Phrases**: `"in the beginning"` matches consecutive words in order,
///   ignoring case and punctuation between them.
/// - **Boolean operators**: `AND`, `OR`, and `NOT` are recognized only in
///   uppercase, so lowercase `and` searches for the word "and". `NOT` binds
///   tighter than `AND`, which binds tighter than `OR`.
/// - **Grouping**: parentheses control precedence, as in
///   `(faith OR hope) AND NOT doubt`.
/// - **Implicit AND**: adjacent expressions are combined with `AND`, so
///   `faith love` means `faith AND love`.
///
/// Results are returned in canonical Bible order, not ranked by relevance.
/// `offset` and `limit` paginate matches after the full hit count is known;
/// [`SearchResults::total_matches`] always reports the unpaginated total.
///
/// # Errors
///
/// Returns a [`QueryError`] when the query is empty, exceeds the documented
/// limits ([`MAX_QUERY_LEN`], [`MAX_QUERY_TOKENS`], [`MAX_QUERY_NESTING`]), or
/// is syntactically invalid.
///
/// # Examples
///
/// ```
/// use bible::{search, BookId, SearchOptions};
///
/// let results = search("\"in the beginning\"", &SearchOptions::new()).unwrap();
/// assert_eq!(results.matches()[0].reference().to_string(), "Genesis 1:1");
///
/// let page = search(
///     "lov* AND world",
///     &SearchOptions::new().book(BookId::John).limit(3),
/// ).unwrap();
/// assert_eq!(page.matches()[0].reference().to_string(), "John 3:16");
/// assert!(page.len() <= 3);
/// assert!(page.total_matches() >= page.len());
///
/// let first = &page.matches()[0];
/// let highlighted: Vec<&str> = first
///     .highlights()
///     .iter()
///     .filter_map(|highlight| highlight.get(first.text()))
///     .collect();
/// assert_eq!(highlighted, ["loved", "world"]);
/// ```
pub fn search(query: &str, options: &SearchOptions) -> Result<SearchResults, QueryError> {
    let ast = parse_query(query, options.case_sensitive)?;
    let allowed = allowed_books(&options.books, options.testament);

    let mut positive_atoms = Vec::new();
    collect_positive_atoms(&ast, false, &mut positive_atoms);

    let mut matches = Vec::new();
    let mut total_matches = 0usize;

    for book in &crate::BIBLE {
        if !allowed[book.id().index()] {
            continue;
        }

        for (chapter_index, chapter_text) in book.chapters().iter().enumerate() {
            let Ok(chapter_number) = u8::try_from(chapter_index + 1) else {
                continue;
            };

            for (verse_index, &verse_text) in chapter_text.iter().enumerate() {
                let tokens = tokenize(verse_text, options.case_sensitive);
                if !evaluate(&ast, &tokens) {
                    continue;
                }

                let ordinal = total_matches;
                total_matches += 1;

                let in_page = ordinal >= options.offset
                    && options
                        .limit
                        .is_none_or(|limit| ordinal - options.offset < limit);
                if !in_page {
                    continue;
                }

                let Ok(verse_number) = u8::try_from(verse_index + 1) else {
                    continue;
                };
                let Some(reference) = Reference::new(book.id(), chapter_number, verse_number)
                else {
                    continue;
                };

                let mut spans = Vec::new();
                for atom in &positive_atoms {
                    atom.add_highlights(&tokens, &mut spans);
                }

                matches.push(SearchMatch {
                    reference,
                    text: verse_text,
                    highlights: merge_highlights(spans),
                });
            }
        }
    }

    Ok(SearchResults {
        matches,
        total_matches,
    })
}
