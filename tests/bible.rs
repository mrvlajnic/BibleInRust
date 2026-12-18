//! Integration tests for the complete KJV text and public API.

use bible::{
    book, books, chapter, verse, BookId, Testament, BIBLE, BOOK_COUNT, CHAPTER_COUNT, VERSE_COUNT,
};

/// (id, name, abbreviation, chapters, verses) for all 66 books.
const EXPECTED_BOOKS: [(BookId, &str, &str, usize, usize); 66] = [
    (BookId::Genesis, "Genesis", "Gen", 50, 1533),
    (BookId::Exodus, "Exodus", "Exod", 40, 1213),
    (BookId::Leviticus, "Leviticus", "Lev", 27, 859),
    (BookId::Numbers, "Numbers", "Num", 36, 1288),
    (BookId::Deuteronomy, "Deuteronomy", "Deut", 34, 959),
    (BookId::Joshua, "Joshua", "Josh", 24, 658),
    (BookId::Judges, "Judges", "Judg", 21, 618),
    (BookId::Ruth, "Ruth", "Ruth", 4, 85),
    (BookId::FirstSamuel, "1 Samuel", "1 Sam", 31, 810),
    (BookId::SecondSamuel, "2 Samuel", "2 Sam", 24, 695),
    (BookId::FirstKings, "1 Kings", "1 Kgs", 22, 816),
    (BookId::SecondKings, "2 Kings", "2 Kgs", 25, 719),
    (BookId::FirstChronicles, "1 Chronicles", "1 Chr", 29, 942),
    (BookId::SecondChronicles, "2 Chronicles", "2 Chr", 36, 822),
    (BookId::Ezra, "Ezra", "Ezra", 10, 280),
    (BookId::Nehemiah, "Nehemiah", "Neh", 13, 406),
    (BookId::Esther, "Esther", "Esth", 10, 167),
    (BookId::Job, "Job", "Job", 42, 1070),
    (BookId::Psalms, "Psalms", "Ps", 150, 2461),
    (BookId::Proverbs, "Proverbs", "Prov", 31, 915),
    (BookId::Ecclesiastes, "Ecclesiastes", "Eccl", 12, 222),
    (BookId::SongOfSolomon, "Song of Solomon", "Song", 8, 117),
    (BookId::Isaiah, "Isaiah", "Isa", 66, 1292),
    (BookId::Jeremiah, "Jeremiah", "Jer", 52, 1364),
    (BookId::Lamentations, "Lamentations", "Lam", 5, 154),
    (BookId::Ezekiel, "Ezekiel", "Ezek", 48, 1273),
    (BookId::Daniel, "Daniel", "Dan", 12, 357),
    (BookId::Hosea, "Hosea", "Hos", 14, 197),
    (BookId::Joel, "Joel", "Joel", 3, 73),
    (BookId::Amos, "Amos", "Amos", 9, 146),
    (BookId::Obadiah, "Obadiah", "Obad", 1, 21),
    (BookId::Jonah, "Jonah", "Jonah", 4, 48),
    (BookId::Micah, "Micah", "Mic", 7, 105),
    (BookId::Nahum, "Nahum", "Nah", 3, 47),
    (BookId::Habakkuk, "Habakkuk", "Hab", 3, 56),
    (BookId::Zephaniah, "Zephaniah", "Zeph", 3, 53),
    (BookId::Haggai, "Haggai", "Hag", 2, 38),
    (BookId::Zechariah, "Zechariah", "Zech", 14, 211),
    (BookId::Malachi, "Malachi", "Mal", 4, 55),
    (BookId::Matthew, "Matthew", "Matt", 28, 1071),
    (BookId::Mark, "Mark", "Mark", 16, 678),
    (BookId::Luke, "Luke", "Luke", 24, 1151),
    (BookId::John, "John", "John", 21, 879),
    (BookId::Acts, "Acts", "Acts", 28, 1007),
    (BookId::Romans, "Romans", "Rom", 16, 433),
    (BookId::FirstCorinthians, "1 Corinthians", "1 Cor", 16, 437),
    (BookId::SecondCorinthians, "2 Corinthians", "2 Cor", 13, 257),
    (BookId::Galatians, "Galatians", "Gal", 6, 149),
    (BookId::Ephesians, "Ephesians", "Eph", 6, 155),
    (BookId::Philippians, "Philippians", "Phil", 4, 104),
    (BookId::Colossians, "Colossians", "Col", 4, 95),
    (
        BookId::FirstThessalonians,
        "1 Thessalonians",
        "1 Thess",
        5,
        89,
    ),
    (
        BookId::SecondThessalonians,
        "2 Thessalonians",
        "2 Thess",
        3,
        47,
    ),
    (BookId::FirstTimothy, "1 Timothy", "1 Tim", 6, 113),
    (BookId::SecondTimothy, "2 Timothy", "2 Tim", 4, 83),
    (BookId::Titus, "Titus", "Titus", 3, 46),
    (BookId::Philemon, "Philemon", "Phlm", 1, 25),
    (BookId::Hebrews, "Hebrews", "Heb", 13, 303),
    (BookId::James, "James", "Jas", 5, 108),
    (BookId::FirstPeter, "1 Peter", "1 Pet", 5, 105),
    (BookId::SecondPeter, "2 Peter", "2 Pet", 3, 61),
    (BookId::FirstJohn, "1 John", "1 John", 5, 105),
    (BookId::SecondJohn, "2 John", "2 John", 1, 13),
    (BookId::ThirdJohn, "3 John", "3 John", 1, 14),
    (BookId::Jude, "Jude", "Jude", 1, 25),
    (BookId::Revelation, "Revelation", "Rev", 22, 404),
];

