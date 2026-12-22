use super::{framed::*, *};

/// Decodes the receipt returned by transaction simulation.
pub fn decode_simulate_transaction_response<Decoder>(
    bytes: &[u8],
    decoder: &Decoder,
) -> ResponseDecodeResult<Decoder>
where
    Decoder: ResponseDecoder,
{
    if bytes.starts_with(FRAMED_DYNAMIC_WIRE_MAGIC) {
        return decode_framed_simulate_transaction_response(bytes, decoder);
    }
    decode_legacy_simulate_transaction_response(bytes, decoder)
}

pub(super) fn decode_legacy_simulate_transaction_response<Decoder>(
    bytes: &[u8],
    decoder: &Decoder,
) -> ResponseDecodeResult<Decoder>
where
    Decoder: ResponseDecoder,
{
    let mut remaining = bytes;
    let tx_id = B96::from(take_fixed::<12, Decoder::Error>(&mut remaining)?);
    let tx_hash = B256::from(take_fixed::<32, Decoder::Error>(&mut remaining)?);
    let state = take(&mut remaining)?;
    let access_len: usize = take(&mut remaining)?;
    let mut access = Vec::new();
    for _ in 0..access_len {
        access.push(decode_access_record(&mut remaining, decoder)?);
    }
    let events_len: usize = take(&mut remaining)?;
    let mut events = Vec::new();
    for _ in 0..events_len {
        events.push(decode_event(&mut remaining, decoder)?);
    }
    let error = decode_optional_failure(&mut remaining)?;
    let gas_charged = take(&mut remaining)?;
    if !remaining.is_empty() {
        return Err(DecodeError::TrailingBytes {
            remaining: remaining.len(),
        });
    }
    Ok(SimulationReceipt {
        tx_id,
        tx_hash,
        state,
        access,
        events,
        error,
        gas_charged,
        signers: Vec::new(),
    })
}

/// Decodes persisted transaction history and its typed resource and event values.
///
/// Node histories include a `TxHistoryType` byte (`0x00` for Base) before the
/// postcard body. The `MSDK` framed format is also supported. Unprefixed postcard
/// histories cannot be reliably distinguished from typed histories.
pub fn decode_transaction_history<Decoder>(
    bytes: &[u8],
    decoder: &Decoder,
) -> Result<TxHistory<Decoder::Resource, Decoder::Event>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    let (history, remaining) = decode_history_prefix(bytes, decoder, true)?;
    ensure_empty(remaining).map_err(|remaining| DecodeError::TrailingBytes { remaining })?;
    Ok(history)
}

/// Decodes one persisted transaction history and returns the unconsumed bytes.
///
/// This is useful for decoding transaction histories embedded in a batch response.
pub fn decode_transaction_history_prefix<'a, Decoder>(
    bytes: &'a [u8],
    decoder: &Decoder,
) -> Result<(TxHistory<Decoder::Resource, Decoder::Event>, &'a [u8]), DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    decode_history_prefix(bytes, decoder, false)
}

fn decode_history_prefix<'a, Decoder>(
    bytes: &'a [u8],
    decoder: &Decoder,
    complete_record: bool,
) -> Result<(TxHistory<Decoder::Resource, Decoder::Event>, &'a [u8]), DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    let mut remaining = bytes;
    let history = if remaining.starts_with(FRAMED_DYNAMIC_WIRE_MAGIC) {
        decode_framed_transaction_history_prefix(&mut remaining, decoder, complete_record)?
    } else {
        // TxHistory and TxHistoryRef both serialize the type byte, including
        // when embedded in a batch. Consume it before reading the stamp.
        let variant = take::<u8, Decoder::Error>(&mut remaining)?;
        if variant != 0 {
            return Err(DecodeError::InvalidVariant {
                field: "history_type",
                variant,
            });
        }
        decode_base_transaction_history_prefix(&mut remaining, decoder)?
    };
    Ok((history, remaining))
}

fn decode_base_transaction_history_prefix<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<TxHistory<Decoder::Resource, Decoder::Event>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    let stamp = take(remaining)?;
    let payer = take(remaining)?;
    let signatures = decode_history_signatures(remaining)?;
    let instructions = take(remaining)?;
    let receipt = decode_persistent_receipt(remaining, decoder)?;
    Ok(TxHistory {
        stamp,
        payer,
        signatures,
        instructions,
        receipt,
    })
}

pub(super) fn decode_history_signatures<DecoderError>(
    remaining: &mut &[u8],
) -> Result<Vec<TxSignature>, DecodeError<DecoderError>> {
    let signatures_len: usize = take(remaining)?;
    let mut signatures = Vec::with_capacity(signatures_len);
    for _ in 0..signatures_len {
        signatures.push(TxSignature {
            signer: take(remaining)?,
            auth_bit: take(remaining)?,
            sig_bit: take(remaining)?,
        });
    }
    Ok(signatures)
}

