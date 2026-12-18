//! Contract fixtures are derived from the sibling chain's IDLs, independently of SDK bindings.
use milon_client::{decode_instruction, decode_resource, get_app_err, idl_core};
use serde_json::Value;
use std::{fs, path::Path};

#[path = "chain_idl_contract/app_upgrade.rs"]
mod app_upgrade;
#[path = "chain_idl_contract/social.rs"]
mod social;

#[test]
fn current_chain_idls_decode_all_instructions_and_errors() {
    let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("idls");
    let chain = sdk.join("../../../Milon/app/idl");
    let index: Value =
        serde_json::from_slice(&fs::read(chain.join("index.json")).unwrap()).unwrap();
    let embedded_index: Value =
        serde_json::from_slice(&fs::read(sdk.join("index.json")).unwrap()).unwrap();
    assert_eq!(embedded_index, index, "stale SDK IDL index");
    assert!(!sdk.join("keyless.idl.json").exists());
    for entry in index["apps"].as_array().unwrap() {
        let file = entry["idl"].as_str().unwrap();
        let document: Value = serde_json::from_slice(&fs::read(chain.join(file)).unwrap()).unwrap();
        let embedded: Value = serde_json::from_slice(&fs::read(sdk.join(file)).unwrap()).unwrap();
        assert_eq!(document, embedded, "stale SDK IDL: {file}");
        assert_app_contract(
            entry["app_id"].as_u64().unwrap() as u8,
            entry["name"].as_str().unwrap(),
            &document,
        );
    }
    assert_errors(&index);
    assert_eq!(get_app_err(69).unwrap().name, "PqSignatureRequired");
}

#[test]
fn supplemental_bridge_bindings_decode_instructions_and_errors() {
    let document = serde_json::from_str(include_str!("../idls/bridge.idl.json")).unwrap();
    assert_app_contract(14, "bridge", &document);
}

fn assert_app_contract(app_id: u8, app_name: &str, document: &Value) {
    for method in document["instructions"].as_array().unwrap() {
        let method_name = method["name"].as_str().unwrap();
        let mut wire = vec![app_id];
        wire.extend_from_slice(&(method["discriminator"].as_u64().unwrap() as u16).to_le_bytes());
        for arg in method["args"].as_array().unwrap() {
            encode_default(arg["type"].as_str().unwrap(), document, &mut wire);
        }
        let decoded = decode_instruction(&wire)
            .unwrap_or_else(|error| panic!("{app_name}::{method_name}: {error}"));
        assert_eq!(decoded.app_name, app_name);
        assert_eq!(decoded.instruction_name, method_name);
        wire.push(0);
        assert!(
            decode_instruction(&wire).is_err(),
            "accepted trailing bytes: {app_name}::{method_name}"
        );
    }
    assert_errors(document);
}

#[test]
fn system_epoch_clock_binding_matches_chain_wire() {
    use milon_client::{
        idl_core::{Method, Token},
        system,
    };

    let instruction = system::EpochClock {}.pack().unwrap();
    assert_eq!(instruction.as_slice(), &[0, 0x61, 0x58]);
    let response = postcard::to_allocvec(&(
        7_u64,
        100_u64,
        1_950_u64,
        5_000_u64,
        110_u64,
        1_000_u64,
        50_u64,
        111_u64,
        2_000_u64,
        20_u64,
        119_u64,
        6_950_u64,
        Some(117_u64),
        Some(6_850_u64),
        2_u64,
        21_u64,
    ))
    .unwrap();
    let status: system::EpochClockStatus = postcard::from_bytes(&response).unwrap();
    assert_eq!(status.epoch, 7);
    assert_eq!(status.start_block, 100);
    assert_eq!(status.next_epoch_timestamp_ms, 6_950);
    assert_eq!(status.freeze_slot, Some(117));
    assert_eq!(status.validator_count, 21);

    let output = idl_core::decode_view_output(instruction, response).unwrap();
    let Token::Struct { name, fields } = output else {
        panic!("expected EpochClockStatus")
    };
    assert_eq!(name, "EpochClockStatus");
    assert_eq!(fields[0].value, Token::U64(7));
    assert_eq!(fields[15].value, Token::U64(21));
}

