import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test, { after, before } from 'node:test';

import { Bible, BibleError, loadBible } from '../index.js';

let bible;

before(async () => {
  bible = await loadBible();
});

after(() => {
  bible.dispose();
});

test('loads from default location and from explicit bytes', async () => {
  const bytes = await readFile(new URL('../bible_wasm_bg.wasm', import.meta.url));
  const custom = await Bible.load({ bytes });
  assert.equal(custom.info().verses, 31102);
  assert.equal(custom.verse('John', 3, 16).reference, 'John 3:16');
  custom.dispose();
  assert.throws(() => custom.info(), /has been disposed/);

  await assert.rejects(() => Bible.load({ bytes: 'not bytes' }), /options\.bytes/);
});

test('info and books expose the complete corpus metadata', () => {
  const info = bible.info();
  assert.deepEqual(Object.keys(info).sort(), [
    'name',
    'abbreviation',
    'edition',
    'books',
    'oldTestamentBooks',
    'newTestamentBooks',
    'chapters',
    'verses',
    'apiVersion',
  ].sort());
  assert.equal(info.name, 'King James Version');
  assert.equal(info.abbreviation, 'KJV');
  assert.equal(info.edition, '1769 standardized text');
  assert.equal(info.books, 66);
  assert.equal(info.oldTestamentBooks, 39);
  assert.equal(info.newTestamentBooks, 27);
  assert.equal(info.chapters, 1189);
  assert.equal(info.verses, 31102);
  assert.equal(info.apiVersion, '0.2.0');

  const books = bible.books();
  assert.equal(books.length, 66);
  assert.deepEqual(books[0], {
    id: 'Genesis',
    name: 'Genesis',
    abbreviation: 'Gen',
    testament: 'old',
    chapters: 50,
    verses: 1533,
    index: 0,
  });
  assert.equal(books[38].id, 'Malachi');
  assert.equal(books[38].testament, 'old');
  assert.equal(books[39].id, 'Matthew');
  assert.equal(books[39].testament, 'new');
  assert.equal(books[42].id, 'John');
  assert.equal(books[42].chapters, 21);
  assert.equal(books[42].verses, 879);
  assert.equal(books[61].id, 'FirstJohn');
  assert.equal(books[61].name, '1 John');
  assert.equal(books[65].id, 'Revelation');
  assert.equal(books[65].verses, 404);
  assert.equal(books.reduce((total, book) => total + book.verses, 0), 31102);
  assert.equal(books.reduce((total, book) => total + book.chapters, 0), 1189);
  assert.deepEqual(
    books.map((book) => book.testament),
    [...Array(39).fill('old'), ...Array(27).fill('new')],
  );
});

test('verse lookup accepts ids, names, abbreviations, slugs, and indexes', () => {
  const expected = {
    reference: 'John 3:16',
    book: 'John',
    bookName: 'John',
    chapter: 3,
    verse: 16,
    text: 'For God so loved the world, that he gave his only begotten Son, that whosoever believeth in him should not perish, but have everlasting life.',
  };

  assert.deepEqual(bible.verse('John', 3, 16), expected);
  assert.deepEqual(bible.verse('john', 3, 16), expected);
  assert.deepEqual(bible.verse('  John  ', 3, 16), expected);
  assert.deepEqual(bible.verse(42, 3, 16), expected);

  const firstJohn = bible.verse('1 John', 4, 8);
  assert.deepEqual(firstJohn, {
    reference: '1 John 4:8',
    book: 'FirstJohn',
    bookName: '1 John',
    chapter: 4,
    verse: 8,
    text: 'He that loveth not knoweth not God; for God is love.',
  });
  for (const alias of ['FirstJohn', '1john', 'first-john', 'FIRST-JOHN', 61]) {
    assert.deepEqual(bible.verse(alias, 4, 8), firstJohn, `alias ${alias}`);
  }

  assert.deepEqual(bible.verse('1 Cor', 13, 4), {
    reference: '1 Corinthians 13:4',
    book: 'FirstCorinthians',
    bookName: '1 Corinthians',
    chapter: 13,
    verse: 4,
    text: 'Charity suffereth long, and is kind; charity envieth not; charity vaunteth not itself, is not puffed up,',
  });
  assert.equal(bible.verse('song-of-solomon', 2, 1).reference, 'Song of Solomon 2:1');
  assert.equal(bible.verse('Ps', 23, 1).reference, 'Psalms 23:1');
  assert.equal(bible.verse('Ps', 23, 1).text, 'The LORD is my shepherd; I shall not want.');
});

