use super::{AccountSignature, Address, PackedInstruction, Transaction};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

const BASE_TRANSACTION_FORMAT: u8 = 0x00;

// Only the binary encoding is prefixed. Keep the existing human-readable object.
#[derive(Serialize, Deserialize)]
#[serde(rename = "Transaction")]
struct TransactionBody<Instructions, Signatures> {
    stamp: u64,
    payer: Option<Address>,
    instructions: Instructions,
    signatures: Signatures,
}

type OwnedTransactionBody =
    TransactionBody<Vec<PackedInstruction>, Vec<(Address, AccountSignature)>>;

struct BaseTransactionFormat;

impl<'de> Deserialize<'de> for BaseTransactionFormat {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let format = u8::deserialize(deserializer)?;
        if format != BASE_TRANSACTION_FORMAT {
            return Err(de::Error::custom(format_args!(
                "unknown transaction type 0x{format:02x}"
            )));
        }
        Ok(Self)
    }
}

impl Serialize for Transaction {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let body = TransactionBody {
            stamp: self.stamp,
            payer: self.payer,
            instructions: self.instructions.as_slice(),
            signatures: self.signatures.as_slice(),
        };
        if serializer.is_human_readable() {
            body.serialize(serializer)
        } else {
            (BASE_TRANSACTION_FORMAT, body).serialize(serializer)
        }
    }
}

impl<'de> Deserialize<'de> for Transaction {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let body = if deserializer.is_human_readable() {
            OwnedTransactionBody::deserialize(deserializer)?
        } else {
            let (_, body) =
                <(BaseTransactionFormat, OwnedTransactionBody)>::deserialize(deserializer)?;
            body
        };
        Ok(Self {
            stamp: body.stamp,
            payer: body.payer,
            instructions: body.instructions,
            signatures: body.signatures,
            chain_id: Default::default(),
        })
    }
}
