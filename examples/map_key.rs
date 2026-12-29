//! How do I find a URN in a map when it can be written in different ways?
//!
//! `URN:ISBN:0451450523` and `urn:isbn:0451450523` name the same book, but `==` compares the text, so a map with the
//! URNs as they are gets two entries. The normal forms of two assigned names are equal exactly when the URNs are
//! equivalent by RFC 8141, so use that as the key.
//!
//! Don't leave out `assigned_name()`. `normalized()` alone keeps the parameters and the fragment, which don't count
//! when URNs are compared.

use std::collections::{HashMap, HashSet};
use urn_rs::{Urn, error::SyntaxError};

/// The key of a URN, which is the same for all equivalent ones.
fn key(text: &str) -> Result<Urn, SyntaxError> {
    let urn = Urn::parse(text)?;
    Ok(urn.assigned_name().normalized().into_owned())
}

fn main() -> Result<(), SyntaxError> {
    let texts = [
        "urn:isbn:0451450523",
        "URN:ISBN:0451450523",
        "urn:isbn:0451450523#page=7",
        "urn:isbn:0395363411",
    ];

    let mut loans: HashMap<Urn, u32> = HashMap::new();
    for text in texts {
        *loans.entry(key(text)?).or_default() += 1;
    }
    assert_eq!(loans.len(), 2);
    assert_eq!(loans.get(&key("Urn:Isbn:0451450523")?), Some(&3));

    // If you know that a text is a key already, you can look it up without parsing it.
    assert_eq!(loans.get("urn:isbn:0451450523"), Some(&3));

    let as_written: HashSet<Urn<&str>> = texts.into_iter().map(Urn::parse).collect::<Result<_, _>>()?;
    assert_eq!(as_written.len(), 4);

    for (urn, count) in &loans {
        println!("{count} {urn}");
    }
    Ok(())
}
