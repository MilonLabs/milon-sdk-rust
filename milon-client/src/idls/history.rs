//! Wire layouts retained for archived data after the Milon `703602d2` APP update.

use super::{
    idl_core::{
        Address, DecodedInstruction, DecodedResource, Error, NamedToken, Result, Token,
        decode_resource, decode_resource_prefix,
    },
    sftoken,
};
use std::cell::Cell;

pub(super) const FOLLOW_SPONSOR_TAG: u64 = 14_805_218_812_742_557_103;
const SFT_BALANCE_STATE_TAG: u64 = 5_332_615_791_021_347_137;
const TOKEN_METADATA_UPDATES_TAG: u64 = 7_148_194_360_195_132_254;

pub(super) fn sft_instruction(wire: &[u8]) -> Result<Option<DecodedInstruction>> {
    let [sftoken::APP_ID, low, high, args @ ..] = wire else {
        return Ok(None);
    };
    let (name, has_owner) = match u16::from_le_bytes([*low, *high]) {
        34242 => ("BackfillTotalBalance", true),
        63205 => ("BackfillTotalSupply", false),
        56878 => ("TotalBalanceStatus", true),
        30765 => ("TotalSupplyStatus", false),
        _ => return Ok(None),
    };
    let (sft, tail) = postcard::take_from_bytes::<Address>(args)?;
    let mut fields = vec![NamedToken {
        name: "sft",
        value: Token::Address(sft),
    }];
    let tail = if has_owner {
        let (owner, tail) = postcard::take_from_bytes::<Address>(tail)?;
        fields.push(NamedToken {
            name: "owner",
            value: Token::Address(owner),
        });
        tail
    } else {
        tail
    };
    require_empty(tail).map_err(|_| Error::InvalidInstructionFormat)?;
    Ok(Some(DecodedInstruction {
        app_id: sftoken::APP_ID,
        app_name: "sftoken",
        instruction_name: name,
        token: Token::Struct { name, fields },
    }))
}

pub(super) fn sft_error_name(code: u16) -> Option<&'static str> {
    match code {
        1297 => Some("TotalBalanceNotReady"),
        1298 => Some("TotalSupplyNotReady"),
        _ => None,
    }
}

#[derive(Default)]
pub(super) struct ResourceLayouts {
    historical_sponsor: bool,
    saw_sponsor: Cell<bool>,
}

impl ResourceLayouts {
    /// Try the current sponsor layout first. Without a body length, only the
    /// complete receipt can distinguish a misaligned legacy read.
    pub(super) fn decode<T, E>(
        read: impl Fn(&Self) -> std::result::Result<T, E>,
    ) -> std::result::Result<T, E> {
        let current = Self::default();
        let result = read(&current);
        if result.is_err() && current.saw_sponsor.get() {
            let historical = Self {
                historical_sponsor: true,
                ..Self::default()
            };
            if let Ok(value) = read(&historical) {
                return Ok(value);
            }
        }
        result
    }

    pub(super) fn prefix<'a>(
        &self,
        type_tag: u64,
        bytes: &'a [u8],
    ) -> Result<(DecodedResource, &'a [u8])> {
        if type_tag == FOLLOW_SPONSOR_TAG {
            self.saw_sponsor.set(true);
        }
        resource_prefix(type_tag, bytes, self.historical_sponsor)
    }
}

pub(super) fn complete(type_tag: u64, bytes: &[u8]) -> Result<DecodedResource> {
    if bytes.is_empty() {
        return Err(Error::ResourceIsEmpty);
    }
    // The legacy FollowSponsor is two fixed-width addresses followed by a bool.
    let historical_sponsor = bytes.len() == 41;
    match type_tag {
        FOLLOW_SPONSOR_TAG | SFT_BALANCE_STATE_TAG | TOKEN_METADATA_UPDATES_TAG => {
            let (resource, tail) = resource_prefix(type_tag, bytes, historical_sponsor)?;
            require_empty(tail)?;
            Ok(resource)
        },
        _ => decode_resource(type_tag, bytes),
    }
}

fn resource_prefix(
    type_tag: u64,
    bytes: &[u8],
    historical_sponsor: bool,
) -> Result<(DecodedResource, &[u8])> {
    if bytes.is_empty() {
        return Err(Error::ResourceIsEmpty);
    }
    let (name, fields, tail) = match type_tag {
        SFT_BALANCE_STATE_TAG => {
            let ((amount, next_token_id, ready), tail) =
                postcard::take_from_bytes::<(u64, u64, bool)>(bytes)?;
            (
                "SftBalanceState",
                vec![
                    NamedToken {
                        name: "amount",
                        value: Token::U64(amount),
                    },
                    NamedToken {
                        name: "next_token_id",
                        value: Token::U64(next_token_id),
                    },
                    NamedToken {
                        name: "ready",
                        value: Token::Bool(ready),
                    },
                ],
                tail,
            )
        },
        TOKEN_METADATA_UPDATES_TAG => {
            let ((icon, uri), tail) =
                postcard::take_from_bytes::<(Option<String>, Option<String>)>(bytes)?;
            (
                "TokenMetadataUpdates",
                vec![
                    NamedToken {
                        name: "icon",
                        value: Token::Option(icon.map(|value| Box::new(Token::String(value)))),
                    },
                    NamedToken {
                        name: "uri",
                        value: Token::Option(uri.map(|value| Box::new(Token::String(value)))),
                    },
                ],
                tail,
            )
        },
        FOLLOW_SPONSOR_TAG if historical_sponsor => {
            let ((owner, target, active), tail) =
                postcard::take_from_bytes::<(Address, Address, bool)>(bytes)?;
            if owner != target {
                return Err(postcard::Error::DeserializeBadEncoding.into());
            }
            (
                "FollowSponsor",
                vec![
                    NamedToken {
                        name: "owner",
                        value: Token::Address(owner),
                    },
                    NamedToken {
                        name: "target",
                        value: Token::Address(target),
                    },
                    NamedToken {
                        name: "active",
                        value: Token::Bool(active),
                    },
                ],
                tail,
            )
        },
        _ => return decode_resource_prefix(type_tag, bytes),
    };
    Ok((
        DecodedResource {
            name,
            type_tag,
            token: Token::Struct { name, fields },
        },
        tail,
    ))
}

fn require_empty(bytes: &[u8]) -> Result<()> {
    if !bytes.is_empty() {
        return Err(postcard::Error::DeserializeBadEncoding.into());
    }
    Ok(())
}
