//! Port of `src/game/interact.zig`.

use rosebed_core::math::Vec3;
use rosebed_core::world::JavaRandom;
use rosebed_core::world::block_pos::BlockPos;

use crate::shim::assets;
use crate::shim::entities::{Entities, Target};
use crate::shim::entity::{Entity, EntityId, NO_ID};
use crate::shim::inventory::ItemStack;
use crate::shim::level::Level;
use crate::shim::mobs::{Animal, Painting, Pig, Sheep, ThrownKind, Use, Wolf};
use crate::shim::player::Player;
use crate::shim::raycast;
use crate::shim::stats::Stats;
use crate::shim::world::{self, Block, Dimension, Fill, Id, Item, MinecartKind, Side};

pub const REACH_DISTANCE: f64 = 4.5;
pub const BOAT_REACH: f64 = 5.0;
pub const BUCKET_REACH: f64 = 5.0;

/// PORT-STUB: the Zig `gpa`/`frame` allocators are dropped (Rust collections
/// own their memory), and the three pointers become references.
pub struct Context<'a> {
    pub level: &'a mut Level,
    pub player: &'a mut Player,
    pub stats: &'a mut Stats,
    pub dimension: Dimension,
}

impl Context<'_> {
    pub fn apply_block_changes(&mut self) {
        self.level.apply_block_changes();
    }

    pub fn picked_block(&self) -> Option<raycast::Hit> {
        raycast::cast(
            &self.level.world_map,
            self.player.eye_position(),
            self.player.look_vector(),
            REACH_DISTANCE,
        )
    }

    pub fn picked_entity(&mut self, roster: &[*mut Player]) -> Option<Target> {
        let mut reach: f64 = REACH_DISTANCE;
        if let Some(hit) = self.picked_block() {
            reach = hit.distance;
        }
        reach = reach.min(Entities::ENTITY_REACH);
        self.level.entities.pick(
            self.player.eye_position(),
            self.player.look_vector(),
            reach,
            roster,
        )
    }

    pub fn consume_selected_stack(&mut self) {
        let selected = self.player.inventory.selected as usize;
        let slot = &mut self.player.inventory.slots[selected];
        if let Some(stack) = slot {
            stack.count -= 1;
            if stack.count == 0 {
                *slot = None;
            }
        }
    }

    pub fn damage_held_item(&mut self, cost: u16) {
        if cost == 0 {
            return;
        }

        let selected = self.player.inventory.selected as usize;
        let slot = &mut self.player.inventory.slots[selected];
        if let Some(stack) = slot {
            let id = stack.id;
            self.stats.r#use(id);
            stack.damage(cost);
            if stack.count == 0 {
                self.stats.deplete(id);
                *slot = None;
            }
        }
    }

    pub fn wear_held_item(&mut self, destroyed: Block) {
        let stack = match self.player.inventory.selected_stack() {
            Some(stack) => stack,
            None => return,
        };
        let cost = match stack.id {
            Id::Block(_) => return,
            Id::Item(id) => id.block_destroyed_cost(destroyed),
        };
        self.damage_held_item(cost);
    }

    pub fn spawn_dropped_item(&mut self, pos: BlockPos, stack: ItemStack) {
        self.level.drop_stack_at(pos, stack);
    }

    pub fn hold_stack(&mut self, held: Item) {
        let selected = self.player.inventory.selected as usize;
        self.player.inventory.slots[selected] = Some(ItemStack {
            id: Id::Item(held),
            count: 1,
            meta: 0,
        });
    }

    pub fn dismount(&mut self) {
        let mount = self.player.riding;
        self.player.riding = NO_ID;
        if mount == NO_ID {
            return;
        }

        let base: Option<Entity> = 'blk: {
            if let Some(cart) = self.level.entities.minecart_by_id(mount) {
                cart.rider = NO_ID;
                break 'blk Some(cart.base);
            }
            if let Some(boat) = self.level.entities.boat_by_id(mount) {
                break 'blk Some(boat.base);
            }
            if let Some(entry) = self.level.entities.mob_by_id(mount) {
                break 'blk Some(entry.animal.base);
            }
            break 'blk None;
        };

        let Some(stood_on) = base else { return };
        self.player.base.position = Entity::dismount_position(stood_on);
        self.player.base.prev_position = self.player.base.position;
    }
}

