//! Single-element tuple generation fixture.

use milon_idl_macro::idl;

idl!("tests/ui/pass/single_tuple.idl.json");

fn main() {
    let _method = tuple_demo::Wrap { value: (7,) };
}
