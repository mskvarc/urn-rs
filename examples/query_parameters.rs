//! How do I read and change the parameters of a URN?
//!
//! `pairs()` splits the q-component, and you decode each name and value afterwards. If you decode the whole
//! q-component first, a `%26` in a value turns into a `&` and splits the value in two.
//!
//! A `+` stays a `+`. HTML forms use it for a space, but RFC 8141 has no such rule.

use std::error::Error;
use urn_rs::{
    Urn,
    component::{QComponent, QParam},
};

/// The decoded value of the first parameter called `name`.
fn param(urn: &Urn, name: &str) -> Option<String> {
    let query = urn.q_component()?;
    let (_, value) = query.pairs().find(|(key, _)| key.decode().eq(name.bytes()))?;
    Some(value?.decode().into_utf8().ok()?.into_owned())
}

/// Sets the parameter `name` to `value` and puts it first. The others stay as they are.
fn set_param(urn: &mut Urn, name: &str, value: &str) -> Result<(), Box<dyn Error>> {
    let mut query = format!("{}={}", QParam::encode(name), QParam::encode(value));
    for (key, old) in urn.q_component().iter().flat_map(QComponent::pairs) {
        if !key.decode().eq(name.bytes()) {
            query.push('&');
            query.push_str(key.as_str());
            if let Some(old) = old {
                query.push('=');
                query.push_str(old.as_str());
            }
        }
    }
    urn.set_q_component(Some(QComponent::parse(&query)?));
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut urn: Urn = "urn:example:weather?=city=Novo%20mesto&note=wind%20%26%20rain".parse()?;
    assert_eq!(param(&urn, "city").as_deref(), Some("Novo mesto"));
    assert_eq!(param(&urn, "note").as_deref(), Some("wind & rain"));
    assert_eq!(param(&urn, "day"), None);

    // Decoded first, the text has a third parameter that nobody wrote.
    let decoded = urn.q_component().ok_or("no parameters")?.decode().into_utf8()?.into_owned();
    assert_eq!(decoded.split('&').count(), 3);

    set_param(&mut urn, "city", "Škofja Loka")?;
    assert_eq!(urn, "urn:example:weather?=city=%C5%A0kofja%20Loka&note=wind%20%26%20rain");
    println!("{urn}");
    Ok(())
}
