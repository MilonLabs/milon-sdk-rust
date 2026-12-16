use idl_core::{Address, Method, Signer, Token};
use milon_client::{idl_core, primitives};
use primitives::AccessValue;
use serde::Serialize;

#[test]
fn facade_reexports_all_sdk_crates() {
    assert_eq!(core::mem::size_of::<primitives::B256>(), 32);
}

#[test]
fn official_facade_decodes_token_claim_faucet() {
    let claimer = Signer::new(Address::from_bytes(&[7; 20]).unwrap());
    let wire = milon_client::token::ClaimFaucet { claimer }.pack().unwrap();
    let decoded = milon_client::decode_instruction(wire).unwrap();

    assert_eq!(decoded.app_id, 2);
    assert_eq!(decoded.app_name, "token");
    assert_eq!(decoded.instruction_name, "ClaimFaucet");
    assert!(matches!(decoded.token, Token::Struct {
        name: "ClaimFaucet",
        ..
    }));
}

#[test]
fn official_facade_decodes_funds_reward_reserve() {
    let wire = milon_client::funds::RewardReserve {
        asset: Address::from_bytes(&[7; 20]).unwrap(),
    }
    .pack()
    .unwrap();
    let decoded = milon_client::decode_instruction(wire).unwrap();

    assert_eq!(decoded.app_id, 11);
    assert_eq!(decoded.app_name, "funds");
    assert_eq!(decoded.instruction_name, "RewardReserve");
}

#[test]
fn official_facade_decodes_commission_order() {
    let wire = milon_client::commission::Order {
        order_id: Address::from_bytes(&[8; 20]).unwrap(),
    }
    .pack()
    .unwrap();
    let decoded = milon_client::decode_instruction(wire).unwrap();

    assert_eq!(decoded.app_id, 12);
    assert_eq!(decoded.app_name, "commission");
    assert_eq!(decoded.instruction_name, "Order");
}

#[test]
fn official_facade_decodes_randomness_latest_beacon() {
    let wire = milon_client::randomness::LatestBeacon {}.pack().unwrap();
    let decoded = milon_client::decode_instruction(wire).unwrap();

    assert_eq!(decoded.app_id, 7);
    assert_eq!(decoded.app_name, "randomness");
    assert_eq!(decoded.instruction_name, "LatestBeacon");
}

#[test]
fn official_facade_decodes_current_validator_register_method() {
    let owner = Signer::new(Address::from_bytes(&[7; 20]).unwrap());
    let consensus_account = Signer::new(Address::from_bytes(&[8; 20]).unwrap());
    let wire = milon_client::validator::RegisterValidator {
        owner,
        consensus_account,
        consensus_pubkey: vec![10; 32],
        bls_pubkey: vec![11; 48],
        bls_proof: vec![12; 96],
        ed25519_pubkey: vec![13; 32],
        self_stake: 10_000,
        commission_rate_bps: 100,
    }
    .pack()
    .unwrap();
    let decoded = milon_client::decode_instruction(wire).unwrap();

    assert_eq!(decoded.app_id, 7);
    assert_eq!(decoded.app_name, "validator");
    assert_eq!(decoded.instruction_name, "RegisterValidator");
}

#[test]
fn official_facade_decodes_current_system_validator_bootstrap_schema() {
    let wire = milon_client::system::BootstrapRegisteredValidatorSet {
        validators: vec![primitives::B256::new([9; 32])],
    }
    .pack()
    .unwrap();
    let decoded = milon_client::decode_instruction(wire).unwrap();

    assert_eq!(decoded.app_id, 0);
    assert_eq!(decoded.app_name, "system");
    assert_eq!(decoded.instruction_name, "BootstrapRegisteredValidatorSet");
}

#[test]
fn official_facade_decodes_randomness_demo_request_reveal() {
    let owner = Signer::new(Address::from_bytes(&[8; 20]).unwrap());
    let token_id = primitives::B256::new([9; 32]);
    let wire = milon_client::randomness_demo::RequestReveal { owner, token_id }
        .pack()
        .unwrap();
    let decoded = milon_client::decode_instruction(wire).unwrap();

    assert_eq!(decoded.app_id, 254);
    assert_eq!(decoded.app_name, "randomness_demo");
    assert_eq!(decoded.instruction_name, "RequestReveal");
}

#[test]
fn official_facade_preserves_unknown_app_id() {
    let decoded = milon_client::decode_instruction([242, 0, 0]).unwrap();

    assert_eq!(decoded.app_id, 242);
    assert!(matches!(decoded.token, Token::Unknown {
        type_tag: 242,
        ..
    }));
}

