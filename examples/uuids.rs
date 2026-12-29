//! How do I write UUIDs as URNs, and read them again?
//!
//! `Urn::from(uuid)` writes the URN, and `to_uuid()` reads the UUID in upper and in lower case. It returns `None` for a
//! URN of another namespace.
//!
//! Don't compare such URNs with `equivalent()`. RFC 8141 has no rule for UUIDs, so the two spellings of one UUID are
//! different there. Compare the UUIDs, or use `normalized_for_namespace()` when you need a text.

use std::error::Error;
use urn_rs::Urn;
use uuid::Uuid;

fn main() -> Result<(), Box<dyn Error>> {
    let uuid = Uuid::parse_str("f81d4fae-7dec-11d0-a765-00a0c91e6bf6")?;
    let urn = Urn::from(uuid);
    assert_eq!(urn, "urn:uuid:f81d4fae-7dec-11d0-a765-00a0c91e6bf6");
    println!("{urn}");

    let upper = Urn::parse("urn:uuid:F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6")?;
    assert!(!upper.equivalent(&urn));
    assert_eq!(upper.to_uuid(), Some(uuid));
    assert_eq!(upper.normalized_for_namespace(), urn);

    assert_eq!(Urn::parse("urn:isbn:0451450523")?.to_uuid(), None);

    // The text after the namespace isn't a UUID, but it is still a valid URN.
    assert_eq!(Urn::parse("urn:uuid:f81d4fae")?.to_uuid(), None);
    Ok(())
}
