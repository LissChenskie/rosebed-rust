//! Port of `src/game/wire.zig`.
//!
//! Glue between the world's item stacks and the network packet
//! representation, plus the packet a sign edit produces.

use rosebed_block::block::{Id, Stack};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_net::packet;
use rosebed_tiles::sign;

pub fn to_stack(stack: Option<Stack>) -> Option<packet::Stack> {
    let held = stack?;
    Some(packet::Stack {
        id: held.id.numeric(),
        count: held.count as i8,
        damage: held.meta as i16,
    })
}

pub fn from_stack(stack: Option<packet::Stack>) -> Option<Stack> {
    let held = stack?;
    if held.count <= 0 {
        return None;
    }
    Some(Stack {
        id: Id::from_numeric(held.id),
        count: held.count as u8,
        meta: held.damage as u16,
    })
}

pub fn sign_packet(pos: BlockPos, post: &sign::Sign) -> packet::Packet {
    let line = |index: usize| String::from_utf8_lossy(post.line(index)).into_owned();
    packet::Packet::UpdateSign {
        x: pos.x,
        y: pos.y as i16,
        z: pos.z,
        lines: [line(0), line(1), line(2), line(3)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stack_survives_the_round_trip_through_the_wire_form() {
        let stack = Stack {
            id: Id::from_numeric(264),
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
            sign_packet(BlockPos::new(4, 63, -7), &post)
        else {
            panic!("expected an update-sign packet");
        };
        assert_eq!((x, y, z), (4, 63, -7));
        assert_eq!(
            lines,
            [
                String::from("Welcome"),
                String::new(),
                String::from("to the mine"),
                String::from("mind the lava"),
            ]
        );
    }
}
