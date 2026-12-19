//! Integration tests for boolean search, filters, pagination, highlights,
//! query errors, and safety limits.

use bible::{
    search, BookId, QueryError, Reference, SearchOptions, SearchResults, Testament, MAX_QUERY_LEN,
    MAX_QUERY_NESTING, MAX_QUERY_TOKENS, VERSE_COUNT,
};

fn refs(query: &str, options: &SearchOptions) -> Vec<String> {
    search(query, options)
        .unwrap()
        .matches()
        .iter()
        .map(|m| m.reference().to_string())
        .collect()
}

fn assert_valid_highlights(results: &SearchResults) {
    for m in results.matches() {
        let text = m.text();
        let mut previous_end = 0usize;

        for highlight in m.highlights() {
            assert!(!highlight.is_empty(), "{m:?}");
            assert_eq!(highlight.len(), highlight.end() - highlight.start());
            assert!(highlight.start() >= previous_end, "{m:?}");
            assert!(highlight.end() <= text.len(), "{m:?}");

            let slice = highlight.get(text).expect("highlight on char boundaries");
            assert_eq!(slice.len(), highlight.len());
            previous_end = highlight.end();
        }
    }
}

#[test]
fn whole_word_search_is_case_insensitive() {
    let options = SearchOptions::new();
    let lower = search("love", &options).unwrap();
    let title = search("Love", &options).unwrap();
    let upper = search("LOVE", &options).unwrap();

    assert_eq!(lower, title);
    assert_eq!(lower, upper);
    assert_eq!(lower.total_matches(), 280);
    assert_eq!(lower.len(), 280);
    assert!(!lower.is_empty());
    assert_eq!(lower.matches()[0].reference().to_string(), "Genesis 27:4");
    assert_eq!(
        lower.matches().last().unwrap().reference().to_string(),
        "Revelation 3:19"
    );

    // "love" is a whole-word search: "loved" and "loveth" do not match.
    assert!(!refs("love", &options).contains(&"John 3:16".to_string()));
    assert_valid_highlights(&lower);

    // A trailing * is a prefix wildcard.
    let prefix = search("lov*", &options).unwrap();
    assert_eq!(prefix.total_matches(), 471);
    assert_eq!(prefix.matches()[0].reference().to_string(), "Genesis 22:2");
    assert_eq!(
        prefix.matches().last().unwrap().reference().to_string(),
        "Revelation 22:15"
    );
    assert!(refs("lov*", &options).contains(&"John 3:16".to_string()));
    assert_valid_highlights(&prefix);

    // Words are not substring searches.
    let beginning = search("beginning", &options).unwrap();
    assert_eq!(beginning.total_matches(), 104);
    assert_eq!(
        beginning.matches()[0].reference().to_string(),
        "Genesis 1:1"
    );
    assert_eq!(
        beginning.matches().last().unwrap().reference().to_string(),
        "Revelation 22:13"
    );
}

#[test]
fn phrase_search_matches_consecutive_words_and_ignores_punctuation() {
    let options = SearchOptions::new();

    let beginning = search("\"in the beginning\"", &options).unwrap();
    assert_eq!(beginning.total_matches(), 17);
    let beginning_refs = refs("\"in the beginning\"", &options);
    assert_eq!(beginning_refs[0], "Genesis 1:1");
    assert_eq!(beginning_refs.last().unwrap(), "Hebrews 1:10");
    assert!(beginning_refs.contains(&"John 1:1".to_string()));
    assert!(!beginning_refs.contains(&"Genesis 1:2".to_string()));
    assert_valid_highlights(&beginning);
    assert_eq!(
        beginning.matches()[0]
            .highlights()
            .iter()
            .filter_map(|h| h.get(beginning.matches()[0].text()))
            .collect::<Vec<_>>(),
        ["In the beginning"]
    );

    let only_begotten = search("\"only begotten\"", &options).unwrap();
    assert_eq!(only_begotten.total_matches(), 6);
    assert_eq!(
        only_begotten.matches()[0].reference().to_string(),
        "John 1:14"
    );
    assert!(refs("\"only begotten\"", &options).contains(&"John 3:16".to_string()));
    assert_eq!(
        only_begotten
            .matches()
            .last()
            .unwrap()
            .reference()
            .to_string(),
        "1 John 4:9"
    );

    // Phrase matching compares words, so the period after "wept" is ignored.
    let wept = search("\"Jesus wept\"", &options).unwrap();
    assert_eq!(wept.total_matches(), 1);
    let m = &wept.matches()[0];
    assert_eq!(m.reference().to_string(), "John 11:35");
    assert_eq!(m.text(), "Jesus wept.");
    assert_eq!(m.highlights().len(), 1);
    assert_eq!(m.highlights()[0].start(), 0);
    assert_eq!(m.highlights()[0].end(), 10);
    assert_eq!(m.highlights()[0].get(m.text()), Some("Jesus wept"));
}

