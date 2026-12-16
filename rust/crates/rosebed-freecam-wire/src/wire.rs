//! Port of `src/game/wire.zig`.
//!
//! Glue between the world's item stacks and the network packet
//! representation, plus the packet a sign edit produces.

use self::net::packet;
use self::world::sign;

/// PORT-STUB: stand-in for `src/world/`, covering only the pieces `wire.zig`
/// uses. The real modules are being ported in parallel; swap this out once
/// they land.
pub mod world {
    pub use rosebed_core::world::block_pos::BlockPos;

    /// PORT-STUB: `src/world/block.zig`'s `Id` is a union of the full block and
    /// item enums. `wire.zig` only ever moves ids across the wire as numbers,
    /// and the real `numeric`/`fromNumeric` pair round-trips every `i16`
    /// (values below 256 name a block, the rest an item), so the numeric
    /// representation is kept directly.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct Id(pub i16);

    impl Id {
        /// `Id.numeric`.
        pub fn numeric(self) -> i16 {
            self.0
        }

        /// `Id.fromNumeric`.
        pub fn from_numeric(value: i16) -> Id {
            Id(value)
        }
    }

    /// PORT-STUB: `src/world/block.zig`'s `Stack`.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Stack {
        pub id: Id,
        pub count: u8,
        pub meta: u16,
    }

    pub mod sign {
        //! PORT-STUB: `src/world/sign.zig`'s `Sign`, keeping only what
        //! `wire.zig` reads (a line) plus the setter used to build one.

        pub const LINE_COUNT: usize = 4;
        pub const MAX_LINE_LENGTH: usize = 15;

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Sign {
            pub lines: [[u8; MAX_LINE_LENGTH]; LINE_COUNT],
            pub lengths: [u8; LINE_COUNT],
        }

        impl Default for Sign {
            fn default() -> Sign {
                Sign {
                    lines: [[0; MAX_LINE_LENGTH]; LINE_COUNT],
                    lengths: [0; LINE_COUNT],
                }
            }
        }

        impl Sign {
            pub fn line(&self, index: usize) -> &[u8] {
                &self.lines[index][..self.lengths[index] as usize]
            }

            pub fn set_line(&mut self, index: usize, text: &[u8]) {
                let kept = text.len().min(MAX_LINE_LENGTH);
                self.lines[index][..kept].copy_from_slice(&text[..kept]);
                self.lengths[index] = kept as u8;
            }
        }
    }
}

/// PORT-STUB: stand-in for `src/net/packet.zig`, covering only the pieces
/// `wire.zig` uses. The real packet module is being ported in parallel.
pub mod net {
    pub mod packet {
        /// `sign_lines`.
        pub const SIGN_LINES: usize = 4;

        /// PORT-STUB: `packet.zig`'s `Stack`.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct Stack {
            pub id: i16,
            pub count: i8,
            pub damage: i16,
        }

        /// PORT-STUB: `packet.zig`'s `Packet` union, reduced to the one arm
        /// `wire.zig` builds (`update_sign`). Lines borrow from the sign, as in
        /// the original; the full port owns them as `String`s.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Packet<'a> {
            UpdateSign {
                x: i32,
                y: i16,
                z: i32,
                lines: [&'a [u8]; SIGN_LINES],
            },
        }
    }
}

pub fn to_stack(stack: Option<world::Stack>) -> Option<packet::Stack> {
    let held = stack?;
    Some(packet::Stack {
        id: held.id.numeric(),
        count: held.count as i8,
        damage: held.meta as i16,
    })
}

pub fn from_stack(stack: Option<packet::Stack>) -> Option<world::Stack> {
    let held = stack?;
    if held.count <= 0 {
        return None;
    }
    Some(world::Stack {
        id: world::Id::from_numeric(held.id),
        count: held.count as u8,
        meta: held.damage as u16,
    })
}

pub fn sign_packet(pos: world::BlockPos, post: &sign::Sign) -> packet::Packet<'_> {
    packet::Packet::UpdateSign {
        x: pos.x,
        y: pos.y as i16,
        z: pos.z,
        lines: [post.line(0), post.line(1), post.line(2), post.line(3)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stack_survives_the_round_trip_through_the_wire_form() {
        let stack = world::Stack {
            id: world::Id::from_numeric(264),
            count: 3,
            meta: 7,
        };
        let wire = to_stack(Some(stack)).unwrap();
        assert_eq!(wire.id, 264);
        assert_eq!(wire.count, 3);
        assert_eq!(wire.damage, 7);
        assert_eq!(from_stack(Some(wire)), Some(stack));

        assert_eq!(to_stack(None), None);
        assert_eq!(from_stack(None), None);
        assert_eq!(
            from_stack(Some(packet::Stack { id: 264, count: 0, damage: 0 })),
            None
        );
    }

    #[test]
    fn a_sign_packet_carries_the_position_and_all_four_lines() {
        let mut post = sign::Sign::default();
        post.set_line(0, b"Welcome");
        post.set_line(1, b"");
        post.set_line(2, b"to the mine");
        post.set_line(3, b"mind the lava");

        let packet::Packet::UpdateSign { x, y, z, lines } =
            sign_packet(world::BlockPos::new(4, 63, -7), &post);
        assert_eq!((x, y, z), (4, 63, -7));
        assert_eq!(lines, [&b"Welcome"[..], b"", b"to the mine", b"mind the lava"]);
    }
}
