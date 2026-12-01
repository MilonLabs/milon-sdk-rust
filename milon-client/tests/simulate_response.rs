use milon_client::{
    AccessValue, decode_transaction_response,
    demo::{Label, events::EventCreditApplied},
    idl_core::Address,
    primitives::{B96, B144, B256},
};
use serde::{Serialize, Serializer, ser::SerializeTuple};

struct Tagged<'a, T> {
    type_tag: u64,
    value: &'a T,
}

impl<T: Serialize> Serialize for Tagged<'_, T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut tuple = serializer.serialize_tuple(2)?;
        tuple.serialize_element(&self.type_tag)?;
        tuple.serialize_element(self.value)?;
        tuple.end()
    }
}

#[derive(Serialize)]
enum WireValue<'a> {
    Inline(Tagged<'a, Label>),
}

#[derive(Serialize)]
struct WireAccess<'a> {
    resource_id: B144,
    first_snapshot: Option<WireValue<'a>>,
    last_written: WireValue<'a>,
}

#[derive(Serialize)]
struct WireReceipt<'a> {
    tx_id: B96,
    tx_hash: B256,
    state: u8,
    access: Vec<WireAccess<'a>>,
    events: Vec<Tagged<'a, EventCreditApplied>>,
    error: Option<WireFailure>,
    gas_charged: u64,
}

#[derive(Serialize)]
struct WireFailure {
    code: u16,
    message: String,
    data: Vec<u8>,
}

#[test]
fn decodes_inline_resource_event_and_failure() {
    let pool = Address::from_bytes(&[7; 20]).expect("valid address");
    let label = Label {
        text: "simulate batch credit".to_owned(),
    };
    let label_bytes = postcard::to_allocvec(&Tagged {
        type_tag: Label::TYPE_TAG,
        value: &label,
    })
    .expect("serialize tagged resource");
    let (resource_type_tag, resource_raw) =
        postcard::take_from_bytes::<u64>(&label_bytes).expect("decode resource type tag");
    let (_, resource_remaining) =
        milon_client::idl_core::decode_resource_prefix(resource_type_tag, resource_raw)
            .expect("decode resource prefix");
    assert!(resource_remaining.is_empty());
    let event = EventCreditApplied {
        pool,
        recipient: Address::from_bytes(&[8; 20]).expect("valid address"),
        amount: 42,
    };
    let event_bytes = postcard::to_allocvec(&Tagged {
        type_tag: EventCreditApplied::TYPE_TAG,
        value: &event,
    })
    .expect("serialize tagged event");
    let (event_type_tag, event_raw) =
        postcard::take_from_bytes::<u64>(&event_bytes).expect("decode event type tag");
    let (_, event_remaining) =
        milon_client::idl_core::decode_event_prefix(event_type_tag, event_raw)
            .expect("decode event prefix");
    assert!(event_remaining.is_empty());
    let receipt = WireReceipt {
        tx_id: B96::from([1; 12]),
        tx_hash: B256::from([2; 32]),
        state: 2,
        access: vec![WireAccess {
            resource_id: B144::from([3; 18]),
            first_snapshot: None,
            last_written: WireValue::Inline(Tagged {
                type_tag: Label::TYPE_TAG,
                value: &label,
            }),
        }],
        events: vec![Tagged {
            type_tag: EventCreditApplied::TYPE_TAG,
            value: &event,
        }],
        gas_charged: 42,
        error: Some(WireFailure {
            code: 7,
            message: "rejected".to_owned(),
            data: vec![3, 4, 5],
        }),
    };
    let bytes = postcard::to_allocvec(&receipt).expect("serialize chain receipt wire");
    let decoded = decode_transaction_response(&bytes).expect("decode chain receipt wire");

    assert_eq!(decoded.tx_id, B96::from([1; 12]));
    assert_eq!(decoded.access.len(), 1);
    assert!(matches!(
        decoded.access[0].last_written,
        AccessValue::Inline(ref resource) if resource.name == "Label"
    ));
    assert_eq!(decoded.events[0].event_name, "EventCreditApplied");
    assert_eq!(decoded.error.expect("failure payload").code, 7);
}