#[test]
fn boolean_operators_follow_documented_precedence() {
    let options = SearchOptions::new();

    let faith_and_love = search("faith AND love", &options).unwrap();
    let expected_faith_and_love = [
        "2 Corinthians 8:7",
        "Galatians 5:6",
        "Galatians 5:22",
        "Ephesians 1:15",
        "Ephesians 3:17",
        "Ephesians 6:23",
        "Colossians 1:4",
        "1 Thessalonians 1:3",
        "1 Thessalonians 5:8",
        "1 Timothy 1:14",
        "1 Timothy 6:10",
        "1 Timothy 6:11",
        "2 Timothy 1:13",
        "Titus 3:15",
        "Philemon 1:5",
        "James 2:5",
    ];
    assert_eq!(faith_and_love.total_matches(), 16);
    assert_eq!(refs("faith AND love", &options), expected_faith_and_love);
    // Adjacent expressions imply AND.
    assert_eq!(search("faith love", &options).unwrap(), faith_and_love);
    assert_valid_highlights(&faith_and_love);

    let faith_and_works = search("faith AND works", &options).unwrap();
    assert_eq!(faith_and_works.total_matches(), 15);
    assert_eq!(
        faith_and_works.matches()[0].reference().to_string(),
        "Romans 3:27"
    );
    assert_eq!(
        faith_and_works
            .matches()
            .last()
            .unwrap()
            .reference()
            .to_string(),
        "Revelation 2:19"
    );

    let faith = search("faith", &options).unwrap();
    let hope = search("hope", &options).unwrap();
    let both = search("faith AND hope", &options).unwrap();
    let either = search("faith OR hope", &options).unwrap();
    assert_eq!(faith.total_matches(), 231);
    assert_eq!(hope.total_matches(), 121);
    assert_eq!(both.total_matches(), 8);
    assert_eq!(either.total_matches(), 344);
    assert_eq!(
        either.total_matches(),
        faith.total_matches() + hope.total_matches() - both.total_matches()
    );
    assert_eq!(
        either.matches()[0].reference().to_string(),
        "Deuteronomy 32:20"
    );
    assert_eq!(
        either.matches().last().unwrap().reference().to_string(),
        "Revelation 14:12"
    );
    assert_valid_highlights(&either);

    let charity = search("(faith OR hope) AND charity", &options).unwrap();
    assert_eq!(charity.total_matches(), 11);
    let expected_charity = [
        "1 Corinthians 13:2",
        "1 Corinthians 13:13",
        "1 Thessalonians 3:6",
        "2 Thessalonians 1:3",
        "1 Timothy 1:5",
        "1 Timothy 2:15",
        "1 Timothy 4:12",
        "2 Timothy 2:22",
        "2 Timothy 3:10",
        "Titus 2:2",
        "Revelation 2:19",
    ];
    assert_eq!(
        refs("(faith OR hope) AND charity", &options),
        expected_charity
    );

    // NOT binds tighter than AND.
    let faith_without_doubt = search("faith AND NOT doubt", &options).unwrap();
    assert_eq!(faith_without_doubt.total_matches(), 229);
    assert_eq!(
        faith_without_doubt.matches()[0].reference().to_string(),
        "Deuteronomy 32:20"
    );
    assert_eq!(
        faith_without_doubt
            .matches()
            .last()
            .unwrap()
            .reference()
            .to_string(),
        "Revelation 14:12"
    );
    // Positive highlights do not include the negated term.
    for m in faith_without_doubt.matches() {
        for highlight in m.highlights() {
            let text = highlight.get(m.text()).unwrap();
            assert!(text.eq_ignore_ascii_case("faith"), "{text}");
        }
    }

    // AND binds tighter than OR: this is faith OR (hope AND charity).
    let implicit_precedence = search("faith OR hope AND charity", &options).unwrap();
    let explicit_precedence = search("faith OR (hope AND charity)", &options).unwrap();
    assert_eq!(implicit_precedence, explicit_precedence);
    assert_ne!(implicit_precedence, charity);
}