pub fn eject_jukebox_record(ctx: &mut Context, pos: BlockPos) -> bool {
    if ctx.level.world_map.get_block_metadata(pos) == 0 {
        return false;
    }

    let taken = world::jukebox::take_record(&mut ctx.level.world_map, pos);
    let Some(record) = taken else { return true };
    ctx.level.entities.eject_record(
        pos,
        ItemStack {
            id: Id::Item(record),
            count: 1,
            meta: 0,
        },
        &mut ctx.level.world_map.rand,
    );
    ctx.apply_block_changes();
    true
}

pub fn light_redstone_ore(ctx: &mut Context, pos: BlockPos) {
    // Rust cannot hand out `&World` and `&mut World.rand` at once; the original
    // passes both. Clone the RNG, let the shim advance it, then write it back.
    let mut rand = ctx.level.world_map.rand.clone();
    ctx.level
        .entities
        .spawn_redstone_ore_particles(&ctx.level.world_map, pos, &mut rand);
    ctx.level.world_map.rand = rand;
    world::redstone::light_redstone_ore(&mut ctx.level.world_map, pos);
    ctx.apply_block_changes();
}

pub fn eat_cake_slice(ctx: &mut Context, pos: BlockPos) {
    if ctx.player.health >= 20 {
        return;
    }
    ctx.player.heal(3);

    let eaten = ctx.level.world_map.get_block_metadata(pos) + 1;
    if eaten as usize >= world::block::cake_slices {
        ctx.level.world_map.set_block_with_notify(pos, Block::air);
    } else {
        ctx.level
            .world_map
            .set_block_metadata_with_notify(pos, eaten);
    }
    ctx.apply_block_changes();
}

pub fn break_painting(ctx: &mut Context, id: EntityId) {
    let Some(painting) = ctx.level.entities.remove_painting(id) else {
        return;
    };
    ctx.level.entities.drop_stack_at(
        painting.position,
        ItemStack {
            id: Id::Item(Item::painting),
            count: 1,
            meta: 0,
        },
        &mut ctx.level.world_map.rand,
    );
}

pub fn hang_painting_at_target(ctx: &mut Context) -> bool {
    let Some(hit) = ctx.picked_block() else {
        return false;
    };

    let Some(direction) = Painting::direction_from_face(hit.face) else {
        return false;
    };
    // `pick_art` reads the world while also advancing the world RNG; split the
    // borrow the same way `light_redstone_ore` does.
    let mut rand = ctx.level.world_map.rand.clone();
    let hung = Painting::pick_art(
        [hit.pos.x, hit.pos.y, hit.pos.z],
        direction,
        &ctx.level.world_map,
        &ctx.level.entities.paintings,
        &mut rand,
    );
    ctx.level.world_map.rand = rand;
    let Some(hung) = hung else { return true };

    ctx.level.entities.spawn_painting(hung);
    ctx.stats.r#use(Id::Item(Item::painting));
    ctx.consume_selected_stack();
    true
}

pub fn use_held_item(ctx: &mut Context) {
    let stack = match ctx.player.inventory.selected_stack() {
        Some(stack) => stack,
        None => return,
    };
    let held: Option<Item> = match stack.id {
        Id::Item(id) => Some(id),
        Id::Block(_) => None,
    };
    let Some(item) = held else { return };
    if let Some(amount) = item.heal_amount() {
        eat_held_food(ctx, item, amount);
        return;
    }
    if let Some(kind) = Entities::thrown_kind(Some(item)) {
        return throw_held(ctx, kind);
    }
    if item != Item::bow {
        return;
    }
    if !ctx.player.inventory.consume_item(Id::Item(Item::arrow)) {
        return;
    }

    let at = ctx.player.eye_position();
    let pitch = bow_pitch(&mut ctx.level.world_map.rand);
    ctx.level
        .world_map
        .play_sound_effect(at, assets::sounds::random::bow, BOW_VOLUME, pitch);
    ctx.level
        .entities
        .shoot_arrow(ctx.player, &mut ctx.level.world_map.rand);
    ctx.stats.r#use(Id::Item(Item::bow));
}

