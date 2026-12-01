//! Verifies the SDK registry delegates resource decoding to `idl!` output.

use milon_client::idl_core::B256;

#[test]
fn official_resource_decoder_uses_generated_resource_name() {
    let vote = milon_client::account::VoteMeta {
        intent_hash: B256::new([1; 32]),
        expires_at_ms: 42,
        source_tx_hash: B256::new([2; 32]),
    };
    let encoded = postcard::to_allocvec(&vote).expect("encode vote slot");

    let decoded = milon_client::decode_resource(2370275984328722986, encoded)
        .expect("decode account vote slot resource");

    assert_eq!(decoded.name, "VoteSlot");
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
