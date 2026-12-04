use super::MAX_IX_COUNT;
use crate::{Bitmap64, TxHash};
use milon_crypto::hash32_hasher;

pub const VOTE_PROPOSAL_HASH_DOMAIN: &[u8] = b"milon.ix-auth.batch.v1";

/// Hashes all proposal instruction hashes, followed by the authorized subset in instruction order.
///
/// The subset is limited to instruction positions, excluding the vote and payer flags.
pub fn vote_proposal_hash(auth_bit: Bitmap64, all_ix_hashes: &[TxHash]) -> TxHash {
    let mut hasher = hash32_hasher(VOTE_PROPOSAL_HASH_DOMAIN);
    for hash in all_ix_hashes {
        hasher.update(hash.as_ref());
    }
    for (index, hash) in all_ix_hashes.iter().take(MAX_IX_COUNT).enumerate() {
        if auth_bit.test(index as u8) {
            hasher.update(hash.as_ref());
        }
    }
    TxHash::new(*hasher.finalize().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AUTH_PAYER_BIT, AUTH_VOTE_BIT};

    #[test]
    fn appends_only_selected_instruction_hashes_in_order() {
        let hashes: [TxHash; 64] = std::array::from_fn(|index| TxHash::new([index as u8; 32]));
        let auth_bit = Bitmap64::default()
            .set(61)
            .set(2)
            .set(AUTH_PAYER_BIT)
            .set(AUTH_VOTE_BIT);
        let mut expected = hash32_hasher(b"milon.ix-auth.batch.v1");
        for hash in hashes.iter().chain([&hashes[2], &hashes[61]]) {
            expected.update(hash.as_ref());
        }
        assert_eq!(
            vote_proposal_hash(auth_bit, &hashes),
            TxHash::new(*expected.finalize().as_bytes())
        );
    }
}