const BOW_VOLUME: f32 = 1.0;
const THROW_VOLUME: f32 = 0.5;

fn bow_pitch(rand: &mut JavaRandom) -> f32 {
    1.0 / (rand.next_float() * 0.4 + 0.8)
}

fn throw_pitch(rand: &mut JavaRandom) -> f32 {
    0.4 / (rand.next_float() * 0.4 + 0.8)
}

pub fn throw_held(ctx: &mut Context, kind: ThrownKind) {
    ctx.consume_selected_stack();

    let at = ctx.player.eye_position();
    let pitch = throw_pitch(&mut ctx.level.world_map.rand);
    ctx.level
        .world_map
        .play_sound_effect(at, assets::sounds::random::bow, THROW_VOLUME, pitch);

    ctx.level
        .entities
        .throw_item(kind, ctx.player, &mut ctx.level.world_map.rand);
    ctx.stats.r#use(Id::Item(kind.item()));
}

pub fn eat_held_food(ctx: &mut Context, held: Item, heal_amount: u8) {
    ctx.player.heal(heal_amount as i32);
    ctx.consume_selected_stack();
    if held == Item::mushroom_stew {
        ctx.hold_stack(Item::bowl);
    }
}

/// Mirrors Zig's `@fieldParentPtr("animal", animal)`.
fn pig_from_animal(animal: &mut Animal) -> &mut Pig {
    unsafe {
        let base = animal as *mut Animal as *mut u8;
        &mut *base.sub(std::mem::offset_of!(Pig, animal)).cast::<Pig>()
    }
}

/// Mirrors Zig's `@fieldParentPtr("animal", animal)`.
fn sheep_from_animal(animal: &mut Animal) -> &mut Sheep {
    unsafe {
        let base = animal as *mut Animal as *mut u8;
        &mut *base
            .sub(std::mem::offset_of!(Sheep, animal))
            .cast::<Sheep>()
    }
}

/// Mirrors Zig's `@fieldParentPtr("animal", animal)`.
fn wolf_from_animal(animal: &mut Animal) -> &mut Wolf {
    unsafe {
        let base = animal as *mut Animal as *mut u8;
        &mut *base.sub(std::mem::offset_of!(Wolf, animal)).cast::<Wolf>()
    }
}

pub fn interact_with_pig(ctx: &mut Context, animal: &mut Animal, held: Option<Item>) -> bool {
    let id = animal.base.id;
    let pig = pig_from_animal(animal);
    if pig.saddled {
        ctx.player.riding = id;
        return true;
    }

    if (match held {
        Some(held) => held,
        None => return false,
    }) != Item::saddle
    {
        return false;
    }
    pig.saddled = true;
    ctx.stats.r#use(Id::Item(Item::saddle));
    ctx.consume_selected_stack();
    true
}

pub fn interact_with_sheep(ctx: &mut Context, animal: &mut Animal, held: Option<Item>) -> bool {
    if (match held {
        Some(held) => held,
        None => return false,
    }) != Item::shears
    {
        return false;
    }

    let sheep = sheep_from_animal(animal);
    let Some(drops) = sheep.shear(&mut ctx.level.world_map.rand) else {
        return false;
    };
    ctx.level
        .entities
        .drop_sheared_wool(sheep, drops, &mut ctx.level.world_map.rand);
    ctx.damage_held_item(1);
    true
}

