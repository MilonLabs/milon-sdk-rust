//! Method identifier selection for generated IDL instruction structs.

use crate::schema::{IdlDocument, IdlInstruction};
use convert_case::{Case, Casing};
use proc_macro2::{Ident, Span};

/// Chooses a collision-free Rust struct identifier for an IDL instruction.
pub(super) fn method_struct_ident(instruction: &IdlInstruction, document: &IdlDocument) -> Ident {
    if !document
        .types
        .iter()
        .any(|type_def| type_def.name == instruction.name)
    {
        return ident(&instruction.name);
    }

    let instruction_name = instruction.name.to_case(Case::Pascal);
    match instruction.kind.as_str() {
        "view" => ident(&format!("Get{instruction_name}")),
        "entry" | "write" => ident(&format!("Entry{instruction_name}")),
        _ => unreachable!("validated instruction kind"),
    }
}

fn ident(name: &str) -> Ident {
    Ident::new(name, Span::call_site())
}
