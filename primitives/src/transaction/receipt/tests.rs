use super::{
    AccessValue, DecodeError, FRAMED_DYNAMIC_WIRE_MAGIC, Receipt, ResponseDecoder, TxSignature,
    decode_simulate_transaction_response, decode_transaction_history,
    decode_transaction_history_prefix,
};
use crate::{Address, B256, Bitmap64, PackedInstruction};
use serde::Serialize;

const TYPE_TAG: u64 = 9;

#[derive(Serialize)]
struct WireTxHistory {
    stamp: u64,
    payer: Option<u8>,
    signatures: Vec<TxSignature>,
    instructions: Vec<PackedInstruction>,
    receipt: WireTxReceipt,
}

#[derive(Serialize)]
struct WireTxReceipt {
    tx_id: [u8; 12],
    tx_hash: [u8; 32],
    state: u8,
    access: Vec<WireAccessRecord>,
    events: Vec<TaggedValue>,
    error: Option<u16>,
    gas_charged: u64,
}

#[derive(Serialize)]
struct WireAccessRecord {
    resource_id: [u8; 18],
    first_snapshot: Option<WirePersistedValue>,
    last_written: WirePersistedValue,
}

#[derive(Serialize)]
enum WirePersistedValue {
    Inline(TaggedValue),
    External([u8; 32]),
}

#[derive(Clone, Copy, Serialize)]
struct TaggedValue(u64, u64);

#[derive(Debug, Clone, PartialEq, Eq)]
enum OpaqueValue {
    Known(u64),
    Unknown { type_tag: u64, raw_bytes: Vec<u8> },
}

struct ForwardDecoder;

impl ResponseDecoder for ForwardDecoder {
    type Error = postcard::Error;
    type Event = OpaqueValue;
    type Resource = OpaqueValue;

    fn decode_resource<'a>(
        &self,
        type_tag: u64,
        bytes: &'a [u8],
    ) -> Result<(Self::Resource, &'a [u8]), Self::Error> {
        if type_tag == TYPE_TAG {
            let (value, remaining) = postcard::take_from_bytes(bytes)?;
            Ok((OpaqueValue::Known(value), remaining))
        } else {
            Ok((
                OpaqueValue::Unknown {
                    type_tag,
                    raw_bytes: bytes.to_vec(),
                },
                &[],
            ))
        }
    }

    fn decode_event<'a>(
        &self,
        type_tag: u64,
        bytes: &'a [u8],
    ) -> Result<(Self::Event, &'a [u8]), Self::Error> {
        self.decode_resource(type_tag, bytes)
    }
}

struct U64Decoder;

impl ResponseDecoder for U64Decoder {
    type Error = postcard::Error;
    type Event = u64;
    type Resource = u64;

    fn decode_resource<'a>(
        &self,
        type_tag: u64,
        bytes: &'a [u8],
    ) -> Result<(Self::Resource, &'a [u8]), Self::Error> {
        assert_eq!(type_tag, TYPE_TAG);
        postcard::take_from_bytes(bytes)
    }

    fn decode_event<'a>(
        &self,
        type_tag: u64,
        bytes: &'a [u8],
    ) -> Result<(Self::Event, &'a [u8]), Self::Error> {
        assert_eq!(type_tag, TYPE_TAG);
        postcard::take_from_bytes(bytes)
    }
}

#[test]
fn tx_history_decodes_chain_persistence_wire_layout() {
    let signer = Address::from_bytes(&[4; 20]).expect("address");
    let history = WireTxHistory {
        stamp: 42,
        payer: Some(0),
        signatures: vec![TxSignature {
            signer,
            auth_bit: Bitmap64::from_raw(3),
            sig_bit: Bitmap64::from_raw(5),
        }],
        instructions: vec![PackedInstruction::new(vec![1, 2, 3])],
        receipt: WireTxReceipt {
            tx_id: [6_u8; 12],
            tx_hash: [7_u8; 32],
            state: 1,
            access: vec![
                WireAccessRecord {
                    resource_id: [3_u8; 18],
                    first_snapshot: None,
                    last_written: WirePersistedValue::Inline(TaggedValue(TYPE_TAG, 11)),
                },
                WireAccessRecord {
                    resource_id: [4_u8; 18],
                    first_snapshot: Some(WirePersistedValue::External([5_u8; 32])),
                    last_written: WirePersistedValue::External([8_u8; 32]),
                },
            ],
            events: vec![TaggedValue(TYPE_TAG, 22)],
            error: None,
            gas_charged: 73,
        },
    };

    // The node serializes TxHistory as (TxHistoryType::Base, body).
    let wire = postcard::to_allocvec(&(0_u8, &history)).expect("encode chain tx history");
    let decoded = decode_transaction_history(&wire, &U64Decoder).expect("decode tx history");
    let receipt: Receipt<u64, u64, u16> = decoded.receipt;

    assert_eq!(decoded.stamp, 42);
    assert_eq!(decoded.payer, Some(0));
    assert_eq!(decoded.signatures[0].signer, signer);
    assert_eq!(decoded.instructions[0].as_ref(), &[1, 2, 3]);
    assert_eq!(receipt.tx_id.as_array(), &[6_u8; 12]);
    assert_eq!(receipt.tx_hash, B256::from([7_u8; 32]));
    assert_eq!(receipt.access[0].last_written, AccessValue::Inline(11));
    assert_eq!(
        receipt.access[1].first_snapshot,
        Some(AccessValue::External(B256::from([5_u8; 32])))
    );
    assert_eq!(receipt.events, vec![22]);
    assert_eq!(receipt.gas_charged, 73);
}