#[test]
fn account_vote_wire_matches_chain_vectors() {
    use milon_client::{
        account,
        idl_core::{Method, SigningMode, Token},
        primitives::{Address, AnySigner, Bitmap64, ChainId},
    };

    let chain_id = ChainId::new(900_000_001);
    let owner = Address::from_bytes(&[0x11; 20]).unwrap();
    let instruction = account::GetAccount { owner }.pack().unwrap();
    assert_eq!(
        instruction.as_slice(),
        hex_bytes("01562b1111111111111111111111111111111111111111")
    );
    assert_eq!(
        instruction.ix_hash(chain_id).as_bytes().as_slice(),
        hex_bytes("2b5b4de4d702af4e1cce891caea82c262b74b07a5881d13c65f4ba222a0a0ebf")
    );
    let proposal = account::VoteProposal {
        instructions: vec![instruction.into_vec()],
        auth_bit: Bitmap64::from_raw(1),
    };
    let proposal_hash = proposal.proposal_hash(chain_id);
    assert_eq!(
        proposal_hash.as_bytes().as_slice(),
        hex_bytes("f7f7735ff5cdd5ccb82864a4388c4ff272782de034d3b408f9d5495e916a31a2")
    );
    let vote_init = account::VoteInit {
        owner: AnySigner::new(owner),
        proposal,
    };
    let vote = account::Vote {
        owner: AnySigner::new(owner),
        proposal_hash,
    };
    let get_vote = account::GetVote {
        owner,
        proposal_hash,
    };
    assert_eq!(
        account::VoteInit::SIGNING_MODE,
        SigningMode::InstructionsOnly
    );
    let vote_init_wire = "01b5ce1111111111111111111111111111111111111111011701562b111111111111111111111111111111111111111101";
    for (packed, expected) in [
        (vote_init.pack().unwrap(), vote_init_wire),
        (
            vote.pack().unwrap(),
            "01565f1111111111111111111111111111111111111111f7f7735ff5cdd5ccb82864a4388c4ff272782de034d3b408f9d5495e916a31a2",
        ),
        (
            get_vote.pack().unwrap(),
            "01abcb1111111111111111111111111111111111111111f7f7735ff5cdd5ccb82864a4388c4ff272782de034d3b408f9d5495e916a31a2",
        ),
    ] {
        assert_eq!(packed.as_slice(), hex_bytes(expected));
    }

    let decoded = decode_instruction(hex_bytes(vote_init_wire)).unwrap();
    let Token::Struct { fields, .. } = decoded.token else {
        panic!("expected VoteInit fields")
    };
    assert_eq!(fields.iter().map(|field| field.name).collect::<Vec<_>>(), [
        "owner", "proposal"
    ]);
    let Token::Struct { fields, .. } = &fields[1].value else {
        panic!("expected VoteProposal fields")
    };
    assert_eq!(fields[1].name, "auth_bit");
    assert_eq!(fields[1].value, Token::Bitmap64(Bitmap64::from_raw(1)));
}

