//! [`Parts`], the components of a URN.

use crate::component::{FComponent, Nid, Nss, QComponent, RComponent};

/// The components of a URN. [`Urn::parts`](crate::Urn::parts) gives them, and `Urn::compose` builds a URN from them.
///
/// ```
/// use urn_rs::{
///     Parts,
///     Urn,
///     component::{Nss, RComponent},
///     nid,
/// };
///
/// let parts = Parts {
///     r_component: Some(RComponent::parse("res")?),
///     ..Parts::new(nid!("example"), Nss::parse("a/b")?)
/// };
/// # #[cfg(feature = "alloc")]
/// assert_eq!(Urn::compose(parts), "urn:example:a/b?+res");
/// # Ok::<(), urn_rs::error::SyntaxError>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Parts<'a> {
    /// The namespace identifier.
    pub nid: Nid<'a>,
    /// The namespace-specific string.
    pub nss: Nss<'a>,
    /// The r-component, written after `?+`.
    pub r_component: Option<RComponent<'a>>,
    /// The q-component, written after `?=`.
    pub q_component: Option<QComponent<'a>>,
    /// The f-component, written after `#`.
    pub f_component: Option<FComponent<'a>>,
}

impl<'a> Parts<'a> {
    /// The parts of `urn:NID:NSS`, with no r-, q- or f-component.
    #[must_use]
    pub const fn new(nid: Nid<'a>, nss: Nss<'a>) -> Parts<'a> {
        Parts {
            nid,
            nss,
            r_component: None,
            q_component: None,
            f_component: None,
        }
    }
}
