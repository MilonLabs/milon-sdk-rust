//! Built-in implementations of the provider trait.

use crate::{Provider, RootProvider};
use std::sync::Arc;

impl Provider for RootProvider {
    /// Returns this root provider.
    #[inline]
    fn root(&self) -> &RootProvider {
        self
    }
}

impl<P> Provider for Arc<P>
where
    P: Provider,
{
    /// Returns the root provider associated with the `Arc`-wrapped provider.
    #[inline]
    fn root(&self) -> &RootProvider {
        self.as_ref().root()
    }
}
