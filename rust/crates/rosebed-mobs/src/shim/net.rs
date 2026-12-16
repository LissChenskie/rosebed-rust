//! Adapter onto the real `rosebed-net` metadata payloads.
//!
//! The ported `Metadata`/`Watched` live in `rosebed_net::packet`; nothing is
//! shimmed here any more.

pub use rosebed_net::packet::{
    MAX_METADATA_TEXT, METADATA_END, Metadata, MetadataEntry, MetadataKind, MetadataValue, Watched,
};
