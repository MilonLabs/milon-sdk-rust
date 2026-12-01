//! Minimal valid IDL macro fixture.

use milon_idl_core::Method;
use milon_idl_macro::idl;

idl!("tests/ui/pass/minimal.idl.json");

fn main() {
    assert_eq!(demo::Label::TYPE_TAG, 4454442085531989710);
    assert_eq!(demo::DemoMode::TYPE_TAG, 17947950995871299984);
    assert_eq!(demo::events::LabelChanged::TYPE_TAG, 777);
    assert_eq!(demo::LabelOf::OUTPUT_TYPE_TAG, None);

    let value = demo::ByteContainers {
        fixed: [7_u8; 32].into(),
        short_fixed: [8_u8; 12].into(),
        resource_fixed: [9_u8; 18].into(),
        dynamic: vec![1_u8, 2, 3],
        chunks: vec![vec![4_u8, 5, 6]],
    };

    assert_eq!(value.fixed.as_slice(), &[7_u8; 32]);
    assert_eq!(value.short_fixed.as_slice(), &[8_u8; 12]);
    assert_eq!(value.resource_fixed.as_slice(), &[9_u8; 18]);
    assert_eq!(value.dynamic.as_slice(), &[1_u8, 2, 3]);
    assert_eq!(value.chunks[0].as_slice(), &[4_u8, 5, 6]);

    let pool = milon_idl_core::Address::default();
    let packed = demo::LabelOf { pool }.pack().unwrap();
    assert_eq!(&packed.as_slice()[..3], &[demo::APP_ID, 0xef, 0xbe]);
    use milon_idl_core::DecodeInstruction as _;
    let decoded: demo::Method = packed.decode_instruction().unwrap();
    assert_eq!(decoded, demo::Method::LabelOf { pool });
}
