//! Decodes batch transaction history responses.

use crate::{ApiFailure, ProviderError};
use milon_idl_core::{self as idl_core};
use milon_primitives::{ResponseDecoder, TxHistory, decode_transaction_history_prefix};
use serde::de::DeserializeOwned;
use std::fmt::Display;

pub(super) fn decode_batch_transaction_histories<Decoder>(
    bytes: &[u8],
    decoder: &Decoder,
) -> Result<Vec<Result<TxHistory<Decoder::Resource, Decoder::Event>, ApiFailure>>, ProviderError>
where
    Decoder: ResponseDecoder,
    Decoder::Error: Display,
{
    let mut remaining = bytes;
    let result_count: usize = take(&mut remaining)?;
    if result_count > remaining.len() {
        return Err(invalid_response(
            "batch result count exceeds encoded response size",
        ));
    }

    let mut results = Vec::with_capacity(result_count);
    for _ in 0..result_count {
        let variant: u32 = take(&mut remaining)?;
        match variant {
            0 => {
                let (history, rest) = decode_transaction_history_prefix(remaining, decoder)
                    .map_err(|error| {
                        invalid_response(format!("invalid transaction history: {error}"))
                    })?;
                remaining = rest;
                results.push(Ok(history));
            },
            1 => results.push(Err(take(&mut remaining)?)),
            _ => return Err(invalid_response("invalid batch result variant")),
        }
    }
    if !remaining.is_empty() {
        return Err(invalid_response(format!(
            "batch response has {} trailing bytes",
            remaining.len()
        )));
    }
    Ok(results)
}

pub(crate) struct TransactionHistoryDecoder;

impl ResponseDecoder for TransactionHistoryDecoder {
    type Error = idl_core::Error;
    type Event = idl_core::DecodedEvent;
    type Resource = idl_core::DecodedResource;

    fn decode_resource<'a>(
        &self,
        type_tag: u64,
        bytes: &'a [u8],
    ) -> Result<(Self::Resource, &'a [u8]), Self::Error> {
        idl_core::decode_resource_prefix(type_tag, bytes)
    }

    fn decode_resource_complete(
        &self,
        type_tag: u64,
        bytes: &[u8],
    ) -> Result<Self::Resource, Self::Error> {
        idl_core::decode_resource(type_tag, bytes)
    }

    fn decode_event<'a>(
        &self,
        type_tag: u64,
        bytes: &'a [u8],
    ) -> Result<(Self::Event, &'a [u8]), Self::Error> {
        idl_core::decode_event_prefix(type_tag, bytes)
    }

    fn decode_event_complete(
        &self,
        type_tag: u64,
        bytes: &[u8],
    ) -> Result<Self::Event, Self::Error> {
        idl_core::decode_event(type_tag, bytes)
    }
}

fn take<T: DeserializeOwned>(remaining: &mut &[u8]) -> Result<T, ProviderError> {
    let (value, rest) = postcard::take_from_bytes(remaining).map_err(ProviderError::Decode)?;
    *remaining = rest;
    Ok(value)
}

fn invalid_response(message: impl Into<String>) -> ProviderError {
    ProviderError::InvalidResponse {
        message: message.into(),
    }
}