test('chapter lookup returns ordered verses and metadata', () => {
  const chapter = bible.chapter('John', 3);
  assert.deepEqual(Object.keys(chapter), ['book', 'bookName', 'chapter', 'verseCount', 'verses']);
  assert.equal(chapter.book, 'John');
  assert.equal(chapter.bookName, 'John');
  assert.equal(chapter.chapter, 3);
  assert.equal(chapter.verseCount, 36);
  assert.equal(chapter.verses.length, 36);
  assert.deepEqual(
    chapter.verses.map((verse) => verse.verse),
    Array.from({ length: 36 }, (_, index) => index + 1),
  );
  assert.deepEqual(chapter.verses[0], {
    verse: 1,
    text: 'There was a man of the Pharisees, named Nicodemus, a ruler of the Jews:',
  });
  assert.equal(chapter.verses[15].verse, 16);
  assert.equal(
    chapter.verses[15].text,
    'For God so loved the world, that he gave his only begotten Son, that whosoever believeth in him should not perish, but have everlasting life.',
  );
  assert.equal(chapter.verses[35].verse, 36);
  assert.equal(
    chapter.verses[35].text,
    'He that believeth on the Son hath everlasting life: and he that believeth not the Son shall not see life; but the wrath of God abideth on him.',
  );

  const short = bible.chapter('2 John', 1);
  assert.equal(short.book, 'SecondJohn');
  assert.equal(short.bookName, '2 John');
  assert.equal(short.verseCount, 13);
  assert.equal(short.verses[12].verse, 13);
});

test('boolean search supports phrases, wildcards, negation, and pagination', () => {
  const page = bible.search('faith AND love', { limit: 4, offset: 2 });
  assert.deepEqual(Object.keys(page).sort(), ['totalMatches', 'offset', 'limit', 'matches'].sort());
  assert.equal(page.totalMatches, 16);
  assert.equal(page.offset, 2);
  assert.equal(page.limit, 4);
  assert.deepEqual(
    page.matches.map((match) => match.reference),
    ['Galatians 5:22', 'Ephesians 1:15', 'Ephesians 3:17', 'Ephesians 6:23'],
  );

  const first = page.matches[0];
  assert.deepEqual(Object.keys(first).sort(), [
    'reference',
    'book',
    'bookName',
    'chapter',
    'verse',
    'text',
    'highlights',
  ].sort());
  assert.equal(first.book, 'Galatians');
  assert.equal(first.chapter, 5);
  assert.equal(first.verse, 22);
  assert.deepEqual(
    first.highlights.map((highlight) => first.text.slice(highlight.start, highlight.end)),
    ['love', 'faith'],
  );

  const single = bible.search('"Jesus wept"');
  assert.equal(single.totalMatches, 1);
  assert.equal(single.offset, 0);
  assert.equal(single.limit, null);
  assert.equal(single.matches[0].reference, 'John 11:35');
  assert.equal(single.matches[0].text, 'Jesus wept.');
  assert.deepEqual(single.matches[0].highlights, [{ start: 0, end: 10 }]);

  const prefix = bible.search('lov* AND world', { books: ['John'], limit: 3 });
  assert.equal(prefix.totalMatches, 8);
  assert.deepEqual(
    prefix.matches.map((match) => match.reference),
    ['John 3:16', 'John 3:19', 'John 12:25'],
  );
  assert.deepEqual(
    prefix.matches[0].highlights.map((highlight) =>
      prefix.matches[0].text.slice(highlight.start, highlight.end),
    ),
    ['loved', 'world'],
  );

  const negated = bible.search('NOT love', { limit: 1 });
  assert.equal(negated.totalMatches, 30822);
  assert.equal(negated.matches[0].reference, 'Genesis 1:1');
  assert.deepEqual(negated.matches[0].highlights, []);

  const zeroLimit = bible.search('faith AND love', { limit: 0 });
  assert.equal(zeroLimit.totalMatches, 16);
  assert.deepEqual(zeroLimit.matches, []);
});

test('book, testament, and case options filter search results', () => {
  const john = bible.search('love', { books: ['John'], testament: 'new', limit: 2 });
  assert.equal(john.totalMatches, 19);
  assert.equal(john.matches.length, 2);
  assert.equal(john.matches[0].reference, 'John 5:42');
  assert.equal(john.matches[0].book, 'John');

  const empty = bible.search('love', { books: ['John'], testament: 'old' });
  assert.equal(empty.totalMatches, 0);
  assert.deepEqual(empty.matches, []);

  const indexed = bible.search('love', { books: [42], limit: 1 });
  assert.equal(indexed.totalMatches, 19);
  assert.equal(indexed.matches[0].reference, 'John 5:42');

  const upper = bible.search('LORD', { caseSensitive: true, limit: 1 });
  assert.equal(upper.totalMatches, 5486);
  assert.equal(upper.matches[0].reference, 'Genesis 2:4');
  assert.equal(
    upper.matches[0].text.slice(
      upper.matches[0].highlights[0].start,
      upper.matches[0].highlights[0].end,
    ),
    'LORD',
  );

  const insensitive = bible.search('lord', { limit: 1 });
  assert.equal(insensitive.totalMatches, 6667);

  const oldTestament = bible.search('love', { testament: 'old', limit: 1 });
  assert.equal(oldTestament.totalMatches, 124);
  assert.equal(oldTestament.matches[0].reference, 'Genesis 27:4');

  const newTestament = bible.search('love', { testament: 'New Testament', limit: 1 });
  assert.equal(newTestament.totalMatches, 156);
  assert.equal(newTestament.matches[0].reference, 'Matthew 5:43');
});

