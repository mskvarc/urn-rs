//! How do I replace the `urn` crate?
//!
//! `UrnSlice` becomes `Urn<&str>`, and `UrnBuilder` becomes `Urn::compose`. Replace `a == b` with `a.equivalent(&b)`,
//! because `==` compares the text here. It still compiles, so search for it, and also for maps and sets with URNs as
//! keys. The example `map_key` shows what to use there.
//!
//! `urn` writes the normal form while it parses, and here `Urn::parse_normalized` does that. The encoders also differ.
//! `urn` escapes `~` and `&` in a name, and `a~b` and `a%7Eb` are two different URNs. If you have stored such names, keep
//! on escaping the two characters. In the optional components it escapes only the `~`.

use std::error::Error;
use urn::{UrnSlice, percent};
use urn_rs::{Urn, component::Nss};

fn main() -> Result<(), Box<dyn Error>> {
    for text in [
        "urn:isbn:0451450523",
        "URN:Example:a%2fb?+r?=x=1#f",
        "urn:uuid:6e8bc430-9c3a-11d9-9669-0800200c9a66",
    ] {
        let (old, new) = (UrnSlice::try_from(text)?, Urn::parse_normalized(text)?);
        assert_eq!(new.as_str(), old.as_str());
        assert_eq!(new.nid(), old.nid());
        assert_eq!(new.nss(), old.nss());
        assert_eq!(new.q_component().map(|q| q.as_str()), old.q_component());
    }

    let (one, two) = ("urn:example:a", "URN:EXAMPLE:a#f");
    assert_eq!(UrnSlice::try_from(one)?, UrnSlice::try_from(two)?);
    assert!(Urn::parse(one)?.equivalent(&Urn::parse(two)?));
    assert_ne!(Urn::parse(one)?, Urn::parse(two)?);

    let name = "a~b & c";
    let old = percent::encode_nss(name)?;
    assert_eq!(old, "a%7Eb%20%26%20c");
    assert_eq!(Nss::encode(name), "a~b%20&%20c");
    assert_eq!(Nss::encode(name).replace('~', "%7E").replace('&', "%26"), old);

    // RFC 8141 doesn't allow a hyphen at the end of the namespace.
    assert!(UrnSlice::try_from("urn:shop-:a").is_ok());
    assert!(Urn::parse("urn:shop-:a").is_err());
    Ok(())
}
