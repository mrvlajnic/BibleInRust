//! Integration tests for word concordance counts, filters, highlights, and
//! input validation.

use bible::{
    concordance, concordance_with, BookId, Concordance, ConcordanceError, ConcordanceOptions,
    Reference, Testament,
};

fn assert_consistent(concordance: &Concordance, case_insensitive_word: bool) {
    let mut counted = 0usize;

    for entry in concordance.entries() {
        assert_eq!(entry.reference().text(), entry.text());
        assert_eq!(entry.occurrences(), entry.highlights().len());
        assert!(entry.occurrences() > 0);
        counted += entry.occurrences();

        let mut previous_end = 0usize;
        for highlight in entry.highlights() {
            assert!(!highlight.is_empty());
            assert_eq!(highlight.len(), highlight.end() - highlight.start());
            assert!(highlight.start() >= previous_end);
            previous_end = highlight.end();

            let matched = highlight.get(entry.text()).expect("valid char boundary");
            if case_insensitive_word {
                assert_eq!(matched.replace('’', "'").to_lowercase(), concordance.word());
            } else {
                assert_eq!(matched.replace('’', "'"), concordance.word());
            }
        }
    }

    assert_eq!(counted, concordance.total_occurrences());
    assert_eq!(concordance.entries().len(), concordance.verse_count());
    assert_eq!(
        concordance.total_occurrences() >= concordance.verse_count(),
        !concordance.is_empty()
    );
}

#[test]
fn love_has_expected_counts_and_entries() {
    let result = concordance("love").unwrap();
    assert_eq!(result.word(), "love");
    assert_eq!(result.total_occurrences(), 310);
    assert_eq!(result.verse_count(), 280);
    assert_eq!(result.entries().len(), 280);
    assert!(!result.is_empty());
    assert_eq!(result.entries()[0].reference().to_string(), "Genesis 27:4");
    assert_eq!(
        result.entries().last().unwrap().reference().to_string(),
        "Revelation 3:19"
    );
    assert_consistent(&result, true);

    let luke = result
        .entries()
        .iter()
        .find(|entry| entry.reference() == Reference::new(BookId::Luke, 6, 32).unwrap())
        .expect("Luke 6:32 contains love four times");
    assert_eq!(luke.occurrences(), 4);
    assert_eq!(
        luke.text(),
        "For if ye love them which love you, what thank have ye? for sinners also love those that love them."
    );
    assert_eq!(
        luke.highlights()
            .iter()
            .map(|highlight| highlight.get(luke.text()).unwrap())
            .collect::<Vec<_>>(),
        ["love", "love", "love", "love"]
    );
}

#[test]
fn the_has_expected_counts_and_byte_spans() {
    let result = concordance("the").unwrap();
    assert_eq!(result.word(), "the");
    assert_eq!(result.total_occurrences(), 63_919);
    assert_eq!(result.verse_count(), 24_091);
    assert_eq!(
        result.entries().last().unwrap().reference().to_string(),
        "Revelation 22:21"
    );
    assert_consistent(&result, true);

    let genesis = &result.entries()[0];
    assert_eq!(genesis.reference().to_string(), "Genesis 1:1");
    assert_eq!(genesis.occurrences(), 3);
    let spans: Vec<(usize, usize)> = genesis
        .highlights()
        .iter()
        .map(|highlight| (highlight.start(), highlight.end()))
        .collect();
    assert_eq!(spans, [(3, 6), (29, 32), (44, 47)]);
    assert_eq!(
        genesis
            .highlights()
            .iter()
            .map(|highlight| highlight.get(genesis.text()).unwrap())
            .collect::<Vec<_>>(),
        ["the", "the", "the"]
    );

    // The verse with the most occurrences of "the" has 18.
    let max = result
        .entries()
        .iter()
        .max_by_key(|entry| entry.occurrences())
        .unwrap();
    assert_eq!(max.reference().to_string(), "Ezekiel 48:21");
    assert_eq!(max.occurrences(), 18);
}