#[test]
fn books_match_canonical_metadata_and_counts() {
    assert_eq!(BOOK_COUNT, 66);
    assert_eq!(BookId::ALL.len(), BOOK_COUNT);
    assert_eq!(EXPECTED_BOOKS.len(), BOOK_COUNT);

    let mut total_chapters = 0;
    let mut total_verses = 0;

    for (index, &(id, name, abbreviation, expected_chapters, expected_verses)) in
        EXPECTED_BOOKS.iter().enumerate()
    {
        assert_eq!(id as usize, index, "canonical index of {name}");
        assert_eq!(id.index(), index);
        assert_eq!(BookId::ALL[index], id);

        let record = book(id);
        assert_eq!(record.id(), id);
        assert_eq!(record.name(), name);
        assert_eq!(id.name(), name);
        assert_eq!(record.abbreviation(), abbreviation);
        assert_eq!(id.abbreviation(), abbreviation);
        assert_eq!(id.to_string(), name);

        let expected_testament = if index < 39 {
            Testament::Old
        } else {
            Testament::New
        };
        assert_eq!(id.testament(), expected_testament);
        assert_eq!(record.testament(), expected_testament);

        assert_eq!(BIBLE[index].id(), id, "BIBLE ordering for {name}");
        assert_eq!(books()[index].id(), id);
        assert_eq!(record.chapter_count(), expected_chapters, "{name}");
        assert_eq!(record.chapters().len(), expected_chapters, "{name}");
        assert_eq!(record.verse_count(), expected_verses, "{name}");

        let single_chapter = id.chapter(1).expect("every book has chapter 1");
        assert_eq!(record.chapter(1), Some(single_chapter));

        let mut counted_verses = 0;
        for (chapter_index, chapter_text) in record.chapters().iter().enumerate() {
            let chapter_number = u8::try_from(chapter_index + 1).unwrap();
            assert!(
                !chapter_text.is_empty(),
                "{name} {chapter_number} must not be empty"
            );
            assert_eq!(id.chapter(chapter_number), Some(*chapter_text));
            assert_eq!(chapter(id, chapter_number), Some(*chapter_text));
            counted_verses += chapter_text.len();

            for (verse_index, &verse_text) in chapter_text.iter().enumerate() {
                let verse_number = u8::try_from(verse_index + 1).unwrap();
                assert_eq!(record.verse(chapter_number, verse_number), Some(verse_text));
                assert_eq!(id.verse(chapter_number, verse_number), Some(verse_text));
                assert_eq!(
                    verse(id, chapter_number, verse_number),
                    Some(verse_text),
                    "{name} {chapter_number}:{verse_number}"
                );
            }
        }

        assert_eq!(counted_verses, expected_verses, "{name}");
        assert_eq!(record.verses().count(), expected_verses, "{name}");
        assert_eq!(
            record.verses().next(),
            Some(record.chapters()[0][0]),
            "first verse of {name}"
        );
        assert_eq!(
            record.verses().last(),
            record.chapters().last().and_then(|c| c.last()).copied(),
            "last verse of {name}"
        );

        total_chapters += expected_chapters;
        total_verses += expected_verses;
    }

    assert_eq!(total_chapters, CHAPTER_COUNT);
    assert_eq!(total_verses, VERSE_COUNT);
    assert_eq!(CHAPTER_COUNT, 1_189);
    assert_eq!(VERSE_COUNT, 31_102);
}

