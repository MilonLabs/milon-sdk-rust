use milon_client::{commission, decode_resource, get_app_err, idl_core::Token, primitives::B256};

#[test]
fn ttl_managed_commission_receipt_decodes_the_wire_tuple() {
    let tag = 2_195_621_350_115_453_600;
    let group = B256::from([4; 32]);
    let wire = postcard::to_allocvec(&(Some(true), Some(group))).unwrap();
    let (resource, tail) = commission::resources::Resource::decode_prefix(tag, &wire).unwrap();
    assert!(tail.is_empty());
    assert_eq!(
        resource,
        commission::resources::Resource::CollectionSftReceived((Some(true), Some(group)))
    );
    let value = decode_resource(tag, &wire).unwrap();
    assert!(matches!(
        value.token,
        Token::Tuple(ref fields) if fields.first() == Some(&Token::Option(Some(Box::new(Token::Bool(true)))))
    ));
    assert_eq!(get_app_err(80).unwrap().name, "TtlRejected");
}