pub fn interact_with_wolf(ctx: &mut Context, animal: &mut Animal, held: Option<Item>) -> bool {
    let wolf = wolf_from_animal(animal);
    let view = Entities::view_of(ctx.player);
    let Some(used) = wolf.interact_with(view, held, &mut ctx.level.world_map.rand) else {
        return false;
    };

    match used {
        Use::Tamed | Use::Refused => {
            ctx.consume_selected_stack();
            let animal = wolf.animal;
            ctx.level.entities.spawn_treat_reaction(
                animal,
                used == Use::Tamed,
                &mut ctx.level.world_map.rand,
            );
            ctx.stats.r#use(Id::Item(Item::bone));
        }
        Use::Fed => {
            ctx.consume_selected_stack();
            ctx.stats.r#use(Id::Item(held.unwrap()));
        }
        Use::Sat | Use::Stood => {}
    }
    true
}

pub fn strike_flint_at_target(ctx: &mut Context) -> bool {
    let Some(hit) = ctx.picked_block() else {
        return false;
    };

    let target = world::block_update::placement_target(&ctx.level.world_map, hit.pos, hit.face);
    if target.pos.y < 0 || target.pos.y >= rosebed_chunk::chunk::HEIGHT as i32 {
        return false;
    }

    if ctx.level.world_map.get_block(target.pos) == Block::air {
        ctx.level.world_map.play_ignite_at(target.pos);
        ctx.level
            .world_map
            .set_block_with_notify(target.pos, Block::fire);
        ctx.apply_block_changes();
    }

    ctx.damage_held_item(1);
    true
}

pub fn use_bucket(ctx: &mut Context, held: Item, fill: Fill) -> bool {
    let Some(hit) = raycast::cast_with(
        &ctx.level.world_map,
        ctx.player.eye_position(),
        ctx.player.look_vector(),
        BUCKET_REACH,
        fill == Fill::Empty,
    ) else {
        return false;
    };

    match fill {
        Fill::Empty => {
            let Some(scooped) =
                world::block_update::scoop_liquid(&mut ctx.level.world_map, hit.pos)
            else {
                return false;
            };
            ctx.hold_stack(scooped.bucket_item());
        }
        Fill::Milk => ctx.hold_stack(Item::bucket),
        Fill::Water | Fill::Lava => {
            let step = hit.face.step();
            let px = hit.pos.x + step[0];
            let py = hit.pos.y + step[1];
            let pz = hit.pos.z + step[2];
            if !world::block_update::pour_liquid(
                &mut ctx.level.world_map,
                BlockPos::new(px, py, pz),
                fill,
            ) {
                return false;
            }
            ctx.hold_stack(Item::bucket);
        }
    }

    ctx.stats.r#use(Id::Item(held));
    ctx.apply_block_changes();
    true
}

pub fn till_with_hoe(ctx: &mut Context, held: Item) -> bool {
    let Some(hit) = ctx.picked_block() else {
        return false;
    };
    if !world::farming::till(&mut ctx.level.world_map, hit.pos, hit.face) {
        return false;
    }

    ctx.stats.r#use(Id::Item(held));
    ctx.damage_held_item(1);
    ctx.apply_block_changes();
    true
}

pub fn apply_bone_meal(ctx: &mut Context) -> bool {
    let Some(hit) = ctx.picked_block() else {
        return false;
    };
    if !world::farming::apply_bone_meal(&mut ctx.level.world_map, hit.pos) {
        return false;
    }

    ctx.stats.r#use(Id::Item(Item::dye));
    ctx.consume_selected_stack();
    ctx.apply_block_changes();
    true
}

pub fn plant_seeds_at_target(ctx: &mut Context) -> bool {
    let Some(hit) = ctx.picked_block() else {
        return false;
    };
    if !world::farming::plant(&mut ctx.level.world_map, hit.pos, hit.face) {
        return false;
    }

    ctx.stats.r#use(Id::Item(Item::seeds));
    ctx.consume_selected_stack();
    ctx.apply_block_changes();
    true
}

