//! The messages, sizes and parts of the errors.

use crate::error::{Component, Reason, SyntaxError};
use std::{mem::size_of, string::ToString};

#[test]
fn a_syntax_error_takes_twelve_bytes() {
    assert_eq!(size_of::<SyntaxError>(), 12);
}

#[test]
#[expect(deprecated, reason = "a deprecated reason keeps its message and component")]
fn every_reason_has_its_message() {
    let cases = [
        (Reason::NotUrn, "the scheme is not `urn`"),
        (Reason::NidLength, "the NID is not 2 to 32 characters long"),
        (Reason::NidHyphen, "the NID starts or ends with `-`"),
        (Reason::ReservedNid, "the NID `urn` is reserved"),
        (Reason::MissingNss, "no `:` and NSS after the NID"),
        (
            Reason::Empty {
                component: Component::RComponent,
            },
            "the r-component is empty",
        ),
        (
            Reason::LeadingCharacter {
                character: '/',
                component: Component::Nss,
            },
            "the NSS starts with '/'",
        ),
        (Reason::BareQuestionMark, "`?` not followed by `+` or `=`"),
        (
            Reason::InvalidCharacter {
                character: '_',
                component: Component::Nid,
            },
            "'_' is not allowed in the NID",
        ),
        (
            Reason::NotAscii {
                character: 'é',
                component: Component::FComponent,
            },
            "non-ASCII character 'é' in the f-component, which must be percent-encoded",
        ),
        (
            Reason::InvalidPercentEncoding {
                component: Component::QComponent,
            },
            "malformed percent-encoding in the q-component",
        ),
        (Reason::TooLong, "the text is 4 GiB or longer"),
    ];
    for (reason, text) in cases {
        assert_eq!(reason.to_string(), text, "{reason:?}");
    }
}

#[test]
#[expect(deprecated, reason = "a deprecated reason keeps its message and component")]
fn every_reason_names_its_component() {
    let (character, component) = ('_', Component::QComponent);
    let cases = [
        (Reason::NotUrn, None),
        (Reason::TooLong, None),
        (Reason::NidLength, Some(Component::Nid)),
        (Reason::NidHyphen, Some(Component::Nid)),
        (Reason::ReservedNid, Some(Component::Nid)),
        (Reason::MissingNss, Some(Component::Nss)),
        (Reason::BareQuestionMark, Some(Component::Nss)),
        (Reason::Empty { component }, Some(component)),
        (Reason::LeadingCharacter { character, component }, Some(component)),
        (Reason::InvalidCharacter { character, component }, Some(component)),
        (Reason::NotAscii { character, component }, Some(component)),
        (Reason::InvalidPercentEncoding { component }, Some(component)),
    ];
    for (reason, expected) in cases {
        assert_eq!(reason.component(), expected, "{reason:?}");
        assert_eq!(SyntaxError::new(7, reason).component(), expected, "{reason:?}");
    }
}

#[test]
fn a_syntax_error_displays_its_offset() {
    let error = SyntaxError::new(13, Reason::BareQuestionMark);
    assert_eq!(error.to_string(), "`?` not followed by `+` or `=` at byte 13");
    assert_eq!(error.component(), Some(Component::Nss));
}

#[cfg(feature = "alloc")]
#[test]
fn a_parse_error_gives_the_input_back() {
    use crate::error::ParseError;

    let error = SyntaxError::new(13, Reason::BareQuestionMark);
    let parse = ParseError::new("urn:example:a?b", error);
    assert_eq!(parse.to_string(), "invalid URN: `?` not followed by `+` or `=` at byte 13");
    assert_eq!(*parse.input(), "urn:example:a?b");
    assert_eq!(parse.syntax_error(), error);
}

#[cfg(feature = "alloc")]
#[test]
fn a_parse_error_becomes_its_syntax_error() {
    use crate::{Urn, error::ParseError};
    use std::string::String;

    /// Parses owned text, with `?` on the `ParseError` of `TryFrom<String>`.
    fn owned(text: &str) -> Result<Urn, SyntaxError> {
        Ok(Urn::try_from(String::from(text))?)
    }

    let error = SyntaxError::new(13, Reason::BareQuestionMark);
    assert_eq!(SyntaxError::from(ParseError::new("urn:example:a?b", error)), error);
    assert_eq!(owned("urn:example:a?b"), Err(error));
    assert_eq!(owned("urn:example:a").map(Urn::into_inner).as_deref(), Ok("urn:example:a"));
}
