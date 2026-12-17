//! Adapters for the modules `src/remote/Connection.zig` imports.
//!
//! This module is public: [`game::Level`] is the level type
//! [`crate::connection::Connection::handle`] takes, so dependent crates have
//! to be able to name and construct it. The usual entry point is
//! `game::Level::init(world::Generator::new(dimension, seed))`, followed by
//! `attach` and `enter` before packets are handed to the connection:
//!
//! ```
//! use rosebed_remote::connection::Connection;
//! use rosebed_remote::shims::game::{Level, Player};
//! use rosebed_remote::shims::world::{Dimension, Generator};
//! use rosebed_core::math::Vec3;
//!
//! let mut level = Level::init(Generator::new(Dimension::Overworld, 1));
//! level.attach();
//! level.enter(Player::spawn(Vec3::ZERO));
//! let mut connection = Connection::default();
//! ```
//!
//! `assets`, `world` and `game` each live in their own file; every remaining
//! stand-in inside them is marked `PORT-STUB:` with the exact reason it is kept.

pub mod assets;
pub mod game;
pub mod world;
