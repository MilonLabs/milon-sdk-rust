//! IDL method contracts.

use crate::Result;
use milon_primitives::{Address, PackedInstruction};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Identifies whether an IDL method writes state or only reads state.
pub enum MethodKind {
    /// A state-changing method.
    Write,
    /// A read-only method.
    View,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Describes the account threshold policy for the instruction.
pub enum SigningMode {
    /// Business signers must meet the full threshold.
    PayerAndInstructions,
    /// The business role accepts an individual member of the account.
    InstructionsOnly,
}

/// Gas payment policy declared by the chain IDL.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum GasPayment {
    /// An instruction payer or default payer is required.
    #[default]
    Required,
    /// The application can pay when both explicit payment sources are absent.
    Sponsored,
    /// The instruction incurs no gas charge.
    Exempt,
    /// The transaction requires explicit payment and cannot use application sponsorship.
    Explicit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Marker type for methods that write application state.
pub struct Write;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Marker type for read-only methods.
pub struct View;

/// Describes how an IDL method is identified, signed, packed, and decoded.
pub trait Method: Sized {
    /// Marker type used to distinguish write and view methods at compile time.
    type Kind;
    /// Rust type represented by the method's output.
    type Output;

    /// Application identifier encoded at the start of the packed instruction.
    const APP_ID: u8;
    /// Runtime method category.
    const KIND: MethodKind;
    /// Stable IDL method name.
    const NAME: &'static str;
    /// Optional type tag used to decode the method output.
    const OUTPUT_TYPE_TAG: Option<u64> = None;
    /// Transaction signing mode required by this method.
    const SIGNING_MODE: SigningMode = SigningMode::PayerAndInstructions;

    /// Gas payment policy for this instruction.
    const GAS_PAYMENT: GasPayment = GasPayment::Required;

    /// Returns the business signer addresses when they are all encoded in the method.
    ///
    /// An empty list denotes a method with zero business signers. An implicit signer role
    /// is resolved outside the method and returns `None`.
    fn signer_addresses(&self) -> Option<Vec<Address>> {
        None
    }

    /// Encodes this method into the wire instruction consumed by the chain.
    fn pack(self) -> Result<PackedInstruction>;
}

/// Compile-time capability implemented by state-changing [`Method`] values.
pub trait WriteMethod: Method<Kind = Write> {}

impl<T> WriteMethod for T where T: Method<Kind = Write> {}

/// Compile-time capability implemented by read-only [`Method`] values.
pub trait ViewMethod: Method<Kind = View> {}

impl<T> ViewMethod for T where T: Method<Kind = View> {}

/// Decodes a packed instruction into a concrete Rust instruction type.
pub trait TypedInstruction: Sized {
    /// Decodes the instruction bytes and returns a typed value or an IDL error.
    fn decode_instruction(wire: impl AsRef<[u8]>) -> Result<Self>;
}

/// Provides typed instruction decoding as an extension method on byte buffers.
pub trait DecodeInstruction {
    /// Decodes this byte buffer using the target type's [`TypedInstruction`] implementation.
    fn decode_instruction<T>(&self) -> Result<T>
    where
        T: TypedInstruction;
}

impl<Wire> DecodeInstruction for Wire
where
    Wire: AsRef<[u8]> + ?Sized,
{
    #[inline]
    fn decode_instruction<T>(&self) -> Result<T>
    where
        T: TypedInstruction,
    {
        T::decode_instruction(self.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use milon_primitives::PackedInstruction;

    struct CreateAccount;

    struct AnySignerMethod;

    impl Method for CreateAccount {
        type Kind = Write;
        type Output = ();

        const APP_ID: u8 = 7;
        const KIND: MethodKind = MethodKind::Write;
        const NAME: &'static str = "create_account";

        fn pack(self) -> Result<PackedInstruction> {
            Ok(PackedInstruction::new(vec![Self::APP_ID, 1, 2, 3]))
        }
    }

    impl Method for AnySignerMethod {
        type Kind = Write;
        type Output = ();

        const APP_ID: u8 = 7;
        const KIND: MethodKind = MethodKind::Write;
        const NAME: &'static str = "any_signer_method";
        const SIGNING_MODE: SigningMode = SigningMode::InstructionsOnly;

        fn pack(self) -> Result<PackedInstruction> {
            Ok(PackedInstruction::new(vec![Self::APP_ID, 4, 5, 6]))
        }
    }

    #[test]
    fn method_metadata_is_static_contract() {
        assert_eq!(CreateAccount::APP_ID, 7);
        assert_eq!(CreateAccount::NAME, "create_account");
        assert_eq!(CreateAccount::KIND, MethodKind::Write);
        assert_eq!(
            CreateAccount::SIGNING_MODE,
            SigningMode::PayerAndInstructions
        );
    }

    #[test]
    fn any_signer_first_field_uses_instructions_only_signing_mode() {
        assert_eq!(AnySignerMethod::SIGNING_MODE, SigningMode::InstructionsOnly);
    }

    #[test]
    fn method_pack_returns_packed_instruction() {
        let packed = CreateAccount.pack().unwrap();

        assert_eq!(packed.as_slice(), &[7, 1, 2, 3]);
    }

    #[derive(Debug, PartialEq, Eq)]
    struct TestInstruction(Vec<u8>);

    impl TypedInstruction for TestInstruction {
        fn decode_instruction(wire: impl AsRef<[u8]>) -> Result<Self> {
            Ok(Self(wire.as_ref().to_vec()))
        }
    }

    #[test]
    fn decode_instruction_extension_uses_target_type() {
        let decoded: TestInstruction = [7_u8, 1, 2].decode_instruction().unwrap();

        assert_eq!(decoded, TestInstruction(vec![7, 1, 2]));
    }
}
