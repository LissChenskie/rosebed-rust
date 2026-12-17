//! Port of `src/server/handshake_test.zig`.
//!
//! Every Zig test in the original is carried over. The harness (`Pair`,
//! `Trio`) wires a server `Session` to a client `Connection` over the real
//! packet codec from `rosebed-net`; the `shims` module provides the remaining
//! adapters around the real world/entity types.

#![allow(clippy::module_inception)]
// This module is a test file: its helpers exist only for the `#[test]`
// functions, which the test harness strips from non-test builds.
#![allow(dead_code)]

use rosebed_core::math::Vec3;
use rosebed_net::packet;

use crate::shims::{Ptr, Result, game, remote, session, world};

use game::Level;
use remote::Connection;
use session::Session;
#[allow(unused_imports)]
use world::{BlockConsts, BlockPos, ChunkDims, ItemConsts};

/// Zig `@backingInt(enum)` for the shims' newtype enums.
fn backing_int<T: Into<i32>>(value: T) -> i32 {
    value.into()
}

fn expect_approx_eq_abs<T: Into<f64> + Copy>(expected: T, actual: T, tolerance: f64) {
    let expected: f64 = expected.into();
    let actual: f64 = actual.into();
    assert!(
        (expected - actual).abs() <= tolerance,
        "expected {expected} +/- {tolerance}, got {actual}"
    );
}

struct Pair {
    server_level: Level,
    client_level: Level,
    session: Session,
    connection: Connection,
    client_player: Ptr<game::Player>,
}

impl Pair {
    const USERNAME: &'static str = "Tester";

    fn init() -> Result<Pair> {
        Ok(Pair {
            server_level: Level::init(world::Generator::init(world::Dimension::Overworld, 4242)?),
            client_level: Level::init(world::Generator::init(world::Dimension::Overworld, 0)?),
            session: Session::default(),
            connection: Connection::default(),
            client_player: game::Player::spawn(Vec3::new(0.0, 0.0, 0.0)),
        })
    }

    fn deinit(&mut self) {
        self.session.leave(&mut self.server_level);
        self.session.deinit();
        self.connection.deinit();
        self.server_level.deinit();
        self.client_level.deinit();
    }

    fn block_needs_update(context: *mut (), pos: BlockPos) -> Result<()> {
        let pair: &mut Pair = unsafe { &mut *(context as *mut Pair) };
        if pos.y < 0 || pos.y >= world::Chunk::HEIGHT as i32 {
            return Ok(());
        }
        let block = pair.server_level.world_map.get_block(pos);
        let metadata = pair.server_level.world_map.get_block_metadata(pos);
        match pair.session.send_block_change(pos, block, metadata) {
            Ok(()) => Ok(()),
            Err(_) => Err(crate::shims::Error::OutOfMemory),
        }
    }

    fn redraw_all(_: *mut ()) {}

    fn play_note(context: *mut (), pos: BlockPos, instrument: world::note::Instrument, pitch: u8) {
        let pair: &mut Pair = unsafe { &mut *(context as *mut Pair) };
        let _ = pair.session.send_note(pos, instrument, pitch);
    }

    fn start(&mut self) -> Result<()> {
        self.server_level.attach();
        self.server_level.world_map.access = world::Access {
            context: self as *mut Pair as *mut (),
            mark_block_needs_update: Self::block_needs_update,
            update_all_renderers: Self::redraw_all,
        };
        self.server_level.world_map.note_sink = world::NoteSink {
            context: self as *mut Pair as *mut (),
            play_note: Self::play_note,
        };
        self.server_level.spawn = [8, 70, 8];
        self.client_level.attach();
        self.client_level.world_map.remote = true;
        self.client_level.enter(self.client_player.clone())?;
        self.connection.begin(Self::USERNAME)?;
        Ok(())
    }

    fn pump_to_server(&mut self) -> Result<()> {
        let bytes = self.connection.take_outbox();

        let mut reader = packet::Reader::new(&bytes);
        while reader.remaining() > 0 {
            let id = packet::read_id(&mut reader)?;
            assert!(packet::direction(id).to_server);
            let message = packet::read_body(&mut reader, id)?;
            self.session.handle(&mut self.server_level, message)?;
        }
        Ok(())
    }

    fn pump_to_client(&mut self) -> Result<usize> {
        let bytes = self.session.take_outbox();

        let mut seen: usize = 0;
        let mut reader = packet::Reader::new(&bytes);
        while reader.remaining() > 0 {
            let id = packet::read_id(&mut reader)?;
            assert!(packet::direction(id).to_client);
            let message = packet::read_body(&mut reader, id)?;
            self.connection
                .handle(&mut self.client_level, Self::USERNAME, message)?;
            seen += 1;
        }
        Ok(seen)
    }

    fn settle(&mut self, rounds: usize) -> Result<()> {
        for _ in 0..rounds {
            self.pump_to_server()?;
            let _ = self
                .session
                .stream_chunks(&mut self.server_level, Session::CHUNKS_PER_TICK)?;
            let _ = self.pump_to_client()?;
        }
        Ok(())
    }

    fn track_mobs(&mut self) -> Result<()> {
        let mut peers: Vec<SessionPeer> = Vec::new();

        for entry in &self.server_level.entities.mobs {
            peers.push(SessionPeer {
                id: entry.base.id,
                body: session::PeerBody::Mob(entry.clone()),
            });
        }

        self.session.track_peers(&peers)?;
        let _ = self.pump_to_client()?;
        Ok(())
    }

    fn track_world(&mut self, rounds: usize) -> Result<()> {
        let mut peers: Vec<SessionPeer> = Vec::new();

        for _ in 0..rounds {
            self.server_level.entities.stamp_ids();
            peers.clear();
            Session::collect_world_peers(&self.server_level, &mut peers);
            self.session.track_peers(&peers)?;
            let _ = self.pump_to_client()?;
            self.connection.tick_bodies(&mut self.client_level)?;
        }
        Ok(())
    }

    fn stand_on_ground(&mut self) -> [i32; 3] {
        let feet = self.client_player.base.position;
        let x: i32 = feet.x.floor() as i32;
        let z: i32 = feet.z.floor() as i32;

        let mut y: i32 = world::Chunk::HEIGHT as i32 - 1;
        while y > 0
            && !self
                .server_level
                .world_map
                .get_block(BlockPos::new(x, y, z))
                .is_solid()
        {
            y -= 1;
        }

        let stand = Vec3::new(x as f64 + 0.5, (y + 1) as f64, z as f64 + 0.5);
        self.client_player.base.position = stand;
        self.session.player.as_mut().unwrap().base.position = stand;
        [x, y, z]
    }
}

type SessionPeer = session::Peer;

#[test]
fn a_rosebed_client_and_a_rosebed_server_complete_the_join_handshake() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;

    pair.settle(3)?;

    assert_eq!(session::State::Playing, pair.session.state);
    assert_eq!(remote::State::Playing, pair.connection.state);
    assert_eq!("Tester", pair.session.name.text());
    assert_eq!(
        pair.session.player.as_ref().unwrap().base.id,
        pair.connection.entity_id
    );
    assert_eq!(
        pair.server_level.generator.world_seed(),
        pair.connection.map_seed
    );
    assert_eq!([8, 70, 8], pair.connection.spawn);

    pair.deinit();
    Ok(())
}

#[test]
fn the_client_is_put_where_the_server_says_feet_and_eye_line_the_right_way_round() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;

    pair.settle(3)?;

    assert!(pair.connection.placed);
    expect_approx_eq_abs(8.5_f64, pair.client_player.base.position.x, 1.0e-9);
    expect_approx_eq_abs(70.0_f64, pair.client_player.base.position.y, 1.0e-9);
    expect_approx_eq_abs(8.5_f64, pair.client_player.base.position.z, 1.0e-9);

    pair.deinit();
    Ok(())
}

#[test]
fn chunks_the_server_streams_arrive_as_real_blocks_on_the_client() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;

    pair.settle(6)?;

    assert!(pair.connection.loaded_chunks > 0);

    let mut matched: usize = 0;
    for (coord, chunk) in &pair.client_level.world_map.chunks {
        let theirs = match pair.server_level.world_map.get_chunk(coord.x, coord.z) {
            Some(theirs) => theirs,
            None => continue,
        };
        assert_eq!(theirs.blocks, chunk.blocks);
        assert_eq!(theirs.sky_light.data, chunk.sky_light.data);
        matched += 1;
    }
    assert!(matched > 0);

    pair.deinit();
    Ok(())
}

#[test]
fn a_block_the_client_digs_is_broken_on_the_server_and_echoed_back() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let ground = pair.stand_on_ground();
    let (x, y, z) = (ground[0], ground[1], ground[2]);

    assert!(
        pair.server_level
            .world_map
            .get_block(BlockPos::new(x, y, z))
            != world::Block::AIR
    );
    assert!(
        pair.client_level
            .world_map
            .get_block(BlockPos::new(x, y, z))
            != world::Block::AIR
    );

    pair.connection.report_dig(BlockPos::new(x, y, z), 1)?;
    pair.settle(2)?;

    assert_eq!(
        world::Block::AIR,
        pair.server_level
            .world_map
            .get_block(BlockPos::new(x, y, z))
    );
    assert_eq!(
        world::Block::AIR,
        pair.client_level
            .world_map
            .get_block(BlockPos::new(x, y, z))
    );

    pair.deinit();
    Ok(())
}