#[test]
fn official_facade_preserves_unknown_method() {
    let wire = [milon_client::token::APP_ID, 0xFF, 0xFF];
    let decoded = milon_client::decode_instruction(wire).unwrap();

    assert_eq!(decoded.app_id, milon_client::token::APP_ID);
    assert_eq!(decoded.instruction_name, "Unknown");
    assert!(matches!(
        decoded.token,
        Token::Unknown {
            type_tag: 0xffff,
            raw_bytes,
        } if raw_bytes == wire
    ));
}

#[test]
fn official_facade_decodes_block_seed_payloads_in_typed_history() {
    const RAW_HASH32_TYPE_TAG: u64 = 12_016_729_314_829_497_160;
    const FIRST_SEED: [u8; 32] = [
        0xF4, 0x83, 0x5E, 0xCB, 0x74, 0x2B, 0xE0, 0x61, 0x11, 0xF2, 0xFC, 0xFA, 0x48, 0xDC, 0x00,
        0x7B, 0x96, 0x8B, 0x02, 0x58, 0x56, 0x65, 0xD0, 0x7B, 0x1E, 0xAA, 0xCB, 0xEB, 0x9B, 0xED,
        0x08, 0x32,
    ];
    const LAST_SEED: [u8; 32] = [
        0xD4, 0x67, 0xAF, 0x59, 0xD0, 0x17, 0x16, 0x2F, 0xB1, 0x76, 0xBA, 0xD2, 0xEC, 0x1E, 0x7F,
        0xCC, 0x15, 0x8C, 0x52, 0x71, 0xF6, 0x03, 0x7C, 0xAB, 0x98, 0x45, 0x84, 0x8F, 0xAD, 0x32,
        0x76, 0x04,
    ];

    #[derive(Serialize)]
    struct TaggedValue(u64, [u8; 32]);

    #[derive(Serialize)]
    enum PersistedValue {
        Inline(TaggedValue),
    }

    #[derive(Serialize)]
    struct AccessRecord {
        resource_id: [u8; 18],
        first_snapshot: Option<PersistedValue>,
        last_written: PersistedValue,
    }

    #[derive(Serialize)]
    struct Receipt {
        tx_id: [u8; 12],
        tx_hash: [u8; 32],
        state: u8,
        access: Vec<AccessRecord>,
        events: Vec<TaggedValue>,
        error: Option<u16>,
        gas_charged: u64,
    }

    #[derive(Serialize)]
    struct History {
        history_type: u8,
        stamp: u64,
        payer: Option<u8>,
        signatures: Vec<primitives::TxSignature>,
        instructions: Vec<primitives::PackedInstruction>,
        receipt: Receipt,
    }

    let wire = postcard::to_allocvec(&History {
        history_type: 0,
        stamp: 0,
        payer: None,
        signatures: Vec::new(),
        instructions: vec![primitives::PackedInstruction::new(vec![0, 0x30, 0xC1])],
        receipt: Receipt {
            tx_id: [0; 12],
            tx_hash: [0; 32],
            state: 1,
            access: vec![AccessRecord {
                resource_id: [0; 18],
                first_snapshot: Some(PersistedValue::Inline(TaggedValue(
                    RAW_HASH32_TYPE_TAG,
                    FIRST_SEED,
                ))),
                last_written: PersistedValue::Inline(TaggedValue(RAW_HASH32_TYPE_TAG, LAST_SEED)),
            }],
            events: Vec::new(),
            error: None,
            gas_charged: 0,
        },
    })
    .expect("encode typed transaction history");

    let decoded = milon_client::decode_transaction_history(&wire).expect("decode history");
    let access = &decoded.receipt.access[0];

    let first_snapshot = match access.first_snapshot.as_ref() {
        Some(AccessValue::Inline(resource)) => resource,
        other => panic!("unexpected first snapshot: {other:?}"),
    };
    // The wire tag identifies the shared B256 payload type of both system resources.
    assert_eq!(first_snapshot.name, "B256");
    assert_eq!(first_snapshot.type_tag, RAW_HASH32_TYPE_TAG);
    assert_eq!(first_snapshot.token, Token::FixedBytes(FIRST_SEED.to_vec()));

    let last_written = match &access.last_written {
        AccessValue::Inline(resource) => resource,
        other => panic!("unexpected last written value: {other:?}"),
    };
    assert_eq!(last_written.name, "B256");
    assert_eq!(last_written.type_tag, RAW_HASH32_TYPE_TAG);
    assert_eq!(last_written.token, Token::FixedBytes(LAST_SEED.to_vec()));
}
