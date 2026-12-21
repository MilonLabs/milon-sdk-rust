//! Verifies the SDK macro accepts the checked-in demo IDL schema.

use milon_idl_core::{
    Address, Method, NamedToken, SigningMode, Token, decode_resource, decode_view_output,
};
use milon_idl_macro::idl;

idl!("../milon-client/idls/demo.idl.json");
idl!("../milon-client/idls/account.idl.json");
idl!("../milon-client/idls/identity.idl.json");

#[test]
fn account_idl_derives_signing_mode_from_first_argument() {
    assert_eq!(
        account::VoteInit::SIGNING_MODE,
        SigningMode::InstructionsOnly
    );
    assert_eq!(account::Vote::SIGNING_MODE, SigningMode::InstructionsOnly);
    assert_eq!(
        account::Create::SIGNING_MODE,
        SigningMode::PayerAndInstructions
    );
}

#[test]
fn latest_demo_idl_exposes_dynamic_instruction_decoder() {
    let wire = demo::OpenGasSponsorPool {
        pool: Address::from_bytes(&[1; 20]).unwrap(),
    }
    .pack()
    .unwrap();

    let decoded = demo::decode_decoded_instruction(wire.as_ref()).unwrap();

    assert_eq!(decoded.app_id, demo::APP_ID);
    assert_eq!(decoded.app_name, "demo");
    assert_eq!(decoded.instruction_name, "OpenGasSponsorPool");
}

#[test]
fn latest_demo_idl_exports_type_tags() {
    assert_eq!(demo::Label::TYPE_TAG, 17171651226162355183);
    assert_eq!(demo::DemoMode::TYPE_TAG, 5404942628480427284);
    assert_eq!(
        demo::events::EventCreditApplied::TYPE_TAG,
        14232600292727055113
    );
    assert_eq!(demo::LabelOf::OUTPUT_TYPE_TAG, Some(demo::Label::TYPE_TAG));
    assert_eq!(
        demo::EchoMode::OUTPUT_TYPE_TAG,
        Some(demo::DemoMode::TYPE_TAG)
    );
}

#[test]
fn latest_demo_idl_decodes_resource_type_by_tag() {
    let raw = postcard::to_allocvec(&demo::Label {
        text: "resource".to_owned(),
    })
    .unwrap();
    let decoded = decode_resource(demo::Label::TYPE_TAG, raw).unwrap();

    assert_eq!(decoded.name, "Label");
    assert_eq!(decoded.token, Token::Struct {
        name: "Label",
        fields: vec![NamedToken {
            name: "text",
            value: Token::String("resource".to_owned()),
        }],
    });
}

#[test]
fn latest_demo_idl_generates_named_resource_enum() {
    let address = Address::from_bytes(&[6; 20]).unwrap();
    let raw = postcard::to_allocvec(&address).unwrap();

    let resource = demo::resources::Resource::decode(17438174819379414968, &raw).unwrap();

    assert_eq!(resource, demo::resources::Resource::Admin(address));
    let decoded = resource.into_decoded();
    assert_eq!(decoded.name, "Admin");
    assert_eq!(decoded.type_tag, 17438174819379414968);
    assert_eq!(decoded.token, Token::Address(address));
}

#[test]
fn resource_enum_uses_payload_type_from_types() {
    let schemas = identity::CredentialSchemas {
        schemas: vec!["KycLevel2".to_owned()],
    };
    let wire = postcard::to_allocvec(&schemas).unwrap();
    let resource =
        identity::resources::Resource::decode(identity::CredentialSchemas::TYPE_TAG, &wire)
            .unwrap();
    assert_eq!(
        resource,
        identity::resources::Resource::CredentialSchemas(schemas)
    );
}

#[test]
fn latest_demo_idl_decodes_builtin_address_resource_type_by_tag() {
    let address = Address::from_bytes(&[7; 20]).unwrap();
    let raw = postcard::to_allocvec(&address).unwrap();
    let decoded = decode_resource(17438174819379414968, raw).unwrap();

    assert_eq!(decoded.name, "Address");
    assert_eq!(decoded.token, Token::Address(address));
}

#[test]
fn identity_idl_decodes_compound_builtin_resource_types_by_tag() {
    let raw = postcard::to_allocvec(&vec![[4u8; 16]]).unwrap();
    let decoded = decode_resource(identity::DisclosedCredentials::TYPE_TAG, raw).unwrap();
    assert_eq!(decoded.token, Token::Struct {
        name: "DisclosedCredentials",
        fields: vec![NamedToken {
            name: "ids",
            value: Token::Vec(vec![Token::Array(vec![Token::U8(4); 16])]),
        }],
    });
}

#[test]
fn latest_demo_idl_decodes_view_output_as_token() {
    let pool = Address::from_bytes(&[8; 20]).unwrap();
    let account = Address::from_bytes(&[9; 20]).unwrap();
    let packed = demo::ScoreOf { pool, account }.pack().unwrap();
    let raw = postcard::to_allocvec(&77_u64).unwrap();

    let token = decode_view_output(&packed, raw).unwrap();

    assert_eq!(token, Token::U64(77));
}
