//! IDL view multicall support.

use crate::{Provider, ProviderCall, ProviderError, RawBytes, ViewResult};
use milon_idl_core::{Result as IdlResult, Token, ViewMethod, decode_view_output_by_discriminator};
use milon_primitives::PackedInstruction;
use milon_rpc_client::SdkMethod;
use serde::de::DeserializeOwned;

/// An ordered collection of packed IDL view methods for a dynamic multicall.
#[derive(Debug, Default)]
pub struct DynMulticall(Vec<PackedInstruction>);

impl DynMulticall {
    pub fn new() -> Self {
        Default::default()
    }

    /// Packs and appends one IDL view method.
    pub fn add<M>(&mut self, method: M) -> IdlResult<()>
    where
        M: ViewMethod,
    {
        self.0.push(method.pack()?);
        Ok(())
    }

    /// Packs and appends IDL view methods in their input order.
    pub fn batch_add<M>(&mut self, methods: Vec<M>) -> IdlResult<()>
    where
        M: ViewMethod,
    {
        for method in methods {
            self.0.push(method.pack()?);
        }
        Ok(())
    }

    fn into_instructions(self) -> Vec<PackedInstruction> {
        self.0
    }
}

pub(crate) fn multicall<P, M>(
    provider: &P,
    methods: M,
) -> ProviderCall<Vec<PackedInstruction>, RawBytes, M::Output>
where
    P: Provider,
    M: MulticallMethods,
{
    let packed = methods.pack();
    ProviderCall::new(
        provider
            .root()
            .client()
            .request(SdkMethod::BatchView, packed),
        |bytes: RawBytes| M::decode(decode_view_results(&bytes.0)?),
    )
}

pub(crate) fn dyn_multicall<P>(
    provider: &P,
    methods: DynMulticall,
) -> ProviderCall<Vec<PackedInstruction>, RawBytes, Vec<ViewResult<Token>>>
where
    P: Provider,
{
    let packed = methods.into_instructions();
    let output_keys = view_output_keys(&packed);
    ProviderCall::new(
        provider
            .root()
            .client()
            .request(SdkMethod::BatchView, packed),
        move |bytes: RawBytes| {
            let output_keys = output_keys?;
            decode_view_tokens(&bytes.0, &output_keys)
        },
    )
}

pub(crate) fn typed_multicall<P, M>(
    provider: &P,
    methods: Vec<M>,
) -> ProviderCall<Vec<PackedInstruction>, RawBytes, Vec<ViewResult<M::Output>>>
where
    P: Provider,
    M: ViewMethod + Send + 'static,
    M::Output: DeserializeOwned + Send + 'static,
{
    let packed = methods
        .into_iter()
        .map(|method| method.pack().expect("idl view method pack"))
        .collect();
    ProviderCall::new(
        provider
            .root()
            .client()
            .request(SdkMethod::BatchView, packed),
        |bytes: RawBytes| decode_typed_outputs::<M::Output>(&bytes.0),
    )
}

/// Packs a heterogeneous tuple of IDL view methods for a multicall request.
pub trait MulticallMethods {
    /// Heterogeneous tuple of method output types.
    type Output;

    /// Packs each view method in tuple order.
    fn pack(self) -> Vec<PackedInstruction>;

    /// Decodes the ordered view payloads into the heterogeneous output tuple.
    fn decode(results: Vec<ViewResult<Vec<u8>>>) -> Result<Self::Output, ProviderError>;
}

/// A view method whose serialized output can be decoded by the provider.
pub trait MulticallMethod: ViewMethod {
    type Output: DeserializeOwned;
}

impl<T> MulticallMethod for T
where
    T: ViewMethod,
    T::Output: DeserializeOwned,
{
    type Output = T::Output;
}

impl<A: MulticallMethod> MulticallMethods for (A,) {
    type Output = (ViewResult<<A as MulticallMethod>::Output>,);

    fn pack(self) -> Vec<PackedInstruction> {
        vec![self.0.pack().expect("idl view method pack")]
    }

    fn decode(results: Vec<ViewResult<Vec<u8>>>) -> Result<Self::Output, ProviderError> {
        let mut results = results.into_iter();
        let output = (decode_multicall_result(results.next())?,);
        ensure_multicall_complete(results)?;
        Ok(output)
    }
}