#[test]
fn a_block_the_client_places_appears_on_both_sides() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let ground = pair.stand_on_ground();
    let (x, y, z) = (ground[0], ground[1], ground[2]);

    pair.server_level
        .world_map
        .set_block_with_notify(BlockPos::new(x, y + 1, z), world::Block::AIR);
    pair.settle(2)?;

    let mut holder = pair.session.player.clone().unwrap();
    let selected = holder.inventory.selected as usize;
    holder.inventory.slots[selected] = Some(world::Stack {
        id: world::Id::Block(world::Block::PLANKS),
        count: 2,
        meta: 0,
    });

    pair.connection.report_place(
        BlockPos::new(x, y, z),
        1,
        Some(packet::Stack {
            id: backing_int(world::Block::PLANKS.raw()) as i16,
            count: 2,
            damage: 0,
        }),
    )?;
    pair.settle(2)?;

    assert_eq!(
        world::Block::PLANKS,
        pair.server_level
            .world_map
            .get_block(BlockPos::new(x, y + 1, z))
    );
    assert_eq!(
        world::Block::PLANKS,
        pair.client_level
            .world_map
            .get_block(BlockPos::new(x, y + 1, z))
    );
    assert_eq!(1, holder.inventory.slots[selected].unwrap().count);

    pair.deinit();
    Ok(())
}

#[test]
fn where_the_client_walks_is_where_the_server_puts_it() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(3)?;

    pair.client_player.base.position = Vec3::new(40.25, 72.0, -13.5);
    pair.client_player.yaw = 123.0;
    pair.connection.report_position(&pair.client_player)?;
    pair.pump_to_server()?;

    let on_server = pair.session.player.clone().unwrap();
    expect_approx_eq_abs(40.25_f64, on_server.base.position.x, 1.0e-9);
    expect_approx_eq_abs(72.0_f64, on_server.base.position.y, 1.0e-9);
    expect_approx_eq_abs(-13.5_f64, on_server.base.position.z, 1.0e-9);
    expect_approx_eq_abs(123.0_f32, on_server.yaw, 1.0e-6);

    pair.deinit();
    Ok(())
}

fn spawn_server_mob(pair: &mut Pair, type_id: game::mob::Id) -> Result<Ptr<game::Animal>> {
    let at = pair.session.player.as_ref().unwrap().base.position;
    let animal = pair.server_level.entities.spawn_mob(
        type_id,
        Vec3::new(at.x + 2.0, at.y, at.z - 1.0),
        &mut pair.server_level.world_map.rand,
    )?;
    Ok(animal)
}

#[test]
fn a_mob_on_the_server_turns_into_a_real_mob_on_the_client() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(3)?;

    let mut pig = spawn_server_mob(&mut pair, game::mob::PIG)?;
    pig.saddled = true;
    pair.track_mobs()?;

    let seen = pair.client_level.entities.first(game::mob::PIG).unwrap();
    assert_eq!(pig.base.id, seen.base.id);
    assert!(seen.saddled);
    expect_approx_eq_abs(pig.base.position.x, seen.base.position.x, 1.0 / 32.0);
    expect_approx_eq_abs(pig.base.position.z, seen.base.position.z, 1.0 / 32.0);

    pair.deinit();
    Ok(())
}

#[test]
fn a_slime_arrives_at_the_size_the_server_rolled_for_it_not_a_default_one() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(3)?;

    let mut slime = spawn_server_mob(&mut pair, game::mob::SLIME)?;
    slime.set_size(4);
    pair.track_mobs()?;

    let seen = pair.client_level.entities.first(game::mob::SLIME).unwrap();
    assert_eq!(4_u8, seen.size);
    assert_eq!(slime.base.width, seen.base.width);

    pair.deinit();
    Ok(())
}

#[test]
fn shearing_a_sheep_the_client_can_already_see_reaches_it_as_a_metadata_update() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(3)?;

    let mut sheep = spawn_server_mob(&mut pair, game::mob::SHEEP)?;
    sheep.fleece_color = 12;
    pair.track_mobs()?;

    let woolly = pair.client_level.entities.first(game::mob::SHEEP).unwrap();
    assert_eq!(12_u8, woolly.fleece_color);
    assert!(!woolly.sheared);

    sheep.sheared = true;
    pair.track_mobs()?;

    assert_eq!(1, pair.client_level.entities.mobs.len());
    assert!(
        pair.client_level
            .entities
            .first(game::mob::SHEEP)
            .unwrap()
            .sheared
    );

    pair.deinit();
    Ok(())
}

#[test]
fn a_mob_the_server_stops_sending_is_taken_off_the_client() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(3)?;

    let cow = spawn_server_mob(&mut pair, game::mob::COW)?;
    pair.track_mobs()?;
    assert_eq!(1, pair.client_level.entities.mobs.len());

    assert!(pair.server_level.entities.remove_mob(cow.base.id));
    pair.track_mobs()?;

    assert_eq!(0, pair.client_level.entities.mobs.len());

    pair.deinit();
    Ok(())
}

struct Trio {
    level: Level,
    a: Side,
    b: Side,
}

struct Side {
    name: &'static str,
    session: Session,
    connection: Connection,
    level: Level,
    player: Ptr<game::Player>,
}

impl Trio {
    fn init() -> Result<Trio> {
        Ok(Trio {
            level: Level::init(world::Generator::init(world::Dimension::Overworld, 77)?),
            a: Side {
                name: "Alice",
                session: Session::default(),
                connection: Connection::default(),
                level: Level::init(world::Generator::init(world::Dimension::Overworld, 0)?),
                player: game::Player::spawn(Vec3::new(0.0, 0.0, 0.0)),
            },
            b: Side {
                name: "Bob",
                session: Session::default(),
                connection: Connection::default(),
                level: Level::init(world::Generator::init(world::Dimension::Overworld, 0)?),
                player: game::Player::spawn(Vec3::new(0.0, 0.0, 0.0)),
            },
        })
    }

    fn deinit(&mut self) {
        let sides = [&mut self.a, &mut self.b];
        for side in sides {
            side.session.leave(&mut self.level);
            side.session.deinit();
            side.connection.deinit();
            side.level.deinit();
        }
        self.level.deinit();
    }

    fn start(&mut self) -> Result<()> {
        self.level.attach();
        self.level.spawn = [8, 70, 8];
        let sides = [&mut self.a, &mut self.b];
        for side in sides {
            side.level.attach();
            side.level.enter(side.player.clone())?;
            side.connection.begin(side.name)?;
        }
        Ok(())
    }

    fn peers(&self, out: &mut Vec<session::Peer>) -> Result<()> {
        out.clear();
        for side in [&self.a, &self.b] {
            if side.session.state != session::State::Playing {
                continue;
            }
            let player = match &side.session.player {
                Some(player) => player.clone(),
                None => continue,
            };
            out.push(session::Peer {
                id: player.base.id,
                body: session::PeerBody::Player(session::PlayerBody {
                    name: session::NameBuffer::from_str(side.session.name.text()),
                    player,
                }),
            });
        }

        for entry in &self.level.entities.mobs {
            out.push(session::Peer {
                id: entry.base.id,
                body: session::PeerBody::Mob(entry.clone()),
            });
        }
        Ok(())
    }

    fn pump(side: &mut Side, level: &mut Level) -> Result<()> {
        let up = side.connection.take_outbox();
        let mut reader = packet::Reader::new(&up);
        while reader.remaining() > 0 {
            let id = packet::read_id(&mut reader)?;
            let message = packet::read_body(&mut reader, id)?;
            side.session.handle(level, message)?;
        }

        let down = side.session.take_outbox();
        let mut back = packet::Reader::new(&down);
        while back.remaining() > 0 {
            let id = packet::read_id(&mut back)?;
            let message = packet::read_body(&mut back, id)?;
            side.connection
                .handle(&mut side.level, side.name, message)?;
        }
        Ok(())
    }

