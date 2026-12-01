//! Chain-wide signer address newtypes.

use milon_crypto::Address;
use serde::{Deserialize, Serialize};

/// An address that signs a transaction.
///
/// The wire representation matches [`Address`].
#[repr(transparent)]
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Signer(Address);

impl Signer {
    /// Creates a signer identity for an address.
    /// Creates a signer from an address.
    #[inline]
    pub const fn new(address: Address) -> Self {
        Self(address)
    }

    /// Borrows the signer's address.
    #[inline]
    pub const fn address(&self) -> &Address {
        &self.0
    }

    /// Consumes the signer and returns its address.
    #[inline]
    pub const fn into_address(self) -> Address {
        self.0
    }
}

impl AsRef<Address> for Signer {
    #[inline]
    fn as_ref(&self) -> &Address {
        self.address()
    }
}

/// An address that participates in partial multisig authorization.
///
/// The wire representation matches [`Address`].
#[repr(transparent)]
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct AnySigner(Address);

impl AnySigner {
    /// Creates an address-backed signer identity.
    /// Creates a partial multisig signer from an address.
    #[inline]
    pub const fn new(address: Address) -> Self {
        Self(address)
    }

    /// Borrows the signer's address.
    #[inline]
    pub const fn address(&self) -> &Address {
        &self.0
    }

    /// Consumes the signer and returns its address.
    #[inline]
    pub const fn into_address(self) -> Address {
        self.0
    }
}

impl AsRef<Address> for AnySigner {
    #[inline]
    fn as_ref(&self) -> &Address {
        self.address()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::B160;

    #[test]
    fn signer_accessors_preserve_address() {
        let address = Address::from_bytes(&[7_u8; 20]).unwrap();
        let signer = Signer::new(address);

        let address_bytes = postcard::to_allocvec(&address).unwrap();
        let signer_bytes = postcard::to_allocvec(&signer).unwrap();
        let raw_address_bytes = postcard::to_allocvec(&B160::from(address.to_bytes())).unwrap();

        assert_eq!(signer_bytes, address_bytes);
        assert_eq!(signer_bytes, raw_address_bytes);
        assert_eq!(signer.address(), &address);
        assert_eq!(signer.as_ref(), &address);
        assert_eq!(signer.into_address(), address);
    }

    #[test]
    fn address_wire_deserializes_as_signer() {
        let address = Address::from_bytes(&[9_u8; 20]).unwrap();
        let address_bytes = postcard::to_allocvec(&address).unwrap();
        let signer: Signer = postcard::from_bytes(&address_bytes).unwrap();

        assert_eq!(signer.address(), &address);
    }

    #[test]
    fn any_signer_wire_matches_address() {
        let address = Address::from_bytes(&[11_u8; 20]).unwrap();
        let any_signer = AnySigner::new(address);

        assert_eq!(
            postcard::to_allocvec(&any_signer).unwrap(),
            postcard::to_allocvec(&address).unwrap()
        );
        assert_eq!(any_signer.address(), &address);
        assert_eq!(any_signer.into_address(), address);
    }
}
