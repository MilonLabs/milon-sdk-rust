//! Length-delimited transaction receipts carried by the Milon gRPC block stream.

use super::{AccessRecord, AccessValue, DecodeError, ResponseDecoder, TxReceipt};
use crate::{B96, B144, B256};
use serde::Deserialize;

#[derive(Deserialize)]
struct StreamReceipt<'a> {
    tx_id: [u8; 12],
    tx_hash: [u8; 32],
    state: u8,
    #[serde(borrow)]
    access: Vec<StreamAccess<'a>>,
    #[serde(borrow)]
    events: Vec<DynamicValue<'a>>,
    error: Option<u16>,
    gas_charged: u64,
}

#[derive(Deserialize)]
struct StreamAccess<'a> {
    hash: [u8; 18],
    resource_id: Option<ResourceId>,
    #[serde(borrow)]
    first_snapshot: Option<PersistedValue<'a>>,
    #[serde(borrow)]
    last_written: PersistedValue<'a>,
}

#[derive(Deserialize)]
struct ResourceId {
    _namespace: [u8; 2],
    _path: Vec<PathSegment>,
    hash: [u8; 18],
}

#[allow(
    dead_code,
    reason = "Serde consumes each resource path segment from the stream"
)]
#[derive(Deserialize)]
enum PathSegment {
    Address([u8; 20]),
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
    Bytes32([u8; 32]),
}

#[derive(Deserialize)]
struct DynamicValue<'a> {
    type_tag: u64,
    body: &'a [u8],
}

#[derive(Deserialize)]
enum PersistedValue<'a> {
    Inline(#[serde(borrow)] DynamicValue<'a>),
    External([u8; 32]),
}

pub(super) fn decode_receipt<Decoder: ResponseDecoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<Option<TxReceipt<Decoder::Resource, Decoder::Event>>, DecodeError<Decoder::Error>> {
    let Ok((receipt, [])) = postcard::take_from_bytes::<StreamReceipt<'_>>(remaining) else {
        return Ok(None);
    };
    // A path-bearing stream access repeats the same hash in its complete identifier.
    if receipt.access.iter().any(|access| {
        access
            .resource_id
            .as_ref()
            .is_some_and(|id| id.hash != access.hash)
    }) {
        return Ok(None);
    }
    let access = receipt
        .access
        .into_iter()
        .map(|access| {
            Ok(AccessRecord {
                resource_id: B144::from(access.hash),
                first_snapshot: access
                    .first_snapshot
                    .map(|value| decode_value(value, decoder))
                    .transpose()?,
                last_written: decode_value(access.last_written, decoder)?,
            })
        })
        .collect::<Result<_, _>>()?;
    let events = receipt
        .events
        .into_iter()
        .map(|value| decoder.decode_event_complete(value.type_tag, value.body))
        .collect::<Result<_, _>>()
        .map_err(DecodeError::Decoder)?;
    *remaining = &[];
    Ok(Some(TxReceipt {
        tx_id: B96::from(receipt.tx_id),
        tx_hash: B256::from(receipt.tx_hash),
        state: receipt.state,
        access,
        events,
        error: receipt.error,
        gas_charged: receipt.gas_charged,
    }))
}

fn decode_value<Decoder: ResponseDecoder>(
    value: PersistedValue<'_>,
    decoder: &Decoder,
) -> Result<AccessValue<Decoder::Resource>, DecodeError<Decoder::Error>> {
    match value {
        PersistedValue::Inline(value) => decoder
            .decode_resource_complete(value.type_tag, value.body)
            .map(AccessValue::Inline)
            .map_err(DecodeError::Decoder),
        PersistedValue::External(hash) => Ok(AccessValue::External(B256::from(hash))),
    }
}
