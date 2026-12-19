use milon_client::{
    evidence::{BlockEvidenceError, CommittedBlock, transaction_root, verified_access_value},
    idls::decode_transaction_history_metadata,
};

#[test]
fn external_values_require_a_known_layout_even_when_the_hash_matches() {
    let unknown = postcard::to_allocvec(&(u64::MAX, 42_u64)).unwrap();
    let hash = *blake3::hash(&unknown).as_bytes();
    assert!(matches!(
        verified_access_value(hash, hash, &unknown),
        Err(BlockEvidenceError::History(_))
    ));
    assert!(matches!(
        verified_access_value(hash, [0; 32], &unknown),
        Err(BlockEvidenceError::Resource)
    ));
}

#[test]
fn a_block_rejects_wrong_history_count_and_root() {
    let history = b"canonical transaction history";
    let root = transaction_root([history.as_slice()]);
    let header = CommittedBlock {
        number: 8,
        epoch: 9,
        slot: 10,
        hash: [0; 32],
        prev_hash: [7; 32],
        state_hash: [3; 32],
        membership_hash: [2; 32],
        tx_root: root,
        tx_count: 1,
        timestamp: 456,
    };
    assert!(matches!(
        header.verify_transactions([]),
        Err(BlockEvidenceError::HistoryCount)
    ));
    assert!(matches!(
        header.verify_transactions([b"wrong".as_slice()]),
        Err(BlockEvidenceError::TransactionRoot)
    ));
    header.verify_transactions([history.as_slice()]).unwrap();
}

#[test]
fn an_archived_bridge_reservation_preserves_its_canonical_event_body() {
    let intent = (
        [4_u8; 32],
        1_u8,
        [5_u8; 20],
        789_u64,
        6_u64,
        vec![([1_u8; 20], [2_u8; 32], [3_u8; 32])],
        [0_u8; 32],
        [8_u8; 20],
    );
    let order = (
        intent,
        [6_u8; 20],
        [7_u8; 32],
        2_u64,
        787_u64,
        [7_u8; 32],
        [8_u8; 32],
        [9_u8; 32],
        0_u8,
        (0_u64, [0_u8; 32], [0_u8; 32], 0_u32),
        Vec::<[u8; 32]>::new(),
    );
    let event = ([9_u8; 32], order, Some(0_u32));
    let raw = postcard::to_allocvec(&event).unwrap();
    let receipt = (
        [1_u8; 12],
        [2_u8; 32],
        1_u8,
        Vec::<()>::new(),
        vec![(7_920_060_100_616_598_627_u64, event)],
        None::<u16>,
        0_u64,
    );
    let canonical = postcard::to_allocvec(&(
        0_u8,
        5_u64,
        None::<u8>,
        Vec::<()>::new(),
        Vec::<()>::new(),
        receipt,
    ))
    .unwrap();
    let decoded = decode_transaction_history_metadata(&canonical).unwrap();
    assert_eq!(decoded.receipt.events[0].raw_data, raw);
}