#[test]
fn account_vote_executed_decodes_from_a_persisted_receipt() {
    use milon_client::{
        account::events::VoteExecuted,
        decode_transaction_history,
        idl_core::Token,
        primitives::{Address, B256},
    };

    const TYPE_TAG: u64 = 11_399_923_413_773_417_331;
    let body = hex_bytes(concat!(
        "f7f7735ff5cdd5ccb82864a4388c4ff272782de034d3b408f9d5495e916a31a2",
        "2222222222222222222222222222222222222222222222222222222222222222",
        "1111111111111111111111111111111111111111",
    ));
    let event = VoteExecuted {
        proposal_hash: B256::new(body[..32].try_into().unwrap()),
        proposal_tx_hash: B256::new([0x22; 32]),
        owner: Address::from_bytes(&[0x11; 20]).unwrap(),
    };
    assert_eq!(VoteExecuted::TYPE_TAG, TYPE_TAG);
    assert_eq!(postcard::to_allocvec(&event).unwrap(), body);

    let mut wire = postcard::to_allocvec(&(
        0_u8,
        1_u64,
        None::<u8>,
        0_u8,
        0_u8,
        [0_u8; 12],
        [0x33_u8; 32],
        1_u8,
        0_u8,
        1_u8,
        TYPE_TAG,
    ))
    .unwrap();
    wire.extend_from_slice(&body);
    wire.extend(postcard::to_allocvec(&(None::<u16>, 17_u64)).unwrap());
    let receipt = decode_transaction_history(&wire).unwrap().receipt;
    assert_eq!(receipt.tx_hash, B256::new([0x33; 32]));
    let [decoded] = receipt.events.as_slice() else {
        panic!("expected one event")
    };
    assert_eq!(decoded.app_name, "account");
    assert_eq!(decoded.event_name, "VoteExecuted");
    assert_eq!(decoded.type_tag, TYPE_TAG);
    let Token::Struct { fields, .. } = &decoded.token else {
        panic!("expected event fields")
    };
    assert_eq!(fields.iter().map(|field| field.name).collect::<Vec<_>>(), [
        "proposal_hash",
        "proposal_tx_hash",
        "owner"
    ]);
    assert_eq!(fields[1].value, Token::FixedBytes(vec![0x22; 32]));
    assert_eq!(receipt.error, None);
    for code in [275, 278, 280, 281] {
        assert_eq!(get_app_err(code).unwrap().name, "UnknownAppError");
    }
}

fn hex_bytes(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|offset| u8::from_str_radix(&hex[offset..offset + 2], 16).unwrap())
        .collect()
}

