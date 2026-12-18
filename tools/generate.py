#!/usr/bin/env python3
"""Generate the Rust source files that contain the King James Version text.

The input is the public-domain eBible.org USFM archive stored at
``source/eng-kjv_usfm.zip``.  Only the 66 protocanonical books are emitted;
the Apocrypha/deuterocanonical books in the archive are intentionally ignored.
"""

from __future__ import annotations

import argparse
import hashlib
import re
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_ARCHIVE = ROOT / "source" / "eng-kjv_usfm.zip"
DEFAULT_OUTPUT = ROOT / "src" / "data"

SOURCE_ZIP_SHA256 = "2d88d0a00a0af0862457416c15656f617cfa64fe4c52b68cd8c4127302385508"

# SHA-256 over every verse record. Hash input for each verse is:
# "{index}|{chapter}|{verse}|{text}\n". It makes parser regressions impossible
# to miss.
EXPECTED_TEXT_SHA256 = "6f8e5f1242606d6d20ef559a0a47f7c5a338ad671a5ea1c370da95c5c9a87f6d"

# (Rust enum variant, display name, abbreviation, USFM file prefix, Rust module,
#  chapters, verses)
BOOKS = [
    ("Genesis", "Genesis", "Gen", "02-GEN", "genesis", 50, 1533),
    ("Exodus", "Exodus", "Exod", "03-EXO", "exodus", 40, 1213),
    ("Leviticus", "Leviticus", "Lev", "04-LEV", "leviticus", 27, 859),
    ("Numbers", "Numbers", "Num", "05-NUM", "numbers", 36, 1288),
    ("Deuteronomy", "Deuteronomy", "Deut", "06-DEU", "deuteronomy", 34, 959),
    ("Joshua", "Joshua", "Josh", "07-JOS", "joshua", 24, 658),
    ("Judges", "Judges", "Judg", "08-JDG", "judges", 21, 618),
    ("Ruth", "Ruth", "Ruth", "09-RUT", "ruth", 4, 85),
    ("FirstSamuel", "1 Samuel", "1 Sam", "10-1SA", "first_samuel", 31, 810),
    ("SecondSamuel", "2 Samuel", "2 Sam", "11-2SA", "second_samuel", 24, 695),
    ("FirstKings", "1 Kings", "1 Kgs", "12-1KI", "first_kings", 22, 816),
    ("SecondKings", "2 Kings", "2 Kgs", "13-2KI", "second_kings", 25, 719),
    ("FirstChronicles", "1 Chronicles", "1 Chr", "14-1CH", "first_chronicles", 29, 942),
    ("SecondChronicles", "2 Chronicles", "2 Chr", "15-2CH", "second_chronicles", 36, 822),
    ("Ezra", "Ezra", "Ezra", "16-EZR", "ezra", 10, 280),
    ("Nehemiah", "Nehemiah", "Neh", "17-NEH", "nehemiah", 13, 406),
    ("Esther", "Esther", "Esth", "18-EST", "esther", 10, 167),
    ("Job", "Job", "Job", "19-JOB", "job", 42, 1070),
    ("Psalms", "Psalms", "Ps", "20-PSA", "psalms", 150, 2461),
    ("Proverbs", "Proverbs", "Prov", "21-PRO", "proverbs", 31, 915),
    ("Ecclesiastes", "Ecclesiastes", "Eccl", "22-ECC", "ecclesiastes", 12, 222),
    ("SongOfSolomon", "Song of Solomon", "Song", "23-SNG", "song_of_solomon", 8, 117),
    ("Isaiah", "Isaiah", "Isa", "24-ISA", "isaiah", 66, 1292),
    ("Jeremiah", "Jeremiah", "Jer", "25-JER", "jeremiah", 52, 1364),
    ("Lamentations", "Lamentations", "Lam", "26-LAM", "lamentations", 5, 154),
    ("Ezekiel", "Ezekiel", "Ezek", "27-EZK", "ezekiel", 48, 1273),
    ("Daniel", "Daniel", "Dan", "28-DAN", "daniel", 12, 357),
    ("Hosea", "Hosea", "Hos", "29-HOS", "hosea", 14, 197),
    ("Joel", "Joel", "Joel", "30-JOL", "joel", 3, 73),
    ("Amos", "Amos", "Amos", "31-AMO", "amos", 9, 146),
    ("Obadiah", "Obadiah", "Obad", "32-OBA", "obadiah", 1, 21),
    ("Jonah", "Jonah", "Jonah", "33-JON", "jonah", 4, 48),
    ("Micah", "Micah", "Mic", "34-MIC", "micah", 7, 105),
    ("Nahum", "Nahum", "Nah", "35-NAM", "nahum", 3, 47),
    ("Habakkuk", "Habakkuk", "Hab", "36-HAB", "habakkuk", 3, 56),
    ("Zephaniah", "Zephaniah", "Zeph", "37-ZEP", "zephaniah", 3, 53),
    ("Haggai", "Haggai", "Hag", "38-HAG", "haggai", 2, 38),
    ("Zechariah", "Zechariah", "Zech", "39-ZEC", "zechariah", 14, 211),
    ("Malachi", "Malachi", "Mal", "40-MAL", "malachi", 4, 55),
    ("Matthew", "Matthew", "Matt", "70-MAT", "matthew", 28, 1071),
    ("Mark", "Mark", "Mark", "71-MRK", "mark", 16, 678),
    ("Luke", "Luke", "Luke", "72-LUK", "luke", 24, 1151),
    ("John", "John", "John", "73-JHN", "john", 21, 879),
    ("Acts", "Acts", "Acts", "74-ACT", "acts", 28, 1007),
    ("Romans", "Romans", "Rom", "75-ROM", "romans", 16, 433),
    ("FirstCorinthians", "1 Corinthians", "1 Cor", "76-1CO", "first_corinthians", 16, 437),
    ("SecondCorinthians", "2 Corinthians", "2 Cor", "77-2CO", "second_corinthians", 13, 257),
    ("Galatians", "Galatians", "Gal", "78-GAL", "galatians", 6, 149),
    ("Ephesians", "Ephesians", "Eph", "79-EPH", "ephesians", 6, 155),
    ("Philippians", "Philippians", "Phil", "80-PHP", "philippians", 4, 104),
    ("Colossians", "Colossians", "Col", "81-COL", "colossians", 4, 95),
    ("FirstThessalonians", "1 Thessalonians", "1 Thess", "82-1TH", "first_thessalonians", 5, 89),
    ("SecondThessalonians", "2 Thessalonians", "2 Thess", "83-2TH", "second_thessalonians", 3, 47),
    ("FirstTimothy", "1 Timothy", "1 Tim", "84-1TI", "first_timothy", 6, 113),
    ("SecondTimothy", "2 Timothy", "2 Tim", "85-2TI", "second_timothy", 4, 83),
    ("Titus", "Titus", "Titus", "86-TIT", "titus", 3, 46),
    ("Philemon", "Philemon", "Phlm", "87-PHM", "philemon", 1, 25),
    ("Hebrews", "Hebrews", "Heb", "88-HEB", "hebrews", 13, 303),
    ("James", "James", "Jas", "89-JAS", "james", 5, 108),
    ("FirstPeter", "1 Peter", "1 Pet", "90-1PE", "first_peter", 5, 105),
    ("SecondPeter", "2 Peter", "2 Pet", "91-2PE", "second_peter", 3, 61),
    ("FirstJohn", "1 John", "1 John", "92-1JN", "first_john", 5, 105),
    ("SecondJohn", "2 John", "2 John", "93-2JN", "second_john", 1, 13),
    ("ThirdJohn", "3 John", "3 John", "94-3JN", "third_john", 1, 14),
    ("Jude", "Jude", "Jude", "95-JUD", "jude", 1, 25),
    ("Revelation", "Revelation", "Rev", "96-REV", "revelation", 22, 404),
]