#[test]
fn negation_and_double_negation() {
    let options = SearchOptions::new();

    let christ = search("christ", &options).unwrap();
    let not_christ = search("NOT christ", &options).unwrap();
    assert_eq!(christ.total_matches(), 522);
    assert_eq!(not_christ.total_matches(), VERSE_COUNT - 522);
    assert_eq!(not_christ.total_matches(), 30_580);
    assert_eq!(
        not_christ.matches()[0].reference().to_string(),
        "Genesis 1:1"
    );
    assert_eq!(
        not_christ.matches().last().unwrap().reference().to_string(),
        "Revelation 22:20"
    );
    // Purely negative queries cannot highlight a positive term.
    assert!(not_christ
        .matches()
        .iter()
        .all(|m| m.highlights().is_empty()));

    let not_love = search("NOT love", &options).unwrap();
    assert_eq!(not_love.total_matches(), VERSE_COUNT - 280);
    assert_eq!(not_love.total_matches(), 30_822);

    let faith = search("faith", &options).unwrap();
    let not_not_faith = search("NOT NOT faith", &options).unwrap();
    let negated_group = search("NOT (NOT faith)", &options).unwrap();
    assert_eq!(not_not_faith, faith);
    assert_eq!(negated_group, faith);
    assert_valid_highlights(&not_not_faith);

    // A negated group contributes no positive highlight atoms.
    let not_group = search("NOT (faith AND love)", &options).unwrap();
    assert_eq!(not_group.total_matches(), VERSE_COUNT - 16);
    assert!(not_group
        .matches()
        .iter()
        .all(|m| m.highlights().is_empty()));

    // A negative branch does not suppress positive terms elsewhere.
    let mixed = search("faith AND NOT doubt OR charity", &options).unwrap();
    assert_valid_highlights(&mixed);
    assert!(mixed.total_matches() > 229);
}

#[test]
fn lowercase_words_named_like_operators_are_search_terms() {
    let options = SearchOptions::new();
    let and = search("and", &options).unwrap();
    let not = search("not", &options).unwrap();

    assert_eq!(and.total_matches(), 23_867);
    assert_eq!(and.matches()[0].reference().to_string(), "Genesis 1:1");
    assert_eq!(
        and.matches().last().unwrap().reference().to_string(),
        "Revelation 22:19"
    );
    assert_eq!(not.total_matches(), 5_591);
    assert_eq!(not.matches()[0].reference().to_string(), "Genesis 2:5");
    assert_eq!(
        not.matches().last().unwrap().reference().to_string(),
        "Revelation 22:10"
    );
    assert_valid_highlights(&and);
    assert_valid_highlights(&not);
}

