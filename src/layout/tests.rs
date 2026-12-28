//! The size of a layout, and the positions and flags it records.

use crate::{
    Parts,
    Urn,
    layout::{Flags, Layout, position, too_long},
    scan::runtime::scan,
};
use std::{mem::size_of, string::String};

#[test]
fn a_layout_takes_sixteen_bytes() {
    assert_eq!(size_of::<Layout>(), 16);
}

#[test]
fn borrowed_and_owned_urns_take_32_and_40_bytes() {
    if size_of::<usize>() == 8 {
        assert_eq!(size_of::<Urn<&str>>(), 32);
        assert_eq!(size_of::<Urn<String>>(), 40);
    }
}

#[test]
fn position_keeps_every_index_that_fits() {
    for index in [0, 1, 255, 256, 65_535, 65_536, 0x00FF_FFFF, u32::MAX as usize] {
        assert_eq!(position(index) as usize, index);
    }
}

#[test]
fn the_flags_record_which_parts_are_normal() {
    let cases = [
        ("urn:ex:a", true, true),
        ("URN:ex:a", false, false),
        ("urn:EX:a", false, false),
        ("urn:ex:%2a", false, false),
        ("urn:ex:%2A", true, true),
        ("urn:ex:a?+%2a", true, false),
        ("urn:ex:a?=%2a", true, false),
        ("urn:ex:a#%2a", true, false),
        ("urn:ex:A", true, true),
    ];
    for (input, assigned_name, whole) in cases {
        let flags = scan(input.as_bytes()).unwrap().flags();
        assert_eq!(flags.has(Flags::SCHEME.with(Flags::NID).with(Flags::NSS)), assigned_name, "{input}");
        assert_eq!(flags.has(Flags::NORMAL), whole, "{input}");
        assert_eq!(Urn::parse(input).unwrap().is_normalized(), whole, "{input}");
    }
}

#[test]
fn a_text_is_too_long_from_4_gib() {
    let longest = u32::MAX as usize;
    assert!(!too_long(0) && !too_long(longest));
    if let Some(longer) = longest.checked_add(1) {
        assert!(too_long(longer) && too_long(usize::MAX));
    }
}

#[test]
fn an_assigned_name_has_the_layout_of_its_text() {
    for input in [
        "urn:ex:a",
        "URN:EX:%2a?+r",
        "urn:ex:a?=%2a",
        "urn:ex:a#%2a",
        "urn:ex:a?+%2a?=q#f",
        "urn:ex:%2a?+r?=%2a#%2a",
    ] {
        let urn = Urn::parse(input).unwrap();
        let name = urn.assigned_name();
        let layout = scan(input.as_bytes()).unwrap().assigned_name();
        assert_eq!(layout, scan(name.as_str().as_bytes()).unwrap(), "{input}");
        assert_eq!(name.parts(), Parts::new(urn.nid(), urn.nss()), "{input}");
    }
}
