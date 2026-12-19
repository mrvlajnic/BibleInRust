/**
 * Zero-dependency JavaScript wrapper for the bible-in-rust WebAssembly module.
 *
 * The whole Bible, the boolean search engine, and the concordance are compiled
 * into one WebAssembly file (`bible_wasm_bg.wasm`). This wrapper loads it from
 * disk under Node.js or fetches it in browsers, and exposes a small synchronous
 * API after `Bible.load()` resolves.
 */

const WASM_FILE = new URL('./bible_wasm_bg.wasm', import.meta.url);

async function loadDefaultBytes() {
  if (typeof process !== 'undefined' && process.versions?.node) {
    const { readFile } = await import('node:fs/promises');
    return readFile(WASM_FILE);
  }

  const response = await fetch(WASM_FILE);
  if (!response.ok) {
    throw new Error(
      `Failed to load Bible WebAssembly (${response.status} ${response.statusText})`,
    );
  }
  return new Uint8Array(await response.arrayBuffer());
}

async function fetchBytes(url) {
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(
      `Failed to load Bible WebAssembly (${response.status} ${response.statusText})`,
    );
  }
  return new Uint8Array(await response.arrayBuffer());
}

async function resolveBytes(options) {
  if (options.bytes !== undefined) {
    const { bytes } = options;
    if (!(bytes instanceof ArrayBuffer) && !ArrayBuffer.isView(bytes)) {
      throw new TypeError('options.bytes must be an ArrayBuffer or an ArrayBuffer view');
    }
    return bytes;
  }
  if (options.url !== undefined) {
    return fetchBytes(options.url);
  }
  return loadDefaultBytes();
}

/** An error returned by the WebAssembly module. */
export class BibleError extends Error {
  /**
   * @param {string} code Stable error code such as `"invalidQuery"` or `"outOfRange"`.
   * @param {string} message Human-readable explanation.
   */
  constructor(code, message) {
    super(message);
    this.name = 'BibleError';
    this.code = code;
  }
}

/**
 * A loaded Bible instance. Create one with `await Bible.load()`.
 *
 * All methods are synchronous once the instance is loaded. Every call returns
 * plain JSON-compatible JavaScript values.
 */
export class Bible {
  #exports;
  #encoder = new TextEncoder();
  #decoder = new TextDecoder('utf-8', { fatal: true });
  #disposed = false;

  /** @param {WebAssembly.Instance} instance */
  constructor(instance) {
    const exports = instance?.exports;
    for (const name of ['memory', 'bible_alloc', 'bible_call', 'bible_free']) {
      if (!exports || !(name in exports)) {
        throw new TypeError(`Invalid Bible WebAssembly instance: missing export \`${name}\``);
      }
    }
    this.#exports = exports;
  }

  /**
   * Loads and instantiates the WebAssembly module.
   *
   * Without options, the sibling `bible_wasm_bg.wasm` file is read from disk
   * under Node.js and fetched in browsers.
   *
   * @param {{ bytes?: BufferSource, url?: string | URL }} [options]
   * @returns {Promise<Bible>}
   */
  static async load(options = {}) {
    const bytes = await resolveBytes(options);
    const { instance } = await WebAssembly.instantiate(bytes, {});
    return new Bible(instance);
  }

  #call(request) {
    if (this.#disposed) {
      throw new Error('This Bible instance has been disposed');
    }

    const exports = this.#exports;
    const input = this.#encoder.encode(JSON.stringify(request));
    const inputPtr = exports.bible_alloc(input.length);
    new Uint8Array(exports.memory.buffer, inputPtr, input.length).set(input);

    const packed = exports.bible_call(inputPtr, input.length);
    if (typeof packed !== 'bigint') {
      throw new Error('Unexpected WebAssembly response type');
    }

    const outputPtr = Number(packed & 0xffffffffn);
    const outputLen = Number(packed >> 32n);
    const outputBytes = new Uint8Array(exports.memory.buffer, outputPtr, outputLen).slice();
    exports.bible_free(outputPtr, outputLen);

    const response = JSON.parse(this.#decoder.decode(outputBytes));
    if (!response.ok) {
      throw new BibleError(response.error.code, response.error.message);
    }
    return response.data;
  }

  /** Returns translation metadata and corpus totals. */
  info() {
    return this.#call({ op: 'info' });
  }

  /** Returns all 66 books in canonical order with ids, names, abbreviations, and counts. */
  books() {
    return this.#call({ op: 'books' });
  }

  /**
   * Looks up one verse.
   *
   * @param {string | number} book Book id (`"FirstJohn"`), name (`"1 John"`),
   *   abbreviation (`"1 Cor"`), kebab slug (`"first-john"`), or 0-based index.
   * @param {number} chapter 1-based chapter number.
   * @param {number} verse 1-based verse number.
   */
  verse(book, chapter, verse) {
    return this.#call({ op: 'verse', book, chapter, verse });
  }

  /**
   * Returns every verse of one chapter in order.
   *
   * @param {string | number} book Book id, name, abbreviation, slug, or index.
   * @param {number} chapter 1-based chapter number.
   */
  chapter(book, chapter) {
    return this.#call({ op: 'chapter', book, chapter });
  }

  /**
   * Runs a boolean full-text search.
   *
   * Query syntax: whole words, `"quoted phrases"`, `prefix*`, uppercase
   * `AND` / `OR` / `NOT`, parentheses, and implicit `AND` between adjacent
   * expressions. Results are in canonical order.
   *
   * @param {string} query
   * @param {object} [options]
   * @param {Array<string | number>} [options.books] Restrict to these books.
   * @param {"old" | "new"} [options.testament] Restrict to one testament.
   * @param {boolean} [options.caseSensitive=false] Match case exactly.
   * @param {number} [options.limit] Maximum matches to return.
   * @param {number} [options.offset=0] Matches to skip before collecting results.
   */
  search(query, options = {}) {
    return this.#call({ op: 'search', query, options });
  }

  /**
   * Lists every occurrence of one word, grouped by verse in canonical order.
   *
   * @param {string} word A single word (letters/digits with optional internal apostrophes).
   * @param {object} [options]
   * @param {Array<string | number>} [options.books] Restrict to these books.
   * @param {"old" | "new"} [options.testament] Restrict to one testament.
   * @param {boolean} [options.caseSensitive=false] Match case exactly.
   */
  concordance(word, options = {}) {
    return this.#call({ op: 'concordance', word, options });
  }

  /** Releases the WebAssembly instance reference. Further calls throw. */
  dispose() {
    this.#disposed = true;
    this.#exports = null;
  }
}

/**
 * Convenience wrapper around `Bible.load(options)`.
 *
 * @param {{ bytes?: BufferSource, url?: string | URL }} [options]
 * @returns {Promise<Bible>}
 */
export async function loadBible(options) {
  return Bible.load(options);
}

export default Bible;
