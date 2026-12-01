use super::*;
use std::fmt::Display;

fn assert_display_matches<T: std::fmt::Debug + Display>(value: &T, expected: String) {
    assert_eq!(value.to_string(), expected);
}

#[test]
fn receipt_structs_implement_display() {
    let receipt = Receipt::<(), (), u16> {
        tx_id: B96::from([1_u8; 12]),
        tx_hash: B256::from([2_u8; 32]),
        state: 1,
        access: Vec::new(),
        events: Vec::new(),
        error: Some(7),
        gas_charged: 73,
    };
    assert_display_matches(
        &receipt,
        format!(
            "Receipt {{ tx_id: {}, tx_hash: {}, state: {}, access: {:?}, events: {:?}, error: {:?}, gas_charged: {} }}",
            receipt.tx_id,
            receipt.tx_hash,
            receipt.state,
            receipt.access,
            receipt.events,
            receipt.error,
            receipt.gas_charged
        ),
    );

    let access_record = AccessRecord::<()> {
        resource_id: B144::from([3_u8; 18]),
        first_snapshot: None,
        last_written: AccessValue::Inline(()),
    };
    assert_display_matches(
        &access_record,
        format!(
            "AccessRecord {{ resource_id: {}, first_snapshot: {:?}, last_written: {:?} }}",
            access_record.resource_id, access_record.first_snapshot, access_record.last_written
        ),
    );

    let signature = TxSignature {
        signer: Address::default(),
        auth_bit: Bitmap64::default(),
        sig_bit: Bitmap64::default(),
    };
    assert_display_matches(
        &signature,
        format!(
            "TxSignature {{ signer: {}, auth_bit: {:?}, sig_bit: {:?} }}",
            signature.signer, signature.auth_bit, signature.sig_bit
        ),
    );

    let history = TxHistory::<(), (), u16> {
        stamp: 42,
        payer: None,
        signatures: Vec::new(),
        instructions: Vec::new(),
        receipt: Receipt::<(), (), u16> {
            tx_id: B96::from([1_u8; 12]),
            tx_hash: B256::from([2_u8; 32]),
            state: 1,
            access: Vec::new(),
            events: Vec::new(),
            error: None,
            gas_charged: 73,
        },
    };
    assert_display_matches(
        &history,
        format!(
            "TxHistory {{ stamp: {}, payer: {:?}, signatures: {:?}, instructions: {:?}, receipt: {} }}",
            history.stamp, history.payer, history.signatures, history.instructions, history.receipt
        ),
    );

    let failure = TxFailure {
        code: 7,
        message: "rejected".to_owned(),
        data: vec![1, 2, 3],
    };
    assert_display_matches(
        &failure,
        format!(
            "TxFailure {{ code: {}, message: {}, data: {:?} }}",
            failure.code, failure.message, failure.data
        ),
    );
}
