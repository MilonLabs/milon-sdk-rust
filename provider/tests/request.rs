use milon_crypto::Address;
use milon_idl_core::{Method, MethodKind, SigningMode, Write};
use milon_primitives::{ChainId, PackedInstruction, SigningPlan};
use milon_provider::{ProviderError, TransactionRequest};

struct OrdinaryMethod;

struct AnySignerMethod;

impl Method for OrdinaryMethod {
    type Kind = Write;
    type Output = ();

    const APP_ID: u8 = 1;
    const KIND: MethodKind = MethodKind::Write;
    const NAME: &'static str = "ordinary";

    fn pack(self) -> milon_idl_core::Result<PackedInstruction> {
        Ok(instruction())
    }
}

impl Method for AnySignerMethod {
    type Kind = Write;
    type Output = ();

    const APP_ID: u8 = 1;
    const KIND: MethodKind = MethodKind::Write;
    const NAME: &'static str = "any_signer";
    const SIGNING_MODE: SigningMode = SigningMode::InstructionsOnly;

    fn pack(self) -> milon_idl_core::Result<PackedInstruction> {
        Ok(instruction())
    }
}

fn instruction() -> PackedInstruction {
    PackedInstruction::from(vec![1, 2, 3])
}

#[test]
fn request_preserves_explicit_fields_and_moves_into_transaction() {
    let owner = Address::from_bytes(&[7; 20]).unwrap();
    let request = TransactionRequest::new(vec![instruction()])
        .unwrap()
        .with_chain_id(ChainId::new(9))
        .with_stamp(42)
        .with_payer(owner);
    let transaction = request.into_transaction().unwrap();
    assert_eq!(transaction.chain_id(), ChainId::new(9));
    assert_eq!(transaction.stamp(), 42);
    assert_eq!(transaction.payer, Some(owner));
}

#[test]
fn request_rejects_missing_metadata_and_empty_instructions() {
    assert!(matches!(
        TransactionRequest::new(Vec::new()),
        Err(ProviderError::InvalidTransactionRequest { .. })
    ));
    assert!(matches!(
        TransactionRequest::new(vec![instruction()])
            .unwrap()
            .with_stamp(42)
            .into_transaction(),
        Err(ProviderError::IncompleteTransaction)
    ));
}

#[test]
fn request_rejects_payer_plan_conflict() {
    let plan = SigningPlan::new(Address::from_bytes(&[1; 20]).unwrap());
    let result = TransactionRequest::new(vec![instruction()])
        .unwrap()
        .with_chain_id(ChainId::new(9))
        .with_stamp(42)
        .with_payer(Address::from_bytes(&[2; 20]).unwrap())
        .with_signing_plan(plan)
        .into_transaction();
    assert!(matches!(
        result,
        Err(ProviderError::InvalidTransactionRequest { .. })
    ));
}

#[test]
fn request_from_method_preserves_signing_mode() {
    assert_eq!(
        TransactionRequest::from_method(OrdinaryMethod)
            .unwrap()
            .signing_mode(),
        SigningMode::PayerAndInstructions
    );
    assert_eq!(
        TransactionRequest::from_method(AnySignerMethod)
            .unwrap()
            .signing_mode(),
        SigningMode::InstructionsOnly
    );
}
