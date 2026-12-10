//! Generates strongly typed IDL methods and dynamic instruction decoders.

use crate::schema::{IdlDocument, IdlInstruction};
use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::Ident;

mod definitions;
mod method_name;
mod methods;
mod resources;
mod token;
mod type_tag;

use definitions::{
    generate_builtin_resource_decoder, generate_event, generate_token_helper, generate_type_def,
};
use method_name::method_struct_ident;
use methods::{gas_payment, generate_method};
use resources::generate_resources;
use token::{rust_type, token_from_source};

/// Generates the complete Rust module represented by an IDL document.
pub(crate) fn generate_document(document: &IdlDocument) -> syn::Result<TokenStream> {
    let type_defs = document
        .types
        .iter()
        .filter(|type_def| type_def.kind != "builtin")
        .map(|type_def| {
            let use_legacy_decoder = !document
                .resources
                .iter()
                .any(|resource| resource.type_tag == type_def.type_tag);
            generate_type_def(type_def, document, use_legacy_decoder)
        })
        .collect::<syn::Result<Vec<_>>>()?;
    let builtin_resource_decoders = document
        .types
        .iter()
        .filter(|type_def| type_def.kind == "builtin")
        .filter(|type_def| {
            !document
                .resources
                .iter()
                .any(|resource| resource.type_tag == type_def.type_tag)
        })
        .map(generate_builtin_resource_decoder)
        .collect::<syn::Result<Vec<_>>>()?;
    let events = document
        .events
        .iter()
        .map(|event| generate_event(event, document))
        .collect::<syn::Result<Vec<_>>>()?;
    let resources = generate_resources(document)?;
    let token_helpers = document
        .types
        .iter()
        .filter(|type_def| type_def.kind != "builtin")
        .map(generate_token_helper)
        .collect::<syn::Result<Vec<_>>>()?;
    let methods = document
        .instructions
        .iter()
        .map(|instruction| generate_method(instruction, document))
        .collect::<syn::Result<Vec<_>>>()?;

    let method_variants = document
        .instructions
        .iter()
        .map(|instruction| generate_method_variant(instruction))
        .collect::<syn::Result<Vec<_>>>()?;
    let decode_arms = document
        .instructions
        .iter()
        .map(|instruction| generate_decode_arm(instruction))
        .collect::<syn::Result<Vec<_>>>()?;
    let wire_decode_arms = document
        .instructions
        .iter()
        .map(|instruction| generate_wire_decode_arm(instruction, document))
        .collect::<syn::Result<Vec<_>>>()?;
    let payment_arms = document
        .instructions
        .iter()
        .filter_map(|instruction| {
            let payment = gas_payment(instruction)?;
            let discriminator =
                u16::try_from(instruction.discriminator).expect("validated discriminator");
            Some(quote!(#discriminator => ::milon_idl_core::GasPayment::#payment))
        })
        .collect();
    let signer_arms = document
        .instructions
        .iter()
        .map(generate_signer_arm)
        .collect();
    let app_error_arms = document
        .errors
        .iter()
        .map(|error| {
            let code = error.code;
            let name = &error.name;
            quote!(#code => Some(#name))
        })
        .collect();

    Ok(generate_document_module(GeneratedDocument {
        module: ident(&document.metadata.name),
        app_id: document.metadata.app_id,
        app_name: &document.metadata.name,
        type_defs,
        builtin_resource_decoders,
        resources,
        events,
        methods,
        token_helpers,
        method_variants,
        decode_arms,
        wire_decode_arms,
        app_error_arms,
        payment_arms,
        signer_arms,
    }))
}

struct GeneratedDocument<'a> {
    module: Ident,
    app_id: u8,
    app_name: &'a str,
    type_defs: Vec<TokenStream>,
    builtin_resource_decoders: Vec<TokenStream>,
    resources: TokenStream,
    events: Vec<TokenStream>,
    methods: Vec<TokenStream>,
    token_helpers: Vec<TokenStream>,
    method_variants: Vec<TokenStream>,
    decode_arms: Vec<TokenStream>,
    wire_decode_arms: Vec<TokenStream>,
    app_error_arms: Vec<TokenStream>,
    payment_arms: Vec<TokenStream>,
    signer_arms: Vec<TokenStream>,
}

fn generate_document_module(generated: GeneratedDocument<'_>) -> TokenStream {
    let GeneratedDocument {
        module,
        app_id,
        app_name,
        type_defs,
        builtin_resource_decoders,
        resources,
        events,
        methods,
        token_helpers,
        method_variants,
        decode_arms,
        wire_decode_arms,
        app_error_arms,
        payment_arms,
        signer_arms,
    } = generated;
    let instruction_decoding =
        generate_instruction_decoding(app_name, token_helpers, decode_arms, wire_decode_arms);

    quote! {
        pub mod #module {
            /// Application identifier encoded in every instruction produced by this module.
            pub const APP_ID: u8 = #app_id;

            /// Returns the symbolic name associated with an application error code.
            pub fn app_error_name(code: u16) -> Option<&'static str> {
                match code {
                    #(#app_error_arms,)*
                    _ => None,
                }
            }

            /// Returns the payment policy for a method discriminator.
            pub fn gas_payment(discriminator: u16) -> ::milon_idl_core::GasPayment {
                match discriminator {
                    #(#payment_arms,)*
                    _ => ::milon_idl_core::GasPayment::Required,
                }
            }

            #(#type_defs)*
            #(#builtin_resource_decoders)*
            #resources
            pub mod events {
                #(#events)*
            }
            #(#methods)*

            #[derive(
                Debug,
                Clone,
                PartialEq,
                Eq,
                ::milon_idl_core::__private::serde::Serialize,
                ::milon_idl_core::__private::serde::Deserialize,
            )]
            #[serde(crate = "::milon_idl_core::__private::serde")]
            /// Generated instruction enum containing all IDL methods.
            pub enum Method {
                #(#method_variants),*
            }

            /// Decodes the business signer roles. An implicit role returns `None`.
            pub fn instruction_signers(
                wire: &[u8],
            ) -> ::milon_idl_core::Result<Option<Vec<::milon_idl_core::Address>>> {
                Ok(match decode_instruction(wire)? {
                    #(#signer_arms),*
                })
            }

            #instruction_decoding
        }
    }
}