    fn settle(&mut self, rounds: usize) -> Result<()> {
        let mut list: Vec<session::Peer> = Vec::new();

        for _ in 0..rounds {
            Self::pump(&mut self.a, &mut self.level)?;
            Self::pump(&mut self.b, &mut self.level)?;

            self.peers(&mut list)?;
            let sides = [&mut self.a, &mut self.b];
            for side in sides {
                side.session.track_peers(&list)?;
                side.session.report_health()?;
            }

            let mut sides = [&mut self.a, &mut self.b];
            for speaker_index in 0..sides.len() {
                let line = sides[speaker_index].session.take_chat();
                let line = match line {
                    Some(line) => line,
                    None => continue,
                };
                for listener in sides.iter_mut() {
                    listener.session.send_chat(line.text())?;
                }
            }

            let sides = [&mut self.a, &mut self.b];
            for dresser_index in 0..sides.len() {
                let worn_by = match sides[dresser_index].session.player.clone() {
                    Some(player) => player,
                    None => continue,
                };
                let mut changed = [false; Session::EQUIPMENT_SLOTS];
                if !sides[dresser_index].session.refresh_equipment(&mut changed) {
                    continue;
                }
                for (slot, dirty) in changed.iter().enumerate() {
                    if !dirty {
                        continue;
                    }
                    let worn = Session::equipment_at(&worn_by, slot);
                    for onlooker_index in 0..sides.len() {
                        if onlooker_index == dresser_index {
                            continue;
                        }
                        sides[onlooker_index].session.send_equipment(
                            worn_by.base.id,
                            slot,
                            worn.clone(),
                        )?;
                    }
                }
            }

            let sides = [&mut self.a, &mut self.b];
            for speaker_index in 0..sides.len() {
                if !sides[speaker_index].session.take_swing() {
                    continue;
                }
                let swinger = match sides[speaker_index].session.player.clone() {
                    Some(player) => player,
                    None => continue,
                };
                for listener_index in 0..sides.len() {
                    if listener_index == speaker_index {
                        continue;
                    }
                    sides[listener_index].session.send_swing(swinger.base.id)?;
                }
            }

            Self::pump(&mut self.a, &mut self.level)?;
            Self::pump(&mut self.b, &mut self.level)?;

            let sides = [&mut self.a, &mut self.b];
            for side in sides {
                side.connection.tick_bodies(&mut side.level)?;
            }
        }
        Ok(())
    }
}

#[test]
fn two_players_on_one_server_are_told_about_each_other() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;

    trio.settle(4)?;

    assert_eq!(1, trio.a.connection.peers.len());
    assert_eq!(1, trio.b.connection.peers.len());

    assert_eq!("Bob", trio.a.connection.peers[0].name.text());
    assert_eq!("Alice", trio.b.connection.peers[0].name.text());

    assert_eq!(
        trio.b.session.player.as_ref().unwrap().base.id,
        trio.a.connection.peers[0].id
    );
    assert_eq!(
        trio.a.session.player.as_ref().unwrap().base.id,
        trio.b.connection.peers[0].id
    );

    trio.deinit();
    Ok(())
}

#[test]
fn one_player_walking_is_seen_moving_by_the_other() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    let before = trio.a.connection.peers[0].player.base.position;

    trio.b.player.base.position = Vec3::new(before.x + 6.0, before.y, before.z - 3.0);
    trio.b.connection.report_position(&trio.b.player)?;
    trio.settle(12)?;

    let after = trio.a.connection.peers[0].player.base.position;
    expect_approx_eq_abs(before.x + 6.0, after.x, 0.05);
    expect_approx_eq_abs(before.z - 3.0, after.z, 0.05);

    while trio.b.player.yaw < 90.0 {
        trio.b.player.yaw = f32::min(trio.b.player.yaw + 15.0, 90.0);
        trio.b.connection.report_position(&trio.b.player)?;
        trio.settle(2)?;
    }
    trio.settle(6)?;
    expect_approx_eq_abs(90.0_f32, trio.a.connection.peers[0].player.yaw, 10.0);

    trio.deinit();
    Ok(())
}

#[test]
fn a_peer_eases_across_the_gap_between_updates_instead_of_jumping_it() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    let watched = trio.a.connection.peers[0].player.clone();
    let start = watched.base.position;

    trio.b.player.base.position = Vec3::new(start.x + 1.0, start.y, start.z);
    trio.b.connection.report_position(&trio.b.player)?;
    trio.settle(2)?;

    let stepped = watched.base.position.x - start.x;
    assert!(stepped > 0.0);
    assert!(stepped < 1.0);
    assert!(watched.base.prev_position.x != watched.base.position.x);

    trio.settle(8)?;
    expect_approx_eq_abs(start.x + 1.0, watched.base.position.x, 0.05);

    trio.deinit();
    Ok(())
}

#[test]
fn walking_makes_a_peers_legs_swing_on_the_watchers_screen() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    let watched = trio.a.connection.peers[0].player.clone();
    expect_approx_eq_abs(0.0_f32, watched.limb_swing_amount, 1.0e-6);

    for _step in 0..6 {
        trio.b.player.base.position.x += 0.2;
        trio.b.connection.report_position(&trio.b.player)?;
        trio.settle(1)?;
    }

    assert!(watched.limb_swing_amount > 0.0);
    assert!(watched.limb_swing > 0.0);

    trio.deinit();
    Ok(())
}

#[test]
fn a_swing_on_one_screen_is_a_swing_on_the_other() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    let watched = trio.a.connection.peers[0].player.clone();
    assert!(!watched.is_swinging);

    trio.b.player.swing_item();
    trio.b.connection.report_swing()?;
    trio.settle(3)?;

    assert!(watched.is_swinging);
    assert!(watched.swing_progress(1.0) > 0.0);

    trio.deinit();
    Ok(())
}

#[test]
fn a_player_who_leaves_is_taken_off_the_others_screen() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    assert_eq!(1, trio.a.connection.peers.len());

    trio.b.session.leave(&mut trio.level);
    trio.settle(2)?;

    assert_eq!(0, trio.a.connection.peers.len());

    trio.deinit();
    Ok(())
}

#[test]
fn a_player_far_away_is_not_tracked_at_all() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    trio.b.session.player.as_mut().unwrap().base.position = Vec3::new(5000.0, 70.0, 5000.0);
    trio.settle(2)?;

    assert_eq!(0, trio.a.connection.peers.len());

    trio.deinit();
    Ok(())
}

#[test]
fn the_server_tells_the_client_what_its_health_is() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    assert_eq!(20, trio.a.connection.health);

    trio.a.session.player.as_mut().unwrap().health = 6;
    trio.settle(2)?;

    assert_eq!(6, trio.a.connection.health);

    trio.deinit();
    Ok(())
}

#[test]
fn a_login_carries_the_username_through_to_the_player_on_the_server() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    assert_eq!("Alice", trio.a.session.player.as_ref().unwrap().name.text());
    assert_eq!("Bob", trio.b.session.player.as_ref().unwrap().name.text());

    trio.deinit();
    Ok(())
}

#[test]
fn what_one_player_says_reaches_everybody_named() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    for side in [&mut trio.a, &mut trio.b] {
        let _drained = side.connection.take_chat();
    }

    trio.a.connection.say("hello world")?;
    trio.settle(2)?;

    for side in [&mut trio.a, &mut trio.b] {
        let heard = side.connection.take_chat();
        assert_eq!(1, heard.len());
        assert_eq!("<Alice> hello world", heard[0].text());
    }

    trio.deinit();
    Ok(())
}

#[test]
fn a_slash_command_is_kept_off_the_wires_broadcast() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    for side in [&mut trio.a, &mut trio.b] {
        let _drained = side.connection.take_chat();
    }

    trio.a.connection.say("/time set 0")?;
    trio.settle(2)?;

    let heard = trio.b.connection.take_chat();
    assert_eq!(0, heard.len());

    trio.deinit();
    Ok(())
}

#[test]
fn the_weather_command_turns_the_sky_the_server_keeps() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    for side in [&mut trio.a, &mut trio.b] {
        let _drained = side.connection.take_chat();
    }

    trio.a.connection.say("/weather thunder")?;
    trio.settle(2)?;

    assert!(trio.level.world_map.weather.raining);
    assert!(trio.level.world_map.weather.thundering);

    for side in [&mut trio.a, &mut trio.b] {
        side.session
            .send_rain_state(trio.level.world_map.weather.raining)?;
    }
    trio.settle(1)?;

    assert!(trio.b.level.world_map.weather.raining);

    let heard = trio.a.connection.take_chat();
    assert_eq!(1, heard.len());
    assert_eq!("Set the weather to thunder", heard[0].text());

    trio.deinit();
    Ok(())
}

#[test]
fn chat_that_breaks_the_rules_disconnects_the_talker() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    trio.a.connection.say("bad\x07bell")?;
    trio.settle(2)?;

    assert_eq!(session::State::Closed, trio.a.session.state);
    assert!(trio.a.session.kicked);

    trio.deinit();
    Ok(())
}

#[test]
fn joining_is_announced_to_whoever_is_already_there() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    trio.b.session.announce("Carol", true)?;
    trio.settle(1)?;

    let heard = trio.b.connection.take_chat();

    let mut found = false;
    for line in &heard {
        if line.text().contains("Carol joined the game.") {
            found = true;
        }
    }
    assert!(found);

    trio.deinit();
    Ok(())
}

#[test]
fn a_dropped_item_on_the_server_becomes_a_dropped_item_on_the_client() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let at = pair.session.player.as_ref().unwrap().base.position;
    pair.server_level.drop_stack_at(
        BlockPos::new(at.x as i32, at.y as i32, at.z as i32),
        world::Stack {
            id: world::Id::Item(world::Item::DIAMOND),
            count: 3,
            meta: 0,
        },
    )?;
    pair.track_world(1)?;

    assert_eq!(1, pair.client_level.entities.items.len());
    let seen = pair.client_level.entities.items[0].clone();
    assert!(seen.stack.id.eql(world::Id::Item(world::Item::DIAMOND)));
    assert_eq!(3, seen.stack.count);
    assert_eq!(pair.server_level.entities.items[0].base.id, seen.base.id);

    pair.deinit();
    Ok(())
}

