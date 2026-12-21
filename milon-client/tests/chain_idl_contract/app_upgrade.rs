use milon_client::{
    decode_instruction, decode_resource, get_app_err,
    idl_core::{Method, Token, decode_view_output},
    nft,
    primitives::Address,
    sftoken, social,
};

#[test]
fn sft_totals_use_the_chain_u64_wire_type() {
    let sft = Address::from_bytes(&[7; 20]).unwrap();
    let owner = Address::from_bytes(&[9; 20]).unwrap();
    let amount = [0xAC, 0x02]; // Postcard u64 300
    for query in [
        sftoken::TotalBalanceOf { sft, owner }.pack().unwrap(),
        sftoken::TotalSupply { sft }.pack().unwrap(),
        sftoken::BalanceOf {
            sft,
            token_id: 10,
            owner,
        }
        .pack()
        .unwrap(),
        nft::TotalSupply {
            collection: sft,
            seed: 10,
        }
        .pack()
        .unwrap(),
    ] {
        assert_eq!(decode_view_output(query, amount).unwrap(), Token::U64(300));
    }
    let value = decode_resource(5_563_585_020_063_213_298, amount).unwrap();
    assert_eq!((value.name, value.token), ("u64", Token::U64(300)));
}

#[test]
fn follow_sponsor_view_returns_address_and_archived_resources_still_decode() {
    const FOLLOW_SPONSOR_TAG: u64 = 14_805_218_812_742_557_103;
    let owner = Address::from_bytes(&[7; 20]).unwrap();
    let query = social::FollowSponsor { sponsor: owner }.pack().unwrap();
    assert_eq!(
        decode_view_output(query, owner.to_bytes()).unwrap(),
        Token::Address(owner)
    );

    let body = postcard::to_allocvec(&(owner, true)).unwrap();
    let token = decode_resource(FOLLOW_SPONSOR_TAG, &body).unwrap().token;
    let Token::Struct { fields, .. } = token else {
        panic!("expected FollowSponsor fields");
    };
    assert_eq!(fields.iter().map(|field| field.name).collect::<Vec<_>>(), [
        "owner", "active"
    ]);
}

#[test]
fn archived_sft_backfill_decodes_and_reused_errors_follow_current_chain() {
    let mut wire = vec![5, 0xC2, 0x85]; // BackfillTotalBalance
    wire.extend([7; 20]);
    wire.extend([9; 20]);
    assert_eq!(
        decode_instruction(&wire).unwrap().instruction_name,
        "BackfillTotalBalance"
    );
    assert_eq!(get_app_err(1297).unwrap().name, "SlotMintLimitExceeded");
    assert_eq!(get_app_err(1298).unwrap().name, "SlotPolicyLocked");
}

#[test]
fn archived_hongbao_settlements_decode_after_the_live_view_was_removed() {
    let creator = Address::from_bytes(&[7; 20]).unwrap();
    let body = postcard::to_allocvec(&(creator, 3_u8, 257_u64, 257_u64)).unwrap();
    let decoded = decode_resource(5_588_666_060_635_835_217, body).unwrap();
    let Token::Struct { name, fields } = decoded.token else {
        panic!("expected archived HongbaoSettlement");
    };
    assert_eq!(name, "HongbaoSettlement");
    assert_eq!(fields[0].value, Token::Address(creator));
    assert_eq!(fields[2].value, Token::U64(257));
}

#[test]
fn archived_framed_token_metadata_decodes_before_max_supply_was_added() {
    let body = postcard::to_allocvec(&("Voucher", "VCH", 6_u8, "icon", "uri")).unwrap();
    let decoded = decode_resource(12_540_935_430_733_747_277, body).unwrap();
    let Token::Struct { fields, .. } = decoded.token else {
        panic!("expected Token Metadata");
    };
    assert_eq!(fields.len(), 5);
    assert_eq!(fields[1].value, Token::String("VCH".into()));
    assert_eq!(fields[4].value, Token::String("uri".into()));
}
