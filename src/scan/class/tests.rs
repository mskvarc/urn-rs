//! The class table holds the characters of RFC 8141 section 2.

use std::vec::Vec;

use crate::scan::class::{CLASS, PATH, QUERY};

#[test]
fn the_class_table_holds_the_classes_of_the_grammar() {
    let path: Vec<u8> = (0..=255u8).filter(|&byte| CLASS[usize::from(byte)] & PATH != 0).collect();
    assert_eq!(path, b"!$&'()*+,-./0123456789:;=@ABCDEFGHIJKLMNOPQRSTUVWXYZ_abcdefghijklmnopqrstuvwxyz~");
    let query: Vec<u8> = (0..=255u8).filter(|&byte| CLASS[usize::from(byte)] & QUERY != 0).collect();
    assert_eq!(query, b"!$&'()*+,-./0123456789:;=?@ABCDEFGHIJKLMNOPQRSTUVWXYZ_abcdefghijklmnopqrstuvwxyz~");
}
