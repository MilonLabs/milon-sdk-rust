use super::{decode::*, *};

pub(super) fn decode_framed_simulate_transaction_response<Decoder>(
    bytes: &[u8],
    decoder: &Decoder,
) -> ResponseDecodeResult<Decoder>
where
    Decoder: ResponseDecoder,
{
    let mut remaining = bytes;
    let version = consume_framed_header(&mut remaining)?;
    let tx_id = B96::from(take_fixed::<12, Decoder::Error>(&mut remaining)?);
    let tx_hash = B256::from(take_fixed::<32, Decoder::Error>(&mut remaining)?);
    let state = take(&mut remaining)?;
    let access_len: usize = take(&mut remaining)?;
    let mut access = Vec::with_capacity(access_len);
    for _ in 0..access_len {
        access.push(decode_framed_access_record(&mut remaining, decoder)?);
    }
    let events_len: usize = take(&mut remaining)?;
    let mut events = Vec::with_capacity(events_len);
    for _ in 0..events_len {
        events.push(decode_framed_event(&mut remaining, decoder)?);
    }
    let error = decode_optional_failure(&mut remaining)?;
    let gas_charged = take(&mut remaining)?;
    // Version 2 requires signer metadata; version 1 ends after gas_charged.
    let signers = if version == 1 {
        Vec::new()
    } else {
        take(&mut remaining)?
    };
    ensure_empty(remaining).map_err(|remaining| DecodeError::TrailingBytes { remaining })?;
    Ok(SimulationReceipt {
        tx_id,
        tx_hash,
        state,
        access,
        events,
        error,
        gas_charged,
        signers,
    })
}

pub(super) fn decode_framed_transaction_history_prefix<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
    complete_record: bool,
) -> Result<TxHistory<Decoder::Resource, Decoder::Event>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    let version = consume_framed_header(remaining)?;
    if version != 1 {
        return Err(DecodeError::InvalidVariant {
            field: "history_wire_version",
            variant: version,
        });
    }
    let stamp = take(remaining)?;
    let payer = take(remaining)?;
    let signatures = decode_history_signatures(remaining)?;
    let instructions = take(remaining)?;
    // Streaming records have an outer length. Their inner version byte is shared with
    // the older layout, so only try the extended receipt at a known record boundary.
    let stream_receipt = if complete_record {
        super::stream::decode_receipt(remaining, decoder)?
    } else {
        None
    };
    let receipt = match stream_receipt {
        Some(receipt) => receipt,
        None => decode_framed_persistent_receipt(remaining, decoder)?,
    };
    Ok(TxHistory {
        stamp,
        payer,
        signatures,
        instructions,
        receipt,
    })
}

pub(super) fn decode_framed_persistent_receipt<Decoder>(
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
        access.push(decode_framed_persistent_access_record(remaining, decoder)?);
    }
    let events_len: usize = take(remaining)?;
    let mut events = Vec::with_capacity(events_len);
    for _ in 0..events_len {
        events.push(decode_framed_event(remaining, decoder)?);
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

pub(super) fn decode_framed_access_record<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<AccessRecord<Decoder::Resource>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    Ok(AccessRecord {
        resource_id: B144::from(take_fixed::<18, Decoder::Error>(remaining)?),
        first_snapshot: decode_framed_optional_value(remaining, decoder)?,
        last_written: decode_framed_value(remaining, decoder)?,
    })
}

pub(super) fn decode_framed_persistent_access_record<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<AccessRecord<Decoder::Resource>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    Ok(AccessRecord {
        resource_id: B144::from(take_fixed::<18, Decoder::Error>(remaining)?),
        first_snapshot: decode_framed_persistent_optional_value(remaining, decoder)?,
        last_written: decode_framed_persistent_value(remaining, decoder)?,
    })
}

pub(super) fn decode_framed_optional_value<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<Option<AccessValue<Decoder::Resource>>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    match take::<u8, Decoder::Error>(remaining)? {
        0 => Ok(None),
        1 => decode_framed_value(remaining, decoder).map(Some),
        variant => Err(DecodeError::InvalidVariant {
            field: "first_snapshot",
            variant,
        }),
    }
}

pub(super) fn decode_framed_persistent_optional_value<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<Option<AccessValue<Decoder::Resource>>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    match take::<u8, Decoder::Error>(remaining)? {
        0 => Ok(None),
        1 => decode_framed_persistent_value(remaining, decoder).map(Some),
        variant => Err(DecodeError::InvalidVariant {
            field: "first_snapshot",
            variant,
        }),
    }
}

pub(super) fn decode_framed_value<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<AccessValue<Decoder::Resource>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    match take::<u8, Decoder::Error>(remaining)? {
        0 => decode_framed_resource(remaining, decoder).map(AccessValue::Inline),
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

pub(super) fn decode_framed_persistent_value<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<AccessValue<Decoder::Resource>, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    decode_framed_value(remaining, decoder)
}

pub(super) fn decode_framed_resource<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<Decoder::Resource, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    let type_tag = take(remaining)?;
    let body: Vec<u8> = take(remaining)?;
    decoder
        .decode_resource_complete(type_tag, &body)
        .map_err(DecodeError::Decoder)
}

pub(super) fn decode_framed_event<Decoder>(
    remaining: &mut &[u8],
    decoder: &Decoder,
) -> Result<Decoder::Event, DecodeError<Decoder::Error>>
where
    Decoder: ResponseDecoder,
{
    let type_tag = take(remaining)?;
    let body: Vec<u8> = take(remaining)?;
    decoder
        .decode_event_complete(type_tag, &body)
        .map_err(DecodeError::Decoder)
}

pub(super) fn consume_framed_header<DecoderError>(
    remaining: &mut &[u8],
) -> Result<u8, DecodeError<DecoderError>> {
    let header: [u8; 4] = take_fixed(remaining)?;
    if header != *FRAMED_DYNAMIC_WIRE_MAGIC {
        return Err(DecodeError::TrailingBytes {
            remaining: remaining.len(),
        });
    }
    let version: u8 = take(remaining)?;
    if !matches!(version, 1 | 2) {
        return Err(DecodeError::InvalidVariant {
            field: "dynamic_wire_version",
            variant: version,
        });
    }
    Ok(version)
}

pub(super) fn ensure_empty(remaining: &[u8]) -> Result<(), usize> {
    if remaining.is_empty() {
        Ok(())
    } else {
        Err(remaining.len())
    }
}