FOOTNOTE_RE = re.compile(r"\\f\b.*?\\f\*", re.DOTALL)
CROSSREF_RE = re.compile(r"\\x\b.*?\\x\*", re.DOTALL)
WORD_ATTR_RE = re.compile(r"\|[^\\]*(?=\\)")
INLINE_MARKER_RE = re.compile(
    r"\\\+?(?:add|nd|wj|tl|w|bk|it|bd|sc|qs|ord|sig|sls|no|k)\*?"
)
CHAPTER_RE = re.compile(r"^\\c\s+(\d+)\b(.*)$")
VERSE_RE = re.compile(r"^\\v\s+(\d+)\b(.*)$")
SKIP_LINE_RE = re.compile(r"^\\(?:d|s1|s2|r|mt1|mt2|b|id|h|toc1|toc2|toc3|is|ms)\b")
CONTINUATION_RE = re.compile(r"^\\(?:p|q1|q2|m|pi|pc|nb|li|pr|cls)\b(.*)$")


class SourceError(RuntimeError):
    """Raised when the source archive does not match expectations."""


def clean_inline(text: str) -> str:
    """Strip inline USFM markup while preserving every word and punctuation mark."""
    text = WORD_ATTR_RE.sub("", text)
    text = INLINE_MARKER_RE.sub("", text)
    # The pilcrow is a paragraph indicator, not part of the Scripture text.
    text = text.replace("\u00b6", " ")
    text = re.sub(r"\s+", " ", text)
    text = re.sub(r"\s+([,.;:!?])", r"\1", text)
    text = re.sub(r"\(\s+", "(", text)
    text = text.replace(" )", ")")
    return text.strip()