macro_rules! impl_multicall_methods {
	($(($method:ident, $($methods:ident),+)),+ $(,)?) => {
	$(
		#[allow(non_snake_case)]
		impl<$method, $($methods),+> MulticallMethods for ($method, $($methods),+)
		where
			$method: MulticallMethod,
			$($methods: MulticallMethod),+
		{
			type Output = (
				ViewResult<<$method as MulticallMethod>::Output>,
				$(ViewResult<<$methods as MulticallMethod>::Output>),+
			);

			fn pack(self) -> Vec<PackedInstruction> {
				let ($method, $($methods),+) = self;
				vec![
					$method.pack().expect("idl view method pack"),
					$($methods.pack().expect("idl view method pack")),+
				]
			}

			fn decode(results: Vec<ViewResult<Vec<u8>>>) -> Result<Self::Output, ProviderError> {
				let mut results = results.into_iter();
				let output = (
					decode_multicall_result::<<$method as MulticallMethod>::Output>(results.next())?,
					$(decode_multicall_result::<<$methods as MulticallMethod>::Output>(results.next())?),+
				);
				ensure_multicall_complete(results)?;
				Ok(output)
			}
		}
	)+
	};
}

impl_multicall_methods!(
    (A, B),
    (A, B, C),
    (A, B, C, D),
    (A, B, C, D, E),
    (A, B, C, D, E, F),
    (A, B, C, D, E, F, G),
    (A, B, C, D, E, F, G, H),
    (A, B, C, D, E, F, G, H, I),
    (A, B, C, D, E, F, G, H, I, J),
    (A, B, C, D, E, F, G, H, I, J, K),
    (A, B, C, D, E, F, G, H, I, J, K, L),
    (A, B, C, D, E, F, G, H, I, J, K, L, M),
    (A, B, C, D, E, F, G, H, I, J, K, L, M, N),
    (A, B, C, D, E, F, G, H, I, J, K, L, M, N, O),
    (A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P),
    (A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q),
    (A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R),
    (A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S),
    (A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T),
    (
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U
    ),
    (
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V
    ),
    (
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W
    ),
    (
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X
    ),
    (
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y
    ),
    (
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z
    ),
);

pub(crate) fn decode_view_results(bytes: &[u8]) -> Result<Vec<ViewResult<Vec<u8>>>, ProviderError> {
    postcard::from_bytes(bytes).map_err(ProviderError::Decode)
}

fn decode_typed_outputs<T>(bytes: &[u8]) -> Result<Vec<ViewResult<T>>, ProviderError>
where
    T: DeserializeOwned,
{
    decode_view_results(bytes)?
        .into_iter()
        .map(|result| match result {
            Ok(payload) => postcard::from_bytes(&payload)
                .map(Ok)
                .map_err(ProviderError::Decode),
            Err(error) => Ok(Err(error)),
        })
        .collect()
}

fn decode_multicall_result<T>(
    result: Option<ViewResult<Vec<u8>>>,
) -> Result<ViewResult<T>, ProviderError>
where
    T: DeserializeOwned,
{
    let result = result.ok_or_else(|| ProviderError::InvalidResponse {
        message: "view result count mismatch".to_owned(),
    })?;
    match result {
        Ok(payload) => postcard::from_bytes(&payload)
            .map(Ok)
            .map_err(ProviderError::Decode),
        Err(error) => Ok(Err(error)),
    }
}

fn ensure_multicall_complete<I>(mut results: I) -> Result<(), ProviderError>
where
    I: Iterator<Item = ViewResult<Vec<u8>>>,
{
    if results.next().is_some() {
        return Err(ProviderError::InvalidResponse {
            message: "view result count mismatch".to_owned(),
        });
    }
    Ok(())
}

fn decode_view_tokens(
    bytes: &[u8],
    output_keys: &[(u8, u16)],
) -> Result<Vec<ViewResult<Token>>, ProviderError> {
    let results = decode_view_results(bytes)?;
    if results.len() != output_keys.len() {
        return Err(ProviderError::InvalidResponse {
            message: format!(
                "view result count mismatch: expected {}, got {}",
                output_keys.len(),
                results.len()
            ),
        });
    }
    results
        .into_iter()
        .zip(output_keys)
        .map(|(result, &(app_id, discriminator))| match result {
            Ok(payload) => decode_view_output_by_discriminator(app_id, discriminator, payload)
                .map(Ok)
                .map_err(ProviderError::Idl),
            Err(error) => Ok(Err(error)),
        })
        .collect()
}

fn view_output_keys(packed: &[PackedInstruction]) -> Result<Vec<(u8, u16)>, ProviderError> {
    packed
        .iter()
        .map(|instruction| {
            let wire = instruction.as_ref();
            if wire.len() < 3 {
                return Err(ProviderError::InvalidResponse {
                    message: "invalid packed instruction wire format".to_owned(),
                });
            }
            Ok((wire[0], u16::from_le_bytes([wire[1], wire[2]])))
        })
        .collect()
}
