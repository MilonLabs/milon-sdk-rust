//! IDL view output dynamic decoder registry.

use crate::{Error, Result, Token};
use ahash::HashMap;
use milon_primitives::{MAX_PACKED_INSTRUCTION_LEN, MIN_PACKED_INSTRUCTION_LEN};
use std::sync::LazyLock;

/// Decodes the raw output of a registered view method.
pub type DecodeViewOutputFn = fn(&[u8]) -> Result<Token>;

/// Runtime decoder selected by an application ID and view discriminator.
pub struct ViewOutputDecoder {
    /// Application identifier encoded in the packed method instruction.
    pub app_id: u8,
    /// Little-endian method discriminator encoded in the packed instruction.
    pub discriminator: u16,
    /// Human-readable application name used in diagnostics.
    pub app_name: &'static str,
    /// Human-readable view method name used in diagnostics.
    pub instruction_name: &'static str,
    /// Function that decodes the raw view output.
    pub decode: DecodeViewOutputFn,
}

inventory::collect!(ViewOutputDecoder);

enum ViewOutputDecoderSlot {
    Unique(&'static ViewOutputDecoder),
    Duplicate(Vec<&'static str>),
}

static VIEW_OUTPUT_DECODERS: LazyLock<HashMap<(u8, u16), ViewOutputDecoderSlot>> =
    LazyLock::new(|| {
        let mut decoders = HashMap::default();
        for decoder in inventory::iter::<ViewOutputDecoder> {
            decoders
                .entry((decoder.app_id, decoder.discriminator))
                .and_modify(|slot| match slot {
                    ViewOutputDecoderSlot::Unique(existing) => {
                        let mut methods = vec![existing.instruction_name, decoder.instruction_name];
                        methods.sort_unstable();
                        *slot = ViewOutputDecoderSlot::Duplicate(methods);
                    },
                    ViewOutputDecoderSlot::Duplicate(methods) => {
                        methods.push(decoder.instruction_name);
                        methods.sort_unstable();
                    },
                })
                .or_insert(ViewOutputDecoderSlot::Unique(decoder));
        }
        decoders
    });

/// Decodes a view output using the application ID and discriminator in `packed`.
///
/// The packed instruction must satisfy the standard instruction length limits;
/// its first byte is the application ID and bytes one through two contain the
/// little-endian discriminator. The raw output is passed to the registered
/// decoder without copying.
///
/// # Errors
///
/// Returns an error for invalid packed-instruction lengths, an unknown decoder,
/// duplicate decoder registrations, or a decoder failure.
pub fn decode_view_output(packed: impl AsRef<[u8]>, output_raw: impl AsRef<[u8]>) -> Result<Token> {
    let (app_id, discriminator) = view_output_key(packed.as_ref())?;
    decode_view_output_by_discriminator(app_id, discriminator, output_raw)
}

/// Decodes a view output using an explicit application ID and discriminator.
///
/// This entry point is useful when the packed instruction has already been
/// parsed. The raw output is passed directly to the unique registered decoder.
///
/// # Errors
///
/// Returns an error when no decoder exists, multiple decoders share the key, or
/// the selected decoder rejects the output.
pub fn decode_view_output_by_discriminator(
    app_id: u8,
    discriminator: u16,
    output_raw: impl AsRef<[u8]>,
) -> Result<Token> {
    match VIEW_OUTPUT_DECODERS.get(&(app_id, discriminator)) {
        Some(ViewOutputDecoderSlot::Unique(decoder)) => (decoder.decode)(output_raw.as_ref()),
        Some(ViewOutputDecoderSlot::Duplicate(methods)) => Err(Error::DuplicateViewOutputDecoder {
            app_id,
            discriminator,
            methods: methods.clone(),
        }),
        None => Err(Error::UnknownViewOutputDecoder(app_id, discriminator)),
    }
}

fn view_output_key(wire: &[u8]) -> Result<(u8, u16)> {
    if wire.len() < MIN_PACKED_INSTRUCTION_LEN {
        return Err(Error::InvalidInstructionFormat);
    }
    if wire.len() > MAX_PACKED_INSTRUCTION_LEN {
        return Err(Error::InstructionTooLarge(wire.len()));
    }
    Ok((wire[0], u16::from_le_bytes([wire[1], wire[2]])))
}
