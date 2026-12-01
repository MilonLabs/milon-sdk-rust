use crate::Provider;

/// Transforms an inner provider into another provider implementation.
pub trait ProviderLayer<P: Provider> {
    type Provider: Provider;

    /// Applies this layer to an inner provider.
    fn layer(&self, inner: P) -> Self::Provider;
}

#[derive(Clone, Copy, Debug, Default)]
/// A provider layer that returns the inner provider unchanged.
pub struct Identity;

impl<P: Provider> ProviderLayer<P> for Identity {
    type Provider = P;

    fn layer(&self, inner: P) -> Self::Provider {
        inner
    }
}

#[derive(Clone, Debug)]
/// Composes an outer provider layer with an inner provider layer.
pub struct Stack<Outer, Inner> {
    outer: Outer,
    inner: Inner,
}

impl<Outer, Inner> Stack<Outer, Inner> {
    /// Creates a layer stack from an outer and inner layer.
    pub const fn new(outer: Outer, inner: Inner) -> Self {
        Self { outer, inner }
    }
}

impl<P, Outer, Inner> ProviderLayer<P> for Stack<Outer, Inner>
where
    P: Provider,
    Inner: ProviderLayer<P>,
    Outer: ProviderLayer<Inner::Provider>,
{
    type Provider = Outer::Provider;

    fn layer(&self, provider: P) -> Self::Provider {
        self.outer.layer(self.inner.layer(provider))
    }
}
