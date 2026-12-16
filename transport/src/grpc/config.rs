//! Configuration for the Milon postcard-over-gRPC transport.

use milon_rpc_types::Method;
use std::{sync::Arc, time::Duration};
use url::Url;

const DEFAULT_MAX_REQUEST_BYTES: usize = 1024 * 1024;
const DEFAULT_MAX_RESPONSE_BYTES: usize = 64 * 1024 * 1024;
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Default timeout used by the gRPC transport and the RPC reliability layer.
pub const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const DEFAULT_MAX_CONCURRENT_REQUESTS: usize = 1024;
const METHOD_TIMEOUT_SLOTS: usize = 26;

/// Configuration for a postcard-over-gRPC invoke transport.
#[derive(Clone, Debug)]
pub struct GrpcTransportConfig {
    endpoint: Url,
    authority: Arc<str>,
    connect_timeout: Duration,
    request_timeout: Duration,
    read_timeout: Option<Duration>,
    simulation_timeout: Option<Duration>,
    submit_timeout: Option<Duration>,
    batch_resource_timeout: Option<Duration>,
    method_timeouts: [Option<Duration>; METHOD_TIMEOUT_SLOTS],
    max_request_bytes: usize,
    max_response_bytes: usize,
    max_concurrent_requests: usize,
    tcp_nodelay: bool,
    http2_keep_alive_interval: Option<Duration>,
    traceparent: Option<String>,
    tls_ca: Option<Vec<u8>>,
    tls_domain: Option<String>,
}

impl GrpcTransportConfig {
    /// Parses a node gRPC endpoint.
    pub fn new(endpoint: impl AsRef<str>) -> Self {
        let mut endpoint = Url::parse(endpoint.as_ref()).expect("valid Milon gRPC endpoint");
        if endpoint.path().is_empty() {
            endpoint.set_path("/");
        }
        let authority: Arc<str> = endpoint_authority(&endpoint).into();
        Self {
            endpoint,
            authority,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            request_timeout: DEFAULT_REQUEST_TIMEOUT,
            read_timeout: None,
            simulation_timeout: None,
            submit_timeout: None,
            batch_resource_timeout: None,
            method_timeouts: [None; METHOD_TIMEOUT_SLOTS],
            max_request_bytes: DEFAULT_MAX_REQUEST_BYTES,
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
            max_concurrent_requests: DEFAULT_MAX_CONCURRENT_REQUESTS,
            tcp_nodelay: true,
            http2_keep_alive_interval: None,
            traceparent: None,
            tls_ca: None,
            tls_domain: None,
        }
    }

    /// Returns the configured endpoint.
    pub const fn endpoint(&self) -> &Url {
        &self.endpoint
    }

    pub(crate) fn authority(&self) -> Arc<str> {
        Arc::clone(&self.authority)
    }

    /// Returns the connection timeout.
    pub const fn connect_timeout(&self) -> Duration {
        self.connect_timeout
    }

    /// Returns the default request timeout.
    pub const fn request_timeout(&self) -> Duration {
        self.request_timeout
    }

    /// Returns the timeout selected for a method and optional call override.
    pub fn request_timeout_for(&self, method: Method, call_timeout: Option<Duration>) -> Duration {
        call_timeout
            .or(self.method_timeouts[method_timeout_index(method)])
            .unwrap_or_else(|| self.class_timeout(method))
    }

    /// Returns the largest timeout configured for any request.
    pub fn max_request_timeout(&self) -> Duration {
        let mut maximum = self.request_timeout;
        for timeout in [
            self.read_timeout,
            self.simulation_timeout,
            self.submit_timeout,
            self.batch_resource_timeout,
        ]
        .into_iter()
        .flatten()
        {
            maximum = maximum.max(timeout);
        }
        for timeout in self.method_timeouts.iter().flatten() {
            maximum = maximum.max(*timeout);
        }
        maximum
    }

    /// Returns the maximum request envelope size.
    pub const fn max_request_bytes(&self) -> usize {
        self.max_request_bytes
    }

    /// Returns the maximum response envelope size.
    pub const fn max_response_bytes(&self) -> usize {
        self.max_response_bytes
    }

    /// Returns the maximum number of concurrent calls sharing this transport.
    pub const fn max_concurrent_requests(&self) -> usize {
        self.max_concurrent_requests
    }

    /// Returns whether TCP_NODELAY is enabled for the channel.
    pub const fn tcp_nodelay(&self) -> bool {
        self.tcp_nodelay
    }

    /// Returns the optional HTTP/2 keep-alive interval.
    pub const fn http2_keep_alive_interval(&self) -> Option<Duration> {
        self.http2_keep_alive_interval
    }

    pub(crate) fn traceparent(&self) -> Option<&str> {
        self.traceparent.as_deref()
    }

    pub(crate) fn tls_ca(&self) -> Option<&[u8]> {
        self.tls_ca.as_deref()
    }

    pub(crate) fn tls_domain(&self) -> Option<&str> {
        self.tls_domain.as_deref()
    }

    /// Sets the connection timeout.
    pub const fn with_connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    /// Sets the default request timeout.
    pub const fn with_request_timeout(mut self, timeout: Duration) -> Self {
        self.request_timeout = timeout;
        self
    }

    /// Sets the timeout used by ordinary read methods.
    pub const fn with_read_timeout(mut self, timeout: Duration) -> Self {
        self.read_timeout = Some(timeout);
        self
    }

    /// Sets the timeout used by simulation and view methods.
    pub const fn with_simulation_timeout(mut self, timeout: Duration) -> Self {
        self.simulation_timeout = Some(timeout);
        self
    }

