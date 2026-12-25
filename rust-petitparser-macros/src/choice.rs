use proc_macro2::TokenStream as TokenStream2;

use quote::{quote, quote_spanned};
use syn::parse::Parser;
use syn::spanned::Spanned;
use syn::{Error, Expr, Token, punctuated::Punctuated};

use crate::prelude;

pub fn choice_impl(input: TokenStream2) -> TokenStream2 {
    match parse_parsers(input, "choice!") {
        Ok(parsers) => build_choice(&parsers, |parser| quote! { #parser }),
        Err(err) => err.to_compile_error(),
    }
}

pub fn choice_unit_impl(input: TokenStream2) -> TokenStream2 {
    let pp = prelude();
    match parse_parsers(input, "choice_unit!") {
        Ok(parsers) => build_choice(&parsers, |parser| {
            let unit = quote_spanned! { parser.span() => unit };
            quote! { #pp::ParserExt::#unit(#parser) }
        }),
        Err(err) => err.to_compile_error(),
    }
}

/// Each parser gets its own `Rc`, because they usually have different types. The `Rc` has its parser's
/// span, so if that parser produces the wrong type of value, the error points at it and not at the
/// whole macro.
fn build_choice(parsers: &[Expr], convert: impl Fn(&Expr) -> TokenStream2) -> TokenStream2 {
    let pp = prelude();
    let choices = parsers.iter().map(|parser| {
        let choice = convert(parser);
        quote_spanned! { parser.span() => ::std::rc::Rc::new(#choice) }
    });
    quote! { #pp::ChoiceParser::new(::std::vec![#(#choices),*]) }
}

/// Parses the arguments of the macro called `name`, and checks that there are at least 2.
fn parse_parsers(input: TokenStream2, name: &str) -> Result<Vec<Expr>, Error> {
    let parsers = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(input)?;
    if parsers.len() >= 2 {
        Ok(parsers.into_iter().collect())
    } else {
        let message = format!("{name} macro needs at least 2 parsers");
        Err(Error::new_spanned(parsers, message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_too_few_parsers() {
        for input in [quote! {}, quote! { a }] {
            let output = choice_impl(input.clone()).to_string();
            assert!(output.contains("choice! macro needs at least 2 parsers"));
            let output = choice_unit_impl(input).to_string();
            assert!(output.contains("choice_unit! macro needs at least 2 parsers"));
        }
    }

    #[test]
    fn choice_wraps_each_parser() {
        let pp = prelude();
        let output = choice_impl(quote! { a, b, c }).to_string();
        let expected = quote! {
            #pp::ChoiceParser::new(
                ::std::vec![::std::rc::Rc::new(a), ::std::rc::Rc::new(b), ::std::rc::Rc::new(c)]
            )
        };
        assert_eq!(output, expected.to_string());
    }

    #[test]
    fn choice_unit_adds_unit_to_each_parser() {
        // The trailing comma is allowed, and `unit` applies to all of `b + c`.
        let pp = prelude();
        let output = choice_unit_impl(quote! { a, b + c, }).to_string();
        let expected = choice_impl(quote! { #pp::ParserExt::unit(a), #pp::ParserExt::unit(b + c) });
        assert_eq!(output, expected.to_string());
    }
}
