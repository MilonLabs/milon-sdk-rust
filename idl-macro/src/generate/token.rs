//! Generates Rust type paths and owned dynamic Token conversion expressions.

use crate::type_parser::{IdlType, parse_type};
use convert_case::{Case, Casing};
use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::{Ident, Index};

/// Converts an IDL type expression into the corresponding Rust type tokens.
pub(super) fn rust_type(source: &str) -> syn::Result<TokenStream> {
    let ty = parse_type(source, "generated type").map_err(generation_error)?;
    Ok(rust_type_tokens(&ty, false))
}

/// Converts an IDL type into tokens that reference custom types in the parent module.
pub(super) fn rust_type_from_parent(source: &str) -> syn::Result<TokenStream> {
    let ty = parse_type(source, "generated event type").map_err(generation_error)?;
    Ok(rust_type_tokens(&ty, true))
}

fn rust_type_tokens(ty: &IdlType, parent: bool) -> TokenStream {
    match ty {
        IdlType::Unit => quote!(()),
        IdlType::Bool => quote!(bool),
        IdlType::U8 => quote!(u8),
        IdlType::U16 => quote!(u16),
        IdlType::U32 => quote!(u32),
        IdlType::U64 => quote!(u64),
        IdlType::U128 => quote!(u128),
        IdlType::I8 => quote!(i8),
        IdlType::I16 => quote!(i16),
        IdlType::I32 => quote!(i32),
        IdlType::I64 => quote!(i64),
        IdlType::I128 => quote!(i128),
        IdlType::String => quote!(String),
        IdlType::Address => quote!(::milon_idl_core::Address),
        IdlType::Signer => quote!(::milon_idl_core::Signer),
        IdlType::AnySigner => quote!(::milon_idl_core::AnySigner),
        IdlType::PublicKey => quote!(::milon_idl_core::PublicKey),
        IdlType::Signature => quote!(::milon_idl_core::Signature),
        IdlType::Bitmap64 => quote!(::milon_idl_core::Bitmap64),
        IdlType::Bytes => quote!(::milon_idl_core::Bytes),
        IdlType::FixedBytes(12) => quote!(::milon_idl_core::B96),
        IdlType::FixedBytes(18) => quote!(::milon_idl_core::B144),
        IdlType::FixedBytes(32) => quote!(::milon_idl_core::B256),
        IdlType::FixedBytes(len) => quote!(::milon_idl_core::FixedBytes<#len>),
        IdlType::Vec(inner) => {
            let inner = rust_type_tokens(inner, parent);
            quote!(Vec<#inner>)
        },
        // FixedBytes supplies Serde's fixed-width tuple encoding for large byte arrays.
        IdlType::Array(inner, len) if *len > 32 && matches!(**inner, IdlType::U8) => {
            quote!(::milon_idl_core::FixedBytes<#len>)
        },
        IdlType::Array(inner, len) => {
            let inner = rust_type_tokens(inner, parent);
            quote!([#inner; #len])
        },
        IdlType::Tuple(items) => {
            let items = items.iter().map(|item| rust_type_tokens(item, parent));
            quote!((#(#items,)*))
        },
        IdlType::Option(inner) => {
            let inner = rust_type_tokens(inner, parent);
            quote!(Option<#inner>)
        },
        IdlType::Map(key, value) => {
            let key = rust_type_tokens(key, parent);
            let value = rust_type_tokens(value, parent);
            quote!(::std::collections::HashMap<#key, #value>)
        },
        IdlType::Defined(name) if let Some(alias) = builtin_alias_type(name) => {
            rust_type_tokens(&alias, parent)
        },
        IdlType::Defined(name) => {
            let name = ident(name);
            if parent {
                quote!(super::#name)
            } else {
                quote!(#name)
            }
        },
    }
}

/// Generates an expression that converts a Rust value into a dynamic token.
pub(super) fn token_from_source(source: &str, value: TokenStream) -> syn::Result<TokenStream> {
    let ty = parse_type(source, "generated token").map_err(generation_error)?;
    Ok(token_from_type(&ty, value, false))
}

/// Generates an event token conversion that calls custom helpers in the parent module.
pub(super) fn token_from_parent_source(
    source: &str,
    value: TokenStream,
) -> syn::Result<TokenStream> {
    let ty = parse_type(source, "generated event token").map_err(generation_error)?;
    Ok(token_from_type(&ty, value, true))
}

fn token_from_type(ty: &IdlType, value: TokenStream, parent: bool) -> TokenStream {
    match ty {
        IdlType::Unit => quote!(::milon_idl_core::Token::Unit),
        IdlType::Bool => quote!(::milon_idl_core::Token::Bool(#value)),
        IdlType::U8 => quote!(::milon_idl_core::Token::U8(#value)),
        IdlType::U16 => quote!(::milon_idl_core::Token::U16(#value)),
        IdlType::U32 => quote!(::milon_idl_core::Token::U32(#value)),
        IdlType::U64 => quote!(::milon_idl_core::Token::U64(#value)),
        IdlType::U128 => quote!(::milon_idl_core::Token::U128(#value)),
        IdlType::I8 => quote!(::milon_idl_core::Token::I8(#value)),
        IdlType::I16 => quote!(::milon_idl_core::Token::I16(#value)),
        IdlType::I32 => quote!(::milon_idl_core::Token::I32(#value)),
        IdlType::I64 => quote!(::milon_idl_core::Token::I64(#value)),
        IdlType::I128 => quote!(::milon_idl_core::Token::I128(#value)),
        IdlType::String => quote!(::milon_idl_core::Token::String(#value)),
        IdlType::Address => quote!(::milon_idl_core::Token::Address(#value)),
        IdlType::Signer => quote!(::milon_idl_core::Token::Signer(#value)),
        IdlType::AnySigner => {
            quote!(::milon_idl_core::Token::Address(#value.into_address()))
        },
        IdlType::PublicKey => quote!(::milon_idl_core::Token::PublicKey(Box::new(#value))),
        IdlType::Signature => quote!(::milon_idl_core::Token::Signature(Box::new(#value))),
        IdlType::Bitmap64 => quote!(::milon_idl_core::Token::Bitmap64(#value)),
        IdlType::Bytes => quote!(::milon_idl_core::Token::Bytes(#value)),
        IdlType::FixedBytes(_) => {
            quote!(::milon_idl_core::Token::FixedBytes(#value.as_slice().to_vec()))
        },
        IdlType::Vec(inner) => collect_tokens("Vec", inner, value, parent),
        IdlType::Array(inner, _) => collect_tokens("Array", inner, value, parent),
        IdlType::Tuple(items) => {
            let tokens = items.iter().enumerate().map(|(index, ty)| {
                let index = Index::from(index);
                token_from_type(ty, quote!(#value.#index), parent)
            });
            quote!(::milon_idl_core::Token::Tuple(vec![#(#tokens),*]))
        },
        IdlType::Option(inner) => {
            let token = token_from_type(inner, quote!(value), parent);
            quote! {
                ::milon_idl_core::Token::Option(
                    #value.map(|value| Box::new(#token))
                )
            }
        },
        IdlType::Map(key, map_value) => {
            let key = token_from_type(key, quote!(key), parent);
            let map_value = token_from_type(map_value, quote!(value), parent);
            quote! {
                ::milon_idl_core::Token::Map(
                    #value.into_iter()
                        .map(|(key, value)| (#key, #map_value))
                        .collect()
                )
            }
        },
        IdlType::Defined(name) if let Some(alias) = builtin_alias_type(name) => {
            token_from_type(&alias, value, parent)
        },
        IdlType::Defined(name) => {
            let helper = helper_ident(name);
            if parent {
                quote!(super::#helper(#value))
            } else {
                quote!(#helper(#value))
            }
        },
    }
}

/// Resolves protocol-defined builtin aliases to their underlying IDL types.
pub(super) fn builtin_alias_type(name: &str) -> Option<IdlType> {
    match name {
        "Amount" | "Epoch" => Some(IdlType::U64),
        "HashValue" => Some(IdlType::FixedBytes(32)),
        "PoolId" | "ValidatorId" => Some(IdlType::FixedBytes(32)),
        "ValidatorIndex" => Some(IdlType::U16),
        _ => None,
    }
}

fn collect_tokens(variant: &str, inner: &IdlType, value: TokenStream, parent: bool) -> TokenStream {
    let variant = ident(variant);
    let token = token_from_type(inner, quote!(value), parent);
    quote! {
        ::milon_idl_core::Token::#variant(
            #value.into_iter().map(|value| #token).collect()
        )
    }
}

/// Creates the private helper identifier used for custom token conversion.
pub(super) fn helper_ident(name: &str) -> Ident {
    format_ident!("__token_from_{}", name.to_case(Case::Snake))
}

fn ident(name: &str) -> Ident {
    Ident::new(name, Span::call_site())
}

fn generation_error(message: String) -> syn::Error {
    syn::Error::new(Span::call_site(), message)
}