pub fn place_door_at_target(ctx: &mut Context, held: Item) -> bool {
    let placed: Block = if held == Item::door_wood {
        Block::door_wood
    } else if held == Item::door_iron {
        Block::door_iron
    } else {
        return false;
    };
    let Some(hit) = ctx.picked_block() else {
        return false;
    };
    if hit.face != Side::Up {
        return false;
    }
    if !world::block_update::place_door(
        &mut ctx.level.world_map,
        hit.pos.offset(0, 1, 0),
        placed,
        ctx.player.yaw,
    ) {
        return false;
    }

    ctx.stats.r#use(Id::Item(held));
    ctx.consume_selected_stack();
    ctx.apply_block_changes();
    true
}

pub fn place_bed_at_target(ctx: &mut Context) -> bool {
    let Some(hit) = ctx.picked_block() else {
        return false;
    };
    if hit.face != Side::Up {
        return false;
    }
    if !world::block_update::place_bed(
        &mut ctx.level.world_map,
        hit.pos.offset(0, 1, 0),
        ctx.player.yaw,
    ) {
        return false;
    }

    ctx.stats.r#use(Id::Item(Item::bed));
    ctx.consume_selected_stack();
    ctx.apply_block_changes();
    true
}

pub fn insert_record_at_target(ctx: &mut Context, record: Item) -> bool {
    let Some(hit) = ctx.picked_block() else {
        return false;
    };
    if ctx.level.world_map.get_block(hit.pos) != Block::jukebox {
        return false;
    }
    if ctx.level.world_map.get_block_metadata(hit.pos) != 0 {
        return false;
    }

    world::jukebox::insert_record(&mut ctx.level.world_map, hit.pos, record);
    ctx.stats.r#use(Id::Item(record));
    ctx.consume_selected_stack();
    ctx.apply_block_changes();
    true
}

pub fn place_boat_at_target(ctx: &mut Context) -> bool {
    let Some(hit) = raycast::cast_with(
        &ctx.level.world_map,
        ctx.player.eye_position(),
        ctx.player.look_vector(),
        BOAT_REACH,
        true,
    ) else {
        return false;
    };

    let on_snow = ctx.level.world_map.get_block(hit.pos) == Block::snow_layer;
    let floor = if on_snow { hit.pos.y - 1 } else { hit.pos.y };

    ctx.level.entities.spawn_boat(Vec3::new(
        hit.pos.x as f64 + 0.5,
        floor as f64 + 1.0,
        hit.pos.z as f64 + 0.5,
    ));
    ctx.stats.r#use(Id::Item(Item::boat));
    ctx.consume_selected_stack();
    true
}

