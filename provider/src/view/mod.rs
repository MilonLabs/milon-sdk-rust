//! IDL provider extension.

pub use crate::{
    Provider, ProviderCall, ProviderError, RawBytes, ViewResult,
    view::multicall::{DynMulticall, MulticallMethod, MulticallMethods},
};
use milon_idl_core::ViewMethod;
use milon_primitives::PackedInstruction;
use milon_rpc_client::SdkMethod;
use serde::de::DeserializeOwned;

pub mod multicall;

pub trait IdlProviderExt: Provider {
    /// Calls a single IDL view method and decodes its output into the method's
    /// associated output type.
    ///
    /// The returned [`ProviderCall`] sends one packed instruction through the
    /// `View` RPC method and decodes its result payload.
    fn call<M>(&self, method: M) -> ProviderCall<PackedInstruction, RawBytes, M::Output>
    where
        M: ViewMethod + Send + 'static,
        M::Output: DeserializeOwned + Send + 'static,
    {
        let packed = method.pack().expect("idl view method pack");
        ProviderCall::new(
            self.root().client().request(SdkMethod::View, packed),
            |bytes: RawBytes| decode_view_output::<M::Output>(&bytes.0),
        )
    }

    /// Calls multiple view methods and decodes their results into a
    /// heterogeneous tuple of the methods' associated output types.
    ///
    /// Each view result is wrapped independently in [`ViewResult`].
    fn multicall<M>(&self, methods: M) -> ProviderCall<Vec<PackedInstruction>, RawBytes, M::Output>
    where
        M: MulticallMethods,
    {
        multicall::multicall(self, methods)
    }

    /// Calls packed dynamic view methods and decodes each successful result as a token.
    fn dyn_multicall(
        &self,
        methods: DynMulticall,
    ) -> ProviderCall<Vec<PackedInstruction>, RawBytes, Vec<ViewResult<milon_idl_core::Token>>>
    {
        multicall::dyn_multicall(self, methods)
    }

    /// Calls multiple IDL view methods and decodes each successful result into
    /// the methods' associated output type.
    ///
    /// Individual view failures are preserved as [`ViewResult`] errors.
    fn typed_multicall<M>(
        &self,
        methods: Vec<M>,
    ) -> ProviderCall<Vec<PackedInstruction>, RawBytes, Vec<ViewResult<M::Output>>>
    where
        M: ViewMethod + Send + 'static,
        M::Output: DeserializeOwned + Send + 'static,
    {
        multicall::typed_multicall(self, methods)
    }
}

impl<T> IdlProviderExt for T where T: Provider {}

fn decode_view_output<T>(bytes: &[u8]) -> Result<T, ProviderError>
where
    T: DeserializeOwned,
{
    postcard::from_bytes(bytes).map_err(ProviderError::Decode)
}
