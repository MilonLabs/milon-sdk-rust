//! Resolves IDL type tags for generated methods.

use super::token::builtin_alias_type;
use crate::{
    schema::IdlDocument,
    type_parser::{IdlType, parse_type},
};
use proc_macro2::{Span, TokenStream};
use quote::quote;

/// Generates the output type tag expression for a method return type.
pub(super) fn output_type_tag(source: &str, document: &IdlDocument) -> syn::Result<TokenStream> {
    let ty = parse_type(source, "generated output type").map_err(generation_error)?;
    if let Some(tag) = direct_type_tag(source, document) {
        return Ok(quote!(Some(#tag)));
    }
    if contains_custom_defined_type(&ty) {
        return Ok(quote!(None));
    }
    let canonical = canonical_type_name(&ty, &document.metadata.name);
    let tag = type_name_tag(canonical.as_bytes());
    Ok(quote!(Some(#tag)))
}

/// Hashes a canonical type name into the protocol's stable type tag.
pub(super) fn type_name_tag(bytes: &[u8]) -> u64 {
    let mut hash = 14_695_981_039_346_656_037_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(1_099_511_628_211);
    }
    hash
}

fn direct_type_tag(source: &str, document: &IdlDocument) -> Option<u64> {
    document
        .types
        .iter()
        .find(|type_def| type_def.name == source)
        .map(|type_def| type_def.type_tag)
}

fn contains_custom_defined_type(ty: &IdlType) -> bool {
    match ty {
        IdlType::Defined(name) => builtin_alias_type(name).is_none(),
        IdlType::Vec(inner) | IdlType::Array(inner, _) | IdlType::Option(inner) => {
            contains_custom_defined_type(inner)
        },
        IdlType::Tuple(items) => items.iter().any(contains_custom_defined_type),
        IdlType::Map(key, value) => {
            contains_custom_defined_type(key) || contains_custom_defined_type(value)
        },
        _ => false,
    }
}

fn canonical_type_name(ty: &IdlType, app_name: &str) -> String {
    match ty {
        IdlType::Unit => "()".to_string(),
        IdlType::Bool => "bool".to_string(),
        IdlType::U8 => "u8".to_string(),
        IdlType::U16 => "u16".to_string(),
        IdlType::U32 => "u32".to_string(),
        IdlType::U64 => "u64".to_string(),
        IdlType::U128 => "u128".to_string(),
        IdlType::I8 => "i8".to_string(),
        IdlType::I16 => "i16".to_string(),
        IdlType::I32 => "i32".to_string(),
        IdlType::I64 => "i64".to_string(),
        IdlType::I128 => "i128".to_string(),
        IdlType::String => "alloc::string::String".to_string(),
        IdlType::Address => "milon_crypto::address::Address".to_string(),
        IdlType::Signer => "milon_primitives::signer::Signer".to_string(),
        IdlType::AnySigner => "milon_context::AnySigner".to_string(),
        IdlType::PublicKey => "milon_crypto::publickey::PublicKey".to_string(),
        IdlType::Signature => "milon_crypto::signature::Signature".to_string(),
        IdlType::Bitmap64 => "milon_resource::types::bitmap64::Bitmap64".to_string(),
        IdlType::Bytes => "alloc::vec::Vec<u8>".to_string(),
        IdlType::FixedBytes(len) => format!("[u8; {len}]"),
        IdlType::Vec(inner) => {
            format!("alloc::vec::Vec<{}>", canonical_type_name(inner, app_name))
        },
        IdlType::Array(inner, len) => {
            format!("[{}; {len}]", canonical_type_name(inner, app_name))
        },
        IdlType::Tuple(items) => {
            let items = items
                .iter()
                .map(|item| canonical_type_name(item, app_name))
                .collect::<Vec<_>>();
            if items.len() == 1 {
                format!("({},)", items[0])
            } else {
                format!("({})", items.join(", "))
            }
        },
        IdlType::Option(inner) => {
            format!(
                "core::option::Option<{}>",
                canonical_type_name(inner, app_name)
            )
        },
        IdlType::Map(key, value) => {
            format!(
                "std::collections::hash::map::HashMap<{}, {}>",
                canonical_type_name(key, app_name),
                canonical_type_name(value, app_name)
            )
        },
        IdlType::Defined(name) => match builtin_alias_type(name) {
            Some(alias) => canonical_type_name(&alias, app_name),
            None => format!("milon_app::{app_name}::{app_name}::{name}"),
        },
    }
}

fn generation_error(message: String) -> syn::Error {
    syn::Error::new(Span::call_site(), message)
}
