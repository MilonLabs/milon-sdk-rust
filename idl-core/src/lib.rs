//! Core runtime APIs for Milon IDL.

mod decoded;
mod error;
mod method;
mod registry;
mod token;
mod view_output;

pub use decoded::{DecodedEvent, DecodedInstruction, DecodedResource};
pub use error::{Error, Result};
pub use method::{
    DecodeInstruction, GasPayment, Method, MethodKind, SigningMode, TypedInstruction, View,
    ViewMethod, Write, WriteMethod,
};
pub use milon_crypto::{Address, PublicKey, signature::Signature};
pub use milon_primitives::{
    AnySigner, B96, B144, B256, Bitmap64, Bytes, FixedBytes, MAX_PACKED_INSTRUCTION_LEN,
    MIN_PACKED_INSTRUCTION_LEN, PackedInstruction, Signer,
};
pub use registry::{
    DecodeEventFn, DecodeEventPrefixFn, DecodeInstructionFn, DecodeResourceFn,
    DecodeResourcePrefixFn, EventDecoder, EventPrefixDecoder, InstructionDecoder, ResourceDecoder,
    ResourcePrefixDecoder, decode_event, decode_event_prefix, decode_instruction, decode_resource,
    decode_resource_prefix,
};
pub use token::{
    Detokenize, EnumFields, EnumFieldsRef, InvalidOutputType, NamedToken, NamedTokenRef, Token,
    TokenRef, Tokenizable,
};
pub use view_output::{
    DecodeViewOutputFn, ViewOutputDecoder, decode_view_output, decode_view_output_by_discriminator,
};

pub mod __private {
    pub use inventory;
    pub use postcard;
    pub use serde;
}

#[cfg(test)]
mod tests {
    use super::{Detokenize, Token, Tokenizable};

    #[test]
    fn conversion_traits_are_reexported_by_idl_core() {
        assert_eq!(
            u8::from_tokens(vec![Token::U8(8)]).unwrap().into_token(),
            Token::U8(8)
        );
    }
}