def append_text(existing: str, extra: str) -> str:
    if not extra:
        return existing
    return f"{existing} {extra}".strip()


def parse_book(usfm: str, label: str) -> list[list[str]]:
    """Parse one USFM book into chapters of verse strings (both 1-based logically)."""
    usfm = FOOTNOTE_RE.sub(" ", usfm)
    usfm = CROSSREF_RE.sub(" ", usfm)

    chapters: list[dict[int, str]] = []
    current_chapter: int | None = None
    current_verse: int | None = None

    for line_number, raw_line in enumerate(usfm.splitlines(), 1):
        line = raw_line.strip()
        if not line:
            continue

        chapter_match = CHAPTER_RE.match(line)
        if chapter_match:
            number = int(chapter_match.group(1))
            if number != len(chapters) + 1:
                raise SourceError(
                    f"{label}:{line_number}: chapter {number} out of order"
                )
            chapters.append({})
            current_chapter = number
            current_verse = None
            remainder = chapter_match.group(2).strip()
            if not remainder:
                continue
            line = remainder

        verse_match = VERSE_RE.match(line)
        if verse_match:
            if current_chapter is None:
                raise SourceError(f"{label}:{line_number}: verse before any chapter")
            number = int(verse_match.group(1))
            expected = len(chapters[-1]) + 1
            if number != expected:
                raise SourceError(
                    f"{label}:{line_number}: verse {number} in chapter "
                    f"{current_chapter}, expected {expected}"
                )
            current_verse = number
            chapters[-1][number] = clean_inline(verse_match.group(2))
            continue

        if current_chapter is None or current_verse is None:
            continue

        if SKIP_LINE_RE.match(line):
            continue

        continuation = CONTINUATION_RE.match(line)
        chunk = clean_inline(continuation.group(1) if continuation else line)
        if chunk:
            chapters[-1][current_verse] = append_text(
                chapters[-1][current_verse], chunk
            )

    result: list[list[str]] = []
    for chapter_number, chapter in enumerate(chapters, 1):
        if not chapter:
            raise SourceError(f"{label}: chapter {chapter_number} has no verses")
        if sorted(chapter) != list(range(1, len(chapter) + 1)):
            raise SourceError(f"{label}: chapter {chapter_number} has a verse gap")
        result.append([chapter[v] for v in range(1, len(chapter) + 1)])
    return result


def validate_verse(book: str, chapter: int, verse: int, text: str) -> None:
    where = f"{book} {chapter}:{verse}"
    if not text:
        raise SourceError(f"{where}: empty verse")
    if text != text.strip():
        raise SourceError(f"{where}: leading or trailing whitespace")
    if "  " in text or "\t" in text or "\n" in text or "\r" in text:
        raise SourceError(f"{where}: unexpected whitespace")
    for forbidden in ("\\", "|", "\u00b6", "{", "}", "<", ">"):
        if forbidden in text:
            raise SourceError(f"{where}: leftover markup {forbidden!r}")
    if re.search(r"\s+[,.;:!?)]", text) or re.search(r"\(\s+", text):
        raise SourceError(f"{where}: punctuation spacing artifact")


def rust_literal(text: str) -> str:
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"') + '"'


def read_canonical_books(archive_path: Path) -> dict[str, list[list[str]]]:
    archive_bytes = archive_path.read_bytes()
    digest = hashlib.sha256(archive_bytes).hexdigest()
    if digest != SOURCE_ZIP_SHA256:
        raise SourceError(
            f"unexpected source archive SHA-256: {digest} (expected {SOURCE_ZIP_SHA256})"
        )

    parsed: dict[str, list[list[str]]] = {}
    with zipfile.ZipFile(archive_path) as archive:
        names = archive.namelist()
        for variant, _name, _abbrev, prefix, _module, exp_chapters, exp_verses in BOOKS:
            matches = [
                name
                for name in names
                if name.startswith(prefix) and name.endswith(".usfm")
            ]
            if len(matches) != 1:
                raise SourceError(
                    f"{variant}: expected one USFM file for {prefix}, found {matches}"
                )
            usfm = archive.read(matches[0]).decode("utf-8-sig")
            chapters = parse_book(usfm, matches[0])

            raw_chapters = len(re.findall(r"^\\c\s+\d+\b", usfm, flags=re.MULTILINE))
            raw_verses = len(re.findall(r"^\\v\s+\d+\b", usfm, flags=re.MULTILINE))
            if len(chapters) != raw_chapters:
                raise SourceError(f"{variant}: chapter count changed during parsing")
            parsed_verses = sum(len(chapter) for chapter in chapters)
            if parsed_verses != raw_verses:
                raise SourceError(f"{variant}: verse count changed during parsing")
            if len(chapters) != exp_chapters or parsed_verses != exp_verses:
                raise SourceError(
                    f"{variant}: got {len(chapters)} chapters / {parsed_verses} verses, "
                    f"expected {exp_chapters} / {exp_verses}"
                )
            for chapter_number, chapter in enumerate(chapters, 1):
                for verse_number, text in enumerate(chapter, 1):
                    validate_verse(variant, chapter_number, verse_number, text)
            parsed[variant] = chapters
    return parsed


