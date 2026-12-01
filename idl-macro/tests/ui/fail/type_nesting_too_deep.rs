//! Excessive IDL type nesting rejection fixture.

use milon_idl_macro::idl;

idl!("tests/ui/fail/type_nesting_too_deep.idl.json");

fn main() {}
