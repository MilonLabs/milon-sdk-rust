//! Postcard codec for tonic unary and streaming messages.

use bytes::{Buf, BufMut, Bytes};
use serde::Serialize;
use std::{io, marker::PhantomData};
use tonic::{
    Status,
    codec::{BufferSettings, Codec, DecodeBuf, Decoder, EncodeBuf, Encoder},
};

/// Opaque bytes returned by the postcard gRPC decoder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawFrame(pub Bytes);

/// Tonic codec that serializes request messages with postcard and returns raw response bytes.
#[derive(Debug, Clone, Copy)]
pub struct PostcardCodec<T> {
    settings: BufferSettings,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Default for PostcardCodec<T> {
    fn default() -> Self {
        Self {
            settings: BufferSettings::default(),
            _marker: PhantomData,
        }
    }
}

impl<T> PostcardCodec<T> {
    /// Creates a codec with explicit tonic buffer settings.
    pub fn new(buffer_size: usize, yield_threshold: usize) -> Self {
        Self {
            settings: BufferSettings::new(buffer_size, yield_threshold),
            _marker: PhantomData,
        }
    }
}

impl<T> Codec for PostcardCodec<T>
where
    T: Serialize + Send + 'static,
{
    type Decode = RawFrame;
    type Decoder = PostcardDecoder;
    type Encode = T;
    type Encoder = PostcardEncoder<T>;

    fn encoder(&mut self) -> Self::Encoder {
        PostcardEncoder {
            settings: self.settings,
            _marker: PhantomData,
        }
    }

    fn decoder(&mut self) -> Self::Decoder {
        PostcardDecoder {
            settings: self.settings,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PostcardEncoder<T> {
    settings: BufferSettings,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Encoder for PostcardEncoder<T>
where
    T: Serialize,
{
    type Error = Status;
    type Item = T;

    fn encode(
        &mut self,
        item: Self::Item,
        destination: &mut EncodeBuf<'_>,
    ) -> Result<(), Self::Error> {
        postcard::to_io(&item, EncodeBufWriter(destination))
            .map_err(|error| Status::internal(format!("postcard encode failed: {error}")))?;
        Ok(())
    }

    fn buffer_settings(&self) -> BufferSettings {
        self.settings
    }
}

struct EncodeBufWriter<'a, 'b>(&'a mut EncodeBuf<'b>);

impl io::Write for EncodeBufWriter<'_, '_> {
    fn write(&mut self, source: &[u8]) -> io::Result<usize> {
        self.0.put_slice(source);
        Ok(source.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PostcardDecoder {
    settings: BufferSettings,
}

impl Decoder for PostcardDecoder {
    type Error = Status;
    type Item = RawFrame;

    fn decode(&mut self, source: &mut DecodeBuf<'_>) -> Result<Option<Self::Item>, Self::Error> {
        let length = source.remaining();
        if length == 0 {
            return Ok(None);
        }
        Ok(Some(RawFrame(source.copy_to_bytes(length))))
    }

    fn buffer_settings(&self) -> BufferSettings {
        self.settings
    }
}
