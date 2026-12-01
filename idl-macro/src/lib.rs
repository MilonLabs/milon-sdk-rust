//! Entry points for the Milon IDL compile-time code-generation macros.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use schema::IdlDocument;
use std::{env, fs, path::Path};
use syn::LitStr;

mod generate;
mod schema;
mod tokenizable;
mod type_parser;
mod validate;

/// Reads, validates, and expands an IDL JSON file into strongly typed APIs
/// and dynamic decoders.
#[proc_macro]
pub fn idl(input: TokenStream) -> TokenStream {
    match expand(input.into()) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

/// Derives bidirectional conversion between a named Rust struct and an IDL
/// struct token.
#[proc_macro_derive(Tokenizable)]
pub fn tokenizable(input: TokenStream) -> TokenStream {
    tokenizable::expand(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Loads the referenced IDL file and composes its validated generated tokens.
fn expand(input: TokenStream2) -> syn::Result<TokenStream2> {
    let idl_path = syn::parse2::<LitStr>(input)?;
    let relative_path = idl_path.value();
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").map_err(|error| {
        syn::Error::new_spanned(
            &idl_path,
            format!("failed to read CARGO_MANIFEST_DIR for `{relative_path}`: {error}"),
        )
    })?;
    let full_path = Path::new(&manifest_dir).join(&relative_path);

    let json = fs::read_to_string(&full_path).map_err(|error| {
        syn::Error::new_spanned(
            &idl_path,
            format!("failed to read IDL `{relative_path}`: {error}"),
        )
    })?;
    let document = serde_json::from_str::<IdlDocument>(&json).map_err(|error| {
        syn::Error::new_spanned(
            &idl_path,
            format!("failed to parse IDL JSON `{relative_path}`: {error}"),
        )
    })?;

    validate::validate_document(&document).map_err(|error| {
        syn::Error::new_spanned(&idl_path, format!("invalid IDL `{relative_path}`: {error}"))
    })?;

    let generated = generate::generate_document(&document)?;

    Ok(quote! {
        const _: &str = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/",
            #idl_path
        ));
        #generated
    })
}
