//! How do I add the rules of a namespace, such as ISBN?
//!
//! `urn-rs` checks what all URNs have in common, and a namespace can have more rules. Those for ISBNs say that hyphens
//! don't count, and that an ISBN with 10 digits is converted to 13 digits before it is compared. Write a function that
//! returns the form that your namespace compares, and compare the results. `None` means that there is no valid ISBN, so
//! don't treat two `None` as equal.
//!
//! Compare the namespace with `urn.nid() == "isbn"`. A test for the prefix `urn:isbn:` misses `URN:ISBN:`, which is the
//! same namespace.

use urn_rs::{Urn, error::SyntaxError};

/// `digits` with the check digit of an ISBN-13 behind them.
fn with_check_digit(digits: &str) -> Option<String> {
    let mut sum = 0;
    for (place, digit) in digits.chars().enumerate() {
        sum += digit.to_digit(10)? * if place % 2 == 0 { 1 } else { 3 };
    }
    Some(format!("{digits}{}", (10 - sum % 10) % 10))
}

/// Whether the last character of an ISBN-10 is its check digit, which is an `X` for ten.
fn is_isbn_10(text: &str) -> bool {
    let value = |digit: char| if digit == 'X' { Some(10) } else { digit.to_digit(10) };
    let sum: Option<u32> = (1..=10).rev().zip(text.chars()).map(|(weight, digit)| Some(weight * value(digit)?)).sum();
    sum.is_some_and(|sum| sum % 11 == 0)
}

/// The ISBN of `urn` with 13 digits, or `None` if it has none.
fn isbn(urn: &Urn<&str>) -> Option<String> {
    if urn.nid() != "isbn" {
        return None;
    }
    let text = urn.nss().as_str().replace('-', "");
    match text.len() {
        10 if is_isbn_10(&text) => with_check_digit(&format!("978{}", text.get(..9)?)),
        13 => with_check_digit(text.get(..12)?).filter(|checked| *checked == text),
        _ => None,
    }
}

fn main() -> Result<(), SyntaxError> {
    let old = Urn::parse("URN:ISBN:0-395-36341-1")?;
    let new = Urn::parse("urn:isbn:9780395363416")?;
    assert!(!old.equivalent(&new));
    assert_eq!(isbn(&old), isbn(&new));
    assert_eq!(isbn(&old).as_deref(), Some("9780395363416"));

    // The last digit is wrong, but the text is a valid URN.
    assert_eq!(isbn(&Urn::parse("urn:isbn:0-395-36341-2")?), None);
    assert_eq!(isbn(&Urn::parse("urn:issn:0167-6423")?), None);
    println!("{:?}", isbn(&old));
    Ok(())
}
