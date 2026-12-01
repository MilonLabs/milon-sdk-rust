use milon_idl_core::{Address, Method};
use milon_idl_macro::idl;

idl!("tests/ui/pass/event_instruction_name_collision.idl.json");

fn main() {
    let instruction = collision::Mint {
        token: Address::default(),
    };
    let event = collision::events::Mint {
        token: Address::default(),
    };
    let _ = instruction.pack().unwrap();
    let _ = event;
    let _ = collision::Method::Mint {
        token: Address::default(),
    };
}
