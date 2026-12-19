//! Layouts previously emitted on chain and absent from the current event registry.

type Address = [u8; 20];
type Word = [u8; 32];
type BridgeSource = (Address, Word, Word);
type WithdrawalIntent = (
    Word,
    u8,
    Address,
    u64,
    u64,
    Vec<BridgeSource>,
    Word,
    Address,
);
type EvmLocation = (u64, Word, Word, u32);
type WithdrawalOrder = (
    WithdrawalIntent,
    Address,
    Word,
    u64,
    u64,
    Word,
    Word,
    Word,
    u8,
    EvmLocation,
    Vec<Word>,
);
type WithdrawalReserved = (Word, WithdrawalOrder, Option<u32>);

const WITHDRAWAL_RESERVED: u64 = 7_920_060_100_616_598_627;

pub(super) fn event_suffix(type_tag: u64, bytes: &[u8]) -> milon_idl_core::Result<&[u8]> {
    match milon_idl_core::decode_event_prefix(type_tag, bytes) {
        Ok((_, remaining)) => Ok(remaining),
        Err(milon_idl_core::Error::UnknownEventTypeTag(tag)) if tag == WITHDRAWAL_RESERVED => {
            let (_, remaining) = postcard::take_from_bytes::<WithdrawalReserved>(bytes)?;
            Ok(remaining)
        },
        Err(error) => Err(error),
    }
}
