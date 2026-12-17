//! The reduced wire level is part of `rosebed-remote`'s public API: a
//! dependent crate can name and construct it and drive the real `Connection`
//! without reaching into the crate's internals.

use rosebed_core::math::Vec3;
use rosebed_net::packet;
use rosebed_remote::connection::{Connection, State};
use rosebed_remote::shims::game::{Level, Player};
use rosebed_remote::shims::world::{Block, BlockPos, Dimension, Generator};

#[test]
fn a_dependent_crate_can_construct_the_wire_level_and_drive_the_connection() {
    let mut level = Level::init(Generator::new(Dimension::Overworld, 1));
    level.attach();
    level.enter(Player::spawn(Vec3::ZERO));
    level.world_map.create_chunk(0, 0);

    let mut connection = Connection::default();
    connection.state = State::Playing;

    connection
        .handle(
            &mut level,
            "Tester",
            packet::Packet::BlockChange {
                x: 1,
                y: 2,
                z: 3,
                block: Block::stone.id(),
                metadata: 0,
            },
        )
        .unwrap();

    assert_eq!(Block::stone, level.world_map.get_block(BlockPos::new(1, 2, 3)));
}

#[test]
fn a_dependent_crate_can_drive_the_workspace_level_through_handle_with_level() {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rosebed_level::level::world as workspace_world;
    use rosebed_level::level::Level as WorkspaceLevel;

    let mut level = WorkspaceLevel::init(workspace_world::Generator::init(
        workspace_world::Dimension::Overworld,
        1,
    ));
    level.attach();
    level.enter(Rc::new(RefCell::new(Player::spawn(Vec3::ZERO))));

    let mut connection = Connection::default();
    connection.state = State::Playing;

    connection
        .handle_with_level(&mut level, "Tester", packet::Packet::UpdateTime { time: 42 })
        .unwrap();

    assert_eq!(42, level.world_map.time);
}
