//! Linux: not wired yet; nothing is ever focused.

use crate::Focused;

pub(crate) struct Query;

impl Query {
    pub(crate) fn new() -> Self {
        Query
    }

    pub(crate) fn focused(&mut self) -> Focused {
        Focused::default()
    }
}
