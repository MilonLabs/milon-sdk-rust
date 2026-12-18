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
fn follow_sponsor_view_and_resource_use_owner_and_active() {
    const FOLLOW_SPONSOR_TAG: u64 = 14_805_218_812_742_557_103;
    let owner = Address::from_bytes(&[7; 20]).unwrap();
    let query = social::GetFollowSponsor { sponsor: owner }.pack().unwrap();
    let body = postcard::to_allocvec(&(owner, true)).unwrap();
    let output: social::FollowSponsor = postcard::from_bytes(&body).unwrap();
    assert_eq!(output.owner, owner);
    assert!(output.active);

    let token = decode_view_output(query, &body).unwrap();
    assert_eq!(
        decode_resource(FOLLOW_SPONSOR_TAG, &body).unwrap().token,
        token
    );
    let Token::Struct { fields, .. } = token else {
        panic!("expected FollowSponsor fields");
    };
    assert_eq!(fields.iter().map(|field| field.name).collect::<Vec<_>>(), [
        "owner", "active"
    ]);
}

#[test]
fn archived_sft_backfill_keeps_its_instruction_and_error_names() {
    let mut wire = vec![5, 0xC2, 0x85]; // BackfillTotalBalance
    wire.extend([7; 20]);
    wire.extend([9; 20]);
    assert_eq!(
        decode_instruction(&wire).unwrap().instruction_name,
        "BackfillTotalBalance"
    );
    assert_eq!(get_app_err(1297).unwrap().name, "TotalBalanceNotReady");
    assert_eq!(get_app_err(1298).unwrap().name, "TotalSupplyNotReady");
}
