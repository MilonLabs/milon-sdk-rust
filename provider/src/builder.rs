//! Static provider builder and layer stack.

use crate::{
    FillProvider, Identity, NoTerminal, ProviderLayer, Stack,
    fillers::{
        ChainIdFiller, Identity as FillerIdentity, JoinFill, StampFiller, TerminalTxFiller,
        TxFiller,
    },
};
use milon_rpc_client::RpcClient;

/// The default filler chain that supplies the chain ID and transaction stamp.
pub type RecommendedFillers = JoinFill<ChainIdFiller, StampFiller>;

/// Statically builds a provider with layers, transaction fillers, and a terminal filler.
#[derive(Clone, Debug)]
pub struct ProviderBuilder<L = Identity, F = FillerIdentity, S = NoTerminal> {
    layer: L,
    filler: F,
    terminal: S,
}

impl Default for ProviderBuilder<Identity, FillerIdentity, NoTerminal> {
    fn default() -> Self {
        Self {
            layer: Identity,
            filler: FillerIdentity,
            terminal: NoTerminal,
        }
    }
}

impl ProviderBuilder<Identity, FillerIdentity, NoTerminal> {
    /// Creates a builder with the recommended chain ID and stamp fillers enabled.
    pub fn new() -> ProviderBuilder<Identity, RecommendedFillers, NoTerminal> {
        ProviderBuilder {
            layer: Identity,
            filler: JoinFill::new(ChainIdFiller, StampFiller::default()),
            terminal: NoTerminal,
        }
    }
}

impl<L, F, S> ProviderBuilder<L, F, S> {
    /// Adds a provider layer around the current layer stack.
    pub fn layer<X>(self, layer: X) -> ProviderBuilder<Stack<X, L>, F, S> {
        ProviderBuilder {
            layer: Stack::new(layer, self.layer),
            filler: self.filler,
            terminal: self.terminal,
        }
    }

    /// Appends an ordinary transaction filler to the filler chain.
    pub fn filler<X>(self, filler: X) -> ProviderBuilder<L, JoinFill<F, X>, S>
    where
        F: TxFiller,
        X: TxFiller,
    {
        ProviderBuilder {
            layer: self.layer,
            filler: JoinFill::new(self.filler, filler),
            terminal: self.terminal,
        }
    }

    /// Sets the terminal filler responsible for producing a sendable transaction.
    pub fn terminal_filler<X>(self, terminal: X) -> ProviderBuilder<L, F, X>
    where
        X: TerminalTxFiller,
    {
        ProviderBuilder {
            layer: self.layer,
            filler: self.filler,
            terminal,
        }
    }

    /// Connects the builder to an RPC client and constructs the provider stack.
    pub fn connect_client(
        self,
        client: RpcClient,
    ) -> FillProvider<F, S, <L as ProviderLayer<crate::RootProvider>>::Provider>
    where
        L: ProviderLayer<crate::RootProvider>,
        F: TxFiller,
        S: TerminalTxFiller,
    {
        let root = crate::RootProvider::new(client);
        FillProvider::new(self.layer.layer(root), self.filler, self.terminal)
    }
}

impl<L, S> ProviderBuilder<L, RecommendedFillers, S> {
    /// Removes the recommended chain ID and stamp fillers.
    pub fn disable_recommended_fillers(self) -> ProviderBuilder<L, FillerIdentity, S> {
        ProviderBuilder {
            layer: self.layer,
            filler: FillerIdentity,
            terminal: self.terminal,
        }
    }
}

impl<L, S> ProviderBuilder<L, FillerIdentity, S> {
    /// Enables the recommended chain ID and stamp fillers.
    pub fn with_recommended_fillers(self) -> ProviderBuilder<L, RecommendedFillers, S> {
        ProviderBuilder {
            layer: self.layer,
            filler: JoinFill::new(ChainIdFiller, StampFiller::default()),
            terminal: self.terminal,
        }
    }
}
