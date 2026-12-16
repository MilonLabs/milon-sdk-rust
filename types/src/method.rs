//! Maps SDK facade methods to Milon node wire methods.

use crate::Method;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SdkMethod {
    ChainId,
    ChainHead,
    SubmitTransaction,
    BatchSubmitTransaction,
    SimulateTransaction,
    BatchSimulateTransaction,
    View,
    BatchView,
    GetResource,
    BatchGetResource,
    GetBlockByHeight,
    BatchGetBlockByHeight,
    GetTransactionByHash,
    BatchGetTransactionByHash,
    GetTransactionHistoryProof,
    BatchGetTransactionHistoryProof,
    GetAccount,
    BatchGetAccount,
    EventsByTxHash,
    BatchEventsByTxHash,
    NodeCapability,
    GetEpochInfo,
    GetResourcePathByHash,
    BatchGetResourcePathByHash,
    GetAccessValue,
    BatchGetAccessValue,
    ValidatorLocations,
}

impl SdkMethod {
    #[inline]
    pub const fn wire_method(self) -> Method {
        match self {
            Self::ChainId | Self::ChainHead => Method::ChainHead,
            Self::SubmitTransaction => Method::SubmitTx,
            Self::BatchSubmitTransaction => Method::BatchSubmitTx,
            Self::SimulateTransaction => Method::SimulateTx,
            Self::BatchSimulateTransaction => Method::BatchSimulateTx,
            Self::View => Method::View,
            Self::BatchView => Method::BatchView,
            Self::GetResource => Method::GetResource,
            Self::BatchGetResource => Method::BatchGetResource,
            Self::GetBlockByHeight => Method::GetBlockByHeight,
            Self::BatchGetBlockByHeight => Method::BatchGetBlockByHeight,
            Self::GetTransactionByHash => Method::GetTxByHash,
            Self::BatchGetTransactionByHash => Method::BatchGetTxByHash,
            Self::GetTransactionHistoryProof => Method::GetTxHistoryProof,
            Self::BatchGetTransactionHistoryProof => Method::BatchGetTxHistoryProof,
            Self::GetAccount => Method::GetAccount,
            Self::BatchGetAccount => Method::BatchGetAccount,
            Self::EventsByTxHash => Method::EventsByTxHash,
            Self::BatchEventsByTxHash => Method::BatchEventsByTxHash,
            Self::NodeCapability => Method::NodeCapability,
            Self::GetEpochInfo => Method::GetEpochInfo,
            Self::GetResourcePathByHash => Method::GetResourcePathByHash,
            Self::BatchGetResourcePathByHash => Method::BatchGetResourcePathByHash,
            Self::GetAccessValue => Method::GetAccessValue,
            Self::BatchGetAccessValue => Method::BatchGetAccessValue,
            Self::ValidatorLocations => Method::ValidatorLocations,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Method, SdkMethod};

    #[test]
    fn resource_query_maps_to_wire_method() {
        assert_eq!(SdkMethod::GetResource.wire_method(), Method::GetResource);
    }

    #[test]
    fn block_query_maps_to_wire_method() {
        assert_eq!(
            SdkMethod::GetBlockByHeight.wire_method(),
            Method::GetBlockByHeight
        );
    }

    #[test]
    fn transaction_query_maps_to_wire_method() {
        assert_eq!(
            SdkMethod::GetTransactionByHash.wire_method(),
            Method::GetTxByHash
        );
    }

    #[test]
    fn all_node_methods_have_stable_wire_mappings() {
        let methods = [
            (SdkMethod::ChainHead, Method::ChainHead),
            (SdkMethod::SubmitTransaction, Method::SubmitTx),
            (SdkMethod::BatchSubmitTransaction, Method::BatchSubmitTx),
            (SdkMethod::SimulateTransaction, Method::SimulateTx),
            (SdkMethod::BatchSimulateTransaction, Method::BatchSimulateTx),
            (SdkMethod::View, Method::View),
            (SdkMethod::BatchView, Method::BatchView),
            (SdkMethod::GetAccount, Method::GetAccount),
            (SdkMethod::BatchGetAccount, Method::BatchGetAccount),
            (SdkMethod::EventsByTxHash, Method::EventsByTxHash),
            (SdkMethod::BatchEventsByTxHash, Method::BatchEventsByTxHash),
            (SdkMethod::NodeCapability, Method::NodeCapability),
            (SdkMethod::GetEpochInfo, Method::GetEpochInfo),
            (SdkMethod::GetBlockByHeight, Method::GetBlockByHeight),
            (
                SdkMethod::BatchGetBlockByHeight,
                Method::BatchGetBlockByHeight,
            ),
            (SdkMethod::GetTransactionByHash, Method::GetTxByHash),
            (
                SdkMethod::BatchGetTransactionByHash,
                Method::BatchGetTxByHash,
            ),
            (
                SdkMethod::GetTransactionHistoryProof,
                Method::GetTxHistoryProof,
            ),
            (
                SdkMethod::BatchGetTransactionHistoryProof,
                Method::BatchGetTxHistoryProof,
            ),
            (SdkMethod::GetResource, Method::GetResource),
            (SdkMethod::BatchGetResource, Method::BatchGetResource),
            (
                SdkMethod::GetResourcePathByHash,
                Method::GetResourcePathByHash,
            ),
            (
                SdkMethod::BatchGetResourcePathByHash,
                Method::BatchGetResourcePathByHash,
            ),
            (SdkMethod::GetAccessValue, Method::GetAccessValue),
            (SdkMethod::BatchGetAccessValue, Method::BatchGetAccessValue),
            (SdkMethod::ValidatorLocations, Method::ValidatorLocations),
        ];

        for (sdk_method, wire_method) in methods {
            assert_eq!(sdk_method.wire_method(), wire_method);
        }
    }
}