#[test]
fn case_sensitive_concordance_distinguishes_lord_variants() {
    let sensitive = ConcordanceOptions::new().case_sensitive(true);

    let upper = concordance_with("LORD", &sensitive).unwrap();
    assert_eq!(upper.word(), "LORD");
    assert_eq!(upper.total_occurrences(), 6_456);
    assert_eq!(upper.verse_count(), 5_486);
    assert_eq!(upper.entries()[0].reference().to_string(), "Genesis 2:4");
    assert_eq!(
        upper.entries().last().unwrap().reference().to_string(),
        "Revelation 19:16"
    );
    assert_consistent(&upper, false);
    for entry in upper.entries() {
        for highlight in entry.highlights() {
            assert_eq!(highlight.get(entry.text()), Some("LORD"));
        }
    }

    let title = concordance_with("Lord", &sensitive).unwrap();
    assert_eq!(title.word(), "Lord");
    assert_eq!(title.total_occurrences(), 1_140);
    assert_eq!(title.verse_count(), 1_077);
    assert_eq!(title.entries()[0].reference().to_string(), "Genesis 15:2");
    assert_eq!(
        title.entries().last().unwrap().reference().to_string(),
        "Revelation 22:21"
    );
    assert_consistent(&title, false);

    let insensitive = concordance("LORD").unwrap();
    assert_eq!(insensitive.word(), "lord");
    assert_eq!(insensitive.total_occurrences(), 7_830);
    assert_eq!(insensitive.verse_count(), 6_667);
    assert_eq!(
        insensitive.entries()[0].reference().to_string(),
        "Genesis 2:4"
    );
    assert_eq!(
        insensitive
            .entries()
            .last()
            .unwrap()
            .reference()
            .to_string(),
        "Revelation 22:21"
    );
    assert_eq!(
        insensitive,
        concordance_with("lord", &ConcordanceOptions::new()).unwrap()
    );
    assert_consistent(&insensitive, true);
}

#[test]
fn apostrophe_words_are_validated_and_counted() {
    let lower = concordance("lord's").unwrap();
    assert_eq!(lower.word(), "lord's");
    assert_eq!(lower.total_occurrences(), 134);
    assert_eq!(lower.verse_count(), 131);
    assert_eq!(lower.entries()[0].reference().to_string(), "Genesis 40:7");
    assert_eq!(
        lower.entries().last().unwrap().reference().to_string(),
        "Revelation 1:10"
    );
    assert_eq!(
        lower.entries()[0].highlights()[0].get(lower.entries()[0].text()),
        Some("lord’s")
    );
    assert_eq!(concordance("lord’s").unwrap(), lower);
    assert_eq!(concordance("  lord's  ").unwrap(), lower);
    assert_consistent(&lower, true);

    let sensitive = ConcordanceOptions::new().case_sensitive(true);

    let upper = concordance_with("LORD's", &sensitive).unwrap();
    assert_eq!(upper.word(), "LORD's");
    assert_eq!(upper.total_occurrences(), 108);
    assert_eq!(upper.verse_count(), 105);
    assert_eq!(upper.entries()[0].reference().to_string(), "Exodus 9:29");
    assert_eq!(
        upper.entries().last().unwrap().reference().to_string(),
        "Zechariah 14:20"
    );
    assert_eq!(concordance_with("LORD’s", &sensitive).unwrap(), upper);
    assert_consistent(&upper, false);

    let title = concordance_with("Lord's", &sensitive).unwrap();
    assert_eq!(title.word(), "Lord's");
    assert_eq!(title.total_occurrences(), 15);
    assert_eq!(title.verse_count(), 15);
    assert_eq!(title.entries()[0].reference().to_string(), "Daniel 9:17");
    assert_consistent(&title, false);
}