#[test]
fn book_and_testament_filters_restrict_results() {
    let all = SearchOptions::new();
    let old = SearchOptions::new().testament(Testament::Old);
    let new = SearchOptions::new().testament(Testament::New);
    let john = SearchOptions::new().book(BookId::John);

    assert_eq!(search("love", &old).unwrap().total_matches(), 124);
    assert_eq!(search("love", &new).unwrap().total_matches(), 156);
    assert_eq!(search("love", &john).unwrap().total_matches(), 19);
    assert_eq!(
        search("love", &old).unwrap().total_matches()
            + search("love", &new).unwrap().total_matches(),
        search("love", &all).unwrap().total_matches()
    );
    assert_eq!(
        search("love", &new).unwrap().matches()[0]
            .reference()
            .to_string(),
        "Matthew 5:43"
    );
    assert_eq!(
        search("love", &old).unwrap().matches()[0]
            .reference()
            .to_string(),
        "Genesis 27:4"
    );
    assert_eq!(
        search("love", &john).unwrap().matches()[0]
            .reference()
            .to_string(),
        "John 5:42"
    );

    // Filters intersect: John is in the New Testament, so John + Old is empty.
    let john_old = SearchOptions::new()
        .book(BookId::John)
        .testament(Testament::Old);
    let john_new = SearchOptions::new()
        .book(BookId::John)
        .testament(Testament::New);
    assert_eq!(search("love", &john_old).unwrap().total_matches(), 0);
    assert_eq!(search("love", &john_new).unwrap().total_matches(), 19);

    // Book filters combine as a union.
    let john_and_psalms = SearchOptions::new().books([BookId::John, BookId::Psalms]);
    assert_eq!(
        search("love", &john_and_psalms).unwrap().total_matches(),
        42
    );
    assert_eq!(refs("love", &john_and_psalms)[0], "Psalms 4:2");
    assert_eq!(refs("love", &john_and_psalms).last().unwrap(), "John 21:17");

    // Builders deduplicate books, and `books` replaces the existing list.
    let options = SearchOptions::new()
        .book(BookId::John)
        .book(BookId::John)
        .book(BookId::Psalms);
    assert_eq!(options.books, [BookId::John, BookId::Psalms]);
    let replaced = options.books([BookId::John, BookId::John]);
    assert_eq!(replaced.books, [BookId::John]);
    assert_eq!(replaced.testament, None);
    assert!(!replaced.case_sensitive);
    assert_eq!(replaced.limit, None);
    assert_eq!(replaced.offset, 0);
}

#[test]
fn case_sensitive_search_distinguishes_lord_variants() {
    let insensitive = SearchOptions::new();
    let sensitive = SearchOptions::new().case_sensitive(true);

    let lord_upper = search("LORD", &sensitive).unwrap();
    let lord_title = search("Lord", &sensitive).unwrap();
    let lord_any = search("lord", &insensitive).unwrap();

    assert_eq!(lord_upper.total_matches(), 5_486);
    assert_eq!(lord_title.total_matches(), 1_077);
    assert_eq!(lord_any.total_matches(), 6_667);
    assert_eq!(
        lord_upper.matches()[0].reference().to_string(),
        "Genesis 2:4"
    );
    assert_eq!(
        lord_upper.matches().last().unwrap().reference().to_string(),
        "Revelation 19:16"
    );
    assert_eq!(
        lord_title.matches()[0].reference().to_string(),
        "Genesis 15:2"
    );
    assert_eq!(
        lord_title.matches().last().unwrap().reference().to_string(),
        "Revelation 22:21"
    );
    assert_eq!(lord_any.matches()[0].reference().to_string(), "Genesis 2:4");
    assert_eq!(
        lord_any.matches().last().unwrap().reference().to_string(),
        "Revelation 22:21"
    );

    // Every case-sensitive highlight preserves the original spelling.
    for m in lord_upper.matches() {
        for highlight in m.highlights() {
            assert_eq!(highlight.get(m.text()), Some("LORD"));
        }
    }
    for m in lord_title.matches() {
        for highlight in m.highlights() {
            assert_eq!(highlight.get(m.text()), Some("Lord"));
        }
    }
    assert_valid_highlights(&lord_upper);
    assert_valid_highlights(&lord_title);
    assert_valid_highlights(&lord_any);
}