fn generate_instruction_decoding(
    app_name: &str,
    token_helpers: Vec<TokenStream>,
    decode_arms: Vec<TokenStream>,
    wire_decode_arms: Vec<TokenStream>,
) -> TokenStream {
    quote! {
        #(#token_helpers)*

        /// Decodes a packed instruction into its generated method enum.
        pub fn decode_instruction(wire: impl AsRef<[u8]>) -> ::milon_idl_core::Result<Method> {
            let wire = wire.as_ref();
            if wire.len() < ::milon_idl_core::MIN_PACKED_INSTRUCTION_LEN {
                return Err(::milon_idl_core::Error::InvalidInstructionFormat);
            }
            if wire.len() > ::milon_idl_core::MAX_PACKED_INSTRUCTION_LEN {
                return Err(::milon_idl_core::Error::InstructionTooLarge(wire.len()));
            }
            let actual = wire.first().copied().ok_or(
                ::milon_idl_core::Error::InvalidInstructionFormat,
            )?;
            if actual != APP_ID {
                return Err(::milon_idl_core::Error::AppIdMismatch {
                    expected: APP_ID,
                    actual,
                });
            }
            let discriminator = u16::from_le_bytes([wire[1], wire[2]]);
            let args = &wire[3..];
            match discriminator {
                #(#wire_decode_arms),*,
                _ => Err(::milon_idl_core::Error::UnknownMethodDiscriminator(
                    APP_ID,
                    discriminator,
                )),
            }
        }

        impl ::milon_idl_core::TypedInstruction for Method {
            fn decode_instruction(wire: impl AsRef<[u8]>) -> ::milon_idl_core::Result<Self> {
                decode_instruction(wire)
            }
        }

        fn __method_to_decoded_instruction(
            method: Method,
        ) -> ::milon_idl_core::DecodedInstruction {
            let (instruction_name, token) = match method {
                #(#decode_arms),*
            };
            ::milon_idl_core::DecodedInstruction {
                app_id: APP_ID,
                app_name: #app_name,
                instruction_name,
                token,
            }
        }

        /// Decodes a packed instruction into the generic representation used by registries.
        pub fn decode_decoded_instruction(
            wire: &[u8],
        ) -> ::milon_idl_core::Result<::milon_idl_core::DecodedInstruction> {
            match decode_instruction(wire) {
                Ok(method) => Ok(__method_to_decoded_instruction(method)),
                Err(::milon_idl_core::Error::UnknownMethodDiscriminator(_, discriminator)) => {
                    Ok(::milon_idl_core::DecodedInstruction {
                        app_id: APP_ID,
                        app_name: #app_name,
                        instruction_name: "Unknown",
                        token: ::milon_idl_core::Token::Unknown {
                            raw_bytes: wire.to_vec(),
                            type_tag: u64::from(discriminator),
                        },
                    })
                },
                Err(error) => Err(error),
            }
        }

        ::milon_idl_core::__private::inventory::submit! {
            ::milon_idl_core::InstructionDecoder {
                app_id: APP_ID,
                app_name: #app_name,
                decode: decode_decoded_instruction,
            }
        }
    }
}

