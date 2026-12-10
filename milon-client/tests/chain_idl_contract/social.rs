use milon_client::{
    decode_instruction, decode_resource, dex, identity,
    idl_core::{Method, Token, decode_view_output},
    primitives::{Address, Signer},
    social,
};

#[test]
fn community_membership_instructions_match_chain_wire() {
    let admin = Address::from_bytes(&[0x11; 20]).unwrap();
    let community_did = Address::from_bytes(&[0x22; 20]).unwrap();
    let invited_member = Address::from_bytes(&[0x33; 20]).unwrap();
    let other_member = Address::from_bytes(&[0x44; 20]).unwrap();

    // Postcard uses the same address bytes for signers and inputs.
    let mut invite_wire = vec![10];
    invite_wire.extend_from_slice(&15042_u16.to_le_bytes());
    for address in [admin, community_did, invited_member] {
        invite_wire.extend_from_slice(&address.to_bytes());
    }
    let invite = social::AddCommunityMember {
        admin: Signer::new(admin),
        community_did,
        member: Signer::new(invited_member),
    };
    assert_eq!(invite.pack().unwrap().as_slice(), invite_wire);
    let Token::Struct { fields, .. } = decode_instruction(&invite_wire).unwrap().token else {
        panic!("expected invitation fields");
    };
    assert_eq!(fields[0].value, Token::Signer(Signer::new(admin)));
    assert_eq!(fields[1].name, "community_did");
    assert_eq!(fields[1].value, Token::Address(community_did));
    assert_eq!(fields[2].value, Token::Signer(Signer::new(invited_member)));

    let mut remove_wire = vec![10];
    remove_wire.extend_from_slice(&62596_u16.to_le_bytes());
    remove_wire.extend_from_slice(&admin.to_bytes());
    remove_wire.extend_from_slice(&community_did.to_bytes());
    remove_wire.push(2);
    remove_wire.extend_from_slice(&invited_member.to_bytes());
    remove_wire.extend_from_slice(&other_member.to_bytes());
    let remove = social::RemoveCommunityMembers {
        admin: Signer::new(admin),
        community_did,
        members: vec![invited_member, other_member],
    };
    assert_eq!(remove.pack().unwrap().as_slice(), remove_wire);
    let decoded = decode_instruction(&remove_wire).unwrap();
    assert_eq!(decoded.instruction_name, "RemoveCommunityMembers");
    let Token::Struct { fields, .. } = decoded.token else {
        panic!("expected member removal fields");
    };
    assert_eq!(fields[2].name, "members");
    assert_eq!(
        fields[2].value,
        Token::Vec(vec![
            Token::Address(invited_member),
            Token::Address(other_member),
        ])
    );
}

#[test]
fn community_dids_decode_from_social_and_identity_outputs() {
    let address_bytes = [0x22; 20];
    let community_did: <social::CreateCommunity as Method>::Output =
        Address::from_bytes(&address_bytes).unwrap();
    let hongbao_id = Address::from_bytes(&[0x33; 20]).unwrap();
    let query = social::HongbaoCommunity { hongbao_id }.pack().unwrap();
    let output: <social::HongbaoCommunity as Method>::Output =
        postcard::from_bytes(&address_bytes).unwrap();
    assert_eq!(output, community_did);
    assert_eq!(
        decode_view_output(&query, address_bytes).unwrap(),
        Token::Address(community_did)
    );

    // The chain appends Community after Personal and Organization.
    assert_eq!(
        postcard::from_bytes::<identity::DidSubjectType>(&[2]).unwrap(),
        identity::DidSubjectType::Community
    );
    assert_eq!(
        postcard::from_bytes::<dex::DidSubjectType>(&[2]).unwrap(),
        dex::DidSubjectType::Community
    );
}

#[test]
fn community_settings_decode_as_a_receipt_resource() {
    const COMMUNITY_SETTINGS_TAG: u64 = 14_953_250_702_271_763_066;
    let uri = r#"{"name":"Reading club"}"#;
    let body = postcard::to_allocvec(&(1_u8, true, uri)).unwrap();
    let settings: social::CommunitySettings = postcard::from_bytes(&body).unwrap();
    assert_eq!(settings.join_mode, social::JoinMode::Approval);
    assert!(settings.mutations_enabled);
    assert_eq!(settings.uri, uri);

    let resource = decode_resource(COMMUNITY_SETTINGS_TAG, &body).unwrap();
    let Token::Struct { name, fields } = resource.token else {
        panic!("expected community settings fields");
    };
    assert_eq!(name, "CommunitySettings");
    assert_eq!(fields[2].value, Token::String(uri.into()));
    let mut framed = body;
    framed.push(0xA5);
    let (decoded, remaining) =
        milon_client::idl_core::decode_resource_prefix(COMMUNITY_SETTINGS_TAG, &framed).unwrap();
    assert_eq!(decoded.type_tag, COMMUNITY_SETTINGS_TAG);
    assert_eq!(remaining, &[0xA5]);
}