#[test]
fn a_boat_and_a_minecart_arrive_as_the_right_kind_of_vehicle() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let at = pair.session.player.as_ref().unwrap().base.position;
    pair.server_level
        .entities
        .boats
        .push(game::Boat::spawn(Vec3::new(at.x + 3.0, at.y, at.z)));
    pair.server_level
        .entities
        .minecarts
        .push(game::Minecart::spawn(
            Vec3::new(at.x, at.y, at.z + 3.0),
            game::MinecartKind::Furnace,
        ));
    pair.track_world(1)?;

    assert_eq!(1, pair.client_level.entities.boats.len());
    assert_eq!(1, pair.client_level.entities.minecarts.len());
    assert_eq!(
        game::MinecartKind::Furnace,
        pair.client_level.entities.minecarts[0].kind
    );
    expect_approx_eq_abs(
        at.x + 3.0,
        pair.client_level.entities.boats[0].base.position.x,
        1.0 / 32.0,
    );

    pair.deinit();
    Ok(())
}

#[test]
fn an_arrow_in_flight_is_mirrored_on_the_client_with_its_owner() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let shooter = pair.session.player.clone().unwrap();
    pair.server_level
        .entities
        .shoot_arrow(&shooter, &mut pair.server_level.world_map.rand)?;
    pair.track_world(1)?;

    assert_eq!(1, pair.client_level.entities.arrows.len());
    assert_eq!(shooter.base.id, pair.client_level.entities.arrows[0].owner);

    pair.deinit();
    Ok(())
}

#[test]
fn a_painting_on_the_wall_reaches_the_client_with_its_art_intact() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let at = pair.session.player.as_ref().unwrap().base.position;
    let tile: [i32; 3] = [at.x as i32, at.y as i32 + 2, at.z as i32];
    pair.server_level
        .entities
        .spawn_painting(game::Painting::place(
            tile,
            2,
            game::PaintingArt::SkullAndRoses,
        ));
    pair.track_world(1)?;

    assert_eq!(1, pair.client_level.entities.paintings.len());
    let hung = pair.client_level.entities.paintings[0].clone();
    assert_eq!(game::PaintingArt::SkullAndRoses, hung.art);
    assert_eq!(2, hung.direction);
    assert_eq!(tile, hung.tile);

    pair.deinit();
    Ok(())
}

#[test]
fn hurting_a_mob_shows_as_a_hurt_flash_on_the_client() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let mut cow = spawn_server_mob(&mut pair, game::mob::COW)?;
    pair.track_world(1)?;

    let seen = pair.client_level.entities.first(game::mob::COW).unwrap();
    assert_eq!(0, seen.hurt_time);

    let _ = cow.hurt(&mut pair.server_level.world_map, 3, None);
    pair.track_world(1)?;

    assert!(seen.hurt_time > 0);

    pair.deinit();
    Ok(())
}

struct SoundLog {
    key: &'static str,
    count: usize,
}

impl Default for SoundLog {
    fn default() -> SoundLog {
        SoundLog { key: "", count: 0 }
    }
}

impl SoundLog {
    fn record(context: *mut (), sound: world::Sound, _: Vec3, _: f32, _: f32) {
        let this: &mut SoundLog = unsafe { &mut *(context as *mut SoundLog) };
        this.key = sound.key;
        this.count += 1;
    }

    fn ignore_record(_: *mut (), _: Option<&str>, _: BlockPos) {}

    fn sink(&mut self) -> world::SoundSink {
        world::SoundSink {
            context: self as *mut SoundLog as *mut (),
            play_sound: Self::record,
            play_record: Self::ignore_record,
        }
    }
}

#[test]
fn the_hurt_a_server_deals_its_player_is_felt_and_heard_on_the_client_never_predicted_there()
-> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    pair.session.report_health()?;
    let _ = pair.pump_to_client()?;

    let mut heard = SoundLog::default();
    pair.client_level.world_map.sound_sink = heard.sink();

    {
        let (map, client_player) = (&pair.client_level.world_map, &mut pair.client_player);
        client_player.hurt(map, 4);
    }
    assert_eq!(20, pair.client_player.health);
    assert_eq!(0, pair.client_player.hurt_time);
    assert_eq!(0, heard.count);

    {
        let (server_level, session) = (&mut pair.server_level, &mut pair.session);
        session
            .player
            .as_mut()
            .unwrap()
            .hurt(&server_level.world_map, 4);
    }
    pair.session.report_health()?;
    pair.track_world(1)?;

    assert_eq!(16, pair.client_player.health);
    assert_eq!(20, pair.client_player.prev_health);
    assert!(pair.client_player.hurt_time > 0);
    assert_eq!(1, heard.count);

    {
        let (server_level, session) = (&mut pair.server_level, &mut pair.session);
        session.player.as_mut().unwrap().hurt_resistance = 0;
        session
            .player
            .as_mut()
            .unwrap()
            .hurt(&server_level.world_map, 4);
    }
    pair.session.report_health()?;
    pair.track_world(1)?;

    assert_eq!(12, pair.client_player.health);
    assert_eq!(16, pair.client_player.prev_health);
    assert_eq!(4, pair.client_player.last_damage);
    assert!(pair.client_player.hurt_resistance > 0);

    pair.session.player.as_mut().unwrap().health = 18;
    pair.session.report_health()?;
    let _ = pair.pump_to_client()?;

    assert_eq!(18, pair.client_player.health);
    assert_eq!(16, pair.client_player.prev_health);

    pair.deinit();
    Ok(())
}

#[test]
fn the_hurt_and_death_a_server_reports_are_heard_on_the_client() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let mut heard = SoundLog::default();
    pair.client_level.world_map.sound_sink = heard.sink();

    let mut zombie = spawn_server_mob(&mut pair, game::mob::ZOMBIE)?;
    pair.track_world(1)?;
    assert_eq!(0, heard.count);

    let _ = zombie.hurt(&mut pair.server_level.world_map, 3, None);
    pair.track_world(1)?;
    assert_eq!(1, heard.count);
    assert_eq!(zombie.hurt_sound.unwrap().key, heard.key);

    zombie.hurt_resistance = 0;
    let zombie_health = zombie.max_health;
    let _ = zombie.hurt(&mut pair.server_level.world_map, zombie_health, None);
    pair.track_world(1)?;
    assert_eq!(zombie.death_sound.unwrap().key, heard.key);

    pair.deinit();
    Ok(())
}

#[test]
fn an_item_a_player_scoops_up_is_taken_off_every_other_screen() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let player = pair.session.player.clone().unwrap();
    let at = player.base.position;
    pair.server_level.entities.items.push(game::ItemEntity {
        base: game::Entity::init(at, game::ItemEntity::WIDTH, game::ItemEntity::HEIGHT),
        stack: world::Stack {
            id: world::Id::Block(world::Block::STONE),
            count: 1,
            meta: 0,
        },
        pickup_delay: 0,
    });
    pair.server_level.entities.stamp_ids();
    pair.track_world(1)?;
    assert_eq!(1, pair.client_level.entities.items.len());

    pair.server_level
        .entities
        .tick_items(&mut pair.server_level.world_map, &pair.server_level.roster);
    assert_eq!(1, pair.server_level.entities.collected.len());

    let taken = pair.server_level.entities.collected[0].clone();
    pair.session.send_collect(taken.item, taken.by)?;
    let _ = pair.pump_to_client()?;

    assert_eq!(0, pair.client_level.entities.items.len());
    assert_eq!(1, pair.client_level.entities.pickups.len());

    pair.deinit();
    Ok(())
}

#[test]
fn what_a_player_is_holding_and_wearing_shows_on_the_others_screen() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    let watched = trio.a.connection.peers[0].player.clone();

    let selected = trio.b.player.inventory.selected as usize;
    trio.b.player.inventory.slots[selected] = Some(world::Stack {
        id: world::Id::Item(world::Item::SWORD_DIAMOND),
        count: 1,
        meta: 0,
    });
    trio.b.player.inventory.armor[0] = Some(world::Stack {
        id: world::Id::Item(world::Item::HELMET_IRON),
        count: 1,
        meta: 0,
    });
    trio.b.session.player.as_mut().unwrap().inventory = trio.b.player.inventory.clone();
    trio.settle(2)?;

    assert!(watched.inventory.selected_stack().is_some());
    assert!(
        watched
            .inventory
            .selected_stack()
            .unwrap()
            .id
            .eql(world::Id::Item(world::Item::SWORD_DIAMOND))
    );
    assert!(watched.inventory.armor[0].is_some());
    assert!(
        watched.inventory.armor[0]
            .unwrap()
            .id
            .eql(world::Id::Item(world::Item::HELMET_IRON))
    );

    trio.deinit();
    Ok(())
}