#[test]
fn canonical_order_and_testament_boundaries() {
    assert_eq!(BookId::ALL.first(), Some(&BookId::Genesis));
    assert_eq!(BookId::ALL.last(), Some(&BookId::Revelation));
    assert!(BookId::ALL.windows(2).all(|pair| pair[0] < pair[1]));

    assert_eq!(BookId::Genesis.index(), 0);
    assert_eq!(BookId::Malachi.index(), 38);
    assert_eq!(BookId::Matthew.index(), 39);
    assert_eq!(BookId::John.index(), 42);
    assert_eq!(BookId::Revelation.index(), 65);

    assert_eq!(BookId::Genesis.testament(), Testament::Old);
    assert_eq!(BookId::Malachi.testament(), Testament::Old);
    assert_eq!(BookId::Matthew.testament(), Testament::New);
    assert_eq!(BookId::Revelation.testament(), Testament::New);

    assert_eq!(
        BookId::ALL
            .iter()
            .filter(|id| id.testament() == Testament::Old)
            .count(),
        39
    );
    assert_eq!(
        BookId::ALL
            .iter()
            .filter(|id| id.testament() == Testament::New)
            .count(),
        27
    );

    assert_eq!(Testament::Old.name(), "Old Testament");
    assert_eq!(Testament::New.name(), "New Testament");
    assert_eq!(Testament::Old.to_string(), "Old Testament");
    assert_eq!(Testament::New.to_string(), "New Testament");
}

#[test]
fn known_verses_are_exact() {
    let expected: &[(BookId, u8, u8, &str)] = &[
        (
            BookId::Genesis,
            1,
            1,
            "In the beginning God created the heaven and the earth.",
        ),
        (
            BookId::Genesis,
            1,
            2,
            "And the earth was without form, and void; and darkness was upon the face of the deep. And the Spirit of God moved upon the face of the waters.",
        ),
        (
            BookId::Genesis,
            6,
            5,
            "And GOD saw that the wickedness of man was great in the earth, and that every imagination of the thoughts of his heart was only evil continually.",
        ),
        (
            BookId::Exodus,
            32,
            32,
            "Yet now, if thou wilt forgive their sin—; and if not, blot me, I pray thee, out of thy book which thou hast written.",
        ),
        (
            BookId::Psalms,
            23,
            1,
            "The LORD is my shepherd; I shall not want.",
        ),
        (
            BookId::Psalms,
            117,
            2,
            "For his merciful kindness is great toward us: and the truth of the LORD endureth for ever. Praise ye the LORD.",
        ),
        (
            BookId::Psalms,
            119,
            176,
            "I have gone astray like a lost sheep; seek thy servant; for I do not forget thy commandments.",
        ),
        (
            BookId::Proverbs,
            3,
            5,
            "Trust in the LORD with all thine heart; and lean not unto thine own understanding.",
        ),
        (
            BookId::Isaiah,
            7,
            14,
            "Therefore the Lord himself shall give you a sign; Behold, a virgin shall conceive, and bear a son, and shall call his name Immanuel.",
        ),
        (
            BookId::Matthew,
            5,
            3,
            "Blessed are the poor in spirit: for theirs is the kingdom of heaven.",
        ),
        (
            BookId::John,
            3,
            16,
            "For God so loved the world, that he gave his only begotten Son, that whosoever believeth in him should not perish, but have everlasting life.",
        ),
        (
            BookId::John,
            3,
            17,
            "For God sent not his Son into the world to condemn the world; but that the world through him might be saved.",
        ),
        (BookId::John, 11, 35, "Jesus wept."),
        (
            BookId::FirstJohn,
            2,
            23,
            "Whosoever denieth the Son, the same hath not the Father: [but] he that acknowledgeth the Son hath the Father also.",
        ),
        (
            BookId::Revelation,
            22,
            21,
            "The grace of our Lord Jesus Christ be with you all. Amen.",
        ),
    ];

    for &(id, chapter_number, verse_number, text) in expected {
        assert_eq!(
            verse(id, chapter_number, verse_number),
            Some(text),
            "{id} {chapter_number}:{verse_number}"
        );
        assert_eq!(
            id.book().verse(chapter_number, verse_number),
            Some(text),
            "{id} {chapter_number}:{verse_number}"
        );
    }

    // Shortest and longest chapters by verse count.
    assert_eq!(chapter(BookId::Psalms, 117).unwrap().len(), 2);
    assert_eq!(chapter(BookId::Psalms, 119).unwrap().len(), 176);

    // Single-chapter books.
    for (id, expected_verses) in [
        (BookId::Obadiah, 21),
        (BookId::Philemon, 25),
        (BookId::SecondJohn, 13),
        (BookId::ThirdJohn, 14),
        (BookId::Jude, 25),
    ] {
        assert_eq!(id.book().chapter_count(), 1, "{id}");
        assert_eq!(id.book().chapter(1).unwrap().len(), expected_verses, "{id}");
        assert_eq!(id.chapter(2), None, "{id}");
    }
}

