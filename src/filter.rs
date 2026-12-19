//! Shared book/testament filter helpers.

use crate::{BookId, Testament, BOOK_COUNT};

/// Builds a lookup table of allowed books. An empty `books` list allows every
/// book; a testament filter is then applied on top of the book filter.
pub(crate) fn allowed_books(books: &[BookId], testament: Option<Testament>) -> [bool; BOOK_COUNT] {
    let mut allowed = [books.is_empty(); BOOK_COUNT];

    if !books.is_empty() {
        for &book in books {
            allowed[book.index()] = true;
        }
    }

    if let Some(testament) = testament {
        for id in BookId::ALL {
            if id.testament() != testament {
                allowed[id.index()] = false;
            }
        }
    }

    allowed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_filter_allows_everything() {
        assert_eq!(allowed_books(&[], None), [true; BOOK_COUNT]);
    }

    #[test]
    fn book_filter_allows_only_listed_books() {
        let allowed = allowed_books(&[BookId::John, BookId::Psalms], None);
        assert!(allowed[BookId::John.index()]);
        assert!(allowed[BookId::Psalms.index()]);
        assert!(!allowed[BookId::Genesis.index()]);
        assert_eq!(allowed.iter().filter(|&&v| v).count(), 2);
    }

    #[test]
    fn testament_filter_restricts_all_books() {
        let old = allowed_books(&[], Some(Testament::Old));
        assert!(old[BookId::Genesis.index()]);
        assert!(old[BookId::Malachi.index()]);
        assert!(!old[BookId::Matthew.index()]);
        assert_eq!(old.iter().filter(|&&v| v).count(), 39);

        let new = allowed_books(&[], Some(Testament::New));
        assert!(!new[BookId::Genesis.index()]);
        assert!(new[BookId::Matthew.index()]);
        assert!(new[BookId::Revelation.index()]);
        assert_eq!(new.iter().filter(|&&v| v).count(), 27);
    }

    #[test]
    fn book_and_testament_filters_intersect() {
        let allowed = allowed_books(&[BookId::John, BookId::Genesis], Some(Testament::New));
        assert!(allowed[BookId::John.index()]);
        assert!(!allowed[BookId::Genesis.index()]);
        assert_eq!(allowed.iter().filter(|&&v| v).count(), 1);

        let allowed = allowed_books(&[BookId::Psalms], Some(Testament::New));
        assert_eq!(allowed.iter().filter(|&&v| v).count(), 0);
    }
}