    /// Sets the timeout used by transaction submission.
    pub const fn with_submit_timeout(mut self, timeout: Duration) -> Self {
        self.submit_timeout = Some(timeout);
        self
    }

    /// Sets the timeout used by batch resource queries.
    pub const fn with_batch_resource_timeout(mut self, timeout: Duration) -> Self {
        self.batch_resource_timeout = Some(timeout);
        self
    }

    /// Sets a timeout override for one wire method.
    pub const fn with_method_timeout(mut self, method: Method, timeout: Duration) -> Self {
        self.method_timeouts[method_timeout_index(method)] = Some(timeout);
        self
    }

    /// Sets the maximum request envelope size.
    pub const fn with_max_request_bytes(mut self, limit: usize) -> Self {
        self.max_request_bytes = limit;
        self
    }

    /// Sets the maximum response envelope size.
    pub const fn with_max_response_bytes(mut self, limit: usize) -> Self {
        self.max_response_bytes = limit;
        self
    }

    /// Sets the maximum number of calls that may be in flight concurrently.
    pub const fn with_max_concurrent_requests(mut self, limit: usize) -> Self {
        self.max_concurrent_requests = limit;
        self
    }

    /// Enables or disables TCP_NODELAY for new connections.
    pub const fn with_tcp_nodelay(mut self, enabled: bool) -> Self {
        self.tcp_nodelay = enabled;
        self
    }

    /// Configures the optional HTTP/2 keep-alive interval.
    pub const fn with_http2_keep_alive_interval(mut self, interval: Option<Duration>) -> Self {
        self.http2_keep_alive_interval = interval;
        self
    }

    /// Propagates a W3C traceparent value through gRPC metadata.
    pub fn with_traceparent(mut self, traceparent: impl Into<String>) -> Self {
        self.traceparent = Some(traceparent.into());
        self
    }

    /// Configures a custom PEM-encoded CA certificate for TLS.
    pub fn with_tls_ca(mut self, certificate: impl Into<Vec<u8>>) -> Self {
        self.tls_ca = Some(certificate.into());
        self
    }

    /// Overrides the TLS server name used for certificate verification.
    pub fn with_tls_domain(mut self, domain: impl Into<String>) -> Self {
        self.tls_domain = Some(domain.into());
        self
    }

    fn class_timeout(&self, method: Method) -> Duration {
        match method {
            Method::SubmitTx | Method::BatchSubmitTx => {
                self.submit_timeout.unwrap_or(self.request_timeout)
            },
            Method::SimulateTx | Method::BatchSimulateTx | Method::View | Method::BatchView => {
                self.simulation_timeout.unwrap_or(self.request_timeout)
            },
            Method::BatchGetResource | Method::BatchGetResourcePathByHash => {
                self.batch_resource_timeout.unwrap_or(self.request_timeout)
            },
            _ => self.read_timeout.unwrap_or(self.request_timeout),
        }
    }
}

const fn method_timeout_index(method: Method) -> usize {
    match method {
        Method::ChainHead => 0,
        Method::SubmitTx => 1,
        Method::SimulateTx => 2,
        Method::View => 3,
        Method::GetAccount => 4,
        Method::EventsByTxHash => 5,
        Method::GetBlockByHeight => 6,
        Method::GetTxByHash => 7,
        Method::GetTxHistoryProof => 8,
        Method::GetResource => 9,
        Method::GetResourcePathByHash => 10,
        Method::BatchGetResourcePathByHash => 11,
        Method::GetAccessValue => 12,
        Method::BatchSubmitTx => 13,
        Method::BatchSimulateTx => 14,
        Method::BatchView => 15,
        Method::BatchGetAccount => 16,
        Method::BatchEventsByTxHash => 17,
        Method::BatchGetBlockByHeight => 18,
        Method::BatchGetTxByHash => 19,
        Method::BatchGetTxHistoryProof => 20,
        Method::BatchGetResource => 21,
        Method::BatchGetAccessValue => 22,
        Method::NodeCapability => 23,
        Method::GetEpochInfo => 24,
        Method::ValidatorLocations => 25,
    }
}

fn endpoint_authority(endpoint: &Url) -> String {
    let Some(host) = endpoint.host_str() else {
        return "<unknown>".to_owned();
    };
    let host = if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_owned()
    };
    match endpoint.port() {
        Some(port) => format!("{host}:{port}"),
        None => host,
    }
}

#[cfg(test)]
mod tests {
    use super::{GrpcTransportConfig, Method};
    use std::time::Duration;

    #[test]
    fn transport_config_resolves_method_and_call_timeouts() {
        let config = GrpcTransportConfig::new("http://127.0.0.1:50051")
            .with_request_timeout(Duration::from_secs(12))
            .with_submit_timeout(Duration::from_secs(30))
            .with_method_timeout(Method::View, Duration::from_secs(20))
            .with_tcp_nodelay(false)
            .with_http2_keep_alive_interval(Some(Duration::from_secs(60)));

        assert_eq!(
            config.request_timeout_for(Method::SubmitTx, None),
            Duration::from_secs(30)
        );
        assert_eq!(
            config.request_timeout_for(Method::ChainHead, None),
            Duration::from_secs(12)
        );
        assert_eq!(
            config.request_timeout_for(Method::View, None),
            Duration::from_secs(20)
        );
        assert_eq!(
            config.request_timeout_for(Method::View, Some(Duration::from_secs(5))),
            Duration::from_secs(5)
        );
        assert_eq!(config.max_request_timeout(), Duration::from_secs(30));
        assert!(!config.tcp_nodelay());
        assert_eq!(
            config.http2_keep_alive_interval(),
            Some(Duration::from_secs(60))
        );
    }
}