fn generate_wire_decode_arm(
    instruction: &IdlInstruction,
    document: &IdlDocument,
) -> syn::Result<TokenStream> {
    let discriminator = u16::try_from(instruction.discriminator).expect("validated discriminator");
    let method_name = method_struct_ident(instruction, document);
    let variant = ident(&instruction.name);
    let field_names = instruction
        .args
        .iter()
        .map(|arg| ident(&arg.name))
        .collect::<Vec<_>>();
    let value = if field_names.is_empty() {
        quote!(Method::#variant)
    } else {
        quote! {
            {
                let #method_name { #(#field_names),* } = decoded;
                Method::#variant { #(#field_names),* }
            }
        }
    };
    Ok(quote! {
        #discriminator => {
            let (decoded, remaining) =
                ::milon_idl_core::__private::postcard::take_from_bytes::<#method_name>(args)?;
            if !remaining.is_empty() {
                return Err(::milon_idl_core::Error::InvalidInstructionFormat);
            }
            Ok(#value)
        }
    })
}

fn generate_method_variant(instruction: &IdlInstruction) -> syn::Result<TokenStream> {
    let name = ident(&instruction.name);
    if instruction.args.is_empty() {
        return Ok(quote!(#name));
    }
    let fields = instruction
        .args
        .iter()
        .map(|arg| {
            let name = ident(&arg.name);
            let ty = rust_type(&arg.ty)?;
            Ok(quote!(#name: #ty))
        })
        .collect::<syn::Result<Vec<_>>>()?;
    Ok(quote!(#name { #(#fields),* }))
}

fn generate_decode_arm(instruction: &IdlInstruction) -> syn::Result<TokenStream> {
    let name = ident(&instruction.name);
    let instruction_name = &instruction.name;
    let field_names = instruction
        .args
        .iter()
        .map(|arg| ident(&arg.name))
        .collect::<Vec<_>>();
    let fields = instruction
        .args
        .iter()
        .map(|arg| {
            let name = ident(&arg.name);
            let field_name = &arg.name;
            let token = token_from_source(&arg.ty, quote!(#name))?;
            Ok(quote! {
                ::milon_idl_core::NamedToken {
                    name: #field_name,
                    value: #token,
                }
            })
        })
        .collect::<syn::Result<Vec<_>>>()?;
    let pattern = if field_names.is_empty() {
        quote!(Method::#name)
    } else {
        quote!(Method::#name { #(#field_names),* })
    };
    Ok(quote! {
        #pattern => (
            #instruction_name,
            ::milon_idl_core::Token::Struct {
                name: #instruction_name,
                fields: vec![#(#fields),*],
            },
        )
    })
}

pub(super) fn ident(name: &str) -> Ident {
    Ident::new(name, Span::call_site())
}

fn generate_signer_arm(instruction: &IdlInstruction) -> TokenStream {
    let variant = ident(&instruction.name);
    if instruction.args.is_empty() {
        return if instruction.validator || !instruction.signer_lookups.is_empty() {
            quote!(Method::#variant => None)
        } else {
            quote!(Method::#variant => Some(Vec::new()))
        };
    }
    if instruction.validator || !instruction.signer_lookups.is_empty() {
        return quote!(Method::#variant { .. } => None);
    }
    let signers = instruction
        .args
        .iter()
        .filter(|argument| matches!(argument.ty.as_str(), "Signer" | "AnySigner"))
        .map(|argument| ident(&argument.name))
        .collect::<Vec<_>>();
    quote! {
        Method::#variant { #(#signers,)* .. } => {
            let mut owners = vec![#(*#signers.address()),*];
            owners.sort_unstable();
            owners.dedup();
            Some(owners)
        }
    }
}
