use milon_client::{DecodeError, decode_transaction_response};
use milon_crypto::Address;

// Postcard output from the node's FramedSimulateReceipt at Milon revision 53549db9.
const SUCCESS: &[u8] = include_bytes!("fixtures/simulation/success.postcard");
const FAILURE: &[u8] = include_bytes!("fixtures/simulation/failure.postcard");
const EMPTY_SIGNERS: &[u8] = include_bytes!("fixtures/simulation/empty-signers.postcard");

#[test]
fn decodes_current_chain_simulation_with_pq_requirements() {
    let decoded = decode_transaction_response(SUCCESS).unwrap();
    assert_eq!(decoded.gas_charged, 73);
    assert_eq!(decoded.events.len(), 1);
    assert_eq!(decoded.events[0].event_name, "EventCreditApplied");
    assert_eq!(decoded.signers.len(), 2);
    assert!(!decoded.signers[0].requires_pq_signature);
    assert!(decoded.signers[1].requires_pq_signature);
    assert_eq!(
        decoded.signers[1].address,
        Address::from_bytes(&[2; 20]).unwrap()
    );
}

#[test]
fn current_simulation_requires_complete_metadata_and_rejects_trailing_bytes() {
    let wire = SUCCESS;
    assert!(decode_transaction_response(&wire[..wire.len() - 1]).is_err());
    let mut extended = wire.to_vec();
    extended.push(0);
    assert!(matches!(
        decode_transaction_response(&extended),
        Err(DecodeError::TrailingBytes { .. })
    ));
}

#[test]
fn empty_current_metadata_and_old_framed_receipts_are_supported() {
    let mut wire = EMPTY_SIGNERS.to_vec();
    assert!(
        decode_transaction_response(&wire)
            .unwrap()
            .signers
            .is_empty()
    );
    wire.pop(); // Remove version 2's empty signer vector.
    assert!(decode_transaction_response(&wire).is_err());
    wire[4] = 1;
    assert!(
        decode_transaction_response(&wire)
            .unwrap()
            .signers
            .is_empty()
    );
    wire[4] = 3;
    assert!(matches!(
        decode_transaction_response(&wire),
        Err(DecodeError::InvalidVariant {
            field: "dynamic_wire_version",
            variant: 3
        })
    ));
}

#[test]
fn failed_simulation_keeps_pq_requirements_and_error_payload() {
    let decoded = decode_transaction_response(FAILURE).unwrap();
    let error = decoded.error.unwrap();
    assert_eq!(
        milon_client::idls::app_err::get_app_err(error.code)
            .unwrap()
            .name,
        "PqSignatureRequired"
    );
    assert_eq!(error.message, "PQ authorization required");
    assert_eq!(error.data, [7, 8]);
    assert!(decoded.signers[1].requires_pq_signature);
}