#[test]
fn apostrophe_words_match_across_curly_and_straight_apostrophes() {
    let options = SearchOptions::new();

    let curly_query = search("LORD’s", &options).unwrap();
    let straight_query = search("LORD's", &options).unwrap();
    assert_eq!(curly_query, straight_query);
    assert_eq!(curly_query.total_matches(), 131);
    assert_eq!(
        curly_query.matches()[0].reference().to_string(),
        "Genesis 40:7"
    );
    assert_eq!(
        curly_query
            .matches()
            .last()
            .unwrap()
            .reference()
            .to_string(),
        "Revelation 1:10"
    );
    let first = &curly_query.matches()[0];
    let matched = first.highlights()[0].get(first.text()).unwrap();
    assert_eq!(matched.replace('’', "'").to_lowercase(), "lord's");
    assert!(matched.contains('’'));

    let sensitive = SearchOptions::new().case_sensitive(true);
    let upper = search("LORD's", &sensitive).unwrap();
    let upper_curly = search("LORD’s", &sensitive).unwrap();
    assert_eq!(upper, upper_curly);
    assert_eq!(upper.total_matches(), 105);
    assert_eq!(upper.matches()[0].reference().to_string(), "Exodus 9:29");
    assert_eq!(
        upper.matches().last().unwrap().reference().to_string(),
        "Zechariah 14:20"
    );
    for m in upper.matches() {
        for highlight in m.highlights() {
            let slice = highlight.get(m.text()).unwrap();
            assert_eq!(slice.replace('’', "'"), "LORD's");
        }
    }
}

#[test]
fn pagination_preserves_total_and_canonical_order() {
    let all = refs("faith AND love", &SearchOptions::new());
    assert_eq!(all.len(), 16);

    let page = search("faith AND love", &SearchOptions::new().offset(3).limit(4)).unwrap();
    assert_eq!(page.total_matches(), 16);
    assert_eq!(page.len(), 4);
    assert_eq!(
        page.matches()
            .iter()
            .map(|m| m.reference().to_string())
            .collect::<Vec<_>>(),
        all[3..7]
    );
    assert_valid_highlights(&page);

    let zero_limit = search("faith AND love", &SearchOptions::new().limit(0)).unwrap();
    assert_eq!(zero_limit.total_matches(), 16);
    assert!(zero_limit.is_empty());
    assert_eq!(zero_limit.len(), 0);

    let tail = search("faith AND love", &SearchOptions::new().offset(1)).unwrap();
    assert_eq!(tail.total_matches(), 16);
    assert_eq!(tail.len(), 15);
    assert_eq!(tail.matches()[0].reference().to_string(), all[1]);

    let past_end = search("faith AND love", &SearchOptions::new().offset(20).limit(5)).unwrap();
    assert_eq!(past_end.total_matches(), 16);
    assert!(past_end.is_empty());

    let huge_offset = search("faith AND love", &SearchOptions::new().offset(usize::MAX)).unwrap();
    assert_eq!(huge_offset.total_matches(), 16);
    assert!(huge_offset.is_empty());
}

#[test]
fn highlights_cover_positive_terms_and_merge_overlaps() {
    let results = search(
        "lov* AND world",
        &SearchOptions::new().book(BookId::John).limit(3),
    )
    .unwrap();

    assert_eq!(results.total_matches(), 8);
    assert_eq!(
        results
            .matches()
            .iter()
            .map(|m| m.reference().to_string())
            .collect::<Vec<_>>(),
        ["John 3:16", "John 3:19", "John 12:25"]
    );
    let m = &results.matches()[0];
    assert_eq!(m.reference(), Reference::new(BookId::John, 3, 16).unwrap());
    assert_eq!(m.text(), BookId::John.verse(3, 16).unwrap());
    assert_eq!(m.highlights().len(), 2);

    let loved = m.highlights()[0];
    assert_eq!((loved.start(), loved.end(), loved.len()), (11, 16, 5));
    assert!(!loved.is_empty());
    assert_eq!(loved.get(m.text()), Some("loved"));
    let world = m.highlights()[1];
    assert_eq!((world.start(), world.end()), (21, 26));
    assert_eq!(world.get(m.text()), Some("world"));
    assert_valid_highlights(&results);

    // Overlapping atoms (phrase, prefix, and exact word) merge into two spans.
    let overlap = search(
        "lov* AND loved AND \"only begotten\" AND beg*",
        &SearchOptions::new().book(BookId::John),
    )
    .unwrap();
    let m = &overlap.matches()[0];
    assert_eq!(m.reference().to_string(), "John 3:16");
    assert_eq!(
        m.highlights()
            .iter()
            .map(|h| h.get(m.text()).unwrap())
            .collect::<Vec<_>>(),
        ["loved", "only begotten"]
    );
    assert_eq!(
        (m.highlights()[0].start(), m.highlights()[0].end()),
        (11, 16)
    );
    assert_eq!(
        (m.highlights()[1].start(), m.highlights()[1].end()),
        (45, 58)
    );
    assert_eq!(m.highlights()[1].len(), 13);
}