test('highlight offsets are UTF-16 code units usable with String.prototype.slice', () => {
  const result = bible.search("lord's", { limit: 1 });
  const match = result.matches[0];
  assert.equal(match.reference, 'Genesis 40:7');
  assert.ok(match.text.includes('Pharaoh’s'));

  const highlight = match.highlights[0];
  assert.equal(match.text.slice(highlight.start, highlight.end), 'lord’s');
  assert.equal(match.text.indexOf('lord’s'), highlight.start);
  assert.equal(highlight.end - highlight.start, 'lord’s'.length);

  // The curly apostrophe in "Pharaoh’s" costs three UTF-8 bytes but one
  // UTF-16 code unit, so JavaScript offsets are smaller than byte offsets.
  const jsStart = match.text.indexOf('lord’s');
  const byteStart = Buffer.byteLength(match.text.slice(0, jsStart), 'utf8');
  assert.equal(byteStart - jsStart, 2);
});

test('concordance counts every occurrence and respects filters', () => {
  const result = bible.concordance('love');
  assert.deepEqual(Object.keys(result).sort(), ['word', 'totalOccurrences', 'verseCount', 'entries'].sort());
  assert.equal(result.word, 'love');
  assert.equal(result.totalOccurrences, 310);
  assert.equal(result.verseCount, 280);
  assert.equal(result.entries.length, 280);
  assert.deepEqual(result.entries[0], {
    reference: 'Genesis 27:4',
    book: 'Genesis',
    bookName: 'Genesis',
    chapter: 27,
    verse: 4,
    text: 'And make me savoury meat, such as I love, and bring it to me, that I may eat; that my soul may bless thee before I die.',
    highlights: [{ start: 36, end: 40 }],
    occurrences: 1,
  });
  assert.equal(
    result.entries.reduce((total, entry) => total + entry.occurrences, 0),
    310,
  );
  assert.ok(result.entries.every((entry) => entry.occurrences === entry.highlights.length));

  const luke = result.entries.find((entry) => entry.reference === 'Luke 6:32');
  assert.equal(luke.occurrences, 4);
  assert.deepEqual(
    luke.highlights.map((highlight) => luke.text.slice(highlight.start, highlight.end)),
    ['love', 'love', 'love', 'love'],
  );

  const filtered = bible.concordance('LORD', { caseSensitive: true, testament: 'new' });
  assert.equal(filtered.word, 'LORD');
  assert.equal(filtered.totalOccurrences, 5);
  assert.equal(filtered.verseCount, 5);
  assert.equal(filtered.entries[0].reference, 'Matthew 22:44');
  assert.equal(
    filtered.entries[0].text.slice(
      filtered.entries[0].highlights[0].start,
      filtered.entries[0].highlights[0].end,
    ),
    'LORD',
  );

  const john = bible.concordance('love', { books: ['John'] });
  assert.equal(john.totalOccurrences, 22);
  assert.equal(john.verseCount, 19);
  assert.equal(john.entries[0].reference, 'John 5:42');
});

test('errors are thrown as BibleError with stable codes', () => {
  function expectCode(operation, code) {
    assert.throws(operation, (error) => {
      assert.ok(error instanceof BibleError, `expected BibleError, got ${error}`);
      assert.equal(error.name, 'BibleError');
      assert.equal(error.code, code);
      assert.equal(typeof error.message, 'string');
      assert.ok(error.message.length > 0);
      return true;
    });
  }

  expectCode(() => bible.search(''), 'invalidQuery');
  expectCode(() => bible.search('faith AND'), 'invalidQuery');
  expectCode(() => bible.search('love', { unknown: true }), 'badRequest');
  expectCode(() => bible.search('love', { testament: 'middle' }), 'badRequest');
  expectCode(() => bible.search('love', { limit: -1 }), 'badRequest');
  expectCode(() => bible.search('love', { books: ['Nope'] }), 'unknownBook');
  expectCode(() => bible.verse('Nope', 1, 1), 'unknownBook');
  expectCode(() => bible.verse('John', 3, 37), 'outOfRange');
  expectCode(() => bible.verse('John', 3, 0), 'outOfRange');
  expectCode(() => bible.chapter('John', 22), 'outOfRange');
  expectCode(() => bible.chapter('John', 0), 'outOfRange');
  expectCode(() => bible.concordance('love*'), 'invalidWord');
  expectCode(() => bible.concordance(''), 'invalidWord');
  expectCode(() => bible.concordance('love', { limit: 3 }), 'badRequest');

  try {
    bible.search('faith AND');
    assert.fail('expected search to throw');
  } catch (error) {
    assert.ok(error instanceof BibleError);
    assert.match(error.message, /missing an operand/);
  }
});
