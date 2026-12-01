//! Core IDL error contracts.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("invalid instruction wire format")]
    InvalidInstructionFormat,
    #[error("unknown app id: {0}")]
    UnknownAppId(u8),
    #[error("duplicate app id {app_id}: {apps:?}")]
    DuplicateAppId { app_id: u8, apps: Vec<&'static str> },
    #[error("unknown event type tag: {0}")]
    UnknownEventTypeTag(u64),
    #[error("duplicate event type tag {type_tag}: {events:?}")]
    DuplicateEventTypeTag {
        type_tag: u64,
        events: Vec<&'static str>,
    },
    #[error("unknown resource type tag: {0}")]
    UnknownResourceTypeTag(u64),
    #[error("app id mismatch: expected {expected}, actual {actual}")]
    AppIdMismatch { expected: u8, actual: u8 },
    #[error("unknown method discriminator: app_id={0}, disc={1}")]
    UnknownMethodDiscriminator(u8, u16),
    #[error("unknown view output decoder: app_id={0}, disc={1}")]
    UnknownViewOutputDecoder(u8, u16),
    #[error("duplicate view output decoder app_id={app_id}, disc={discriminator}: {methods:?}")]
    DuplicateViewOutputDecoder {
        app_id: u8,
        discriminator: u16,
        methods: Vec<&'static str>,
    },
    #[error("event type tag mismatch: expected {expected}, actual {actual}")]
    EventTypeTagMismatch { expected: u64, actual: u64 },
    #[error("instruction too large: {0} bytes")]
    InstructionTooLarge(usize),
    #[error("resource is empty")]
    ResourceIsEmpty,
    #[error(transparent)]
    Decode(#[from] postcard::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn postcard_decode_error_converts_into_idl_error() {
        let error = postcard::from_bytes::<bool>(&[2]).unwrap_err();
        let idl_error: Error = error.into();

        assert!(matches!(idl_error, Error::Decode(_)));
    }
}
