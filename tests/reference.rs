//! Tests for validated verse references.

use std::collections::HashSet;

use bible::{BookId, Reference, Testament, BOOK_COUNT, VERSE_COUNT};

#[test]
fn new_accepts_only_existing_verses() {
    let genesis = Reference::new(BookId::Genesis, 1, 1).unwrap();
    assert_eq!(genesis.book(), BookId::Genesis);
    assert_eq!(genesis.chapter(), 1);
    assert_eq!(genesis.verse(), 1);
    assert_eq!(
        genesis.text(),
        "In the beginning God created the heaven and the earth."
    );

    let last = Reference::new(BookId::Revelation, 22, 21).unwrap();
    assert_eq!(last.to_string(), "Revelation 22:21");

    assert_eq!(Reference::new(BookId::Genesis, 0, 1), None);
    assert_eq!(Reference::new(BookId::Genesis, 1, 0), None);
    assert_eq!(Reference::new(BookId::Genesis, 1, 32), None);
    assert_eq!(Reference::new(BookId::Genesis, 51, 1), None);
    assert_eq!(Reference::new(BookId::Psalms, 151, 1), None);
    assert_eq!(Reference::new(BookId::Psalms, 119, 177), None);
    assert_eq!(Reference::new(BookId::John, 3, 37), None);
}

#[test]
fn every_verse_has_a_valid_reference() {
    let mut count = 0usize;

    for id in BookId::ALL {
        let book = id.book();
        for chapter_index in 0..book.chapter_count() {
            let chapter_number = u8::try_from(chapter_index + 1).unwrap();
            let chapter = book.chapter(chapter_number).unwrap();

            for (verse_index, &verse_text) in chapter.iter().enumerate() {
                let verse_number = u8::try_from(verse_index + 1).unwrap();
                let reference = Reference::new(id, chapter_number, verse_number).unwrap();
                assert_eq!(reference.book(), id);
                assert_eq!(reference.chapter(), chapter_number);
                assert_eq!(reference.verse(), verse_number);
                assert_eq!(reference.text(), verse_text);
                count += 1;
            }
        }
    }

    assert_eq!(count, VERSE_COUNT);
}

#[test]
fn display_uses_full_book_names_and_one_based_numbers() {
    let display = |book, chapter, verse| Reference::new(book, chapter, verse).unwrap().to_string();
    assert_eq!(display(BookId::Genesis, 1, 1), "Genesis 1:1");
    assert_eq!(display(BookId::Psalms, 119, 176), "Psalms 119:176");
    assert_eq!(display(BookId::SongOfSolomon, 2, 1), "Song of Solomon 2:1");
    assert_eq!(display(BookId::John, 3, 16), "John 3:16");
    assert_eq!(
        display(BookId::FirstCorinthians, 13, 4),
        "1 Corinthians 13:4"
    );
    assert_eq!(display(BookId::SecondJohn, 1, 13), "2 John 1:13");
    assert_eq!(display(BookId::Revelation, 22, 21), "Revelation 22:21");
}

#[test]
fn references_sort_in_canonical_bible_order() {
    let mut refs = [
        Reference::new(BookId::John, 3, 16).unwrap(),
        Reference::new(BookId::Genesis, 2, 1).unwrap(),
        Reference::new(BookId::Genesis, 1, 31).unwrap(),
        Reference::new(BookId::Malachi, 4, 6).unwrap(),
        Reference::new(BookId::Matthew, 1, 1).unwrap(),
        Reference::new(BookId::John, 3, 15).unwrap(),
        Reference::new(BookId::Revelation, 22, 21).unwrap(),
        Reference::new(BookId::Genesis, 1, 1).unwrap(),
    ];

    refs.sort();

    let rendered: Vec<String> = refs.iter().map(Reference::to_string).collect();
    assert_eq!(
        rendered,
        [
            "Genesis 1:1",
            "Genesis 1:31",
            "Genesis 2:1",
            "Malachi 4:6",
            "Matthew 1:1",
            "John 3:15",
            "John 3:16",
            "Revelation 22:21",
        ]
    );
}

#[test]
fn references_are_hashable_copy_values() {
    let a = Reference::new(BookId::John, 3, 16).unwrap();
    let b = a;
    let mut set = HashSet::new();
    set.insert(a);
    assert!(set.contains(&b));
    assert_eq!(a.cmp(&b), std::cmp::Ordering::Equal);

    let malachi = Reference::new(BookId::Malachi, 4, 6).unwrap();
    let matthew = Reference::new(BookId::Matthew, 1, 1).unwrap();
    assert_eq!(malachi.book().testament(), Testament::Old);
    assert_eq!(matthew.book().testament(), Testament::New);
    assert!(malachi < matthew);
    assert_eq!(BookId::ALL.len(), BOOK_COUNT);
}