#[test]
fn concordance_filters_by_book_and_testament() {
    let all = concordance("love").unwrap();

    let old =
        concordance_with("love", &ConcordanceOptions::new().testament(Testament::Old)).unwrap();
    let new =
        concordance_with("love", &ConcordanceOptions::new().testament(Testament::New)).unwrap();
    assert_eq!(old.total_occurrences(), 131);
    assert_eq!(old.verse_count(), 124);
    assert_eq!(old.entries()[0].reference().to_string(), "Genesis 27:4");
    assert_eq!(
        old.entries().last().unwrap().reference().to_string(),
        "Zechariah 8:19"
    );
    assert_eq!(new.total_occurrences(), 179);
    assert_eq!(new.verse_count(), 156);
    assert_eq!(new.entries()[0].reference().to_string(), "Matthew 5:43");
    assert_eq!(
        new.entries().last().unwrap().reference().to_string(),
        "Revelation 3:19"
    );
    assert_eq!(
        old.total_occurrences() + new.total_occurrences(),
        all.total_occurrences()
    );
    assert_eq!(old.verse_count() + new.verse_count(), all.verse_count());
    assert_consistent(&old, true);
    assert_consistent(&new, true);

    let john = concordance_with("love", &ConcordanceOptions::new().book(BookId::John)).unwrap();
    assert_eq!(john.total_occurrences(), 22);
    assert_eq!(john.verse_count(), 19);
    assert_eq!(john.entries()[0].reference().to_string(), "John 5:42");
    assert_eq!(
        john.entries().last().unwrap().reference().to_string(),
        "John 21:17"
    );

    let john_and_psalms = concordance_with(
        "love",
        &ConcordanceOptions::new().books([BookId::John, BookId::Psalms]),
    )
    .unwrap();
    assert_eq!(john_and_psalms.total_occurrences(), 45);
    assert_eq!(john_and_psalms.verse_count(), 42);
    assert_eq!(
        john_and_psalms.entries()[0].reference().to_string(),
        "Psalms 4:2"
    );
    assert_eq!(
        john_and_psalms
            .entries()
            .last()
            .unwrap()
            .reference()
            .to_string(),
        "John 21:17"
    );

    let john_old = concordance_with(
        "love",
        &ConcordanceOptions::new()
            .book(BookId::John)
            .testament(Testament::Old),
    )
    .unwrap();
    assert!(john_old.is_empty());
    assert_eq!(john_old.total_occurrences(), 0);
    assert_eq!(john_old.verse_count(), 0);
    assert_eq!(john_old.word(), "love");

    let sensitive = ConcordanceOptions::new().case_sensitive(true);
    let old_lord = concordance_with("LORD", &sensitive.clone().testament(Testament::Old)).unwrap();
    let new_lord = concordance_with("LORD", &sensitive.testament(Testament::New)).unwrap();
    assert_eq!(old_lord.total_occurrences(), 6_451);
    assert_eq!(old_lord.verse_count(), 5_481);
    assert_eq!(old_lord.entries()[0].reference().to_string(), "Genesis 2:4");
    assert_eq!(
        old_lord.entries().last().unwrap().reference().to_string(),
        "Malachi 4:5"
    );
    assert_eq!(new_lord.total_occurrences(), 5);
    assert_eq!(new_lord.verse_count(), 5);
    assert_eq!(
        new_lord.entries()[0].reference().to_string(),
        "Matthew 22:44"
    );
    assert_eq!(
        new_lord.entries().last().unwrap().reference().to_string(),
        "Revelation 19:16"
    );

    let old_the =
        concordance_with("the", &ConcordanceOptions::new().testament(Testament::Old)).unwrap();
    let new_the =
        concordance_with("the", &ConcordanceOptions::new().testament(Testament::New)).unwrap();
    assert_eq!(old_the.total_occurrences(), 52_945);
    assert_eq!(old_the.verse_count(), 18_633);
    assert_eq!(new_the.total_occurrences(), 10_974);
    assert_eq!(new_the.verse_count(), 5_458);

    // Builders deduplicate and replace book filters like SearchOptions.
    let options = ConcordanceOptions::new()
        .book(BookId::John)
        .book(BookId::John)
        .book(BookId::Psalms);
    assert_eq!(options.books, [BookId::John, BookId::Psalms]);
    assert_eq!(options.testament, None);
    assert!(!options.case_sensitive);
    let replaced = options.books([BookId::John, BookId::John]);
    assert_eq!(replaced.books, [BookId::John]);
}

