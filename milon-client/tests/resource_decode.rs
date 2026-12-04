//! Verifies the SDK registry delegates resource decoding to `idl!` output.

use milon_client::idl_core::{B256, Token};

#[test]
fn official_resource_decoder_uses_generated_resource_name() {
    const VOTE_SLOT_TYPE_TAG: u64 = 17_310_772_253_093_986_646;
    let proposal_hash = B256::new([1; 32]);
    let proposal_tx_hash = B256::new([2; 32]);
    let encoded = postcard::to_allocvec(&(proposal_hash, 42_u64, proposal_tx_hash))
        .expect("encode vote slot");
    let vote: milon_client::account::VoteMeta =
        postcard::from_bytes(&encoded).expect("decode typed vote metadata");
    assert_eq!(vote.proposal_hash, proposal_hash);
    assert_eq!(vote.expires_at_ms, 42);
    assert_eq!(vote.proposal_tx_hash, proposal_tx_hash);

    let decoded = milon_client::decode_resource(VOTE_SLOT_TYPE_TAG, encoded)
        .expect("decode account vote slot resource");

    assert_eq!(decoded.name, "VoteSlot");
    let Token::Struct { fields, .. } = decoded.token else {
        panic!("expected vote metadata fields");
    };
    assert_eq!(fields.iter().map(|field| field.name).collect::<Vec<_>>(), [
        "proposal_hash",
        "expires_at_ms",
        "proposal_tx_hash"
    ]);
}

#[test]
fn system_generated_resources_decode_legacy_raw_hash32() {
    const RAW_HASH32_TYPE_TAG: u64 = 12_016_729_314_829_497_160;
    let value = B256::new([3; 32]);
    let encoded = postcard::to_allocvec(&value).expect("encode legacy raw hash32");

    let decoded = milon_client::system::resources::decode_resource(RAW_HASH32_TYPE_TAG, &encoded)
        .expect("decode legacy raw hash32 through generated resources");

    assert_eq!(decoded.name, "B256");
    assert_eq!(decoded.type_tag, RAW_HASH32_TYPE_TAG);
    assert_eq!(
        decoded.token,
        milon_client::idl_core::Token::FixedBytes(vec![3; 32])
    );
}
