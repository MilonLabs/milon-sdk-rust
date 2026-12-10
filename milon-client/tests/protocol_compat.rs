use idl_core::{Address, Method, Token};
use milon_client::{account, idl_core, primitives::SignerIdentity};

#[test]
fn account_signer_identity_matches_node_postcard_tags_and_widths() {
    let identities = [
        (SignerIdentity::Secp256k1([7; 33].into()), 33, "Secp256k1"),
        (SignerIdentity::Ed25519([7; 32]), 32, "Ed25519"),
        (SignerIdentity::Bls12381([7; 48].into()), 48, "Bls12381"),
        (SignerIdentity::FnDsa512([7; 897].into()), 897, "FnDsa512"),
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
fn account_signer_identity_rejects_removed_tag() {
    let mut wire = [7; 33];
    wire[0] = 4;
    assert!(postcard::from_bytes::<SignerIdentity>(&wire).is_err());
    assert!(postcard::from_bytes::<account::SignerIdentity>(&wire).is_err());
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
