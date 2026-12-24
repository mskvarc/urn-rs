//! An invalid literal fails the build with the message of its reason.

#[test]
fn invalid_literals_fail_to_compile() {
    trybuild::TestCases::new().compile_fail("tests/ui/*.rs");
}