#[test]
fn collection_helpers_and_iterators_work() {
    let results = search("faith AND love", &SearchOptions::new().offset(0).limit(3)).unwrap();

    let by_ref: Vec<_> = (&results).into_iter().cloned().collect();
    assert_eq!(by_ref.len(), 3);
    assert_eq!(by_ref, results.matches());

    let owned: Vec<_> = results.clone().into_iter().collect();
    assert_eq!(owned, by_ref);
    assert_eq!(results.clone().into_matches(), by_ref);

    let empty = search("zzzznotinthetext", &SearchOptions::new()).unwrap();
    assert!(empty.is_empty());
    assert_eq!(empty.total_matches(), 0);
    assert_eq!(empty.len(), 0);
    assert_eq!(empty.matches(), &[]);
    assert_eq!((&empty).into_iter().count(), 0);
}

#[test]
fn query_syntax_errors_are_reported_with_positions() {
    let cases: Vec<(&str, QueryError)> = vec![
        ("", QueryError::Empty),
        ("   \t\n", QueryError::Empty),
        ("\"unterminated", QueryError::UnclosedPhrase { position: 0 }),
        (
            "faith \"unterminated",
            QueryError::UnclosedPhrase { position: 6 },
        ),
        ("\"\"", QueryError::EmptyPhrase { position: 0 }),
        ("\"   \"", QueryError::EmptyPhrase { position: 0 }),
        ("faith \"\"", QueryError::EmptyPhrase { position: 6 }),
        ("\"lov*\"", QueryError::WildcardInPhrase { position: 0 }),
        (
            "God,",
            QueryError::InvalidTerm {
                term: "God,".to_string(),
                position: 0,
            },
        ),
        (
            "love-hope",
            QueryError::InvalidTerm {
                term: "love-hope".to_string(),
                position: 0,
            },
        ),
        (
            "faith love,",
            QueryError::InvalidTerm {
                term: "love,".to_string(),
                position: 6,
            },
        ),
        (
            "*",
            QueryError::InvalidWildcard {
                term: "*".to_string(),
                position: 0,
            },
        ),
        (
            "**",
            QueryError::InvalidWildcard {
                term: "**".to_string(),
                position: 0,
            },
        ),
        (
            "lov*e",
            QueryError::InvalidWildcard {
                term: "lov*e".to_string(),
                position: 0,
            },
        ),
        (
            "*love",
            QueryError::InvalidWildcard {
                term: "*love".to_string(),
                position: 0,
            },
        ),
        (
            "faith *",
            QueryError::InvalidWildcard {
                term: "*".to_string(),
                position: 6,
            },
        ),
        ("(faith", QueryError::UnclosedGroup { position: 0 }),
        ("((faith)", QueryError::UnclosedGroup { position: 0 }),
        (
            "faith AND (love",
            QueryError::UnclosedGroup { position: 10 },
        ),
        ("faith)", QueryError::UnexpectedClosingParen { position: 5 }),
        ("()", QueryError::UnexpectedClosingParen { position: 1 }),
        (
            "(faith))",
            QueryError::UnexpectedClosingParen { position: 7 },
        ),
        (
            "AND faith",
            QueryError::UnexpectedToken {
                token: "AND",
                position: 0,
            },
        ),
        (
            "OR faith",
            QueryError::UnexpectedToken {
                token: "OR",
                position: 0,
            },
        ),
        (
            "(OR faith)",
            QueryError::UnexpectedToken {
                token: "OR",
                position: 1,
            },
        ),
        (
            "faith AND OR hope",
            QueryError::MissingOperand {
                operator: "AND",
                position: 6,
            },
        ),
        (
            "faith AND",
            QueryError::MissingOperand {
                operator: "AND",
                position: 6,
            },
        ),
        (
            "faith OR",
            QueryError::MissingOperand {
                operator: "OR",
                position: 6,
            },
        ),
        (
            "faith OR AND hope",
            QueryError::MissingOperand {
                operator: "OR",
                position: 6,
            },
        ),
        (
            "NOT",
            QueryError::MissingOperand {
                operator: "NOT",
                position: 0,
            },
        ),
        (
            "faith AND NOT",
            QueryError::MissingOperand {
                operator: "NOT",
                position: 10,
            },
        ),
        (
            "faith NOT",
            QueryError::MissingOperand {
                operator: "NOT",
                position: 6,
            },
        ),
        (
            "NOT AND faith",
            QueryError::MissingOperand {
                operator: "NOT",
                position: 0,
            },
        ),
        (
            "(faith OR )",
            QueryError::MissingOperand {
                operator: "OR",
                position: 7,
            },
        ),
        (
            "(faith AND )",
            QueryError::MissingOperand {
                operator: "AND",
                position: 7,
            },
        ),
    ];

    for (query, expected) in cases {
        let error = search(query, &SearchOptions::new()).unwrap_err();
        assert_eq!(error, expected, "query {query:?}");
        assert!(!error.to_string().is_empty(), "query {query:?}");
    }

    assert_eq!(
        search("faith AND", &SearchOptions::new())
            .unwrap_err()
            .to_string(),
        "operator AND at byte 6 is missing an operand"
    );
    assert_eq!(
        search("(\"", &SearchOptions::new()).unwrap_err(),
        QueryError::UnclosedPhrase { position: 1 }
    );
}

