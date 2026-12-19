export type Testament = 'old' | 'new';

/** A book identifier: canonical id, full name, abbreviation, kebab slug, or 0-based index. */
export type BookInput = string | number;

export interface LoadOptions {
  /** Preloaded WebAssembly bytes. When omitted, the sibling `.wasm` file is read from disk (Node.js) or fetched (browsers). */
  bytes?: BufferSource;
  /** Custom URL to fetch the `.wasm` file from. */
  url?: string | URL;
}

export class BibleError extends Error {
  /** Stable error code: `badRequest`, `unknownOp`, `unknownBook`, `outOfRange`, `invalidQuery`, `invalidWord`, or `internal`. */
  readonly code: string;
  constructor(code: string, message: string);
}

export interface Info {
  name: string;
  abbreviation: string;
  edition: string;
  books: number;
  oldTestamentBooks: number;
  newTestamentBooks: number;
  chapters: number;
  verses: number;
  apiVersion: string;
}

export interface BookInfo {
  /** Canonical Rust enum id, for example `"Genesis"` or `"FirstJohn"`. */
  id: string;
  name: string;
  abbreviation: string;
  testament: Testament;
  chapters: number;
  verses: number;
  /** Zero-based canonical position, 0 through 65. */
  index: number;
}

export interface VerseResult {
  /** Human-readable citation, for example `"John 3:16"`. */
  reference: string;
  /** Canonical book id, for example `"FirstJohn"` (see `BookInfo.id`). */
  book: string;
  /** Full display book name, for example `"1 John"`. */
  bookName: string;
  chapter: number;
  verse: number;
  text: string;
}

export interface ChapterVerse {
  verse: number;
  text: string;
}

export interface ChapterResult {
  book: string;
  bookName: string;
  chapter: number;
  verseCount: number;
  verses: ChapterVerse[];
}

/**
 * A matched range as UTF-16 code-unit offsets into the result's `text`, ready
 * for `text.slice(highlight.start, highlight.end)` in JavaScript.
 */
export interface Highlight {
  start: number;
  end: number;
}

export interface SearchOptions {
  /** Restrict results to these books. Omit for all books. */
  books?: BookInput[];
  /** Restrict results to one testament. */
  testament?: Testament;
  /** Match letter case exactly. Operators `AND`, `OR`, `NOT` are always uppercase. */
  caseSensitive?: boolean;
  /** Maximum number of matches to return. Omit for all remaining matches. */
  limit?: number;
  /** Number of matching verses to skip before collecting matches. Defaults to 0. */
  offset?: number;
}

export interface SearchMatch extends VerseResult {
  /** Sorted, non-overlapping positive-term highlights as UTF-16 offsets into `text`. */
  highlights: Highlight[];
}

export interface SearchResults {
  /** Total matching verses before `offset` and `limit` are applied. */
  totalMatches: number;
  offset: number;
  limit: number | null;
  matches: SearchMatch[];
}

export interface ConcordanceOptions {
  /** Restrict results to these books. Omit for all books. */
  books?: BookInput[];
  /** Restrict results to one testament. */
  testament?: Testament;
  /** Match letter case exactly. */
  caseSensitive?: boolean;
}

export interface ConcordanceEntry extends VerseResult {
  /** Every occurrence of the word in this verse, in reading order. */
  highlights: Highlight[];
  /** Number of occurrences in this verse (`highlights.length`). */
  occurrences: number;
}

export interface ConcordanceResult {
  /** Normalized headword that was counted. */
  word: string;
  /** Total individual occurrences across all matching verses. */
  totalOccurrences: number;
  /** Number of verses containing the word (`entries.length`). */
  verseCount: number;
  entries: ConcordanceEntry[];
}

export class Bible {
  /** Loads and instantiates the WebAssembly module. */
  static load(options?: LoadOptions): Promise<Bible>;

  /** Returns translation metadata and corpus totals. */
  info(): Info;

  /** Returns all 66 books in canonical order. */
  books(): BookInfo[];

  /** Looks up one verse by 1-based chapter and verse numbers. */
  verse(book: BookInput, chapter: number, verse: number): VerseResult;

  /** Returns every verse of one chapter in order. */
  chapter(book: BookInput, chapter: number): ChapterResult;

  /** Runs a boolean full-text search. */
  search(query: string, options?: SearchOptions): SearchResults;

  /** Lists every occurrence of one word, grouped by verse in canonical order. */
  concordance(word: string, options?: ConcordanceOptions): ConcordanceResult;

  /** Marks this instance as disposed. Further calls throw. */
  dispose(): void;
}

/** Convenience wrapper around `Bible.load(options)`. */
export function loadBible(options?: LoadOptions): Promise<Bible>;

export default Bible;
