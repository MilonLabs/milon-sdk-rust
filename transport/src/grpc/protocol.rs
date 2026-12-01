//! Public postcard-over-gRPC service paths, metadata, and health types.

/// Versioned unary invoke service path.
pub const INVOKE_PATH: &str = "/milon.grpc.v1.Rpc/Invoke";
/// Versioned health-check service path.
pub const HEALTH_PATH: &str = "/milon.grpc.v1.Health/Check";
/// Versioned block stream service path.
pub const STREAM_PATH: &str = "/milon.grpc.v1.Stream/Bidi";
/// Metadata identifying postcard payload encoding.
pub const POSTCARD_CODEC_METADATA: (&str, &str) = ("x-milon-codec", "postcard");
/// Metadata identifying the current Milon gRPC transport protocol version.
pub const PROTOCOL_VERSION_METADATA: (&str, &str) = ("x-milon-protocol-version", "2");

/// Postcard health-check wire types.
pub mod health {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    /// Selects the service whose readiness is being checked.
    #[repr(u8)]
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum HealthService {
        Server = 0,
        Rpc = 1,
        Stream = 2,
    }

    impl HealthService {
        /// Converts a wire selector into a known service.
        pub const fn from_u8(value: u8) -> Option<Self> {
            match value {
                0 => Some(Self::Server),
                1 => Some(Self::Rpc),
                2 => Some(Self::Stream),
                _ => None,
            }
        }
    }

    impl Serialize for HealthService {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            (*self as u8).serialize(serializer)
        }
    }

    impl<'de> Deserialize<'de> for HealthService {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            Self::from_u8(u8::deserialize(deserializer)?)
                .ok_or_else(|| serde::de::Error::custom("unknown health service selector"))
        }
    }

    /// Reports readiness of a selected service.
    #[repr(u8)]
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum HealthStatus {
        Unknown = 0,
        Serving = 1,
        NotServing = 2,
    }

    impl Serialize for HealthStatus {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            (*self as u8).serialize(serializer)
        }
    }

    impl<'de> Deserialize<'de> for HealthStatus {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            match u8::deserialize(deserializer)? {
                0 => Ok(Self::Unknown),
                1 => Ok(Self::Serving),
                2 => Ok(Self::NotServing),
                value => Err(serde::de::Error::custom(format!(
                    "unknown health status {value}"
                ))),
            }
        }
    }

    /// Postcard health-check request.
    #[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
    pub struct HealthCheckRequest {
        pub service: u8,
    }

    /// Postcard health-check response.
    #[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
    pub struct HealthCheckResponse {
        pub status: HealthStatus,
        pub protocol_version: u16,
    }
}