#[test]
fn a_punch_aimed_at_a_mob_is_carried_out_by_the_server_not_the_puncher() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let _ = pair.stand_on_ground();
    let cow = spawn_server_mob(&mut pair, game::mob::COW)?;
    let before = cow.health;

    pair.connection.report_use(cow.base.id, true)?;
    pair.pump_to_server()?;

    assert!(cow.health < before);

    pair.deinit();
    Ok(())
}

#[test]
fn sneaking_and_swapping_the_held_slot_reach_the_server() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    pair.connection.report_sneak(true)?;
    pair.connection.report_held_slot(4)?;
    pair.pump_to_server()?;

    assert!(pair.session.player.as_ref().unwrap().base.sneaking);
    assert_eq!(4, pair.session.player.as_ref().unwrap().inventory.selected);

    pair.deinit();
    Ok(())
}

#[test]
fn a_dead_player_who_asks_to_respawn_is_put_back_on_their_feet() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    pair.session.player.as_mut().unwrap().health = 0;
    pair.connection.report_respawn()?;
    pair.pump_to_server()?;
    let _ = pair.pump_to_client()?;

    assert_eq!(20, pair.session.player.as_ref().unwrap().health);
    assert_eq!(20, pair.client_player.health);

    pair.deinit();
    Ok(())
}

#[test]
fn what_the_server_puts_in_a_players_inventory_turns_up_on_their_screen() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let mut held = pair.session.player.clone().unwrap();
    held.inventory.slots[0] = Some(world::Stack {
        id: world::Id::Item(world::Item::DIAMOND),
        count: 4,
        meta: 0,
    });
    held.inventory.slots[20] = Some(world::Stack {
        id: world::Id::Block(world::Block::STONE),
        count: 64,
        meta: 0,
    });
    held.inventory.armor[2] = Some(world::Stack {
        id: world::Id::Item(world::Item::LEGGINGS_GOLD),
        count: 1,
        meta: 0,
    });

    pair.session.sync_window(&mut pair.server_level)?;
    let _ = pair.pump_to_client()?;

    assert!(
        pair.client_player.inventory.slots[0]
            .unwrap()
            .id
            .eql(world::Id::Item(world::Item::DIAMOND))
    );
    assert_eq!(4, pair.client_player.inventory.slots[0].unwrap().count);
    assert!(
        pair.client_player.inventory.slots[20]
            .unwrap()
            .id
            .eql(world::Id::Block(world::Block::STONE))
    );
    assert!(
        pair.client_player.inventory.armor[2]
            .unwrap()
            .id
            .eql(world::Id::Item(world::Item::LEGGINGS_GOLD))
    );

    pair.deinit();
    Ok(())
}

#[test]
fn a_slot_the_client_clicks_is_moved_by_the_server_and_acknowledged() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    pair.session.player.as_mut().unwrap().inventory.slots[0] = Some(world::Stack {
        id: world::Id::Block(world::Block::PLANKS),
        count: 8,
        meta: 0,
    });
    pair.session.send_window_contents(&mut pair.server_level)?;
    let _ = pair.pump_to_client()?;

    pair.connection.report_window_click(
        36,
        false,
        false,
        Some(packet::Stack {
            id: backing_int(world::Block::PLANKS.raw()) as i16,
            count: 8,
            damage: 0,
        }),
    )?;
    pair.pump_to_server()?;

    assert!(pair.session.player.as_ref().unwrap().inventory.slots[0].is_none());
    assert_eq!(8, pair.session.carried.unwrap().count);

    let _ = pair.pump_to_client()?;
    assert!(pair.connection.carried.is_some());
    assert_eq!(8, pair.connection.carried.unwrap().count);
    assert!(pair.client_player.inventory.slots[0].is_none());

    pair.deinit();
    Ok(())
}

#[test]
fn a_click_the_server_disagrees_with_is_answered_with_the_whole_window_back() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    pair.session.player.as_mut().unwrap().inventory.slots[0] = Some(world::Stack {
        id: world::Id::Block(world::Block::PLANKS),
        count: 8,
        meta: 0,
    });
    pair.session.send_window_contents(&mut pair.server_level)?;
    let _ = pair.pump_to_client()?;

    pair.connection.report_window_click(
        36,
        false,
        false,
        Some(packet::Stack {
            id: backing_int(world::Block::STONE.raw()) as i16,
            count: 1,
            damage: 0,
        }),
    )?;
    pair.pump_to_server()?;

    let mut replies: Vec<packet::Packet> = Vec::new();
    drain_to_client(&mut pair, &mut replies)?;

    let mut accepted: Option<bool> = None;
    let mut resent = false;
    for message in &replies {
        match message {
            packet::Packet::Transaction { accepted: body, .. } => accepted = Some(*body),
            packet::Packet::WindowItems { .. } => resent = true,
            _ => {}
        }
    }
    assert_eq!(Some(false), accepted);
    assert!(resent);

    free_all_packets(&mut replies);

    pair.deinit();
    Ok(())
}

#[test]
fn closing_the_window_spills_what_the_player_was_carrying_back_into_the_world() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    pair.session.carried = Some(world::Stack {
        id: world::Id::Item(world::Item::DIAMOND),
        count: 2,
        meta: 0,
    });
    pair.session.crafting[0] = Some(world::Stack {
        id: world::Id::Block(world::Block::PLANKS),
        count: 1,
        meta: 0,
    });

    let before = pair.server_level.entities.items.len();
    pair.connection.report_close_window()?;
    pair.pump_to_server()?;

    assert!(pair.session.carried.is_none());
    assert!(pair.session.crafting[0].is_none());
    assert_eq!(before + 2, pair.server_level.entities.items.len());

    pair.deinit();
    Ok(())
}

fn free_all_packets(list: &mut Vec<packet::Packet>) {
    // Zig frees each packet's heap payload here; Rust's `Packet` owns its
    // payload and drops it, so only the list itself has to be emptied.
    list.clear();
}

fn drain_to_client(pair: &mut Pair, out: &mut Vec<packet::Packet>) -> Result<()> {
    let bytes = pair.session.take_outbox();

    let mut reader = packet::Reader::new(&bytes);
    while reader.remaining() > 0 {
        let id = packet::read_id(&mut reader)?;
        out.push(packet::read_body(&mut reader, id)?);
    }
    Ok(())
}

#[test]
fn a_lever_the_client_right_clicks_is_thrown_by_the_server() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let ground = pair.stand_on_ground();
    let (x, y, z) = (ground[0], ground[1], ground[2]);
    pair.server_level
        .world_map
        .set_block_and_metadata_with_notify(BlockPos::new(x, y + 1, z), world::Block::LEVER, 5);
    pair.settle(2)?;

    let before = pair
        .server_level
        .world_map
        .get_block_metadata(BlockPos::new(x, y + 1, z));
    pair.connection
        .report_place(BlockPos::new(x, y + 1, z), 1, None)?;
    pair.settle(2)?;

    let after = pair
        .server_level
        .world_map
        .get_block_metadata(BlockPos::new(x, y + 1, z));
    assert!(before != after);
    assert_eq!(
        after,
        pair.client_level
            .world_map
            .get_block_metadata(BlockPos::new(x, y + 1, z))
    );

    pair.deinit();
    Ok(())
}

#[test]
fn the_block_a_client_asks_for_is_only_placed_if_the_server_agrees_it_is_held() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let ground = pair.stand_on_ground();
    let (x, y, z) = (ground[0], ground[1], ground[2]);
    pair.server_level
        .world_map
        .set_block_with_notify(BlockPos::new(x, y + 1, z), world::Block::AIR);
    pair.settle(2)?;

    pair.connection.report_place(
        BlockPos::new(x, y, z),
        1,
        Some(packet::Stack {
            id: backing_int(world::Block::BLOCK_DIAMOND.raw()) as i16,
            count: 64,
            damage: 0,
        }),
    )?;
    pair.settle(2)?;

    assert_eq!(
        world::Block::AIR,
        pair.server_level
            .world_map
            .get_block(BlockPos::new(x, y + 1, z))
    );

    pair.deinit();
    Ok(())
}

#[test]
fn one_player_punching_another_takes_health_off_on_the_server() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    let puncher = trio.a.session.player.clone().unwrap();
    let mut struck = trio.b.session.player.clone().unwrap();
    struck.base.position = puncher.base.position;

    let before = struck.health;
    trio.a.connection.report_use(struck.base.id, true)?;
    trio.settle(2)?;

    assert!(struck.health < before);

    trio.deinit();
    Ok(())
}

#[test]
fn a_wolf_tamed_to_one_player_sets_on_whoever_punches_them() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    let puncher = trio.a.session.player.clone().unwrap();
    let mut struck = trio.b.session.player.clone().unwrap();
    struck.base.position = puncher.base.position;

    trio.level
        .entities
        .spawn_wolf(struck.base.position, &mut trio.level.world_map.rand)?;
    let mut dog = trio.level.entities.first(game::mob::WOLF).unwrap();
    dog.tamed = true;
    dog.owner_id = struck.base.id;
    dog.sitting = true;

    trio.a.connection.report_use(struck.base.id, true)?;
    trio.settle(2)?;

    assert!(!dog.sitting);
    assert_eq!(puncher.base.id, dog.target.unwrap().player());

    trio.deinit();
    Ok(())
}

