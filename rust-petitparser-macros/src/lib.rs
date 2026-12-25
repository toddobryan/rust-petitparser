use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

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

/// Tries each parser in order and returns the first success. They must all produce the same type;
/// see `choice_unit!` if they don't and the value doesn't matter. Takes 2 or more parsers.
///
/// If they all fail, it returns the failure that got farthest into the input. To choose a failure in
/// another way, call `with_joiner` on the result, as in `choice!(a, b).with_joiner(SELECT_FIRST)`.
#[proc_macro]
pub fn choice(input: TokenStream) -> TokenStream {
    choice_impl(input.into()).into()
}

/// A choice that discards the value of whichever alternative matches, so that the alternatives can
/// have different types. `choice_unit!(a, b)` is the same as `choice!(a.unit(), b.unit())`.
#[proc_macro]
pub fn choice_unit(input: TokenStream) -> TokenStream {
    choice_unit_impl(input.into()).into()
}

pub(crate) fn prelude() -> TokenStream2 {
    quote! { ::rust_petitparser::prelude }
}
