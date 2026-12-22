use milon_client::{
    NATIVE_TOKEN, decode_instruction, decode_transaction_history,
    idl_core::{Method, Signer, Token},
    primitives::{AccessValue, FRAMED_DYNAMIC_WIRE_MAGIC, PackedInstruction, TxSignature},
    token,
};
use serde::Serialize;

#[test]
fn devnet_genesis_token_create_decodes_the_native_metadata_wire() {
    // Block 0, transaction 0, instruction 3 of devnet genesis
    // GiEix9WcBx59uqQGkn4ydPYAQ7sDUPt7pVeWtRYETN8v.
    let mut wire = vec![2, 0x15, 0x0A];
    wire.extend(NATIVE_TOKEN.to_bytes());
    wire.extend(NATIVE_TOKEN.to_bytes());
    wire.extend(b"\x05Milon\x03MIL\x06\x28https://scan.milonlabs.com/imgs/logo.svg\x1Ahttps://milon.dev/mil.json\x00");

    let decoded = decode_instruction(&wire).unwrap();
    assert_eq!(
        (decoded.app_name, decoded.instruction_name),
        ("token", "Create")
    );
    let token::Method::Create {
        token,
        owner,
        metadata,
    } = token::decode_instruction(&wire).unwrap()
    else {
        panic!("expected Token::Create");
    };
    assert_eq!(token, Signer::new(NATIVE_TOKEN));
    assert_eq!(owner, NATIVE_TOKEN);
    assert_eq!(metadata.symbol, "MIL");
    assert_eq!(metadata.max_supply, None);
    assert_eq!(
        token::Create {
            token,
            owner,
            metadata
        }
        .pack()
        .unwrap()
        .as_slice(),
        wire
    );
}

#[test]
fn devnet_genesis_stream_history_decodes_path_bearing_metadata() {
    #[derive(Serialize)]
    enum Segment {
        Address([u8; 20]),
    }
    let metadata = token::Metadata {
        name: "Milon".into(),
        symbol: "MIL".into(),
        decimals: 6,
        icon: String::new(),
        uri: String::new(),
        max_supply: None,
    };
    let instruction = token::Create {
        token: Signer::new(NATIVE_TOKEN),
        owner: NATIVE_TOKEN,
        metadata: metadata.clone(),
    }
    .pack()
    .unwrap();
    let hash = [3_u8; 18];
    let id = (
        [2_u8, 91],
        vec![Segment::Address(NATIVE_TOKEN.to_bytes())],
        hash,
    );
    let resource = (
        0_u8,
        12_540_935_430_733_747_277_u64,
        postcard::to_allocvec(&metadata).unwrap(),
    );
    let receipt = (
        [0_u8; 12],
        [1_u8; 32],
        1_u8,
        vec![(hash, Some(id), None::<()>, resource)],
        Vec::<()>::new(),
        None::<u16>,
        0_u64,
    );
    let history = postcard::to_allocvec(&(
        *FRAMED_DYNAMIC_WIRE_MAGIC,
        1_u8,
        123_u64,
        None::<u8>,
        Vec::<TxSignature>::new(),
        Vec::<PackedInstruction>::from([instruction]),
        receipt,
    ))
    .unwrap();
    let history = decode_transaction_history(&history).unwrap();
    assert_eq!(
        decode_instruction(&history.instructions[0])
            .unwrap()
            .instruction_name,
        "Create"
    );
    let access = &history.receipt.access[0];
    assert_eq!(access.resource_id.as_array(), &hash);
    let AccessValue::Inline(resource) = &access.last_written else {
        panic!("expected inline metadata");
    };
    let Token::Struct { fields, .. } = &resource.token else {
        panic!("expected Token Metadata fields");
    };
    assert_eq!(fields[1].value, Token::String("MIL".into()));
}
