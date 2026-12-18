//! Generates typed method bindings and their signing metadata.

use super::{
    ident,
    method_name::method_struct_ident,
    token::{rust_type, token_from_source},
    type_tag::output_type_tag,
};
use crate::schema::{IdlDocument, IdlInstruction};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::Ident;

pub(super) fn generate_method(
    instruction: &IdlInstruction,
    document: &IdlDocument,
) -> syn::Result<TokenStream> {
    let name = method_struct_ident(instruction, document);
    let app_name = &document.metadata.name;
    let discriminator = u16::try_from(instruction.discriminator).expect("validated discriminator");
    let fields = instruction
        .args
        .iter()
        .map(|arg| {
            let name = ident(&arg.name);
            let ty = rust_type(&arg.ty)?;
            Ok(quote!(pub #name: #ty))
        })
        .collect::<syn::Result<Vec<_>>>()?;
    let output = instruction
        .returns
        .as_ref()
        .map_or_else(|| Ok(quote!(())), |returns| rust_type(&returns.ty))?;
    let output_type_tag = instruction.returns.as_ref().map_or_else(
        || Ok(quote!(None)),
        |returns| output_type_tag(&returns.ty, document),
    )?;
    let method_kind = match instruction.kind.as_str() {
        "entry" | "write" => quote!(::milon_idl_core::MethodKind::Write),
        "view" => quote!(::milon_idl_core::MethodKind::View),
        _ => unreachable!("validated instruction kind"),
    };
    let kind_type = match instruction.kind.as_str() {
        "entry" | "write" => quote!(::milon_idl_core::Write),
        "view" => quote!(::milon_idl_core::View),
        _ => unreachable!("validated instruction kind"),
    };
    let signers = instruction
        .args
        .iter()
        .filter(|arg| matches!(arg.ty.as_str(), "Signer" | "AnySigner"))
        .collect::<Vec<_>>();
    let signing_mode = if !signers.is_empty() && signers.iter().all(|arg| arg.ty == "AnySigner") {
        quote!(::milon_idl_core::SigningMode::InstructionsOnly)
    } else {
        quote!(::milon_idl_core::SigningMode::PayerAndInstructions)
    };
    let payment = gas_payment(instruction).unwrap_or_else(|| format_ident!("Required"));
    let signer_addresses = if instruction.validator || !instruction.signer_lookups.is_empty() {
        quote!(None)
    } else {
        let fields = signers.iter().map(|arg| ident(&arg.name));
        quote! {
            let mut addresses = vec![#(*self.#fields.address()),*];
            addresses.sort_unstable();
            addresses.dedup();
            Some(addresses)
        }
    };
    let instruction_name = &instruction.name;
    let declaration = if fields.is_empty() {
        quote!(pub struct #name;)
    } else {
        quote!(pub struct #name { #(#fields),* })
    };
    let view_output_decoder = generate_view_output_decoder(instruction, discriminator, app_name)?;

    Ok(quote! {
        #[derive(
            Debug,
            Clone,
            PartialEq,
            Eq,
            ::milon_idl_core::__private::serde::Serialize,
            ::milon_idl_core::__private::serde::Deserialize,
        )]
        #[serde(crate = "::milon_idl_core::__private::serde")]
        #[doc = concat!("Generated instruction type for `", #instruction_name, "`.")]
        #declaration

        impl ::milon_idl_core::Method for #name {
            type Kind = #kind_type;
            type Output = #output;

            const APP_ID: u8 = APP_ID;
            const NAME: &'static str = #instruction_name;
            const KIND: ::milon_idl_core::MethodKind = #method_kind;
            const OUTPUT_TYPE_TAG: Option<u64> = #output_type_tag;
            const SIGNING_MODE: ::milon_idl_core::SigningMode = #signing_mode;
            const GAS_PAYMENT: ::milon_idl_core::GasPayment = ::milon_idl_core::GasPayment::#payment;

            fn signer_addresses(&self) -> Option<Vec<::milon_idl_core::Address>> {
                #signer_addresses
            }

            /// Serializes this method into the wire-format packed instruction.
            fn pack(self) -> ::milon_idl_core::Result<::milon_idl_core::PackedInstruction> {
                let payload = ::milon_idl_core::__private::postcard::to_allocvec(&self)?;
                let wire_len = payload.len() + 3;
                if wire_len > ::milon_idl_core::MAX_PACKED_INSTRUCTION_LEN {
                    return Err(::milon_idl_core::Error::InstructionTooLarge(wire_len));
                }
                let mut wire = Vec::with_capacity(wire_len);
                wire.push(APP_ID);
                wire.extend_from_slice(&#discriminator.to_le_bytes());
                wire.extend_from_slice(&payload);
                Ok(::milon_idl_core::PackedInstruction::new(wire))
            }
        }

        #view_output_decoder
    })
}

fn generate_view_output_decoder(
    instruction: &IdlInstruction,
    discriminator: u16,
    app_name: &str,
) -> syn::Result<TokenStream> {
    if instruction.kind != "view" || instruction.skip_view_output_registration {
        return Ok(TokenStream::new());
    }
    let decoder = format_ident!("__decode_view_output_{}", instruction.name.to_lowercase());
    let instruction_name = &instruction.name;
    let token = if let Some(returns) = &instruction.returns {
        let output = rust_type(&returns.ty)?;
        let token = token_from_source(&returns.ty, quote!(value))?;
        quote! {
            let value: #output = ::milon_idl_core::__private::postcard::from_bytes(bytes)?;
            #token
        }
    } else {
        quote!(::milon_idl_core::Token::Unit)
    };
    Ok(quote! {
        fn #decoder(bytes: &[u8]) -> ::milon_idl_core::Result<::milon_idl_core::Token> {
            Ok({ #token })
        }

        ::milon_idl_core::__private::inventory::submit! {
            ::milon_idl_core::ViewOutputDecoder {
                app_id: APP_ID,
                discriminator: #discriminator,
                app_name: #app_name,
                instruction_name: #instruction_name,
                decode: #decoder,
            }
        }
    })
}

pub(super) fn gas_payment(instruction: &IdlInstruction) -> Option<Ident> {
    let name = if instruction.validator {
        "Exempt"
    } else if instruction.explicit_payment {
        "Explicit"
    } else if instruction.sponsor {
        "Sponsored"
    } else {
        return None;
    };
    Some(format_ident!("{name}"))
}