#[test]
fn with_pvp_off_the_blow_lands_no_damage_but_is_still_tallied() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;
    trio.level.world_map.pvp = false;

    let puncher = trio.a.session.player.clone().unwrap();
    let mut struck = trio.b.session.player.clone().unwrap();
    struck.base.position = puncher.base.position;

    let before = struck.health;
    trio.a.connection.report_use(struck.base.id, true)?;
    trio.settle(2)?;

    assert_eq!(before, struck.health);

    let awards = trio.a.connection.take_awards();
    let mut dealt: i32 = 0;
    for given in &awards {
        if let game::stats::Key::General(which) = given.stat {
            if which == game::stats::General::DamageDealt {
                dealt += given.amount;
            }
        }
    }
    assert!(dealt > 0);

    trio.deinit();
    Ok(())
}

#[test]
fn a_wall_between_two_players_stops_the_blow() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    let _ = trio.level.world_map.create_chunk(0, 0)?;

    let mut puncher = trio.a.session.player.clone().unwrap();
    let mut struck = trio.b.session.player.clone().unwrap();
    let stand = Vec3::new(8.5, 120.0, 8.5);
    let across = Vec3::new(11.5, 120.0, 8.5);

    puncher.base.position = stand;
    struck.base.position = across;
    trio.level.world_map.set_block_and_metadata_with_notify(
        BlockPos::new(10, 121, 8),
        world::Block::STONE,
        0,
    );

    let before = struck.health;
    trio.a.connection.report_use(struck.base.id, true)?;
    trio.settle(2)?;
    assert_eq!(before, struck.health);

    puncher.base.position = stand;
    struck.base.position = across;
    trio.level.world_map.set_block_and_metadata_with_notify(
        BlockPos::new(10, 121, 8),
        world::Block::AIR,
        0,
    );

    trio.a.connection.report_use(struck.base.id, true)?;
    trio.settle(2)?;
    assert!(struck.health < before);

    trio.deinit();
    Ok(())
}

#[test]
fn a_player_in_the_crosshair_is_a_target_the_client_can_name() -> Result<()> {
    let mut trio = Trio::init()?;
    trio.start()?;
    trio.settle(4)?;

    assert_eq!(1, trio.a.connection.peers.len());
    let mut peer_player = trio.a.connection.peers[0].player.clone();

    let eye = trio.a.player.eye_position();
    let look = trio.a.player.look_vector();
    let range = 2.0;
    peer_player.base.position = Vec3::new(
        eye.x + look[0] as f64 * range,
        eye.y + look[1] as f64 * range - game::Player::HEIGHT / 2.0,
        eye.z + look[2] as f64 * range,
    );

    let roster = [peer_player];
    let target = trio
        .a
        .level
        .entities
        .pick(eye, look, game::entities::ENTITY_REACH, &roster);

    assert_eq!(
        Some(game::Target::Player(
            trio.b.session.player.as_ref().unwrap().base.id
        )),
        target
    );

    trio.deinit();
    Ok(())
}

#[test]
fn a_sign_one_player_writes_is_readable_by_the_other() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let ground = pair.stand_on_ground();
    let (x, y, z) = (ground[0], ground[1], ground[2]);
    pair.server_level
        .world_map
        .set_block_and_metadata_with_notify(BlockPos::new(x, y + 1, z), world::Block::SIGN_POST, 0);
    pair.settle(2)?;

    let mut post = world::sign::Sign::default();
    post.set_line(0, b"hello");
    post.set_line(2, b"rosebed");
    pair.connection
        .report_sign(BlockPos::new(x, y + 1, z), &post)?;
    pair.pump_to_server()?;

    let stored = pair
        .server_level
        .world_map
        .sign_at(BlockPos::new(x, y + 1, z))
        .unwrap()
        .clone();
    assert_eq!(b"hello".as_slice(), stored.line(0));
    assert_eq!(b"rosebed".as_slice(), stored.line(2));
    assert!(pair.session.take_sign().is_some());

    pair.session
        .send_sign(BlockPos::new(x, y + 1, z), &stored)?;
    let _ = pair.pump_to_client()?;

    let mirrored = pair
        .client_level
        .world_map
        .sign_at(BlockPos::new(x, y + 1, z))
        .unwrap()
        .clone();
    assert_eq!(b"hello".as_slice(), mirrored.line(0));
    assert_eq!(b"rosebed".as_slice(), mirrored.line(2));

    pair.deinit();
    Ok(())
}

#[test]
fn a_chest_the_client_opens_is_filled_in_from_the_servers_copy() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let ground = pair.stand_on_ground();
    let (x, y, z) = (ground[0], ground[1], ground[2]);
    pair.server_level
        .world_map
        .set_block_with_notify(BlockPos::new(x, y + 1, z), world::Block::CHEST);
    pair.settle(2)?;

    pair.server_level
        .world_map
        .add_chest(BlockPos::new(x, y + 1, z))
        .unwrap()
        .items[3] = Some(world::Stack {
        id: world::Id::Item(world::Item::DIAMOND),
        count: 5,
        meta: 0,
    });

    pair.connection
        .report_place(BlockPos::new(x, y + 1, z), 1, None)?;
    pair.settle(2)?;

    assert!(pair.connection.opened.is_some());
    assert_eq!(packet::Window::CHEST, pair.connection.opened.unwrap().kind);
    assert_eq!(
        world::chest::SLOT_COUNT,
        pair.connection.opened.unwrap().store
    );

    let mirrored = pair
        .client_level
        .world_map
        .chest_at(BlockPos::new(x, y + 1, z))
        .unwrap()
        .clone();
    assert!(
        mirrored.items[3]
            .unwrap()
            .id
            .eql(world::Id::Item(world::Item::DIAMOND))
    );
    assert_eq!(5, mirrored.items[3].unwrap().count);

    pair.deinit();
    Ok(())
}

#[test]
fn taking_from_an_open_chest_moves_the_stack_on_the_server() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let ground = pair.stand_on_ground();
    let (x, y, z) = (ground[0], ground[1], ground[2]);
    pair.server_level
        .world_map
        .set_block_with_notify(BlockPos::new(x, y + 1, z), world::Block::CHEST);
    pair.settle(2)?;

    pair.server_level
        .world_map
        .add_chest(BlockPos::new(x, y + 1, z))
        .unwrap()
        .items[0] = Some(world::Stack {
        id: world::Id::Block(world::Block::STONE),
        count: 12,
        meta: 0,
    });

    pair.connection
        .report_place(BlockPos::new(x, y + 1, z), 1, None)?;
    pair.settle(2)?;

    pair.connection.report_window_click(0, false, true, None)?;
    pair.pump_to_server()?;

    assert!(
        pair.server_level
            .world_map
            .chest_at(BlockPos::new(x, y + 1, z))
            .unwrap()
            .items[0]
            .is_none()
    );
    let mut carried_total: u16 = 0;
    for slot in &pair.session.player.as_ref().unwrap().inventory.slots {
        let stack = match slot {
            Some(stack) => stack,
            None => continue,
        };
        if stack.id.eql(world::Id::Block(world::Block::STONE)) {
            carried_total += stack.count as u16;
        }
    }
    assert_eq!(12, carried_total);

    pair.deinit();
    Ok(())
}

#[test]
fn a_furnace_window_carries_its_burn_and_cook_progress_across() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let ground = pair.stand_on_ground();
    let (x, y, z) = (ground[0], ground[1], ground[2]);
    pair.server_level
        .world_map
        .set_block_with_notify(BlockPos::new(x, y + 1, z), world::Block::FURNACE);
    pair.settle(2)?;

    pair.connection
        .report_place(BlockPos::new(x, y + 1, z), 1, None)?;
    pair.settle(2)?;

    assert_eq!(
        packet::Window::FURNACE,
        pair.connection.opened.unwrap().kind
    );

    {
        let fire = pair
            .server_level
            .world_map
            .furnace_at(BlockPos::new(x, y + 1, z))
            .unwrap();
        fire.input = Some(world::Stack {
            id: world::Id::Block(world::Block::ORE_IRON),
            count: 1,
            meta: 0,
        });
        fire.cook_time = 77;
        fire.burn_time = 300;
        fire.item_burn_time = 1600;
    }

    pair.session.sync_window(&mut pair.server_level)?;
    let _ = pair.pump_to_client()?;

    let seen = pair
        .client_level
        .world_map
        .furnace_at(BlockPos::new(x, y + 1, z))
        .unwrap()
        .clone();
    assert!(
        seen.input
            .unwrap()
            .id
            .eql(world::Id::Block(world::Block::ORE_IRON))
    );
    assert_eq!(77, seen.cook_time);
    assert_eq!(300, seen.burn_time);
    assert_eq!(1600, seen.item_burn_time);

    pair.deinit();
    Ok(())
}

