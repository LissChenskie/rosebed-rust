//! Adapters for the rosebed modules `handshake_test.zig` imports that no
//! single real crate composes into the shape the test drives.
//!
//! `world` is built on the real `rosebed-block`, `rosebed-item`,
//! `rosebed-inventory`, `rosebed-chunk`, `rosebed-map`, `rosebed-core`,
//! `rosebed-tiles` and `rosebed-world` types and keeps only the test's `World`
//! container, flat generator, chest/furnace records and callback sinks. `game`,
//! `remote` and `session` are the local adapters for the client/server pair.
//! Every item that is a stand-in rather than a faithful port carries a
//! `PORT-STUB:` marker.

pub mod game;
pub mod remote;
pub mod session;
pub mod world;

use std::{
    cell::UnsafeCell,
    ops::{Deref, DerefMut},
    rc::Rc,
};

use rosebed_net::packet;

/// PORT-STUB: Rust stand-in for a Zig `*T`.
///
/// The original test passes and stores raw pointers (`*game.Player`,
/// `*game.Animal`, ...) and mutates through them while other code also holds
/// them. `Ptr` mirrors those aliasing semantics with a shared
/// `Rc<UnsafeCell<T>>`; it dereferences like the Zig pointer so the ported test
/// bodies keep their shape. Only used by tests.
pub struct Ptr<T>(Rc<UnsafeCell<T>>);

impl<T> Ptr<T> {
    pub fn new(value: T) -> Ptr<T> {
        Ptr(Rc::new(UnsafeCell::new(value)))
    }
}

impl<T> Clone for Ptr<T> {
    fn clone(&self) -> Ptr<T> {
        Ptr(self.0.clone())
    }
}

impl<T> Deref for Ptr<T> {
    type Target = T;

    fn deref(&self) -> &T {
        unsafe { &*self.0.get() }
    }
}

impl<T> DerefMut for Ptr<T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.0.get() }
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for Ptr<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.deref().fmt(f)
    }
}

impl<T: PartialEq> PartialEq for Ptr<T> {
    fn eq(&self, other: &Ptr<T>) -> bool {
        self.deref() == other.deref()
    }
}

/// The Rust stand-in for Zig's inferred error set.
#[derive(Debug)]
pub enum Error {
    OutOfMemory,
    PacketRead(packet::ReadError),
    PacketWrite(packet::WriteError),
    Disconnected(String),
}

impl From<packet::ReadError> for Error {
    fn from(error: packet::ReadError) -> Error {
        Error::PacketRead(error)
    }
}

impl From<packet::WriteError> for Error {
    fn from(error: packet::WriteError) -> Error {
        Error::PacketWrite(error)
    }
}

pub type Result<T> = std::result::Result<T, Error>;