def digest_text(parsed: dict[str, list[list[str]]]) -> tuple[str, int]:
    digest = hashlib.sha256()
    total_chars = 0
    for index, (variant, *_rest) in enumerate(BOOKS):
        for chapter_number, chapter in enumerate(parsed[variant], 1):
            for verse_number, text in enumerate(chapter, 1):
                total_chars += len(text)
                record = f"{index}|{chapter_number}|{verse_number}|{text}\n"
                digest.update(record.encode("utf-8"))
    return digest.hexdigest(), total_chars


def write_book_module(module: str, chapters: list[list[str]], output_dir: Path) -> None:
    lines = [
        "// Generated by tools/generate.py from source/eng-kjv_usfm.zip.",
        "// Do not edit by hand.",
        "",
        "use crate::Chapter;",
        "",
        "pub(super) static CHAPTERS: &[Chapter] = &[",
    ]
    for chapter in chapters:
        lines.append("    &[")
        for text in chapter:
            lines.append(f"        {rust_literal(text)},")
        lines.append("    ],")
    lines.append("];")
    lines.append("")
    (output_dir / f"{module}.rs").write_text("\n".join(lines), encoding="utf-8", newline="\n")


def write_mod_file(output_dir: Path) -> None:
    lines = [
        "//! Generated Scripture data. Do not edit by hand.",
        "//!",
        "//! Regenerate with `python tools/generate.py`. Each submodule contains one",
        "//! book's chapters as static Rust string literals.",
        "",
        "use crate::Chapter;",
        "",
    ]
    # rustfmt sorts `mod` declarations alphabetically; emit them that way so
    # `cargo fmt --check` stays clean after regeneration. BOOKS keeps canonical order.
    for module in sorted(book[4] for book in BOOKS):
        lines.append(f"mod {module};")
    lines.extend(
        [
            "",
            f"pub(crate) static BOOKS: [&[Chapter]; {len(BOOKS)}] = [",
        ]
    )
    for _variant, _name, _abbrev, _prefix, module, _chapters, _verses in BOOKS:
        lines.append(f"    {module}::CHAPTERS,")
    lines.extend(["];", ""])
    (output_dir / "mod.rs").write_text("\n".join(lines), encoding="utf-8", newline="\n")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, default=DEFAULT_ARCHIVE)
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT)
    args = parser.parse_args()

    parsed = read_canonical_books(args.archive)
    text_sha256, total_chars = digest_text(parsed)
    total_chapters = sum(len(parsed[variant]) for variant, *_ in BOOKS)
    total_verses = sum(len(chapter) for variant, *_ in BOOKS for chapter in parsed[variant])

    print(f"books:    {len(parsed)}")
    print(f"chapters: {total_chapters}")
    print(f"verses:   {total_verses}")
    print(f"chars:    {total_chars}")
    print(f"text SHA: {text_sha256}")
    print(f"expected: {EXPECTED_TEXT_SHA256}")
    if text_sha256 != EXPECTED_TEXT_SHA256:
        raise SourceError("parsed text digest does not match EXPECTED_TEXT_SHA256")

    output_dir: Path = args.output
    output_dir.mkdir(parents=True, exist_ok=True)
    for stale in output_dir.glob("*.rs"):
        stale.unlink()
    for variant, _name, _abbrev, _prefix, module, _chapters, _verses in BOOKS:
        write_book_module(module, parsed[variant], output_dir)
    write_mod_file(output_dir)
    print(f"wrote {len(BOOKS)} book modules and mod.rs to {output_dir}")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except SourceError as error:
        print(f"error: {error}", file=sys.stderr)
        sys.exit(1)