#[test]
fn a_workbench_window_crafts_on_the_server_and_hands_back_the_result() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let ground = pair.stand_on_ground();
    let (x, y, z) = (ground[0], ground[1], ground[2]);
    pair.server_level
        .world_map
        .set_block_with_notify(BlockPos::new(x, y + 1, z), world::Block::WORKBENCH);
    pair.settle(2)?;

    pair.connection
        .report_place(BlockPos::new(x, y + 1, z), 1, None)?;
    pair.settle(2)?;
    assert_eq!(
        packet::Window::WORKBENCH,
        pair.connection.opened.unwrap().kind
    );

    for slot in 0..3 {
        pair.session.workbench[slot] = Some(world::Stack {
            id: world::Id::Block(world::Block::PLANKS),
            count: 1,
            meta: 0,
        });
    }
    pair.session.workbench[4] = Some(world::Stack {
        id: world::Id::Item(world::Item::STICK),
        count: 1,
        meta: 0,
    });
    pair.session.workbench[7] = Some(world::Stack {
        id: world::Id::Item(world::Item::STICK),
        count: 1,
        meta: 0,
    });

    pair.connection.report_window_click(0, false, false, None)?;
    pair.pump_to_server()?;

    assert!(pair.session.carried.is_some());
    assert!(
        pair.session
            .carried
            .unwrap()
            .id
            .eql(world::Id::Item(world::Item::PICKAXE_WOOD))
    );
    assert!(pair.session.workbench[0].is_none());

    pair.deinit();
    Ok(())
}

#[test]
fn closing_a_workbench_spills_its_grid_back_into_the_world() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let ground = pair.stand_on_ground();
    let (x, y, z) = (ground[0], ground[1], ground[2]);
    pair.server_level
        .world_map
        .set_block_with_notify(BlockPos::new(x, y + 1, z), world::Block::WORKBENCH);
    pair.settle(2)?;
    pair.connection
        .report_place(BlockPos::new(x, y + 1, z), 1, None)?;
    pair.settle(2)?;

    pair.session.workbench[4] = Some(world::Stack {
        id: world::Id::Block(world::Block::PLANKS),
        count: 3,
        meta: 0,
    });
    let before = pair.server_level.entities.items.len();

    pair.connection.report_close_window()?;
    pair.pump_to_server()?;

    assert!(pair.session.workbench[4].is_none());
    assert_eq!(before + 1, pair.server_level.entities.items.len());
    assert_eq!(session::Open::Player, pair.session.open);
    assert!(pair.connection.opened.is_none());

    pair.deinit();
    Ok(())
}

#[test]
fn shearing_a_sheep_is_done_by_the_server_when_a_client_asks() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let _ = pair.stand_on_ground();
    let mut sheep = spawn_server_mob(&mut pair, game::mob::SHEEP)?;
    sheep.base.position = pair.session.player.as_ref().unwrap().base.position;

    let mut holder = pair.session.player.clone().unwrap();
    let selected = holder.inventory.selected as usize;
    holder.inventory.slots[selected] = Some(world::Stack {
        id: world::Id::Item(world::Item::SHEARS),
        count: 1,
        meta: 0,
    });

    pair.connection.report_use(sheep.base.id, false)?;
    pair.pump_to_server()?;

    assert!(sheep.sheared);
    assert!(pair.server_level.entities.items.len() > 0);

    pair.deinit();
    Ok(())
}

#[test]
fn a_player_who_walks_through_a_portal_is_handed_over_to_the_other_world() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let mut nether = Level::init(world::Generator::init(world::Dimension::Nether, 4242)?);
    nether.attach();
    nether.spawn = pair.server_level.spawn;

    let mut player = pair.session.player.clone().unwrap();
    player.base.position = Vec3::new(64.0, 70.0, -32.0);

    pair.session.travel(
        &mut pair.server_level,
        &mut nether,
        world::Dimension::Nether,
        8.0,
        70.0,
        -4.0,
    )?;
    let _ = pair.pump_to_client()?;

    assert_eq!(world::Dimension::Nether, pair.session.dimension);
    assert_eq!(1, nether.roster.len());
    assert_eq!(0, pair.server_level.roster.len());
    assert_eq!(world::Dimension::Nether, pair.connection.dimension);

    assert_eq!(
        world::Dimension::Nether,
        pair.connection.take_dimension_change().unwrap()
    );
    assert!(pair.connection.take_dimension_change().is_none());

    let landed = nether.roster[0].base.position;
    assert!((landed.x - 8.0).abs() < 32.0);
    assert!((landed.z - -4.0).abs() < 32.0);

    nether.deinit();
    pair.deinit();
    Ok(())
}

#[test]
fn travelling_forgets_every_entity_and_chunk_the_old_world_had_sent() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(8)?;

    let _cow = spawn_server_mob(&mut pair, game::mob::COW)?;
    pair.track_world(1)?;
    assert!(pair.client_level.entities.mobs.len() > 0);
    assert!(pair.session.sent_chunks.len() > 0);

    let mut nether = Level::init(world::Generator::init(world::Dimension::Nether, 4242)?);
    nether.attach();

    pair.session.travel(
        &mut pair.server_level,
        &mut nether,
        world::Dimension::Nether,
        8.0,
        70.0,
        8.0,
    )?;
    let _ = pair.pump_to_client()?;

    assert_eq!(0, pair.session.sent_chunks.len());
    assert_eq!(0, pair.session.tracked.len());
    assert_eq!(0, pair.client_level.entities.mobs.len());

    nether.deinit();
    pair.deinit();
    Ok(())
}

#[test]
fn what_the_server_counts_for_a_player_lands_in_their_own_tally() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    pair.session.award(
        game::stats::Key::General(game::stats::General::DamageDealt),
        7,
    )?;
    pair.session.award(
        game::stats::Key::Mined(world::Id::Block(world::Block::STONE)),
        3,
    )?;
    let _ = pair.pump_to_client()?;

    let awards = pair.connection.take_awards();
    assert_eq!(2, awards.len());

    let mut dealt: i32 = 0;
    let mut mined: i32 = 0;
    for given in &awards {
        match given.stat {
            game::stats::Key::General(which) => {
                if which == game::stats::General::DamageDealt {
                    dealt += given.amount;
                }
            }
            game::stats::Key::Mined(id) => {
                if id.eql(world::Id::Block(world::Block::STONE)) {
                    mined += given.amount;
                }
            }
            _ => {}
        }
    }
    assert_eq!(7, dealt);
    assert_eq!(3, mined);

    pair.deinit();
    Ok(())
}

#[test]
fn a_tally_bigger_than_one_packet_can_carry_is_sent_in_pieces() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    pair.session.award(
        game::stats::Key::General(game::stats::General::DamageTaken),
        300,
    )?;
    let _ = pair.pump_to_client()?;

    let awards = pair.connection.take_awards();
    assert!(awards.len() > 1);

    let mut total: i32 = 0;
    for given in &awards {
        total += given.amount;
    }
    assert_eq!(300, total);

    pair.deinit();
    Ok(())
}

#[test]
fn digging_a_block_the_server_counts_as_mined_shows_in_the_tally() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let ground = pair.stand_on_ground();
    let (x, y, z) = (ground[0], ground[1], ground[2]);
    let broken = pair
        .server_level
        .world_map
        .get_block(BlockPos::new(x, y, z));

    pair.connection.report_dig(BlockPos::new(x, y, z), 1)?;
    pair.settle(2)?;

    let awards = pair.connection.take_awards();

    let mut seen = false;
    for given in &awards {
        if let game::stats::Key::Mined(id) = given.stat {
            if id.eql(world::Id::Block(broken)) {
                seen = true;
            }
        }
    }
    assert!(seen);

    pair.deinit();
    Ok(())
}

fn stand_note_block(pair: &mut Pair) -> Result<[i32; 3]> {
    let ground = pair.stand_on_ground();
    let (x, y, z) = (ground[0], ground[1], ground[2]);
    pair.server_level
        .world_map
        .set_block_with_notify(BlockPos::new(x, y + 1, z), world::Block::NOTE_BLOCK);
    pair.server_level
        .world_map
        .set_block_with_notify(BlockPos::new(x, y + 2, z), world::Block::AIR);
    pair.settle(2)?;
    Ok([x, y + 1, z])
}

#[test]
fn right_clicking_a_note_block_tunes_it_up_and_sounds_it_for_everyone() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let at = stand_note_block(&mut pair)?;

    pair.connection
        .report_place(BlockPos::new(at[0], at[1], at[2]), 1, None)?;
    pair.pump_to_server()?;

    assert_eq!(
        1,
        pair.server_level
            .world_map
            .note_at(BlockPos::new(at[0], at[1], at[2]))
            .unwrap()
            .note
    );

    let mut heard: Vec<packet::Packet> = Vec::new();
    drain_to_client(&mut pair, &mut heard)?;

    let mut played: Option<packet::Id> = None;
    let mut pitch: u8 = 0;
    for message in &heard {
        let (at_x, at_y, body_pitch) = match message {
            packet::Packet::PlayNoteBlock {
                x,
                y,
                z: _,
                instrument: _,
                pitch,
            } => (*x, *y, *pitch),
            _ => continue,
        };
        played = Some(message.id());
        pitch = body_pitch;
        assert_eq!(at[0], at_x);
        assert_eq!(at[1] as i16, at_y);
    }
    assert_eq!(Some(packet::Id::PlayNoteBlock), played);
    assert_eq!(1, pitch);

    pair.deinit();
    Ok(())
}