fn typed_history_wire(stamp: u64) -> Vec<u8> {
    postcard::to_allocvec(&(0_u8, WireTxHistory {
        stamp,
        payer: None,
        signatures: Vec::new(),
        instructions: Vec::new(),
        receipt: WireTxReceipt {
            tx_id: [6; 12],
            tx_hash: [7; 32],
            state: 2,
            access: Vec::new(),
            events: Vec::new(),
            error: Some(27),
            gas_charged: 0,
        },
    }))
    .expect("encode typed history")
}

#[test]
fn typed_history_prefix_preserves_next_record() {
    for stamp in [0, 42, 1_794_538_903_000] {
        let mut wire = typed_history_wire(stamp);
        let next = typed_history_wire(stamp + 1);
        wire.extend_from_slice(&next);

        let (history, remaining) =
            decode_transaction_history_prefix(&wire, &U64Decoder).expect("decode first history");
        assert_eq!(history.stamp, stamp);
        assert_eq!(history.payer, None);
        assert_eq!(history.receipt.error, Some(27));
        assert_eq!(remaining, next);
        let history =
            decode_transaction_history(remaining, &U64Decoder).expect("decode next history");
        assert_eq!(history.stamp, stamp + 1);
        assert!(matches!(
            decode_transaction_history(&wire, &U64Decoder),
            Err(DecodeError::TrailingBytes { remaining }) if remaining == next.len()
        ));
    }
}

#[test]
fn typed_history_rejects_unknown_formats_and_truncated_input() {
    for variant in [1, 0x7F, 0xFF] {
        let mut wire = typed_history_wire(42);
        wire[0] = variant;
        assert!(matches!(
            decode_transaction_history(&wire, &U64Decoder),
            Err(DecodeError::InvalidVariant { field: "history_type", variant: actual })
                if actual == variant
        ));
    }
    for wire in [&[][..], &[0][..]] {
        assert!(matches!(
            decode_transaction_history(wire, &U64Decoder),
            Err(DecodeError::Postcard(
                postcard::Error::DeserializeUnexpectedEnd
            ))
        ));
    }
}

#[test]
fn framed_history_preserves_unknown_dynamic_values_and_continues() {
    #[derive(Serialize)]
    struct FramedHistory {
        magic: [u8; 4],
        version: u8,
        stamp: u64,
        payer: Option<u8>,
        signatures: Vec<TxSignature>,
        instructions: Vec<PackedInstruction>,
        receipt: FramedReceipt,
    }

    #[derive(Serialize)]
    struct FramedReceipt {
        tx_id: [u8; 12],
        tx_hash: [u8; 32],
        state: u8,
        access: Vec<FramedAccess>,
        events: Vec<TaggedBytes>,
        error: Option<u16>,
        gas_charged: u64,
    }

    #[derive(Serialize)]
    struct FramedAccess {
        resource_id: [u8; 18],
        first_snapshot: Option<FramedValue>,
        last_written: FramedValue,
    }

    #[derive(Serialize)]
    enum FramedValue {
        Inline(TaggedBytes),
    }

    #[derive(Serialize)]
    struct TaggedBytes(u64, Vec<u8>);

    let history = FramedHistory {
        magic: *FRAMED_DYNAMIC_WIRE_MAGIC,
        version: 1,
        stamp: 42,
        payer: None,
        signatures: Vec::new(),
        instructions: Vec::new(),
        receipt: FramedReceipt {
            tx_id: [6; 12],
            tx_hash: [7; 32],
            state: 1,
            access: vec![FramedAccess {
                resource_id: [3; 18],
                first_snapshot: None,
                last_written: FramedValue::Inline(TaggedBytes(0xBAD, vec![1, 2, 3])),
            }],
            events: vec![TaggedBytes(0xDAD, vec![4, 5])],
            error: None,
            gas_charged: 73,
        },
    };

    let wire = postcard::to_allocvec(&history).unwrap();
    let decoded = decode_transaction_history(&wire, &ForwardDecoder).unwrap();

    assert_eq!(decoded.stamp, 42);
    assert_eq!(
        decoded.receipt.access[0].last_written,
        AccessValue::Inline(OpaqueValue::Unknown {
            type_tag: 0xBAD,
            raw_bytes: vec![1, 2, 3],
        })
    );
    assert_eq!(decoded.receipt.events, vec![OpaqueValue::Unknown {
        type_tag: 0xDAD,
        raw_bytes: vec![4, 5],
    }]);
}

#[test]
fn simulate_receipt_decodes_gas_charged() {
    let receipt = WireTxReceipt {
        tx_id: [6_u8; 12],
        tx_hash: [7_u8; 32],
        state: 1,
        access: Vec::new(),
        events: Vec::new(),
        error: None,
        gas_charged: 73,
    };

    let wire = postcard::to_allocvec(&receipt).expect("encode chain simulate receipt");
    let decoded =
        decode_simulate_transaction_response(&wire, &U64Decoder).expect("decode simulate receipt");

    assert_eq!(decoded.gas_charged, 73);
}
