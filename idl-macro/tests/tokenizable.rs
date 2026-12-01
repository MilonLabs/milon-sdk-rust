use milon_idl_core::{NamedToken, Token, Tokenizable as TokenizableTrait};
use milon_idl_macro::Tokenizable;

#[derive(Clone, Debug, PartialEq, Eq, Tokenizable)]
struct NestedValue {
    count: u64,
    labels: Vec<String>,
}

#[test]
fn derives_bidirectional_struct_conversion() {
    let value = NestedValue {
        count: 7,
        labels: vec!["operator".to_owned(), "treasury".to_owned()],
    };
    let token = value.clone().into_token();

    assert_eq!(NestedValue::from_token(token).unwrap(), value);
}

#[test]
fn rejects_wrong_struct_field_names() {
    let token = Token::Struct {
        name: "NestedValue",
        fields: vec![
            NamedToken {
                name: "wrong",
                value: Token::U64(7),
            },
            NamedToken {
                name: "labels",
                value: Token::Vec(vec![]),
            },
        ],
    };

    assert!(NestedValue::from_token(token).is_err());
}