#[test]
fn the_block_below_the_note_block_picks_the_instrument_sent_down_the_wire() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let at = stand_note_block(&mut pair)?;
    pair.server_level
        .world_map
        .set_block_with_notify(BlockPos::new(at[0], at[1] - 1, at[2]), world::Block::GLASS);
    pair.settle(2)?;

    pair.connection
        .report_place(BlockPos::new(at[0], at[1], at[2]), 1, None)?;
    pair.pump_to_server()?;

    let mut heard: Vec<packet::Packet> = Vec::new();
    drain_to_client(&mut pair, &mut heard)?;

    let mut instrument: Option<u8> = None;
    for message in &heard {
        if let packet::Packet::PlayNoteBlock {
            instrument: body, ..
        } = message
        {
            instrument = Some(*body);
        }
    }
    assert_eq!(
        world::note::instrument_raw(world::note::Instrument::Click),
        instrument.unwrap()
    );

    pair.deinit();
    Ok(())
}

#[test]
fn a_finished_dig_leaves_the_break_for_the_server_to_pass_on_to_everyone_else() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let ground = pair.stand_on_ground();
    let at = BlockPos::new(ground[0], ground[1] + 1, ground[2]);
    pair.server_level
        .world_map
        .set_block_and_metadata_with_notify(at, world::Block::WOOL, 5);
    pair.settle(2)?;

    assert!(pair.session.take_break().is_none());

    pair.connection.report_dig(at, 1)?;
    pair.pump_to_server()?;

    let broke = pair.session.take_break().unwrap();
    assert_eq!(at.x, broke.pos.x);
    assert_eq!(at.y, broke.pos.y);
    assert_eq!(at.z, broke.pos.z);
    assert_eq!(backing_int(world::Block::WOOL.raw()) | 5 << 8, broke.data);

    assert!(pair.session.take_break().is_none());

    pair.deinit();
    Ok(())
}

#[test]
fn a_record_the_server_starts_reaches_the_client_as_an_aux_sound_effect() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let mut heard = ClientAuxSfx::default();
    pair.client_level.world_map.aux_sfx_sink = world::AuxSfxSink {
        context: &mut heard as *mut ClientAuxSfx as *mut (),
        play: record_client_aux_sfx,
    };

    pair.session.send(packet::Packet::DoorChange {
        effect: world::AuxSfx::RecordPlay as i32,
        x: 8,
        y: 70,
        z: 8,
        data: backing_int(world::Item::RECORD_CAT.raw()),
    })?;
    let _ = pair.pump_to_client()?;

    assert_eq!(Some(world::AuxSfx::RecordPlay), heard.last);
    assert_eq!(backing_int(world::Item::RECORD_CAT.raw()), heard.data);

    pair.deinit();
    Ok(())
}

#[derive(Default)]
struct ClientAuxSfx {
    last: Option<world::AuxSfx>,
    data: i32,
}

fn record_client_aux_sfx(context: *mut (), effect: world::AuxSfx, _: BlockPos, data: i32) {
    let this: &mut ClientAuxSfx = unsafe { &mut *(context as *mut ClientAuxSfx) };
    this.last = Some(effect);
    this.data = data;
}

#[test]
fn punching_a_note_block_plays_it_without_breaking_it() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let at = stand_note_block(&mut pair)?;

    pair.connection
        .report_dig_start(BlockPos::new(at[0], at[1], at[2]), 1)?;
    pair.pump_to_server()?;

    assert_eq!(
        world::Block::NOTE_BLOCK,
        pair.server_level
            .world_map
            .get_block(BlockPos::new(at[0], at[1], at[2]))
    );

    let mut heard: Vec<packet::Packet> = Vec::new();
    drain_to_client(&mut pair, &mut heard)?;

    let mut played = false;
    for message in &heard {
        if matches!(message, packet::Packet::PlayNoteBlock { .. }) {
            played = true;
        }
    }
    assert!(played);

    pair.deinit();
    Ok(())
}

#[test]
fn a_note_the_server_sounds_turns_into_a_note_particle_on_the_client() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let mut spawned: usize = 0;
    pair.client_level.world_map.note_sink = world::NoteSink {
        context: &mut spawned as *mut usize as *mut (),
        play_note: count_client_note,
    };

    pair.session
        .send_note(BlockPos::new(8, 70, 8), world::note::Instrument::Snare, 12)?;
    let _ = pair.pump_to_client()?;

    assert_eq!(1, spawned);

    pair.deinit();
    Ok(())
}

fn count_client_note(context: *mut (), _: BlockPos, _: world::note::Instrument, _: u8) {
    let spawned: &mut usize = unsafe { &mut *(context as *mut usize) };
    *spawned += 1;
}

#[test]
fn breaking_a_note_block_forgets_how_it_was_tuned() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let at = stand_note_block(&mut pair)?;
    pair.connection
        .report_place(BlockPos::new(at[0], at[1], at[2]), 1, None)?;
    pair.pump_to_server()?;
    assert!(
        pair.server_level
            .world_map
            .note_at(BlockPos::new(at[0], at[1], at[2]))
            .is_some()
    );

    pair.connection
        .report_dig(BlockPos::new(at[0], at[1], at[2]), 1)?;
    pair.settle(2)?;

    assert_eq!(
        world::Block::AIR,
        pair.server_level
            .world_map
            .get_block(BlockPos::new(at[0], at[1], at[2]))
    );
    assert!(
        pair.server_level
            .world_map
            .note_at(BlockPos::new(at[0], at[1], at[2]))
            .is_none()
    );

    pair.deinit();
    Ok(())
}

#[test]
fn the_server_tells_the_client_when_it_starts_and_stops_raining() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    pair.server_level.world_map.weather.raining = true;
    pair.session.send_rain_state(true)?;
    let _ = pair.pump_to_client()?;
    assert!(pair.client_level.world_map.weather.raining);

    pair.session.send_rain_state(true)?;
    let quiet = pair.session.take_outbox();
    assert_eq!(0, quiet.len());

    pair.session.send_rain_state(false)?;
    let _ = pair.pump_to_client()?;
    assert!(!pair.client_level.world_map.weather.raining);

    pair.deinit();
    Ok(())
}

#[test]
fn a_lightning_bolt_the_server_strikes_is_drawn_on_the_client() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let at = pair.session.player.as_ref().unwrap().base.position;
    pair.session.send_lightning(4242, at)?;
    let _ = pair.pump_to_client()?;

    assert_eq!(1, pair.client_level.entities.bolts.len());
    let bolt = pair.client_level.entities.bolts[0].clone();
    assert_eq!(4242, bolt.base.id);
    expect_approx_eq_abs(at.x, bolt.base.position.x, 1.0 / 32.0);
    assert!(bolt.is_visible());

    pair.deinit();
    Ok(())
}

#[test]
fn a_bolt_too_far_away_is_never_sent() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let at = pair.session.player.as_ref().unwrap().base.position;
    pair.session
        .send_lightning(1, Vec3::new(at.x + 5000.0, at.y, at.z))?;

    let quiet = pair.session.take_outbox();
    assert_eq!(0, quiet.len());

    pair.deinit();
    Ok(())
}

#[test]
fn a_bolt_on_the_client_flashes_and_fades_without_setting_fires() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    let ground = pair.stand_on_ground();
    let at = Vec3::new(ground[0] as f64, (ground[1] + 1) as f64, ground[2] as f64);

    pair.session.send_lightning(7, at)?;
    let _ = pair.pump_to_client()?;

    for _ in 0..200 {
        if pair.client_level.entities.bolts.len() == 0 {
            break;
        }
        pair.connection.tick_bodies(&mut pair.client_level)?;
    }

    assert_eq!(0, pair.client_level.entities.bolts.len());
    assert!(
        pair.client_level
            .world_map
            .get_block(BlockPos::new(ground[0], ground[1] + 1, ground[2]))
            != world::Block::FIRE
    );

    pair.deinit();
    Ok(())
}

#[test]
fn rain_eases_in_on_the_client_once_the_server_says_it_started() -> Result<()> {
    let mut pair = Pair::init()?;
    pair.start()?;
    pair.settle(6)?;

    assert_eq!(0.0, pair.client_level.world_map.weather.rain_strength(1.0));

    pair.session.send_rain_state(true)?;
    let _ = pair.pump_to_client()?;

    for _ in 0..100 {
        pair.connection.tick_bodies(&mut pair.client_level)?;
    }
    expect_approx_eq_abs(
        1.0_f32,
        pair.client_level.world_map.weather.rain_strength(1.0),
        1.0e-3,
    );
    assert!(pair.client_level.world_map.weather.is_raining());

    pair.deinit();
    Ok(())
}