#[test]
fn query_limits_are_enforced_without_panicking() {
    let options = SearchOptions::new();

    // One phrase of 4094 characters plus two quotes is exactly at the limit.
    let at_length_limit = format!("\"{}\"", "a".repeat(MAX_QUERY_LEN - 2));
    assert_eq!(at_length_limit.len(), MAX_QUERY_LEN);
    let result = search(&at_length_limit, &options).unwrap();
    assert_eq!(result.total_matches(), 0);

    let too_long = "a".repeat(MAX_QUERY_LEN + 1);
    assert_eq!(
        search(&too_long, &options).unwrap_err(),
        QueryError::QueryTooLong {
            length: MAX_QUERY_LEN + 1,
            max: MAX_QUERY_LEN,
        }
    );

    // Exactly 256 tokens are accepted; the 257th is rejected.
    let at_token_limit = vec!["faith"; MAX_QUERY_TOKENS].join(" ");
    assert_eq!(
        search(&at_token_limit, &options).unwrap().total_matches(),
        231
    );

    let too_many = vec!["faith"; MAX_QUERY_TOKENS + 1].join(" ");
    assert_eq!(
        search(&too_many, &options).unwrap_err(),
        QueryError::TooManyTokens {
            count: MAX_QUERY_TOKENS + 1,
            max: MAX_QUERY_TOKENS,
        }
    );

    // 64 levels of parentheses are accepted; 65 are rejected.
    let at_depth_limit = format!(
        "{}faith{}",
        "(".repeat(MAX_QUERY_NESTING),
        ")".repeat(MAX_QUERY_NESTING)
    );
    assert_eq!(
        search(&at_depth_limit, &options).unwrap().total_matches(),
        231
    );

    let too_deep = format!(
        "{}faith{}",
        "(".repeat(MAX_QUERY_NESTING + 1),
        ")".repeat(MAX_QUERY_NESTING + 1)
    );
    assert_eq!(
        search(&too_deep, &options).unwrap_err(),
        QueryError::NestingTooDeep {
            max: MAX_QUERY_NESTING,
        }
    );
}
