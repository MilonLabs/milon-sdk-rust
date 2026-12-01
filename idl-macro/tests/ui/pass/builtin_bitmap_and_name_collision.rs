//! Verifies built-in bitmap and byte types with colliding instruction names compile.

use milon_crypto::Address;
use milon_idl_core::{AnySigner, B256, Bitmap64, Method};
use milon_idl_macro::idl;

idl!("tests/ui/pass/builtin_bitmap_and_name_collision.idl.json");

fn main() {
	assert_eq!(collision::Metadata::TYPE_TAG, 101);
	assert_eq!(collision::Transfer::TYPE_TAG, 102);
	assert_eq!(collision::GetMetadata::OUTPUT_TYPE_TAG, Some(101));
	assert_eq!(collision::EntryTransfer::OUTPUT_TYPE_TAG, None);

	let request = collision::GetMetadata {
		bits: Bitmap64::from_raw(3),
		tx_hash: B256::new([5; 32]),
		instruction: vec![9, 1],
		any_signer: AnySigner::new(Address::from_bytes(&[3; 20]).unwrap()),
	};
	let _ = request.pack().unwrap();
	let _ = collision::EntryTransfer.pack().unwrap();
    let _ = collision::Metadata {
        bits: Bitmap64::from_raw(7),
        tx_hash: B256::new([6; 32]),
        instruction: vec![9, 2],
        any_signer: AnySigner::new(Address::from_bytes(&[4; 20]).unwrap()),
    };
    let _ = collision::Transfer {};
}
