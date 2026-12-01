//! Registry for dynamic IDL instruction decoding.

use crate::{DecodedEvent, DecodedInstruction, DecodedResource, Error, Result};
use ahash::HashMap;
use milon_primitives::{MAX_PACKED_INSTRUCTION_LEN, MIN_PACKED_INSTRUCTION_LEN};
use std::{array::from_fn, sync::LazyLock};

/// Decodes a complete packed instruction for a registered application.
pub type DecodeInstructionFn = fn(&[u8]) -> Result<DecodedInstruction>;
/// Decodes the payload of a registered event.
pub type DecodeEventFn = fn(&[u8]) -> Result<DecodedEvent>;
/// Decodes the payload of a registered resource.
pub type DecodeResourceFn = fn(&[u8]) -> Result<DecodedResource>;
/// Decodes an event and returns the unconsumed suffix of the input.
pub type DecodeEventPrefixFn = for<'a> fn(&'a [u8]) -> Result<(DecodedEvent, &'a [u8])>;
/// Decodes a resource and returns the unconsumed suffix of the input.
pub type DecodeResourcePrefixFn = for<'a> fn(&'a [u8]) -> Result<(DecodedResource, &'a [u8])>;

/// Runtime decoder selected by an instruction's application identifier.
pub struct InstructionDecoder {
    /// Application identifier encoded in the instruction wire format.
    pub app_id: u8,
    /// Human-readable application name used in diagnostics.
    pub app_name: &'static str,
    /// Function that decodes the complete instruction wire.
    pub decode: DecodeInstructionFn,
}

/// Runtime decoder selected by an event type tag.
pub struct EventDecoder {
    /// Event type tag used as the registry key.
    pub type_tag: u64,
    /// Human-readable application name used in decoded output.
    pub app_name: &'static str,
    /// Human-readable event name used in decoded output.
    pub event_name: &'static str,
    /// Function that decodes the event payload.
    pub decode: DecodeEventFn,
}

/// Runtime decoder selected by a resource type tag.
pub struct ResourceDecoder {
    /// Resource type tag used as the registry key.
    pub type_tag: u64,
    /// Human-readable application name used in decoded output.
    pub app_name: &'static str,
    /// Human-readable resource name used in decoded output.
    pub resource_name: &'static str,
    /// Function that decodes the resource payload.
    pub decode: DecodeResourceFn,
}

/// Prefix decoder selected by an event type tag.
pub struct EventPrefixDecoder {
    /// Event type tag used as the registry key.
    pub type_tag: u64,
    /// Human-readable event name used in diagnostics.
    pub event_name: &'static str,
    /// Function that decodes an event prefix and returns the remainder.
    pub decode: DecodeEventPrefixFn,
}

/// Prefix decoder selected by a resource type tag.
pub struct ResourcePrefixDecoder {
    /// Resource type tag used as the registry key.
    pub type_tag: u64,
    /// Human-readable resource name used in diagnostics.
    pub resource_name: &'static str,
    /// Function that decodes a resource prefix and returns the remainder.
    pub decode: DecodeResourcePrefixFn,
}

inventory::collect!(InstructionDecoder);
inventory::collect!(EventDecoder);
inventory::collect!(ResourceDecoder);
inventory::collect!(EventPrefixDecoder);
inventory::collect!(ResourcePrefixDecoder);

enum DecoderSlot {
    Empty,
    Unique(&'static InstructionDecoder),
    Duplicate(Vec<&'static str>),
}

enum EventDecoderSlot {
    Unique(&'static EventDecoder),
    Duplicate(Vec<&'static str>),
}

enum ResourceDecoderSlot {
    Unique(&'static ResourceDecoder),
}

enum EventPrefixDecoderSlot {
    Unique(&'static EventPrefixDecoder),
    Duplicate(Vec<&'static str>),
}

enum ResourcePrefixDecoderSlot {
    Unique(&'static ResourcePrefixDecoder),
}

static DECODERS: LazyLock<[DecoderSlot; 256]> = LazyLock::new(|| {
    let mut decoders = from_fn(|_| DecoderSlot::Empty);
    for decoder in inventory::iter::<InstructionDecoder> {
        let slot = &mut decoders[usize::from(decoder.app_id)];
        match slot {
            DecoderSlot::Empty => {
                *slot = DecoderSlot::Unique(decoder);
            },
            DecoderSlot::Unique(existing) => {
                let mut apps = vec![existing.app_name, decoder.app_name];
                apps.sort_unstable();
                *slot = DecoderSlot::Duplicate(apps);
            },
            DecoderSlot::Duplicate(apps) => {
                apps.push(decoder.app_name);
                apps.sort_unstable();
            },
        }
    }
    decoders
});

static EVENT_DECODERS: LazyLock<HashMap<u64, EventDecoderSlot>> = LazyLock::new(|| {
    let mut decoders = HashMap::default();
    for decoder in inventory::iter::<EventDecoder> {
        decoders
            .entry(decoder.type_tag)
            .and_modify(|slot| match slot {
                EventDecoderSlot::Unique(existing) => {
                    let mut events = vec![existing.event_name, decoder.event_name];
                    events.sort_unstable();
                    *slot = EventDecoderSlot::Duplicate(events);
                },
                EventDecoderSlot::Duplicate(events) => {
                    events.push(decoder.event_name);
                    events.sort_unstable();
                },
            })
            .or_insert(EventDecoderSlot::Unique(decoder));
    }
    decoders
});

static RESOURCE_DECODERS: LazyLock<HashMap<u64, ResourceDecoderSlot>> = LazyLock::new(|| {
    let mut decoders = HashMap::default();
    for decoder in inventory::iter::<ResourceDecoder> {
        decoders
            .entry(decoder.type_tag)
            .or_insert(ResourceDecoderSlot::Unique(decoder));
    }
    decoders
});

static EVENT_PREFIX_DECODERS: LazyLock<HashMap<u64, EventPrefixDecoderSlot>> =
    LazyLock::new(|| {
        let mut decoders = HashMap::default();
        for decoder in inventory::iter::<EventPrefixDecoder> {
            decoders
                .entry(decoder.type_tag)
                .and_modify(|slot| match slot {
                    EventPrefixDecoderSlot::Unique(existing) => {
                        let mut events = vec![existing.event_name, decoder.event_name];
                        events.sort_unstable();
                        *slot = EventPrefixDecoderSlot::Duplicate(events);
                    },
                    EventPrefixDecoderSlot::Duplicate(events) => {
                        events.push(decoder.event_name);
                        events.sort_unstable();
                    },
                })
                .or_insert(EventPrefixDecoderSlot::Unique(decoder));
        }
        decoders
    });

static RESOURCE_PREFIX_DECODERS: LazyLock<HashMap<u64, ResourcePrefixDecoderSlot>> =
    LazyLock::new(|| {
        let mut decoders = HashMap::default();
        for decoder in inventory::iter::<ResourcePrefixDecoder> {
            decoders
                .entry(decoder.type_tag)
                .or_insert(ResourcePrefixDecoderSlot::Unique(decoder));
        }
        decoders
    });

/// Decodes a packed instruction using its application identifier.
///
/// The input must satisfy the packed-instruction length limits and contain the
/// application identifier in its first byte. The application registry must
/// contain exactly one decoder for that identifier.
///
/// # Errors
///
/// Returns an error for invalid wire lengths, unknown application identifiers,
/// duplicate registrations, or failures reported by the selected decoder.
pub fn decode_instruction(wire: impl AsRef<[u8]>) -> Result<DecodedInstruction> {
    let wire = wire.as_ref();
    let app_id = validate_instruction_wire(wire)?;
    match &DECODERS[usize::from(app_id)] {
        DecoderSlot::Empty => Ok(DecodedInstruction {
            app_id,
            app_name: "Unknown",
            instruction_name: "Unknown",
            token: crate::Token::Unknown {
                raw_bytes: wire.to_vec(),
                type_tag: u64::from(app_id),
            },
        }),
        DecoderSlot::Unique(decoder) => (decoder.decode)(wire),
        DecoderSlot::Duplicate(apps) => Err(Error::DuplicateAppId {
            app_id,
            apps: apps.clone(),
        }),
    }
}

fn validate_instruction_wire(wire: &[u8]) -> Result<u8> {
    if wire.len() < MIN_PACKED_INSTRUCTION_LEN {
        return Err(Error::InvalidInstructionFormat);
    }
    if wire.len() > MAX_PACKED_INSTRUCTION_LEN {
        return Err(Error::InstructionTooLarge(wire.len()));
    }
    Ok(wire[0])
}

/// Decodes a complete event payload using its registered type tag.
///
/// The registry must contain exactly one decoder for `type_tag`; the payload is
/// passed to that decoder without adding or removing framing bytes.
///
/// # Errors
///
/// Returns an error when the type tag is unknown, registered more than once, or
/// the selected decoder rejects the payload.
pub fn decode_event(type_tag: u64, event_raw: impl AsRef<[u8]>) -> Result<DecodedEvent> {
    match EVENT_DECODERS.get(&type_tag) {
        Some(EventDecoderSlot::Unique(decoder)) => (decoder.decode)(event_raw.as_ref()),
        Some(EventDecoderSlot::Duplicate(events)) => Err(Error::DuplicateEventTypeTag {
            type_tag,
            events: events.clone(),
        }),
        None => Ok(DecodedEvent {
            app_name: "Unknown",
            event_name: "Unknown",
            type_tag,
            token: crate::Token::Unknown {
                raw_bytes: event_raw.as_ref().to_vec(),
                type_tag,
            },
        }),
    }
}

/// Decodes one event from the beginning of a byte slice.
///
/// The returned slice is the exact unconsumed suffix supplied by the registered
/// prefix decoder, so callers can decode consecutive events without copying.
///
/// # Errors
///
/// Returns an error when the type tag is unknown, registered more than once, or
/// the selected decoder rejects the input.
pub fn decode_event_prefix(type_tag: u64, event_raw: &[u8]) -> Result<(DecodedEvent, &[u8])> {
    match EVENT_PREFIX_DECODERS.get(&type_tag) {
        Some(EventPrefixDecoderSlot::Unique(decoder)) => (decoder.decode)(event_raw),
        Some(EventPrefixDecoderSlot::Duplicate(events)) => Err(Error::DuplicateEventTypeTag {
            type_tag,
            events: events.clone(),
        }),
        None => Err(Error::UnknownEventTypeTag(type_tag)),
    }
}

/// Decodes a complete non-empty resource payload using its type tag.
///
/// The resource registry must contain exactly one decoder for `type_tag`.
///
/// # Errors
///
/// Returns an error for an empty payload, an unknown type tag, or a decoder
/// failure.
pub fn decode_resource(type_tag: u64, resource_raw: impl AsRef<[u8]>) -> Result<DecodedResource> {
    let resource_raw = resource_raw.as_ref();
    if resource_raw.is_empty() {
        return Err(Error::ResourceIsEmpty);
    }

    match RESOURCE_DECODERS.get(&type_tag) {
        Some(ResourceDecoderSlot::Unique(decoder)) => (decoder.decode)(resource_raw.as_ref()),
        None => Ok(DecodedResource {
            name: "Unknown",
            type_tag,
            token: crate::Token::Unknown {
                raw_bytes: resource_raw.to_vec(),
                type_tag,
            },
        }),
    }
}

/// Decodes one resource from the beginning of a non-empty byte slice.
///
/// The returned slice is the exact unconsumed suffix from the registered prefix
/// decoder, which permits zero-copy processing of consecutive resources.
///
/// # Errors
///
/// Returns an error for an empty input, an unknown type tag, or a decoder
/// failure.
pub fn decode_resource_prefix(
    type_tag: u64,
    resource_raw: &[u8],
) -> Result<(DecodedResource, &[u8])> {
    if resource_raw.is_empty() {
        return Err(Error::ResourceIsEmpty);
    }

    match RESOURCE_PREFIX_DECODERS.get(&type_tag) {
        Some(ResourcePrefixDecoderSlot::Unique(decoder)) => (decoder.decode)(resource_raw),
        None => Err(Error::UnknownResourceTypeTag(type_tag)),
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        DecodedEvent, DecodedInstruction, DecodedResource, Error, EventDecoder, InstructionDecoder,
        ResourceDecoder, Token, decode_event, decode_instruction, decode_resource,
    };

    const TEST_APP_ID: u8 = 240;
    const DUPLICATE_TEST_APP_ID: u8 = 241;
    const TEST_EVENT_TYPE_TAG: u64 = 0xABCD;
    const DUPLICATE_EVENT_TYPE_TAG: u64 = 0xDCBA;
    const TEST_RESOURCE_TYPE_TAG: u64 = 0xACDC;
    const DUPLICATE_RESOURCE_TYPE_TAG: u64 = 0xDCDC;

    fn decode_test_app(wire: &[u8]) -> crate::Result<DecodedInstruction> {
        Ok(DecodedInstruction {
            app_id: wire[0],
            app_name: "test_app",
            instruction_name: "ping",
            token: Token::U8(wire[3]),
        })
    }

    fn decode_duplicate_one(_wire: &[u8]) -> crate::Result<DecodedInstruction> {
        unreachable!("duplicate app id must fail before decoder invocation")
    }

    fn decode_duplicate_two(_wire: &[u8]) -> crate::Result<DecodedInstruction> {
        unreachable!("duplicate app id must fail before decoder invocation")
    }

    fn decode_test_event(_event_raw: &[u8]) -> crate::Result<DecodedEvent> {
        Ok(DecodedEvent {
            app_name: "test_app",
            event_name: "EventPing",
            type_tag: TEST_EVENT_TYPE_TAG,
            token: Token::U8(7),
        })
    }

    fn decode_duplicate_event_one(_event_raw: &[u8]) -> crate::Result<DecodedEvent> {
        unreachable!("duplicate event type tag must fail before decoder invocation")
    }

    fn decode_duplicate_event_two(_event_raw: &[u8]) -> crate::Result<DecodedEvent> {
        unreachable!("duplicate event type tag must fail before decoder invocation")
    }

    fn decode_test_resource(resource_raw: &[u8]) -> crate::Result<DecodedResource> {
        Ok(DecodedResource {
            name: "Balance",
            type_tag: 0,
            token: Token::U8(resource_raw[0]),
        })
    }

    fn decode_duplicate_resource_one(resource_raw: &[u8]) -> crate::Result<DecodedResource> {
        Ok(DecodedResource {
            name: "BalanceOne",
            type_tag: 0,
            token: Token::U8(resource_raw[0]),
        })
    }

    fn decode_duplicate_resource_two(resource_raw: &[u8]) -> crate::Result<DecodedResource> {
        Ok(DecodedResource {
            name: "BalanceTwo",
            type_tag: 0,
            token: Token::U8(resource_raw[0]),
        })
    }

    inventory::submit! {
        InstructionDecoder {
            app_id: TEST_APP_ID,
            app_name: "test_app",
            decode: decode_test_app,
        }
    }

    inventory::submit! {
        InstructionDecoder {
            app_id: DUPLICATE_TEST_APP_ID,
            app_name: "duplicate_one",
            decode: decode_duplicate_one,
        }
    }

    inventory::submit! {
        InstructionDecoder {
            app_id: DUPLICATE_TEST_APP_ID,
            app_name: "duplicate_two",
            decode: decode_duplicate_two,
        }
    }

    inventory::submit! {
        EventDecoder {
            type_tag: TEST_EVENT_TYPE_TAG,
            app_name: "test_app",
            event_name: "EventPing",
            decode: decode_test_event,
        }
    }

    inventory::submit! {
        ResourceDecoder {
            type_tag: TEST_RESOURCE_TYPE_TAG,
            app_name: "test_app",
            resource_name: "Balance",
            decode: decode_test_resource,
        }
    }

    inventory::submit! {
        ResourceDecoder {
            type_tag: DUPLICATE_RESOURCE_TYPE_TAG,
            app_name: "duplicate_one",
            resource_name: "BalanceOne",
            decode: decode_duplicate_resource_one,
        }
    }

    inventory::submit! {
        ResourceDecoder {
            type_tag: DUPLICATE_RESOURCE_TYPE_TAG,
            app_name: "duplicate_two",
            resource_name: "BalanceTwo",
            decode: decode_duplicate_resource_two,
        }
    }

    inventory::submit! {
        EventDecoder {
            type_tag: DUPLICATE_EVENT_TYPE_TAG,
            app_name: "duplicate_one",
            event_name: "EventDuplicateOne",
            decode: decode_duplicate_event_one,
        }
    }

    inventory::submit! {
        EventDecoder {
            type_tag: DUPLICATE_EVENT_TYPE_TAG,
            app_name: "duplicate_two",
            event_name: "EventDuplicateTwo",
            decode: decode_duplicate_event_two,
        }
    }

    #[test]
    fn registered_app_id_decodes_instruction() {
        let decoded = decode_instruction([TEST_APP_ID, 0, 0, 9]).unwrap();

        assert_eq!(decoded, DecodedInstruction {
            app_id: TEST_APP_ID,
            app_name: "test_app",
            instruction_name: "ping",
            token: Token::U8(9),
        });
    }

    #[test]
    fn unknown_app_id_returns_opaque_instruction() {
        let decoded = decode_instruction([242, 0, 0]).unwrap();

        assert_eq!(decoded.app_id, 242);
        assert_eq!(decoded.token, Token::Unknown {
            raw_bytes: vec![242, 0, 0],
            type_tag: 242,
        });
    }

    #[test]
    fn duplicate_app_id_returns_registered_app_names() {
        let error = decode_instruction([DUPLICATE_TEST_APP_ID, 0, 0]).unwrap_err();

        assert!(matches!(
            error,
            Error::DuplicateAppId {
                app_id: DUPLICATE_TEST_APP_ID,
                ref apps
            } if apps.as_slice() == ["duplicate_one", "duplicate_two"]
        ));
    }

    #[test]
    fn instruction_length_must_not_be_too_short() {
        let error = decode_instruction([TEST_APP_ID]).unwrap_err();

        assert!(matches!(error, Error::InvalidInstructionFormat));

        let error = decode_instruction([TEST_APP_ID, 0]).unwrap_err();

        assert!(matches!(error, Error::InvalidInstructionFormat));
    }

    #[test]
    fn instruction_length_must_not_be_too_large() {
        let oversized = vec![TEST_APP_ID; milon_primitives::MAX_PACKED_INSTRUCTION_LEN + 1];
        let error = decode_instruction(oversized).unwrap_err();

        assert!(matches!(
            error,
            Error::InstructionTooLarge(length)
                if length == milon_primitives::MAX_PACKED_INSTRUCTION_LEN + 1
        ));
    }

    #[test]
    fn registered_type_tag_decodes_event() {
        let decoded = decode_event(TEST_EVENT_TYPE_TAG, []).unwrap();

        assert_eq!(decoded, DecodedEvent {
            app_name: "test_app",
            event_name: "EventPing",
            type_tag: TEST_EVENT_TYPE_TAG,
            token: Token::U8(7),
        });
    }

    #[test]
    fn unknown_event_type_tag_returns_opaque_event() {
        let decoded = decode_event(0xBAD, [1, 2]).unwrap();

        assert_eq!(decoded.token, Token::Unknown {
            raw_bytes: vec![1, 2],
            type_tag: 0xBAD,
        });
    }

    #[test]
    fn duplicate_event_type_tag_returns_registered_event_names() {
        let error = decode_event(DUPLICATE_EVENT_TYPE_TAG, []).unwrap_err();

        assert!(matches!(
            error,
            Error::DuplicateEventTypeTag {
                type_tag: DUPLICATE_EVENT_TYPE_TAG,
                ref events
            } if events.as_slice() == ["EventDuplicateOne", "EventDuplicateTwo"]
        ));
    }

    #[test]
    fn registered_type_tag_decodes_resource() {
        let decoded = decode_resource(TEST_RESOURCE_TYPE_TAG, [7]).unwrap();

        assert_eq!(decoded.token, Token::U8(7));
        assert_eq!(decoded.name, "Balance");
    }

    #[test]
    fn unknown_resource_type_tag_returns_error() {
        let decoded = decode_resource(0xBAD, [7]).unwrap();

        assert_eq!(decoded.type_tag, 0xBAD);
        assert_eq!(decoded.token, Token::Unknown {
            raw_bytes: vec![7],
            type_tag: 0xBAD,
        });
    }

    #[test]
    fn duplicate_resource_type_tag_keeps_a_registered_decoder() {
        let decoded = decode_resource(DUPLICATE_RESOURCE_TYPE_TAG, [7]).unwrap();

        assert!(matches!(decoded.name, "BalanceOne" | "BalanceTwo"));
        assert_eq!(decoded.token, Token::U8(7));
    }
}
