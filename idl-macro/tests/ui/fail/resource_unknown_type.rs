//! Resource payloads must resolve through the IDL types section.

use milon_idl_macro::idl;

idl!("tests/ui/fail/resource_unknown_type.idl.json");

fn main() {}
