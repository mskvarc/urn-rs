//! How do I build a URN from text that a user typed?
//!
//! Encode each piece on its own, and join the pieces afterwards. No encoder can tell a separator of yours from the same
//! character in the text of the user.
//!
//! `Nss::encode` keeps a `:`, because a name may have one. If your namespace splits its names at colons, a colon that
//! the user typed adds a level to the name, so replace it as well.

use std::error::Error;
use urn_rs::{
    Parts,
    Urn,
    component::{Nss, QComponent, QParam},
    error::SyntaxError,
    nid,
};

/// `text` as one level of a name whose levels are separated by colons.
fn level(text: &str) -> String {
    Nss::encode(text).replace(':', "%3A")
}

/// The URN of a report, with its owner as a parameter.
fn report(team: &str, title: &str, owner: &str) -> Result<Urn, SyntaxError> {
    let name = format!("{}:{}", level(team), level(title));
    let query = format!("owner={}", QParam::encode(owner));
    Ok(Urn::compose(Parts {
        q_component: Some(QComponent::parse(&query)?),
        ..Parts::new(nid!("example"), Nss::parse(&name)?)
    }))
}

fn main() -> Result<(), Box<dyn Error>> {
    let title = "Q3/Q4: 50% up?";
    let urn = report("sales", title, "Smith & Sons")?;
    assert_eq!(urn, "urn:example:sales:Q3%2FQ4%3A%2050%25%20up%3F?=owner=Smith%20%26%20Sons");
    println!("{urn}");

    // Split the name first and decode each level afterwards.
    let (team, rest) = urn.nss().as_str().split_once(':').ok_or("no title")?;
    assert_eq!(team, "sales");
    assert_eq!(Nss::parse(rest)?.decode().into_utf8()?, title);

    // Without the replacement, the name has three levels.
    let wrong = format!("sales:{}", Nss::encode(title));
    assert_eq!(wrong.split(':').count(), 3);
    Ok(())
}