#[test]
fn current_hongbao_idl_decodes_receipt_events_and_resources() {
    assert_eq!(milon_client::hongbao::APP_ID, 8);
    assert!(matches!(
        get_app_err(13 << 8),
        Err(idl_core::Error::UnknownAppId(13))
    ));
    let chain = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Milon/app/idl/hongbao.idl.json");
    let document: Value = serde_json::from_slice(&fs::read(chain).unwrap()).unwrap();
    for event in document["events"].as_array().unwrap() {
        let name = event["name"].as_str().unwrap();
        let tag = event["typeTag"].as_u64().unwrap();
        let mut wire = postcard::to_allocvec(&tag).unwrap();
        let body_start = wire.len();
        for field in event["fields"].as_array().unwrap() {
            encode_default(field["type"].as_str().unwrap(), &document, &mut wire);
        }
        let decoded = idl_core::decode_event(tag, &wire).unwrap();
        assert_eq!(decoded.app_name, "hongbao");
        assert_eq!(decoded.event_name, name);
        let (decoded_prefix, remaining) =
            idl_core::decode_event_prefix(tag, &wire[body_start..]).unwrap();
        assert_eq!(decoded_prefix, decoded);
        assert!(remaining.is_empty());
    }

    for name in ["_Hongbao", "_HongbaoSettlement"] {
        let resource = document["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|resource| resource["name"] == name)
            .unwrap();
        let tag = resource["typeTag"].as_u64().unwrap();
        let mut body = Vec::new();
        encode_default(resource["type"].as_str().unwrap(), &document, &mut body);
        let decoded = decode_resource(tag, &body).unwrap();
        assert_eq!(decoded.name, name.trim_start_matches('_'));
        assert_eq!(decoded.type_tag, tag);
    }
}

#[test]
fn validator_registration_sequence_decodes_from_receipt() {
    use milon_client::{decode_transaction_history, primitives::AccessValue};

    let document: Value =
        serde_json::from_str(include_str!("../../../Milon/app/idl/validator.idl.json")).unwrap();
    let tag = document["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|resource| resource["name"] == "_ValidatorRegistrationSequence")
        .unwrap()["typeTag"]
        .as_u64()
        .unwrap();
    let sequence = 257_u64;
    let access = vec![([3_u8; 18], None::<()>, (0_u8, tag, sequence))];
    let receipt = (
        [0_u8; 12],
        [1_u8; 32],
        1_u8,
        access,
        Vec::<()>::new(),
        None::<u16>,
        17_u64,
    );
    let history = (
        0_u8,
        1_u64,
        None::<u8>,
        Vec::<()>::new(),
        Vec::<()>::new(),
        receipt,
    );
    let wire = postcard::to_allocvec(&history).unwrap();
    let decoded = decode_transaction_history(&wire).unwrap();
    let AccessValue::Inline(resource) = &decoded.receipt.access[0].last_written else {
        panic!("expected the inline validator registration index");
    };
    assert_eq!(resource.type_tag, tag);
    assert_eq!(resource.token, idl_core::Token::U64(sequence));
    assert_eq!(decoded.receipt.gas_charged, 17);
}

fn assert_errors(document: &Value) {
    let Some(errors) = document.get("errors") else {
        return;
    };
    for error in errors.as_array().unwrap() {
        let code = error["code"].as_u64().unwrap() as u16;
        assert_eq!(
            get_app_err(code).unwrap().name,
            error["name"].as_str().unwrap(),
            "code {code}"
        );
    }
}

fn encode_default(name: &str, document: &Value, wire: &mut Vec<u8>) {
    match name {
        "Address" | "Signer" | "AnySigner" => wire.extend_from_slice(&[0; 20]),
        "B256" => wire.extend_from_slice(&[0; 32]),
        "B144" => wire.extend_from_slice(&[0; 18]),
        "B96" => wire.extend_from_slice(&[0; 12]),
        "Signature" => wire.extend(
            postcard::to_allocvec(&milon_crypto::signature::Signature::ED25519([1; 64].into()))
                .unwrap(),
        ),
        "PublicKey" => {
            wire.extend(postcard::to_allocvec(&milon_crypto::PublicKey::ED25519([1; 32])).unwrap())
        },
        "u8" | "u16" | "u32" | "u64" | "u128" | "usize" | "i8" | "i16" | "i32" | "i64" | "i128"
        | "bool" | "Bitmap64" | "String" | "str" | "bytes" => wire.push(0),
        name if name.starts_with("vec<")
            || name.starts_with("option<")
            || name.starts_with("map<") =>
        {
            wire.push(0)
        },
        name if name.starts_with("tuple<") => {
            let elements = &name[6..name.len() - 1];
            let mut depth = 0;
            let mut start = 0;
            for (offset, character) in elements.char_indices() {
                match character {
                    '<' => depth += 1,
                    '>' => depth -= 1,
                    ',' if depth == 0 => {
                        encode_default(&elements[start..offset], document, wire);
                        start = offset + 1;
                    },
                    _ => {},
                }
            }
            encode_default(&elements[start..], document, wire);
        },
        name if name.starts_with("array<u8;") => {
            let length = name
                .trim_start_matches("array<u8;")
                .trim_end_matches('>')
                .parse::<usize>()
                .unwrap();
            wire.resize(wire.len() + length, 0);
        },
        name => {
            let definition = document["types"]
                .as_array()
                .unwrap()
                .iter()
                .find(|definition| definition["name"] == name)
                .unwrap_or_else(|| panic!("unknown IDL type {name}"));
            let fields = if definition["kind"] == "enum" {
                wire.push(0);
                &definition["variants"][0]["fields"]
            } else {
                &definition["fields"]
            };
            for field in fields.as_array().unwrap() {
                encode_default(field["type"].as_str().unwrap(), document, wire);
            }
        },
    }
}