#[test]
fn invalid_words_are_rejected() {
    let empty_cases = ["", "   \t\n"];
    for word in empty_cases {
        let error = concordance(word).unwrap_err();
        assert_eq!(error, ConcordanceError::Empty, "{word:?}");
        assert_eq!(error.to_string(), "concordance word must not be empty");
    }

    let invalid_cases = [
        "love*",
        "lov*",
        "*love",
        "love, hope",
        "\"in the beginning\"",
        "in the beginning",
        "love,",
        "love.",
        "'love'",
        "love-hope",
        "love AND hope",
        "(love)",
    ];
    for word in invalid_cases {
        let error = concordance(word).unwrap_err();
        assert_eq!(
            error,
            ConcordanceError::InvalidWord {
                word: word.to_string()
            },
            "{word:?}"
        );
        assert_eq!(error.to_string(), format!("`{word}` is not a single word"));
    }
}

#[test]
fn missing_words_return_an_empty_concordance() {
    let empty = concordance("zzzznotinthetext").unwrap();
    assert_eq!(empty.word(), "zzzznotinthetext");
    assert_eq!(empty.total_occurrences(), 0);
    assert_eq!(empty.verse_count(), 0);
    assert!(empty.is_empty());
    assert!(empty.entries().is_empty());
    assert_eq!((&empty).into_iter().count(), 0);
    assert!(empty.into_entries().is_empty());

    // Digits are valid word tokens, even if they do not occur in the KJV text.
    let digits = concordance("12345").unwrap();
    assert_eq!(digits.word(), "12345");
    assert!(digits.is_empty());
}

#[test]
fn word_forms_are_distinct_and_collections_iterate() {
    // A concordance is exact-word: "love" does not count "loved" or "loveth".
    let love = concordance("love").unwrap();
    let begat = concordance("begat").unwrap();
    assert_eq!(begat.word(), "begat");
    assert_eq!(begat.total_occurrences(), 225);
    assert_eq!(begat.verse_count(), 139);
    assert_eq!(begat.entries()[0].reference().to_string(), "Genesis 4:18");
    assert_eq!(begat.entries()[0].occurrences(), 3);
    assert_eq!(
        begat.entries().last().unwrap().reference().to_string(),
        "1 John 5:1"
    );
    for entry in begat.entries() {
        for highlight in entry.highlights() {
            assert!(highlight
                .get(entry.text())
                .unwrap()
                .eq_ignore_ascii_case("begat"));
        }
    }
    assert_consistent(&begat, true);

    let charity = concordance("charity").unwrap();
    assert_eq!(charity.total_occurrences(), 28);
    assert_eq!(charity.verse_count(), 24);
    assert_eq!(
        charity.entries()[0].reference().to_string(),
        "1 Corinthians 8:1"
    );
    assert_eq!(
        charity.entries().last().unwrap().reference().to_string(),
        "Revelation 2:19"
    );
    assert_eq!(love.total_occurrences(), 310);
    assert_ne!(love, charity);

    let by_ref: Vec<_> = (&charity).into_iter().cloned().collect();
    assert_eq!(by_ref.len(), 24);
    assert_eq!(by_ref, charity.entries());
    let owned: Vec<_> = charity.clone().into_iter().collect();
    assert_eq!(owned, by_ref);
    assert_eq!(charity.into_entries(), by_ref);
}

#[test]
fn public_error_types_implement_std_error() {
    fn assert_error<E: std::error::Error + Send + Sync + 'static>() {}

    assert_error::<ConcordanceError>();
    assert_error::<bible::QueryError>();
}