pub(super) fn decode_persistent_receipt<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<TxReceipt<Decoder::Resource, Decoder::Event>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    let tx_id = B96::from(take_fixed::<12, Decoder::Error>(remaining)?);
    let tx_hash = B256::from(take_fixed::<32, Decoder::Error>(remaining)?);
    let state = take(remaining)?;
    let access_len: usize = take(remaining)?;
    let mut access = Vec::with_capacity(access_len);
    for _ in 0..access_len {
        access.push(decode_persistent_access_record(remaining, decoder)?);
    }
    let events_len: usize = take(remaining)?;
    let mut events = Vec::with_capacity(events_len);
    for _ in 0..events_len {
        events.push(decode_erased_event(remaining, decoder)?);
    }
    let error = take(remaining)?;
    let gas_charged = take(remaining)?;
    Ok(TxReceipt {
        tx_id,
        tx_hash,
        state,
        access,
        events,
        error,
        gas_charged,
    })
}

pub(super) fn decode_persistent_access_record<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<AccessRecord<Decoder::Resource>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    Ok(AccessRecord {
        resource_id: B144::from(take_fixed::<18, Decoder::Error>(remaining)?),
        first_snapshot: decode_optional_persisted_value(remaining, decoder)?,
        last_written: decode_persisted_value(remaining, decoder)?,
    })
}

pub(super) fn decode_optional_persisted_value<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<Option<AccessValue<Decoder::Resource>>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    match take::<u8, Decoder::Error>(remaining)? {
        0 => Ok(None),
        1 => decode_persisted_value(remaining, decoder).map(Some),
        variant => Err(DecodeError::InvalidVariant {
            field: "first_snapshot",
            variant,
        }),
    }
}

pub(super) fn decode_persisted_value<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<AccessValue<Decoder::Resource>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    match take::<u8, Decoder::Error>(remaining)? {
        0 => decode_erased_resource(remaining, decoder).map(AccessValue::Inline),
        1 => Ok(AccessValue::External(B256::from(take_fixed::<
            32,
            Decoder::Error,
        >(remaining)?))),
        variant => Err(DecodeError::InvalidVariant {
            field: "persisted_value",
            variant,
        }),
    }
}

pub(super) fn decode_erased_resource<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<Decoder::Resource, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    let type_tag = take(remaining)?;
    let (resource, rest) = decoder
        .decode_resource(type_tag, remaining)
        .map_err(DecodeError::Decoder)?;
    *remaining = rest;
    Ok(resource)
}

pub(super) fn decode_erased_event<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<Decoder::Event, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    let type_tag = take(remaining)?;
    let (event, rest) = decoder
        .decode_event(type_tag, remaining)
        .map_err(DecodeError::Decoder)?;
    *remaining = rest;
    Ok(event)
}

pub(super) fn decode_access_record<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<AccessRecord<Decoder::Resource>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    Ok(AccessRecord {
        resource_id: B144::from(take_fixed::<18, Decoder::Error>(remaining)?),
        first_snapshot: decode_optional_value(remaining, decoder)?,
        last_written: decode_value(remaining, decoder)?,
    })
}

pub(super) fn decode_optional_value<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<Option<AccessValue<Decoder::Resource>>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    match take::<u8, Decoder::Error>(remaining)? {
        0 => Ok(None),
        1 => decode_value(remaining, decoder).map(Some),
        variant => Err(DecodeError::InvalidVariant {
            field: "first_snapshot",
            variant,
        }),
    }
}

pub(super) fn decode_value<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<AccessValue<Decoder::Resource>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    match take::<u8, Decoder::Error>(remaining)? {
        0 => {
            let type_tag = take(remaining)?;
            let (resource, rest) = decoder
                .decode_resource(type_tag, remaining)
                .map_err(DecodeError::Decoder)?;
            *remaining = rest;
            Ok(AccessValue::Inline(resource))
        },
        1 => Ok(AccessValue::External(B256::from(take_fixed::<
            32,
            Decoder::Error,
        >(remaining)?))),
        variant => Err(DecodeError::InvalidVariant {
            field: "persisted_value",
            variant,
        }),
    }
}

pub(super) fn decode_event<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<Decoder::Event, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    let type_tag = take(remaining)?;
    let (event, rest) = decoder
        .decode_event(type_tag, remaining)
        .map_err(DecodeError::Decoder)?;
    *remaining = rest;
    Ok(event)
}

pub(super) fn decode_optional_failure<DecoderError>(
    remaining: &mut &[u8],
) -> Result<Option<TxFailure>, DecodeError<DecoderError>> {
    match take::<u8, DecoderError>(remaining)? {
        0 => Ok(None),
        1 => Ok(Some(TxFailure {
            code: take(remaining)?,
            message: take(remaining)?,
            data: take(remaining)?,
        })),
        variant => Err(DecodeError::InvalidVariant {
            field: "error",
            variant,
        }),
    }
}

pub(super) fn take<T, DecoderError>(remaining: &mut &[u8]) -> Result<T, DecodeError<DecoderError>>
where
    T: DeserializeOwned,
{
    let (value, rest) = postcard::take_from_bytes(remaining).map_err(DecodeError::Postcard)?;
    *remaining = rest;
    Ok(value)
}

pub(super) fn take_fixed<const N: usize, DecoderError>(
    remaining: &mut &[u8],
) -> Result<[u8; N], DecodeError<DecoderError>> {
    let Some((bytes, rest)) = remaining.split_at_checked(N) else {
        return Err(DecodeError::Postcard(
            postcard::Error::DeserializeUnexpectedEnd,
        ));
    };
    let mut fixed = [0; N];
    fixed.copy_from_slice(bytes);
    *remaining = rest;
    Ok(fixed)
}
