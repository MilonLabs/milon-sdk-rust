//! Contract fixtures are derived from the sibling chain's IDLs, independently of SDK bindings.
use milon_client::{decode_instruction, decode_resource, get_app_err, idl_core};
use serde_json::Value;
use std::{fs, path::Path};

#[test]
fn current_chain_idls_decode_all_instructions_and_errors() {
    let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("idls");
    let chain = sdk.join("../../../Milon/app/idl");
    let index: Value =
        serde_json::from_slice(&fs::read(chain.join("index.json")).unwrap()).unwrap();
    let embedded_index: Value =
        serde_json::from_slice(&fs::read(sdk.join("index.json")).unwrap()).unwrap();
    assert_eq!(embedded_index, index, "stale SDK IDL index");
    for entry in index["apps"].as_array().unwrap() {
        let file = entry["idl"].as_str().unwrap();
        let document: Value = serde_json::from_slice(&fs::read(chain.join(file)).unwrap()).unwrap();
        let embedded: Value = serde_json::from_slice(&fs::read(sdk.join(file)).unwrap()).unwrap();
        assert_eq!(document, embedded, "stale SDK IDL: {file}");
        let app_id = entry["app_id"].as_u64().unwrap() as u8;
        for method in document["instructions"].as_array().unwrap() {
            let mut wire = vec![app_id];
            wire.extend_from_slice(
                &(method["discriminator"].as_u64().unwrap() as u16).to_le_bytes(),
            );
            for arg in method["args"].as_array().unwrap() {
                encode_default(arg["type"].as_str().unwrap(), &document, &mut wire);
            }
            let decoded = decode_instruction(&wire)
                .unwrap_or_else(|error| panic!("{file} {}: {error}", method["name"]));
            assert_eq!(decoded.app_name, entry["name"].as_str().unwrap());
            assert_eq!(decoded.instruction_name, method["name"].as_str().unwrap());
        }
        assert_errors(&document);
    }
    assert_errors(&index);
    assert_eq!(get_app_err(69).unwrap().name, "PqSignatureRequired");
}

#[test]
fn current_hongbao_idl_decodes_receipt_events_and_resources() {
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
fn validator_registration_index_decodes_from_persisted_history() {
    use milon_client::{decode_transaction_history, primitives::AccessValue};

    // Runtime tag and wire layout from the devnet genesis receipt.
    const REGISTERED_VALIDATORS_TAG: u64 = 4_791_731_291_309_498_411;
    let validators = [[7_u8; 32], [9_u8; 32]];
    let access = vec![(
        [3_u8; 18],
        None::<()>,
        (0_u8, REGISTERED_VALIDATORS_TAG, validators.as_slice()),
    )];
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
    assert_eq!(resource.name, "RegisteredValidators");
    assert_eq!(resource.type_tag, REGISTERED_VALIDATORS_TAG);
    assert_eq!(
        resource.token,
        idl_core::Token::Vec(
            validators
                .into_iter()
                .map(|validator| idl_core::Token::FixedBytes(validator.to_vec()))
                .collect()
        )
    );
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
