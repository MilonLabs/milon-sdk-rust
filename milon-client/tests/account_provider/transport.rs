use super::public_key;
use bytes::Bytes;
use futures_util::future::Ready;
use milon_client::account;
use milon_crypto::Address;
use milon_idl_core::Method as IdlMethod;
use milon_primitives::{
    AnySigner, B256, Bitmap64, ChainHead, ChainId, PackedInstruction, SignerIdentity, Transaction,
    TxHash,
};
use milon_rpc_types::{ApiFailure, Method, Status};
use milon_transport::{RequestPacket, ResponsePacket, TransportError};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll},
};
use tower::Service;

pub(super) const CHAIN_ID: ChainId = ChainId::new(900_000_027);
pub(super) const PROPOSAL_TX_HASH: TxHash = B256::new([6; 32]);

#[derive(Clone, Default)]
pub(super) struct AccountTransport {
    pub(super) chain_head_calls: Arc<AtomicUsize>,
    pub(super) submitted: Arc<Mutex<Vec<Transaction>>>,
}

impl Service<RequestPacket> for AccountTransport {
    type Error = TransportError;
    type Future = Ready<Result<ResponsePacket, TransportError>>;
    type Response = ResponsePacket;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: RequestPacket) -> Self::Future {
        let bytes = match request.method {
            Method::ChainHead => {
                self.chain_head_calls.fetch_add(1, Ordering::SeqCst);
                let chain_head = ChainHead {
                    chain_id: CHAIN_ID,
                    block_height: 8,
                    block_hash: TxHash::new([7; 32]),
                    timestamp_msecs: 456,
                    genesis_hash: [9; 32].into(),
                };
                postcard::to_allocvec(&chain_head).expect("encode chain head")
            },
            Method::SubmitTx => {
                let transaction: Transaction =
                    postcard::from_bytes(&request.body).expect("decode transaction");
                self.submitted
                    .lock()
                    .expect("submitted transaction lock")
                    .push(transaction);
                [9_u8; 32].to_vec()
            },
            Method::GetTxByHash => {
                let identifier: Vec<u8> =
                    postcard::from_bytes(&request.body).expect("decode transaction identifier");
                assert_eq!(identifier, PROPOSAL_TX_HASH.as_bytes());
                transaction_history_response()
            },
            Method::View => {
                let instruction = postcard::from_bytes(&request.body).expect("decode view");
                view_payload(&instruction)
            },
            Method::BatchView => view_response(&request.body),
            other => panic!("unexpected method: {other:?}"),
        };
        futures_util::future::ready(Ok(ResponsePacket::new(
            request.request_id,
            Status::Ok,
            Bytes::from(bytes),
            None,
        )))
    }
}

fn view_payload(instruction: &PackedInstruction) -> Vec<u8> {
    match discriminator(instruction) {
        11094 => postcard::to_allocvec(&account::Account {
            bitmap: Bitmap64::from_raw(3),
            weight: 2,
            threshold: 1,
            last_modified_block: 0,
        })
        .expect("encode account"),
        24766 => postcard::to_allocvec(&(
            account::Account {
                bitmap: Bitmap64::from_raw((1 << 0) | (1 << 3)),
                weight: 3,
                threshold: 2,
                last_modified_block: 0,
            },
            vec![
                (SignerIdentity::from(public_key([7; 32])), 0_u8, 2_u8),
                (
                    SignerIdentity::Keyless {
                        address_seed: [7; 32],
                    },
                    3,
                    1,
                ),
            ],
        ))
        .expect("encode signer list"),
        27426 => postcard::to_allocvec(&vec![SignerIdentity::Keyless {
            address_seed: [7; 32],
        }])
        .expect("encode resolved"),
        52139 => {
            let account::Method::GetVote { proposal_hash, .. } =
                account::decode_instruction(instruction.as_slice()).expect("decode GetVote")
            else {
                panic!("expected GetVote instruction");
            };
            postcard::to_allocvec(&(vote_meta(proposal_hash), Bitmap64::from_raw(1), true))
                .expect("encode vote")
        },
        46107 => postcard::to_allocvec(&vec![(
            vote_meta(B256::new([5; 32])),
            Bitmap64::from_raw(2),
            false,
        )])
        .expect("encode active votes"),
        other => panic!("unexpected view discriminator: {other}"),
    }
}

fn view_response(body: &[u8]) -> Vec<u8> {
    let instructions: Vec<PackedInstruction> = postcard::from_bytes(body).expect("decode view");
    let results: Vec<Result<Vec<u8>, ApiFailure>> = if instructions.len() > 1 {
        (0..instructions.len())
            .map(|_| {
                Err(ApiFailure {
                    code: Some(256),
                    message: "account not found".to_owned(),
                    data: None,
                })
            })
            .collect()
    } else {
        vec![Ok(view_payload(&instructions[0]))]
    };
    postcard::to_allocvec(&results).expect("encode view response")
}

fn discriminator(instruction: &PackedInstruction) -> u16 {
    let wire = instruction.as_slice();
    u16::from_le_bytes([wire[1], wire[2]])
}

pub(super) fn proposal(discriminator_high_byte: u8) -> account::VoteProposal {
    account::VoteProposal {
        instructions: vec![vec![1, 2, discriminator_high_byte]],
        auth_bit: Bitmap64::from_raw(1),
    }
}

fn transaction_history_response() -> Vec<u8> {
    let owner = Address::default();
    let other_owner = Address::from_bytes(&[1; 20]).expect("valid address");
    let instructions =
        [(owner, 2), (other_owner, 4), (owner, 3)].map(|(owner, discriminator_high_byte)| {
            account::VoteInit {
                owner: AnySigner::new(owner),
                proposal: proposal(discriminator_high_byte),
            }
            .pack()
            .expect("pack vote init")
        });

    let mut response = Vec::new();
    for value in [
        postcard::to_allocvec(&0_u8).expect("encode history type"),
        postcard::to_allocvec(&0_u64).expect("encode stamp"),
        postcard::to_allocvec(&Option::<u8>::None).expect("encode payer"),
        postcard::to_allocvec(&Vec::<milon_primitives::TxSignature>::new())
            .expect("encode signatures"),
        postcard::to_allocvec(&instructions.as_slice()).expect("encode instructions"),
        postcard::to_allocvec(&[0_u8; 12]).expect("encode tx id"),
        postcard::to_allocvec(&PROPOSAL_TX_HASH).expect("encode tx hash"),
        postcard::to_allocvec(&0_u8).expect("encode state"),
        postcard::to_allocvec(&Vec::<()>::new()).expect("encode access"),
        postcard::to_allocvec(&Vec::<()>::new()).expect("encode events"),
        postcard::to_allocvec(&Option::<u16>::None).expect("encode error"),
        postcard::to_allocvec(&0_u64).expect("encode gas"),
    ] {
        response.extend(value);
    }
    response
}

fn vote_meta(proposal_hash: B256) -> account::VoteMeta {
    account::VoteMeta {
        proposal_hash,
        expires_at_ms: 1_700_000_000,
        proposal_tx_hash: PROPOSAL_TX_HASH,
    }
}
