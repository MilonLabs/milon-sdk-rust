use idl_core::{Address, Method, Token};
use milon_client::{account, idl_core, primitives::SignerIdentity};
use serde::Serialize;

#[derive(Serialize)]
struct NodeKeylessProviderWire {
    provider_id: [u8; 32],
    kind: u8,
    display_name: String,
    issuer: String,
    allowed_algs: Vec<String>,
    max_id_token_age_ms: u64,
    max_session_ttl_ms: u64,
    owner: Option<Address>,
    keys: Vec<()>,
    key_revision: u64,
}

#[test]
fn account_signer_identity_matches_node_postcard_tags_and_widths() {
    let identities = [
        (SignerIdentity::Secp256k1([7; 33].into()), 33, "Secp256k1"),
        (SignerIdentity::Ed25519([7; 32]), 32, "Ed25519"),
        (SignerIdentity::Bls12381([7; 48].into()), 48, "Bls12381"),
        (SignerIdentity::FnDsa512([7; 897].into()), 897, "FnDsa512"),
        (
            SignerIdentity::Keyless {
                address_seed: [7; 32],
            },
            32,
            "Keyless",
        ),
    ];

    for (tag, (expected, width, variant)) in (0_u8..).zip(identities) {
        let mut wire = vec![tag];
        wire.resize(1 + width, 7);
        assert_eq!(postcard::to_allocvec(&expected).unwrap(), wire);
        assert!(postcard::from_bytes::<SignerIdentity>(&wire[..width]).is_err());

        wire.push(13); // AccountSigner encodes identity followed by weight.
        let signer: account::AccountSigner = postcard::from_bytes(&wire).unwrap();
        assert_eq!(signer.weight, 13);
        assert_eq!(SignerIdentity::from(signer.identity), expected);

        let decoded =
            milon_client::decode_resource(account::AccountSigner::TYPE_TAG, wire).unwrap();
        let Token::Struct { fields, .. } = decoded.token else {
            panic!("expected typed AccountSigner resource");
        };
        assert_eq!(fields[0].name, "identity");
        assert!(
            matches!(&fields[0].value, Token::Enum { variant: actual, discriminator, .. }
            if *actual == variant && *discriminator == u32::from(tag))
        );
    }
}

#[test]
fn decodes_node_keyless_provider_string_algorithm_wire() {
    let provider = NodeKeylessProviderWire {
        provider_id: [0x11; 32],
        kind: 0,
        display_name: "Google".to_owned(),
        issuer: "https://issuer.example".to_owned(),
        allowed_algs: vec!["RS256".to_owned()],
        max_id_token_age_ms: 300_000,
        max_session_ttl_ms: 86_400_000,
        owner: None,
        keys: Vec::new(),
        key_revision: 0,
    };
    let encoded = postcard::to_allocvec(&provider).expect("encode node provider");

    let decoded =
        milon_client::decode_resource(10056985480167392574, encoded).expect("decode node provider");

    let Token::Struct { name, fields } = decoded.token else {
        panic!("expected KeylessProvider struct token");
    };
    assert_eq!(name, "KeylessProvider");

    let allowed_algs = fields
        .into_iter()
        .find(|field| field.name == "allowed_algs")
        .expect("allowed_algs field");
    assert_eq!(
        allowed_algs.value,
        Token::Vec(vec![Token::String("RS256".to_owned())])
    );
}

#[test]
fn token_set_uri_uses_node_instruction_discriminator() {
    let wire = milon_client::token::SetUri {
        token: Address::default(),
        uri: "https://milon.com/token.json".to_owned(),
    }
    .pack()
    .expect("pack SetUri instruction");

    let decoded = milon_client::decode_instruction(wire).expect("decode SetUri instruction");
    assert_eq!(decoded.instruction_name, "SetUri");
}