pub fn place_minecart_at_target(ctx: &mut Context, kind: MinecartKind) -> bool {
    let Some(hit) = ctx.picked_block() else {
        return false;
    };
    if !world::block::is_rail(ctx.level.world_map.get_block(hit.pos)) {
        return false;
    }

    ctx.level.entities.spawn_minecart(hit.pos.center(), kind);
    ctx.stats
        .r#use(ctx.player.inventory.selected_stack().unwrap().id);
    ctx.consume_selected_stack();
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shim::assets::{Sound, sounds};
    use crate::shim::level::Generator;
    use crate::shim::world::SoundSink;

    #[derive(Default)]
    struct BowSound {
        key: &'static str,
        volume: f32,
        pitch: f32,
        count: usize,
    }

    fn record_sound(context: *mut (), sound: Sound, _: Vec3, volume: f32, pitch: f32) {
        let heard = unsafe { &mut *(context as *mut BowSound) };
        heard.key = sound.key;
        heard.volume = volume;
        heard.pitch = pitch;
        heard.count += 1;
    }

    fn ignore_record(_: *mut (), _: Option<&str>, _: BlockPos) {}

    impl BowSound {
        fn sink(&mut self) -> SoundSink {
            SoundSink {
                context: self as *mut BowSound as *mut (),
                play_sound: record_sound,
                play_record: ignore_record,
            }
        }
    }

    #[test]
    fn loosing_an_arrow_from_a_bow_twangs_it() {
        let mut level = Level::init(Generator::init(Dimension::Overworld, 7));
        level.attach();
        level.world_map.create_chunk(0, 0);

        let mut heard = BowSound::default();
        level.world_map.sound_sink = Some(heard.sink());

        let mut tally = Stats::default();

        let mut player = Player::spawn(Vec3::new(8.0, 40.0, 8.0));
        level.enter(&mut player);
        let selected = player.inventory.selected as usize;
        player.inventory.slots[selected] = Some(ItemStack {
            id: Id::Item(Item::bow),
            count: 1,
            meta: 0,
        });
        player.inventory.slots[1] = Some(ItemStack {
            id: Id::Item(Item::arrow),
            count: 2,
            meta: 0,
        });

        let mut ctx = Context {
            level: &mut level,
            player: &mut player,
            stats: &mut tally,
            dimension: Dimension::Overworld,
        };
        use_held_item(&mut ctx);

        assert_eq!(1, level.entities.arrows.len());
        assert_eq!(1, player.inventory.slots[1].unwrap().count);
        assert_eq!(1, heard.count);
        assert_eq!(sounds::random::bow.key, heard.key);
        assert_eq!(BOW_VOLUME, heard.volume);
        assert!(heard.pitch >= 1.0 / 1.2 && heard.pitch <= 1.0 / 0.8);
    }

    #[test]
    fn right_clicking_a_held_snowball_throws_it() {
        let mut level = Level::init(Generator::init(Dimension::Overworld, 7));
        level.attach();
        level.world_map.create_chunk(0, 0);

        let mut tally = Stats::default();

        let mut player = Player::spawn(Vec3::new(8.0, 40.0, 8.0));
        level.enter(&mut player);
        let selected = player.inventory.selected as usize;
        player.inventory.slots[selected] = Some(ItemStack {
            id: Id::Item(Item::snowball),
            count: 3,
            meta: 0,
        });

        let mut ctx = Context {
            level: &mut level,
            player: &mut player,
            stats: &mut tally,
            dimension: Dimension::Overworld,
        };
        use_held_item(&mut ctx);

        assert_eq!(1, level.entities.thrown.len());
        assert_eq!(ThrownKind::Snowball, level.entities.thrown[0].kind);
        assert_eq!(2, player.inventory.slots[selected].unwrap().count);
    }

    #[test]
    fn a_boat_aimed_at_open_water_lands_on_the_surface_not_the_seabed() {
        let mut level = Level::init(Generator::init(Dimension::Overworld, 7));
        level.attach();
        level.world_map.create_chunk(0, 0);
        level
            .world_map
            .set_block(BlockPos::new(8, 7, 8), Block::stone);
        level
            .world_map
            .set_block(BlockPos::new(8, 8, 8), Block::stationary_water);

        let mut tally = Stats::default();

        let mut player = Player::spawn(Vec3::new(8.5, 10.5, 8.5));
        player.pitch = 90.0;
        level.enter(&mut player);
        let selected = player.inventory.selected as usize;
        player.inventory.slots[selected] = Some(ItemStack {
            id: Id::Item(Item::boat),
            count: 1,
            meta: 0,
        });

        let mut ctx = Context {
            level: &mut level,
            player: &mut player,
            stats: &mut tally,
            dimension: Dimension::Overworld,
        };
        assert!(place_boat_at_target(&mut ctx));

        assert_eq!(1, level.entities.boats.len());
        let boat = level.entities.boats[0];
        assert!((boat.base.position.y - 9.0).abs() < 1.0e-9);
        assert!((boat.base.position.x - 8.5).abs() < 1.0e-9);
        assert!(player.inventory.slots[selected].is_none());
    }
}
