use proc_macro2::TokenStream as TokenStream2;

use quote::{format_ident, quote};
use syn::parse::Parser;
use syn::{Error, Expr, Token, punctuated::Punctuated};

type Parsers = Punctuated<Expr, Token![,]>;

pub fn choice_impl(input: TokenStream2) -> TokenStream2 {
    match parse_parsers(input, "choice!") {
        Ok(parsers) => {
            let function_name = format_ident!("choice{}", parsers.len());
            quote! { #function_name(#parsers) }
        }
        Err(err) => err.to_compile_error(),
    }
}

pub fn choice_unit_impl(input: TokenStream2) -> TokenStream2 {
    match parse_parsers(input, "choice_unit!") {
        Ok(parsers) => {
            let function_name = format_ident!("choice{}", parsers.len());
            let parsers = parsers.iter();
            // The parentheses keep `.unit()` on the whole expression, whatever it is.
            quote! { #function_name(#((#parsers).unit()),*) }
        }
        Err(err) => err.to_compile_error(),
    }
}

/// Parses the arguments of the macro called `name`, and checks that there are 2 to 11.
fn parse_parsers(input: TokenStream2, name: &str) -> Result<Parsers, Error> {
    let parsers = Parsers::parse_terminated.parse2(input)?;
    if (2..=11).contains(&parsers.len()) {
        Ok(parsers)
    } else {
        let message = format!("{name} macro only supports 2-11 parsers");
        Err(Error::new_spanned(parsers, message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_too_few_parsers() {
        let input: TokenStream2 = quote! { a };
        let output = choice_impl(input).to_string();
        assert!(output.contains("choice! macro only supports 2-11 parsers"));
    }

    #[test]
    fn rejects_too_many_parsers() {
        let input: TokenStream2 = quote! { a, b, c, d, e, f, g, h, i, j, k, l };
        let output = choice_impl(input).to_string();
        assert!(output.contains("choice! macro only supports 2-11 parsers"));
    }

    #[test]
    fn accepts_two_parsers() {
        let input: TokenStream2 = quote! { a, b };
        let output = choice_impl(input).to_string();
        assert_eq!(output, quote! { choice2(a, b) }.to_string());
    }

    #[test]
    fn accepts_eleven_parsers() {
        let input: TokenStream2 = quote! { a, b, c, d, e, f, g, h, i, j, k };
        let output = choice_impl(input).to_string();
        assert_eq!(
            output,
            quote! { choice11(a, b, c, d, e, f, g, h, i, j, k) }.to_string()
        );
    }

    #[test]
    fn choice_unit_rejects_wrong_number_of_parsers() {
        for input in [quote! { a }, quote! { a, b, c, d, e, f, g, h, i, j, k, l }] {
            let output = choice_unit_impl(input).to_string();
            assert!(output.contains("choice_unit! macro only supports 2-11 parsers"));
        }
    }

    #[test]
    fn choice_unit_adds_unit_to_each_parser() {
        // The trailing comma is allowed, and `.unit()` applies to all of `b + c`.
        let output = choice_unit_impl(quote! { a, b + c, }).to_string();
        assert_eq!(
            output,
            quote! { choice2((a).unit(), (b + c).unit()) }.to_string()
        );
    }
}
