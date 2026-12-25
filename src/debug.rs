use std::rc::Rc;

use crate::core::{node::ParserKind, parser::ParserNode};

pub(crate) mod backtrack;
pub(crate) mod diagnose;
pub(crate) mod hook;
pub(crate) mod profile;
pub(crate) mod progress;
pub(crate) mod trace;

fn skips_settables(node: &Rc<dyn ParserNode>) -> bool {
    !matches!(node.kind(), ParserKind::Settable | ParserKind::SettableRef)
}
