//! How do I read URNs from JSON without copying each one?
//!
//! A field of the type `Urn` owns its text, so reading it copies the text. `Urn<Cow<str>>` with `#[serde(borrow)]`
//! borrows the text from the JSON, and copies it only if the JSON has an escape in it, such as `\u002F` for a `/`.
//!
//! The JSON has to be in memory for that, so use `from_str` or `from_slice`. With `from_reader`, use `Urn`.
//!
//! Don't use `Urn<&str>` for JSON that others write. It can't copy, so reading fails as soon as there is an escape.

use serde::Deserialize;
use std::{borrow::Cow, error::Error};
use urn_rs::Urn;

/// A book that someone has borrowed.
#[derive(Deserialize)]
struct Loan<'a> {
    /// The book, borrowed from the JSON if it can be.
    #[serde(borrow)]
    book: Urn<Cow<'a, str>>,
    /// For how many days.
    days: u32,
}

/// The same with a URN that can't own its text.
#[derive(Deserialize)]
struct BorrowedLoan<'a> {
    /// The book, always borrowed from the JSON.
    #[serde(borrow)]
    book: Urn<&'a str>,
}

fn main() -> Result<(), Box<dyn Error>> {
    let loan: Loan = serde_json::from_str(r#"{"book": "urn:isbn:0451450523", "days": 14}"#)?;
    assert_eq!(loan.book.nss(), "0451450523");
    assert!(matches!(loan.book.into_inner(), Cow::Borrowed(_)));
    println!("{} days", loan.days);

    let escaped = r#"{"book": "urn:example:shelf\u002F7", "days": 7}"#;
    let loan: Loan = serde_json::from_str(escaped)?;
    assert_eq!(loan.book, "urn:example:shelf/7");
    assert!(serde_json::from_str::<BorrowedLoan>(escaped).is_err());

    let borrowed: BorrowedLoan = serde_json::from_str(r#"{"book": "urn:isbn:0451450523"}"#)?;
    assert_eq!(borrowed.book.nid(), "isbn");

    // The text is checked while it is read, and the error says what is wrong.
    let error = serde_json::from_str::<Loan>(r#"{"book": "isbn:0451450523", "days": 14}"#)
        .err()
        .ok_or("no error")?;
    assert!(error.to_string().starts_with("invalid URN: the scheme is not `urn` at byte 0"));
    Ok(())
}
