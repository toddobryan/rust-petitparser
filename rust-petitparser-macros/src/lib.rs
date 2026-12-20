use proc_macro::TokenStream;

use crate::choice::{choice_impl, choice_unit_impl};
use crate::grammar::grammar_impl;
use crate::seq::seq_impl;

mod choice;
mod grammar;
mod seq;
mod seq_input;

#[proc_macro_attribute]
pub fn grammar(_attr: TokenStream, item: TokenStream) -> TokenStream {
    grammar_impl(item.into()).into()
}

#[proc_macro]
pub fn seq(input: TokenStream) -> TokenStream {
    seq_impl(input.into()).into()
}

#[proc_macro]
pub fn choice(input: TokenStream) -> TokenStream {
    choice_impl(input.into()).into()
}

/// A choice that discards the value of whichever alternative matches, so that the alternatives can
/// have different types. `choice_unit!(a, b)` expands to `choice2(a.unit(), b.unit())`.
#[proc_macro]
pub fn choice_unit(input: TokenStream) -> TokenStream {
    choice_unit_impl(input.into()).into()
}