#[test]
fn lookup_rejects_zero_and_out_of_range_numbers() {
    assert_eq!(chapter(BookId::Genesis, 0), None);
    assert_eq!(chapter(BookId::Genesis, 51), None);
    assert_eq!(BookId::Genesis.chapter(0), None);
    assert_eq!(BookId::Genesis.chapter(51), None);

    assert_eq!(verse(BookId::Genesis, 0, 1), None);
    assert_eq!(verse(BookId::Genesis, 1, 0), None);
    assert_eq!(verse(BookId::Genesis, 1, 32), None);
    assert_eq!(verse(BookId::Genesis, 51, 1), None);
    assert_eq!(BookId::Genesis.verse(1, 32), None);

    assert_eq!(chapter(BookId::Psalms, 151), None);
    assert_eq!(verse(BookId::Psalms, 119, 177), None);
    assert_eq!(verse(BookId::Psalms, 119, 0), None);
    assert_eq!(book(BookId::Psalms).chapter(0), None);
    assert_eq!(book(BookId::Psalms).chapter(151), None);
}

fn fnv1a64_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[test]
fn text_is_clean_and_matches_integrity_fingerprint() {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut total_chars = 0usize;
    let mut total_chapters = 0usize;
    let mut total_verses = 0usize;
    let mut shortest = (usize::MAX, BookId::Genesis, 0u8, 0u8);
    let mut longest = (0usize, BookId::Genesis, 0u8, 0u8);

    for (book_index, book_id) in BookId::ALL.into_iter().enumerate() {
        let record = &BIBLE[book_index];
        let id = u8::try_from(book_index).unwrap();

        for (chapter_index, chapter_text) in record.chapters().iter().enumerate() {
            let chapter_number = u8::try_from(chapter_index + 1).unwrap();
            total_chapters += 1;

            for (verse_index, &text) in chapter_text.iter().enumerate() {
                let verse_number = u8::try_from(verse_index + 1).unwrap();
                total_verses += 1;
                total_chars += text.chars().count();

                let location = format!("{book_id} {chapter_number}:{verse_number}");
                assert!(!text.is_empty(), "{location}: empty verse");
                assert_eq!(text.trim(), text, "{location}: untrimmed text");
                assert!(!text.contains("  "), "{location}: double space");
                assert!(
                    !text.chars().any(char::is_control),
                    "{location}: control character"
                );
                for forbidden in ['\\', '|', '¶', '{', '}', '<', '>', '"', '\''] {
                    assert!(
                        !text.contains(forbidden),
                        "{location}: unexpected {forbidden:?}"
                    );
                }
                assert!(
                    !text.contains(" ,")
                        && !text.contains(" .")
                        && !text.contains(" ;")
                        && !text.contains(" :")
                        && !text.contains(" ?")
                        && !text.contains(" !")
                        && !text.contains("( "),
                    "{location}: punctuation-spacing artifact"
                );

                let length = text.chars().count();
                if length < shortest.0 {
                    shortest = (length, book_id, chapter_number, verse_number);
                }
                if length > longest.0 {
                    longest = (length, book_id, chapter_number, verse_number);
                }

                let record = format!("{id}|{chapter_number}|{verse_number}|{text}\n");
                hash = fnv1a64_update(hash, record.as_bytes());
            }
        }
    }

    assert_eq!(total_chapters, CHAPTER_COUNT);
    assert_eq!(total_verses, VERSE_COUNT);
    assert_eq!(total_chars, 4_107_435);
    assert_eq!(hash, 0x51ca_c7c6_088b_66c4);

    // Shortest verse: John 11:35, "Jesus wept." (11 characters).
    assert_eq!(shortest, (11, BookId::John, 11, 35));
    // Longest verse: Esther 8:9 (528 characters).
    assert_eq!(longest, (528, BookId::Esther, 8, 9));
}
