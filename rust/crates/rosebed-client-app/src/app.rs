#![allow(
    non_upper_case_globals,
    non_snake_case,
    non_camel_case_types,
    unused_variables,
    unused_mut,
    unused_imports,
    dead_code,
    unreachable_code,
    clippy::all
)]

//! Port of `src/client/app.zig`.
//!
//! The app is the client's outer shell: window/GL bring-up, the world
//! lifecycle (create/load/save/quit), the tick loop, input dispatch and the
//! whole UI state machine. It sits on top of every other module of the game:
//! SDL3, OpenGL, network packets and process/runtime pieces come from the real
//! ports (`rosebed-sdl3`, `rosebed-gl`, `rosebed-net`, `rosebed-runtime`), the
//! embedded game assets come from `rosebed-assets`, and
//! `rosebed-core` provides math, the Java RNG, `Timer`, `BlockPos`, `Weather`
//! and the canonical `Dimension`. The world container and its saved data are
//! real ports too: `World` and its tile entities (`rosebed-world`), `Block`
//! and `Side` (`rosebed-block`), `Chunk` (`rosebed-chunk`), `Item`
//! (`rosebed-item`), `Stack`/`StackId` (`rosebed-inventory`), maps
//! (`rosebed-map`), saves (`rosebed-save`), lighting (`rosebed-light`) and
//! terrain generation (`rosebed-terrain`). The game layer is real as well:
//! `Player` (`rosebed-player`), the entity manager and its per-kind handles
//! (`rosebed-entities`), the mob registry (`rosebed-mobs`), `Entity`
//! (`rosebed-entity`) and the `Level` session hub (`rosebed-level`); the app
//! keeps the terrain-generator adapter and the Level entry points whose
//! ownership does not match yet (see `game::Level`). The modules that have no
//! usable real port yet are represented by local shims (marked `PORT-STUB`)
//! that mirror the Zig API surface used by this file.

use std::sync::OnceLock;

use rosebed_core::core::timer::Timer;
use rosebed_core::math::util as math_util;
use rosebed_core::math::{Frustum, Mat4, Vec3};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;
use rosebed_core::world::weather::Weather;

use shim::link::Link;
use shim::*;

/// The platform the file was compiled for.
const WASM: bool = cfg!(target_arch = "wasm32");
const ANDROID: bool = cfg!(target_os = "android");
const IOS: bool = cfg!(target_os = "ios");
const GLES: bool = WASM || ANDROID || IOS;
const TOUCH_UI: bool = ANDROID || IOS;

pub mod shim {
    use super::*;

    // Shared leaf types, re-exported so every nested shim module can reach
    // them with `use crate::app::shim::*;`.
    pub use rosebed_core::math::util as math_util;
    pub use rosebed_core::math::{Frustum, Mat4, Vec3};
    pub use rosebed_core::world::block_pos::BlockPos;
    pub use rosebed_core::world::java_random::JavaRandom;
    pub use rosebed_core::world::weather::Weather;
    // Frequently used world leaves, hoisted so nested shim modules can reach
    // them through `use crate::app::shim::*;`.
    pub use world::{ArmorSlotExt, Block, BlockExt, BlockIds, Chunk, ChunkExt, Dimension, DimensionExt, Generator, Item, ItemExt, ItemIds, MapDataExt, MaterialExt, Side, SideExt, Stack, StackExt, StackId, World, WorldExt};
    // Extension traits that keep the Zig-era call shapes over real crate
    // types; hoisted so `use shim::*` brings them into the app's scope.
    pub use render::map_render::SurfaceExt;
    pub use render::{AtlasExt, ChunkRendererExt, FontExt, GpuMeshExt, MeshBuilderExt, SkyRendererExt, TexturesExt, TextureFxExt};

    /// Error set used in place of the Zig error sets the original propagates.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Error {
        NoInternalStorage,
        GlInitFailed,
        OutOfMemory,
        Io,
        InvalidInput,
        InvalidUtf8,
        Overflow,
        NotFound,
        NotSupported,
        Other,
    }

    pub type Result<T> = std::result::Result<T, Error>;

    /// Writes a diagnostic line to logcat on Android and to stderr elsewhere.
    ///
    /// Native stderr is not redirected by `SDLActivity`, so logcat is the
    /// only channel that survives on a device.
    pub fn log_line(message: &str) {
        #[cfg(target_os = "android")]
        {
            use std::ffi::{CString, c_char, c_int};
            unsafe extern "C" {
                fn __android_log_print(
                    prio: c_int,
                    tag: *const c_char,
                    fmt: *const c_char,
                    ...
                ) -> c_int;
            }
            const ANDROID_LOG_ERROR: c_int = 6;
            let tag = c"rosebed";
            let fmt = c"%s";
            let msg = CString::new(message).unwrap_or_default();
            unsafe {
                __android_log_print(ANDROID_LOG_ERROR, tag.as_ptr(), fmt.as_ptr(), msg.as_ptr());
            }
        }
        #[cfg(not(target_os = "android"))]
        {
            eprintln!("{message}");
        }
    }

    impl From<rosebed_sdl3::Error> for Error {
        fn from(error: rosebed_sdl3::Error) -> Error {
            log_line(&format!("rosebed: SDL error: {error}"));
            Error::Other
        }
    }

    impl From<std::io::Error> for Error {
        fn from(_: std::io::Error) -> Error {
            Error::Io
        }
    }

    impl From<rosebed_save::save::SaveError> for Error {
        fn from(_: rosebed_save::save::SaveError) -> Error {
            Error::Io
        }
    }

    /// Stand-in for `std.mem.Allocator`. Rust manages memory itself, so the
    /// ported code only carries the handle around for signature fidelity.
    #[derive(Clone, Copy, Default)]
    pub struct Gpa;

    impl Gpa {
        pub fn reset(&mut self) {}
        pub fn free<T>(&self, _value: T) {}
    }

    /// Stand-in for `std.Io`.
    #[derive(Clone, Copy, Default)]
    pub struct Io;

    impl Io {
        pub fn from_const_mem(_bytes: &'static [u8]) -> Io {
            Io
        }
    }

    /// Stand-in for `std.Io.Dir`.
    #[derive(Clone, Copy, Default)]
    pub struct Dir;

    impl Dir {
        pub fn close(&mut self, _io: Io) {}
    }

    /// `std.heap.ArenaAllocator`, reduced to its allocator role.
    pub struct Arena;

    impl Arena {
        pub fn init(_gpa: Gpa) -> Arena {
            Arena
        }
        pub fn allocator(&self) -> Gpa {
            Gpa
        }
        pub fn reset(&mut self, _retain_capacity: bool) {}
        pub fn deinit(&mut self) {}
    }

    /// `std.Io.Threaded`.
    pub struct ThreadedIo;

    impl ThreadedIo {
        pub fn init(_gpa: Gpa) -> ThreadedIo {
            ThreadedIo
        }
        pub fn io(&self) -> Io {
            Io
        }
    }

    /// The real SDL3 layer from `rosebed-sdl3`.
    pub use rosebed_sdl3 as sdl3;

    /// The OpenGL bridge. The backend is the real `rosebed-gl` owned
    /// implementation ([`rosebed_gl::GlowGl`]), while the ported app calls the
    /// Zig bindings' free functions (`gl.Enable(..)`, `gl.Clear(..)`). This
    /// module keeps that call shape and forwards every call to the real
    /// backend; there is no local GL implementation left. `load` installs the
    /// backend for the current thread in `init`, and `with` hands out the
    /// `&mut dyn Gl` the real render crates take.
    pub mod gl {
        pub use rosebed_gl::constants::*;
        pub use rosebed_gl::{Gl, GLbitfield, GLboolean, GLenum, GLfloat, GLint, GLsizei, GLuint};

        /// Zig bindings' `gl.sizei`.
        pub type sizei = GLsizei;

        #[cfg(not(target_family = "wasm"))]
        type Backend = rosebed_gl::GlowGl;
        #[cfg(target_family = "wasm")]
        type Backend = rosebed_gl::NullGl;

        thread_local! {
            static BACKEND: std::cell::RefCell<Option<Backend>> =
                const { std::cell::RefCell::new(None) };
        }

        /// Load the real GL entry points. A GL context must be current on the
        /// calling thread; the app does this right after creating its context.
        pub fn load() -> Result<(), String> {
            #[cfg(not(target_family = "wasm"))]
            let backend = rosebed_gl::GlowGl::load().map_err(|err| err.to_string())?;
            #[cfg(target_family = "wasm")]
            let backend = rosebed_gl::NullGl;
            BACKEND.with(|slot| *slot.borrow_mut() = Some(backend));
            Ok(())
        }

        fn call(f: impl FnOnce(&mut dyn Gl)) {
            BACKEND.with(|slot| {
                if let Some(backend) = slot.borrow_mut().as_mut() {
                    f(backend);
                }
            });
        }

        /// Run `f` against the loaded GL backend, when one is present. This is
        /// the bridge that lets real render crates (which take `&mut dyn Gl`)
        /// be driven from the app's free-function call sites.
        pub fn with<R>(f: impl FnOnce(&mut dyn Gl) -> R) -> Option<R> {
            BACKEND.with(|slot| slot.borrow_mut().as_mut().map(|backend| f(backend)))
        }

        pub fn DepthFunc(func: GLenum) {
            call(|gl| gl.depth_func(func))
        }
        pub fn ActiveTexture(texture: GLenum) {
            call(|gl| gl.active_texture(texture))
        }
        pub fn Enable(cap: GLenum) {
            call(|gl| gl.enable(cap))
        }
        pub fn Disable(cap: GLenum) {
            call(|gl| gl.disable(cap))
        }
        pub fn DepthMask(flag: GLboolean) {
            call(|gl| gl.depth_mask(flag))
        }
        pub fn BlendFunc(src: GLenum, dst: GLenum) {
            call(|gl| gl.blend_func(src, dst))
        }
        pub fn PolygonOffset(factor: GLfloat, units: GLfloat) {
            call(|gl| gl.polygon_offset(factor, units))
        }
        pub fn Clear(mask: GLbitfield) {
            call(|gl| gl.clear(mask))
        }
        pub fn Viewport(x: GLint, y: GLint, w: GLsizei, h: GLsizei) {
            call(|gl| gl.viewport(x, y, w, h))
        }
        pub fn LineWidth(width: GLfloat) {
            call(|gl| gl.line_width(width))
        }
        pub fn ClearColor(r: GLfloat, g: GLfloat, b: GLfloat, a: GLfloat) {
            call(|gl| gl.clear_color(r, g, b, a))
        }
    }

    /// Adapter over the generated `rosebed-assets` registry.
    ///
    /// `rosebed-assets` embeds `rust/assets/` and generates the nested module
    /// tree the Zig build wrote to `src/assets/root.zig`: an `Asset` per file
    /// and grouped `sounds.<group>.<name>` entries of type
    /// [`rosebed_assets::Sound`].
    ///
    /// The app code keeps its Zig-era access paths (`assets::font::default_png
    /// ::bytes`, `assets::sounds::...`) through the thin wrappers below; every
    /// byte slice and sound key is the generated registry value.
    pub mod assets {
        pub use rosebed_assets::{Asset, IS_STUB};

        /// A sound handle carrying the generated sound key in field `0`.
        ///
        /// The app and world code only pass the key around, so this keeps the
        /// historical tuple shape instead of the generated
        /// [`rosebed_assets::Sound`] with its audio variants.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub struct Sound(pub &'static str);

        impl Sound {
            /// Adapt a generated [`rosebed_assets::Sound`] to the tuple shape.
            pub const fn from_asset(asset: rosebed_assets::Sound) -> Sound {
                Sound(asset.key)
            }
        }

        impl From<rosebed_assets::Sound> for Sound {
            fn from(asset: rosebed_assets::Sound) -> Sound {
                Sound(asset.key)
            }
        }

        pub mod font {
            pub mod default_png {
                pub const bytes: &[u8] = rosebed_assets::font::default_png.bytes;
            }
        }

        pub mod title {
            pub mod splashes_txt {
                pub const bytes: &[u8] = rosebed_assets::title::splashes_txt.bytes;
            }
        }

        pub mod gui {
            pub mod items_png {
                pub const bytes: &[u8] = rosebed_assets::gui::items_png.bytes;
            }
            pub mod unknown_pack_png {
                pub const bytes: &[u8] = rosebed_assets::gui::unknown_pack_png.bytes;
            }
        }

        pub mod misc {
            pub mod dial_png {
                pub const bytes: &[u8] = rosebed_assets::misc::dial_png.bytes;
            }
        }

        pub mod pack_png {
            pub const bytes: &[u8] = rosebed_assets::pack_png.bytes;
        }

        pub mod sounds {
            use super::Sound;

            pub mod random {
                use super::Sound;
                pub const click: Sound = Sound::from_asset(rosebed_assets::sounds::random::click);
                pub const bow: Sound = Sound::from_asset(rosebed_assets::sounds::random::bow);
                pub const door_open: Sound =
                    Sound::from_asset(rosebed_assets::sounds::random::door_open);
                pub const door_close: Sound =
                    Sound::from_asset(rosebed_assets::sounds::random::door_close);
            }

            pub mod portal {
                use super::Sound;
                pub const trigger: Sound =
                    Sound::from_asset(rosebed_assets::sounds::portal::trigger);
                pub const travel: Sound = Sound::from_asset(rosebed_assets::sounds::portal::travel);
                pub const portal: Sound = Sound::from_asset(rosebed_assets::sounds::portal::portal);
            }

            pub mod ambient {
                pub mod weather {
                    use super::super::super::Sound;
                    pub const rain: Sound =
                        Sound::from_asset(rosebed_assets::sounds::ambient::weather::rain);
                }
            }

            pub mod liquid {
                use super::Sound;
                pub const water: Sound = Sound::from_asset(rosebed_assets::sounds::liquid::water);
            }

            pub mod fire {
                use super::Sound;
                pub const fire: Sound = Sound::from_asset(rosebed_assets::sounds::fire::fire);
            }
        }
    }

    /// PORT-STUB: `audio` (sound manager).
    pub mod audio {
        use super::*;
        use crate::app::shim::*;

        pub struct Manager;

        impl Manager {
            pub const folder_name: &str = "resources";
            pub const fade_distance: f32 = 16.0;

            pub fn init(_gpa: Gpa, _seed: u64) -> Result<Manager> {
                Ok(Manager)
            }

            pub fn deinit(&mut self, _gpa: Gpa) {}

            pub fn loadResources(&mut self, _gpa: Gpa, _io: Io, _root: &str) -> Result<()> {
                Ok(())
            }

            pub fn setVolumes(&mut self, _sound: f32, _music: f32) -> Result<()> {
                Ok(())
            }

            pub fn setListener(&mut self, _position: Vec3, _yaw: f32) -> Result<()> {
                Ok(())
            }

            pub fn playSound(
                &mut self,
                _sound: assets::Sound,
                _at: Vec3,
                _volume: f32,
                _pitch: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn playSoundFx(
                &mut self,
                _sound: assets::Sound,
                _volume: f32,
                _pitch: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn playStreaming(
                &mut self,
                _name: Option<&str>,
                _at: Vec3,
                _volume: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn playRandomMusicIfReady(&mut self) -> Result<()> {
                Ok(())
            }
        }
    }

    /// The real network protocol types from `rosebed-net`.
    pub mod net {
        pub use rosebed_net::packet;
    }

    /// PORT-STUB: `remote` (the remote server connection).
    pub mod remote {
        use super::*;
        use crate::app::shim::*;

        pub struct Peer {
            pub player: game::Player,
        }

        pub struct ChatLine {
            pub text: String,
        }

        impl ChatLine {
            pub fn text(&self) -> &str {
                &self.text
            }
        }

        pub struct Awarded {
            pub stat: game::stats::Stat,
            pub amount: i32,
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum WindowKind {
            workbench,
            furnace,
            dispenser,
            chest,
            other,
        }

        #[derive(Clone, Copy)]
        pub struct Opened {
            pub kind: WindowKind,
            pub at: [i32; 3],
            pub cart: game::EntityId,
        }

        pub struct Connection {
            pub peers: Vec<Peer>,
            pub carried: Option<world::Stack>,
            pub crafting: [Option<world::Stack>; 4],
            pub workbench: [Option<world::Stack>; 9],
            pub opened: Option<Opened>,
            pub placed: bool,
            outbox: Vec<u8>,
            closed: bool,
        }

        impl Connection {
            pub const outside_slot: i16 = -999;

            pub fn new() -> Connection {
                Connection {
                    peers: Vec::new(),
                    carried: None,
                    crafting: [None; 4],
                    workbench: [None; 9],
                    opened: None,
                    placed: false,
                    outbox: Vec::new(),
                    closed: false,
                }
            }

            pub fn reportUse(&mut self, _gpa: Gpa, _target: game::EntityId, _attack: bool) -> Result<()> {
                Ok(())
            }

            pub fn reportDigStart(&mut self, _gpa: Gpa, _pos: BlockPos, _face: u8) -> Result<()> {
                Ok(())
            }

            pub fn reportDig(&mut self, _gpa: Gpa, _pos: BlockPos, _face: u8) -> Result<()> {
                Ok(())
            }

            pub fn reportWindowClick(
                &mut self,
                _gpa: Gpa,
                _slot: i16,
                _right: bool,
                _shift: bool,
                _held: Option<world::Stack>,
            ) -> Result<()> {
                Ok(())
            }

            pub fn reportCloseWindow(&mut self, _gpa: Gpa) -> Result<()> {
                Ok(())
            }

            pub fn reportSign(&mut self, _gpa: Gpa, _pos: BlockPos, _sign: &world::sign::Sign) -> Result<()> {
                Ok(())
            }

            pub fn reportRespawn(&mut self, _gpa: Gpa) -> Result<()> {
                Ok(())
            }

            pub fn say(&mut self, _gpa: Gpa, _message: &str) -> Result<()> {
                Ok(())
            }

            pub fn reportSwing(&mut self, _gpa: Gpa) -> Result<()> {
                Ok(())
            }

            pub fn reportSneak(&mut self, _gpa: Gpa, _sneaking: bool) -> Result<()> {
                Ok(())
            }

            pub fn reportHeldSlot(&mut self, _gpa: Gpa, _slot: u8) -> Result<()> {
                Ok(())
            }

            pub fn reportPosition(&mut self, _gpa: Gpa, _player: &game::Player) -> Result<()> {
                Ok(())
            }

            pub fn reportUseInAir(&mut self, _gpa: Gpa, _held: Option<net::packet::Stack>) -> Result<()> {
                Ok(())
            }

            pub fn reportPlace(
                &mut self,
                _gpa: Gpa,
                _pos: BlockPos,
                _face: u8,
                _held: Option<net::packet::Stack>,
            ) -> Result<()> {
                Ok(())
            }

            pub fn aimAtMinecart(&mut self, _id: game::EntityId) {}

            pub fn takeChat(&mut self, _gpa: Gpa) -> Result<Vec<ChatLine>> {
                Ok(Vec::new())
            }

            pub fn takeAwards(&mut self, _gpa: Gpa) -> Result<Vec<Awarded>> {
                Ok(Vec::new())
            }

            pub fn takeDimensionChange(&mut self) -> Option<world::Dimension> {
                None
            }

            pub fn tickBodies(&mut self, _gpa: Gpa, _level: &mut game::Level) -> Result<()> {
                Ok(())
            }

            pub fn isClosed(&self) -> bool {
                self.closed
            }

            pub fn pump(&mut self, _level: &mut game::Level) {}
        }
    }

    /// PORT-STUB: `Link` (`src/client/Link.zig`, or `WebLink.zig` on wasm).
    pub mod link {
        use super::*;
        use crate::app::shim::*;

        pub struct Link {
            pub connection: remote::Connection,
            open: bool,
            reason: Option<String>,
        }

        impl Link {
            pub fn connect(
                _gpa: Gpa,
                _io: Io,
                _host: &str,
                _port: u16,
                _username: &str,
            ) -> Result<Box<Link>> {
                Ok(Box::new(Link {
                    connection: remote::Connection::new(),
                    open: true,
                    reason: None,
                }))
            }

            pub fn pump(&mut self, level: &mut game::Level) -> Result<()> {
                self.connection.pump(level);
                Ok(())
            }

            pub fn flush(&mut self) -> Result<()> {
                Ok(())
            }

            pub fn isOpen(&self) -> bool {
                self.open
            }

            pub fn disconnectReason(&self) -> Option<&str> {
                self.reason.as_deref()
            }

            pub fn deinit(self: Box<Self>) {}
        }
    }

    pub use game::{
        EntitiesExt, EntityExt, InventoryExt, MinecartExt, MobExt, ParticleExt, PlayerExt,
    };

    pub mod core {
        pub use rosebed_core::core::timer::Timer;
        pub use rosebed_runtime::process;
    }

    /// World facade.
    ///
    /// Real ports: `World`/`ChunkCoord`/`DecorateStep`/`AuxSfx` and the tile
    /// entities (`rosebed-world`), `Block`/`Side` (`rosebed-block`),
    /// `Chunk` (`rosebed-chunk`), `Item` (`rosebed-item`),
    /// `Stack`/`StackId` (`rosebed-inventory`), `MapData` (`rosebed-map`),
    /// `Save`/`LevelInfo`/`PlayerState` (`rosebed-save`), the light table
    /// (`rosebed-light`), `Dimension` (`rosebed-core`) and the terrain
    /// generator (`rosebed-terrain`). The Zig-era names those modules used are
    /// kept by small extension traits (`BlockIds`, `BlockExt`, `SideExt`,
    /// `ChunkExt`, `ItemIds`, `ItemExt`, `StackExt`, `WorldExt`,
    /// `MapDataExt`, `DimensionExt`), so the ported app code reads the same as
    /// the Zig original.
    ///
    /// PORT-STUB: `block_update`, `redstone`, `portal`, `tnt` and the note
    /// hooks - the real ports (`rosebed-block-update`, `rosebed-redstone`,
    /// `rosebed-nether`, `rosebed-bed-tnt`) each drive their own concrete
    /// `World`/`Block` shim, not a shared trait this `World` could implement,
    /// so wiring them in would mean copying the whole world state in and out
    /// of each crate per call. They stay local no-op adapters over the real
    /// `World` until those crates accept the shared types.
    pub mod world {
        use super::*;
        use crate::app::shim::*;

        pub use rosebed_core::world::block_pos::BlockPos;
        pub use rosebed_core::world::java_random::JavaRandom;
        pub use rosebed_core::world::weather::Weather;

        pub mod side {
            //! Adapter over `rosebed-block`'s `Side`. The enum is the real
            //! port; only the Zig-era `backingInt` helper is kept.
            pub use rosebed_block::block::Side;

            pub trait SideExt {
                fn backingInt(self) -> u8;
            }

            impl SideExt for Side {
                fn backingInt(self) -> u8 {
                    self as u8
                }
            }
        }

        pub use side::{Side, SideExt};

        pub mod stack {
            //! Adapter over `rosebed-inventory`'s `Id`/`Stack`: the real
            //! carried-stack pair over `rosebed-block`'s `Block` and
            //! `rosebed-item`'s `Item`. The Zig-era helper names the app uses
            //! are kept by `StackExt`.
            pub use rosebed_inventory::inventory::{Id as StackId, ItemStack, Stack};

            pub trait StackExt {
                fn withMeta(id: StackId, count: u8, meta: u16) -> Stack;
                fn displayName(&self) -> &'static str;
                fn block_meta(&self) -> u8;
            }

            impl StackExt for Stack {
                fn withMeta(id: StackId, count: u8, meta: u16) -> Stack {
                    Stack { id, count, meta }
                }

                fn displayName(&self) -> &'static str {
                    self.id.key()
                }

                fn block_meta(&self) -> u8 {
                    (self.meta & 0xF) as u8
                }
            }
        }

        pub use stack::{Stack, StackExt, StackId};

        /// The item ids the app names, spelled as the Zig port had them.
        pub trait ItemIds {
            const FLINT_AND_STEEL: Item;
            const COAL: Item;
            const DYE: Item;
            const BOAT: Item;
            const BED: Item;
            const MAP: Item;
            const SIGN: Item;
            const SEEDS: Item;
            const FISHING_ROD: Item;
            const PAINTING: Item;
            const BUCKET: Item;
            const FISH: Item;
        }

        impl ItemIds for Item {
            const FLINT_AND_STEEL: Item = Item::flint_and_steel;
            const COAL: Item = Item::coal;
            const DYE: Item = Item::dye;
            const BOAT: Item = Item::boat;
            const BED: Item = Item::bed;
            const MAP: Item = Item::map;
            const SIGN: Item = Item::sign;
            const SEEDS: Item = Item::seeds;
            const FISHING_ROD: Item = Item::fishing_rod;
            const PAINTING: Item = Item::painting;
            const BUCKET: Item = Item::bucket;
            const FISH: Item = Item::fish_raw;
        }

        /// Zig-era camelCase helpers over the real item registry.
        pub trait ItemExt {
            fn name(self) -> &'static str;
            fn damageVsEntity(self) -> i32;
            fn bucketFill(self) -> Option<u8>;
            fn recordName(self) -> Option<&'static str>;
            fn minecartKind(self) -> Option<game::MinecartKind>;
            fn placedBlock(self) -> Option<block::Block>;
            fn eql(self, other: Item) -> bool;
            fn backingInt(self) -> u16;
        }

        impl ItemExt for Item {
            fn name(self) -> &'static str {
                self.def().key
            }

            fn damageVsEntity(self) -> i32 {
                self.damage_vs_entity()
            }

            fn bucketFill(self) -> Option<u8> {
                self.bucket_fill().map(|fill| match fill {
                    Fill::Empty => 0,
                    Fill::Water => 8,
                    Fill::Lava => 10,
                    Fill::Milk => 0,
                })
            }

            fn recordName(self) -> Option<&'static str> {
                self.record_name()
            }

            fn minecartKind(self) -> Option<game::MinecartKind> {
                self.minecart_kind()
            }

            fn placedBlock(self) -> Option<block::Block> {
                self.placed_block().map(|id| block::Block::from_id(id.id()))
            }

            fn eql(self, other: Item) -> bool {
                self == other
            }

            fn backingInt(self) -> u16 {
                self.raw()
            }
        }

        pub mod item {
            //! Adapter over `rosebed-item`'s registry. The item type, tools,
            //! armor, buckets and definitions come from the real port; the
            //! Zig-era names the app uses are kept by `ItemIds`, `ItemExt`
            //! and `ArmorSlotExt`.
            pub use rosebed_item::item::{
                Armor, ArmorMaterial, ArmorSlot, Def, Fill, Item, MinecartKind, Tool, ToolKind,
                ToolMaterial,
            };

            pub const dye_meta_bone: u16 = rosebed_item::item::DYE_META_BONE;

            /// `rosebed-item` has its own `Side` stub; map the real block side
            /// onto it for the `on_use` hook signature.
            pub fn side_from_block(side: super::Side) -> rosebed_item::item::Side {
                match side {
                    super::Side::Down => rosebed_item::item::Side::Down,
                    super::Side::Up => rosebed_item::item::Side::Up,
                    super::Side::North => rosebed_item::item::Side::North,
                    super::Side::South => rosebed_item::item::Side::South,
                    super::Side::West => rosebed_item::item::Side::West,
                    super::Side::East => rosebed_item::item::Side::East,
                }
            }

            /// Zig-era armor slot names over the real enum.
            pub trait ArmorSlotExt {
                fn fromBackingInt(value: u8) -> ArmorSlot;
                fn backingInt(self) -> u8;
            }

            impl ArmorSlotExt for ArmorSlot {
                fn fromBackingInt(value: u8) -> ArmorSlot {
                    match value {
                        1 => ArmorSlot::Chestplate,
                        2 => ArmorSlot::Leggings,
                        3 => ArmorSlot::Boots,
                        _ => ArmorSlot::Helmet,
                    }
                }

                fn backingInt(self) -> u8 {
                    match self {
                        ArmorSlot::Helmet => 0,
                        ArmorSlot::Chestplate => 1,
                        ArmorSlot::Leggings => 2,
                        ArmorSlot::Boots => 3,
                    }
                }
            }
        }

        pub use item::{
            Armor, ArmorMaterial, ArmorSlot, ArmorSlotExt, Fill, Item, MinecartKind, Tool, ToolKind,
            ToolMaterial,
        };

        pub mod block {
            //! Adapter over `rosebed-block`'s registry. `Block`, `Side`,
            //! `Material` and `Def` are the real port; the Zig-era constant and
            //! camelCase names the app uses stay available through `BlockIds`,
            //! `BlockExt` and `MaterialExt`.
            use super::*;

            pub use rosebed_block::block::{Block, Def, Material, Side};

            pub type Stack = super::Stack;
            pub type Bounds = rosebed_core::math::Aabb;

            /// Zig-era constant names for the real block ids.
            pub trait BlockIds {
                const AIR: Block;
                const GRASS: Block;
                const SAND: Block;
                const FLOWING_WATER: Block;
                const STATIONARY_WATER: Block;
                const FLOWING_LAVA: Block;
                const STATIONARY_LAVA: Block;
                const DISPENSER: Block;
                const NOTE_BLOCK: Block;
                const BED: Block;
                const CHEST: Block;
                const FURNACE: Block;
                const BURNING_FURNACE: Block;
                const WORKBENCH: Block;
                const TNT: Block;
                const DOOR_WOOD: Block;
                const DOOR_IRON: Block;
                const TRAPDOOR: Block;
                const CAKE: Block;
                const LEVER: Block;
                const BUTTON: Block;
                const ORE_REDSTONE: Block;
                const ORE_REDSTONE_GLOWING: Block;
                const JUKEBOX: Block;
                const SIGN_POST: Block;
                const WALL_SIGN: Block;
                const REPEATER_OFF: Block;
                const REPEATER_ON: Block;
                const PORTAL: Block;
                const FIRE: Block;
                const TORCH: Block;
                const REDSTONE_WIRE: Block;
                const TORCH_REDSTONE_ON: Block;
                const PUMPKIN: Block;
                const JACK_O_LANTERN: Block;
            }

            impl BlockIds for Block {
                const AIR: Block = Block::air;
                const GRASS: Block = Block::grass;
                const SAND: Block = Block::sand;
                const FLOWING_WATER: Block = Block::flowing_water;
                const STATIONARY_WATER: Block = Block::stationary_water;
                const FLOWING_LAVA: Block = Block::flowing_lava;
                const STATIONARY_LAVA: Block = Block::stationary_lava;
                const DISPENSER: Block = Block::dispenser;
                const NOTE_BLOCK: Block = Block::note_block;
                const BED: Block = Block::bed;
                const CHEST: Block = Block::chest;
                const FURNACE: Block = Block::furnace;
                const BURNING_FURNACE: Block = Block::burning_furnace;
                const WORKBENCH: Block = Block::workbench;
                const TNT: Block = Block::tnt;
                const DOOR_WOOD: Block = Block::door_wood;
                const DOOR_IRON: Block = Block::door_iron;
                const TRAPDOOR: Block = Block::trapdoor;
                const CAKE: Block = Block::cake;
                const LEVER: Block = Block::lever;
                const BUTTON: Block = Block::button;
                const ORE_REDSTONE: Block = Block::ore_redstone;
                const ORE_REDSTONE_GLOWING: Block = Block::ore_redstone_glowing;
                const JUKEBOX: Block = Block::jukebox;
                const SIGN_POST: Block = Block::sign_post;
                const WALL_SIGN: Block = Block::wall_sign;
                const REPEATER_OFF: Block = Block::repeater_off;
                const REPEATER_ON: Block = Block::repeater_on;
                const PORTAL: Block = Block::portal;
                const FIRE: Block = Block::fire;
                const TORCH: Block = Block::torch;
                const REDSTONE_WIRE: Block = Block::redstone_wire;
                const TORCH_REDSTONE_ON: Block = Block::torch_redstone_on;
                const PUMPKIN: Block = Block::pumpkin;
                const JACK_O_LANTERN: Block = Block::jack_o_lantern;
            }

            /// Convert the app stack (over the real block/item ids) to the
            /// stack shape `rosebed-block` uses in its block hooks.
            fn to_real_stack(stack: Stack) -> rosebed_block::block::Stack {
                rosebed_block::block::Stack {
                    id: match stack.id {
                        StackId::Block(id) => rosebed_block::block::Id::Block(id),
                        StackId::Item(id) => rosebed_block::block::Id::Item(
                            rosebed_block::item::Item::from_numeric(id.raw()),
                        ),
                    },
                    count: stack.count,
                    meta: stack.meta as u16,
                }
            }

            fn from_real_stack(stack: rosebed_block::block::Stack) -> Stack {
                Stack {
                    id: match stack.id {
                        rosebed_block::block::Id::Block(id) => StackId::Block(id),
                        rosebed_block::block::Id::Item(id) => {
                            StackId::Item(Item::from_raw(id.numeric()))
                        }
                    },
                    count: stack.count,
                    meta: stack.block_meta() as u16,
                }
            }

            /// The block strength, adapting the app stack for the real hook.
            pub fn strength(block: Block, held: Option<Stack>, dig_speed: f32) -> f32 {
                block.strength(held.map(to_real_stack), dig_speed)
            }

            /// Zig-era camelCase helpers over the real registry.
            pub trait BlockExt {
                fn fromId(id: u8) -> Block;
                fn name(self) -> &'static str;
                fn stepSound(self) -> StepSound;
                fn selectionBounds(self, meta: u8) -> Bounds;
                fn particleTile(self, meta: u8) -> u32;
                fn harvestableWith(self, held: Option<Stack>) -> bool;
                fn harvestDrop(
                    self,
                    meta: u8,
                    held: Option<Stack>,
                    rand: &mut JavaRandom,
                ) -> Option<Stack>;
                fn bonusDrops(
                    self,
                    meta: u8,
                    rand: &mut JavaRandom,
                    extra: &mut [Stack; 3],
                ) -> Vec<Stack>;
                fn isReplaceable(self) -> bool;
                fn isStairs(self) -> bool;
                fn isSign(self) -> bool;
            }

            impl BlockExt for Block {
                fn fromId(id: u8) -> Block {
                    Block::from_id(id)
                }

                fn name(self) -> &'static str {
                    self.def().key
                }

                fn stepSound(self) -> StepSound {
                    StepSound(self.step_sound())
                }

                fn selectionBounds(self, meta: u8) -> Bounds {
                    let bounds = self.selection_bounds(meta);
                    Bounds::new(
                        bounds.min[0] as f64,
                        bounds.min[1] as f64,
                        bounds.min[2] as f64,
                        bounds.max[0] as f64,
                        bounds.max[1] as f64,
                        bounds.max[2] as f64,
                    )
                }

                fn particleTile(self, meta: u8) -> u32 {
                    self.particle_tile(meta) as u32
                }

                fn harvestableWith(self, held: Option<Stack>) -> bool {
                    self.harvestable_with(held.map(to_real_stack))
                }

                fn harvestDrop(
                    self,
                    meta: u8,
                    held: Option<Stack>,
                    rand: &mut JavaRandom,
                ) -> Option<Stack> {
                    self.harvest_drop(meta, held.map(to_real_stack), rand)
                        .map(from_real_stack)
                }

                fn bonusDrops(
                    self,
                    meta: u8,
                    rand: &mut JavaRandom,
                    _extra: &mut [Stack; 3],
                ) -> Vec<Stack> {
                    let mut real_extra: [rosebed_block::block::Stack; 3] = [
                        rosebed_block::block::Stack::new(
                            rosebed_block::block::Id::Block(Block::air),
                            0,
                        );
                        3
                    ];
                    self.bonus_drops(meta, rand, &mut real_extra)
                        .iter()
                        .copied()
                        .map(from_real_stack)
                        .collect()
                }

                fn isReplaceable(self) -> bool {
                    self.is_replaceable()
                }

                fn isStairs(self) -> bool {
                    self.is_stairs()
                }

                fn isSign(self) -> bool {
                    self.is_sign()
                }
            }

            /// Adapter over the real step sound so the app keeps its own
            /// `assets::Sound` handle type.
            #[derive(Clone, Copy)]
            pub struct StepSound(pub rosebed_block::block::StepSound);

            impl Default for StepSound {
                fn default() -> StepSound {
                    StepSound(rosebed_block::block::StepSound::Stone)
                }
            }

            impl StepSound {
                pub fn walk(self) -> assets::Sound {
                    assets::Sound(self.0.walk().0)
                }
                pub fn destroy(self) -> assets::Sound {
                    assets::Sound(self.0.destroy().0)
                }
                pub fn volume(self) -> f32 {
                    self.0.volume()
                }
                pub fn pitch(self) -> f32 {
                    self.0.pitch()
                }
            }

            pub trait MaterialExt {
                fn isSolid(self) -> bool;
            }

            impl MaterialExt for Material {
                fn isSolid(self) -> bool {
                    self.is_solid()
                }
            }

            pub fn signPostFacingFromYaw(yaw: f32) -> u8 {
                rosebed_block::block::sign_post_facing_from_yaw(yaw)
            }
            pub fn furnaceFacingFromYaw(yaw: f32) -> u8 {
                rosebed_block::block::furnace_facing_from_yaw(yaw)
            }
            pub fn dispenserFacingFromYaw(yaw: f32) -> u8 {
                rosebed_block::block::dispenser_facing_from_yaw(yaw)
            }
            pub fn stairsFacingFromYaw(yaw: f32) -> u8 {
                rosebed_block::block::stairs_facing_from_yaw(yaw)
            }
            pub fn pumpkinFacingFromYaw(yaw: f32) -> u8 {
                rosebed_block::block::pumpkin_facing_from_yaw(yaw)
            }
            pub fn bedIsOccupied(meta: u8) -> bool {
                rosebed_block::block::bed_is_occupied(meta)
            }
        }

        pub use block::{Block, BlockExt, BlockIds, MaterialExt};

        pub mod chunk {
            //! Adapter over `rosebed-chunk`: the chunk column itself is the real
            //! port. Only the Zig-era names (`width`, `height`,
            //! `getTemperature`, `getHumidity`) are kept as aliases.
            pub use rosebed_chunk::chunk::Chunk;

            pub const width: i32 = rosebed_chunk::chunk::WIDTH as i32;
            pub const height: i32 = rosebed_chunk::chunk::HEIGHT as i32;

            /// Zig-era accessor names for the real chunk methods.
            pub trait ChunkExt {
                fn getTemperature(&self, lx: u32, lz: u32) -> f32;
                fn getHumidity(&self, lx: u32, lz: u32) -> f32;
            }

            impl ChunkExt for Chunk {
                fn getTemperature(&self, lx: u32, lz: u32) -> f32 {
                    self.get_temperature(lx, lz)
                }
                fn getHumidity(&self, lx: u32, lz: u32) -> f32 {
                    self.get_humidity(lx, lz)
                }
            }
        }

        pub use chunk::{Chunk, ChunkExt};

        // The canonical dimension enum lives in `rosebed-core`; the
        // client-specific numbers (coordinate scale, ambient light, fog) stay
        // here as extension helpers, as the shared type documents.
        pub use rosebed_core::world::dimension::Dimension;

        pub trait DimensionExt {
            fn coordinateScale(self) -> f64;
            fn hasSky(self) -> bool;
            fn ambientLight(self) -> f32;
            fn fogColor(self) -> [f32; 3];
            fn regionPath(self) -> &'static str;
        }

        impl DimensionExt for Dimension {
            fn coordinateScale(self) -> f64 {
                match self {
                    Dimension::Overworld => 1.0,
                    Dimension::Nether => 8.0,
                }
            }

            fn hasSky(self) -> bool {
                self.has_sky()
            }

            fn ambientLight(self) -> f32 {
                match self {
                    Dimension::Overworld => 0.05,
                    Dimension::Nether => 0.1,
                }
            }

            fn fogColor(self) -> [f32; 3] {
                match self {
                    Dimension::Overworld => [0.7529412, 0.84705883, 1.0],
                    Dimension::Nether => [0.2, 0.03, 0.03],
                }
            }

            fn regionPath(self) -> &'static str {
                self.region_path()
            }
        }

        pub const nether_handle: Dimension = Dimension::Nether;

        /// The world container is the real `rosebed-world` port.
        pub use rosebed_world::world::World;

        /// Mirror of `world.Dimension.nether.coordinateScale()`.
        pub struct NetherHandle;

        impl NetherHandle {
            pub fn coordinateScale(self) -> f64 {
                Dimension::Nether.coordinateScale()
            }
        }

        fn toTerrainDimension(dimension: Dimension) -> rosebed_terrain::generator::Dimension {
            match dimension {
                Dimension::Overworld => rosebed_terrain::generator::Dimension::Overworld,
                Dimension::Nether => rosebed_terrain::generator::Dimension::Nether,
            }
        }

        fn fromTerrainDimension(dimension: rosebed_terrain::generator::Dimension) -> Dimension {
            match dimension {
                rosebed_terrain::generator::Dimension::Overworld => Dimension::Overworld,
                rosebed_terrain::generator::Dimension::Nether => Dimension::Nether,
            }
        }

        /// Adapter over the real `rosebed-terrain` generator. `rosebed-world`
        /// asks generators for a shape, a decoration pass and a climate
        /// sample through its own `Generator` trait; the real terrain
        /// generator is written against `rosebed-terrain`'s minimal
        /// `World`/`Chunk` shims (it sits below `rosebed-world`), so this
        /// wrapper copies the chunk state across the seam. No generation or
        /// decoration logic is duplicated.
        pub struct Generator {
            inner: rosebed_terrain::generator::Generator,
        }

        impl Default for Generator {
            fn default() -> Generator {
                Generator {
                    inner: rosebed_terrain::generator::Generator::new(
                        rosebed_terrain::generator::Dimension::Overworld,
                        0,
                    ),
                }
            }
        }

        impl Generator {
            pub fn init(_gpa: Gpa, which: Dimension, seed: i64) -> Result<Generator> {
                Ok(Generator {
                    inner: rosebed_terrain::generator::Generator::new(
                        toTerrainDimension(which),
                        seed,
                    ),
                })
            }

            pub fn deinit(self: Generator, _gpa: Gpa) {}

            pub fn dimension(&self) -> Dimension {
                fromTerrainDimension(self.inner.dimension())
            }

            pub fn worldSeed(self: &Generator) -> i64 {
                self.inner.world_seed()
            }

            pub fn temperatureAt(self: &Generator, x: i32, z: i32) -> f64 {
                self.inner.temperature_at(x, z)
            }
        }

        impl rosebed_world::generator_shim::Generator for Generator {
            fn generate_shape(&mut self, chunk: &mut Chunk) {
                let mut shim = rosebed_terrain::shim::chunk::Chunk::new(chunk.x, chunk.z);
                self.inner.generate_shape(&mut shim);
                *chunk = (*shim).clone();
            }

            fn decorate_chunk(&mut self, world: &mut World, chunk_x: i32, chunk_z: i32) {
                // `step_decoration` guarantees the 3x3 neighbourhood exists;
                // only that slice travels across the seam.
                let mut mirror = rosebed_terrain::shim::world::World::new();
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        let Some(chunk) = world.get_chunk(chunk_x + dx, chunk_z + dz) else {
                            continue;
                        };
                        let target = mirror.create_chunk(chunk_x + dx, chunk_z + dz);
                        **target = chunk.clone();
                    }
                }
                self.inner.decorate_chunk(&mut mirror, chunk_x, chunk_z);
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        let Some(source) = mirror.get_chunk(chunk_x + dx, chunk_z + dz) else {
                            continue;
                        };
                        if let Some(target) = world.get_chunk_mut(chunk_x + dx, chunk_z + dz) {
                            *target = (**source).clone();
                        }
                    }
                }
            }

            fn sample_climate(&mut self, x: i32, z: i32) -> rosebed_worldgen::climate::Sample {
                self.inner.sample_climate(x, z)
            }
        }

        pub mod light {
            use super::*;
            use crate::app::shim::*;

            /// The real brightness table (`[f32; 16]`, matching the real
            /// world's `brightness` field).
            pub fn brightnessTable(ambient: f32) -> [f32; 16] {
                rosebed_light::light::brightness_table(ambient)
            }

            /// Adapter over the real light engine. `rosebed_light::brightness_at`
            /// takes the light crate's own `World` container (it cannot name
            /// `rosebed_world::World`: `rosebed-world` depends on it), so this
            /// reads the same stored levels from the real world and indexes the
            /// real table exactly as `light.zig`'s `brightnessAt` does.
            pub fn brightnessAt(world_map: &World, pos: BlockPos, minimum: u8) -> f32 {
                let sky = world_map
                    .get_sky_light(pos)
                    .saturating_sub(world_map.skylight_subtracted);
                let level = sky.max(world_map.get_block_light(pos)).max(minimum).min(15);
                world_map.brightness[level as usize]
            }
        }

        pub mod RegionFile {
            use super::*;
            use crate::app::shim::*;

            /// Signature adapter over the ported `unix_milliseconds()`.
            pub fn unixMilliseconds(_io: Io) -> i64 {
                rosebed_core::world::region_file::RegionFile::unix_milliseconds()
            }
        }

        pub mod save {
            //! Adapter over the real `rosebed-save` port. The app keeps the
            //! Zig-era camelCase entry points, but the world folder, level
            //! payload and player state are the real types.
            use super::*;
            use crate::app::shim::*;

            pub use rosebed_save::save::{
                InventoryEntry, LevelInfo, PlayerState, Save, Summary,
                MAX_NAME_LEN as max_name_len,
            };

            pub fn openSavesDir(base: &std::path::Path) -> Result<std::path::PathBuf> {
                Ok(rosebed_save::save::open_saves_dir(base)?)
            }

            pub fn open(saves_dir: &std::path::Path, folder: &str) -> Result<Save> {
                Ok(rosebed_save::save::open(saves_dir, folder)?)
            }

            pub fn list(saves_dir: &std::path::Path) -> Result<Vec<Summary>> {
                Ok(rosebed_save::save::list(saves_dir)?)
            }

            pub fn deleteWorld(saves_dir: &std::path::Path, folder: &str) -> Result<()> {
                rosebed_save::save::delete_world(saves_dir, folder)?;
                Ok(())
            }

            pub fn sanitizeFolderName<'a>(
                buffer: &'a mut [u8; max_name_len],
                name: &[u8],
            ) -> &'a [u8] {
                rosebed_save::save::sanitize_folder_name(buffer, name)
            }

            pub fn unusedFolderName(
                saves_dir: &std::path::Path,
                name: &[u8],
            ) -> Result<Vec<u8>> {
                let name = String::from_utf8_lossy(name);
                Ok(rosebed_save::save::unused_folder_name(saves_dir, &name)?.into_bytes())
            }

            /// `rosebed-save` stores the dimension in the terrain generator's
            /// enum; convert the canonical one at the seam.
            pub fn toGeneratorDimension(dimension: Dimension) -> rosebed_terrain::generator::Dimension {
                match dimension {
                    Dimension::Overworld => rosebed_terrain::generator::Dimension::Overworld,
                    Dimension::Nether => rosebed_terrain::generator::Dimension::Nether,
                }
            }

            pub fn fromGeneratorDimension(
                dimension: rosebed_terrain::generator::Dimension,
            ) -> Dimension {
                match dimension {
                    rosebed_terrain::generator::Dimension::Overworld => Dimension::Overworld,
                    rosebed_terrain::generator::Dimension::Nether => Dimension::Nether,
                }
            }
        }

        pub mod map {
            use super::*;
            use crate::app::shim::*;

            pub use rosebed_map::map::{MapData, Marker, default_scale};

            pub struct ViewerState {
                pub id: game::EntityId,
                pub x: f64,
                pub z: f64,
                pub dimension: Dimension,
                pub alive: bool,
                pub holding: bool,
            }

            /// The map crate keeps its own `Dimension` copy (it cannot depend
            /// on anything above it); convert the canonical one at the seam.
            pub fn mapDimension(dimension: Dimension) -> rosebed_map::map::Dimension {
                rosebed_map::map::Dimension::from_i8(dimension.as_i8()).unwrap_or_default()
            }

            /// Build the map crate's minimal world view out of the real
            /// world's chunk storage so `MapData::update_colors` can sample it.
            fn mapWorld(world_map: &World) -> rosebed_map::map::World {
                let mut mirror = rosebed_map::map::World::new();
                for (&coord, chunk) in &world_map.chunks {
                    let target = mirror.create_chunk(coord.x, coord.z);
                    for x in 0..rosebed_map::map::chunk_width {
                        for z in 0..rosebed_map::map::chunk_width {
                            let mut top = 0u8;
                            for y in 0..rosebed_map::map::chunk_height {
                                let id = chunk.get_block(x, y, z);
                                if id == Block::AIR {
                                    continue;
                                }
                                top = y as u8;
                                target.set_block(x, y, z, rosebed_map::map::Block::from_id(id.id()));
                            }
                            target.set_height_value(x, z, top);
                        }
                    }
                }
                mirror
            }

            pub trait MapDataExt {
                fn markDirty(&mut self);
                fn updateMarkers(
                    &mut self,
                    gpa: Gpa,
                    yaw: f32,
                    viewers: &[ViewerState],
                ) -> Result<()>;
                fn updateColors(&mut self, world_map: &World, dimension: Dimension, x: f64, z: f64);
            }

            impl MapDataExt for MapData {
                fn markDirty(&mut self) {
                    self.mark_dirty();
                }

                fn updateMarkers(
                    &mut self,
                    _gpa: Gpa,
                    yaw: f32,
                    viewers: &[ViewerState],
                ) -> Result<()> {
                    let states: Vec<rosebed_map::map::ViewerState> = viewers
                        .iter()
                        .map(|viewer| rosebed_map::map::ViewerState {
                            id: viewer.id as u32,
                            x: viewer.x,
                            z: viewer.z,
                            dimension: mapDimension(viewer.dimension),
                            alive: viewer.alive,
                            holding: viewer.holding,
                        })
                        .collect();
                    self.update_markers(yaw, &states);
                    Ok(())
                }

                fn updateColors(&mut self, world_map: &World, dimension: Dimension, x: f64, z: f64) {
                    let mirror = mapWorld(world_map);
                    self.update_colors(&mirror, mapDimension(dimension), x, z);
                }
            }
        }

        pub use map::MapDataExt;

        pub mod furnace {
            // The world owns the real tile entity; this module re-exports it
            // so the app's container screens keep their `world::furnace` name.
            pub use rosebed_world::tile_shims::furnace::{
                Furnace, cook_ticks, id_key, slot_count, stack_limit,
            };
        }

        pub mod dispenser {
            pub use rosebed_world::tile_shims::dispenser::{
                Dispenser, id_key, slot_count, stack_limit,
            };
        }

        pub mod chest {
            pub use rosebed_world::tile_shims::chest::{Chest, id_key, slot_count, stack_limit};

            /// The container screen counts rows as a byte.
            pub const rows: u8 = 3;
        }

        pub mod sign {
            pub use rosebed_world::tile_shims::sign::{Sign, line_count, max_line_length};
        }

        pub mod jukebox {
            pub use rosebed_world::tile_shims::jukebox::Jukebox;
        }

        pub mod piston {
            pub use rosebed_world::tile_shims::piston::Moving;
        }

        pub mod note {
            use super::*;

            pub use rosebed_world::tile_shims::note::{Instrument, Note, pitch_of};

            // PORT-STUB: the note-block behavior lives in `rosebed-world`'s
            // `on_block_added`/`play_note_at` path now; these two hooks keep
            // the Zig call shape for the app's interaction code.
            pub fn onPunched(_world: &mut World, _pos: BlockPos) -> Result<()> {
                Ok(())
            }

            pub fn onActivated(_world: &mut World, _pos: BlockPos, _id: Block) -> Result<bool> {
                Ok(false)
            }
        }

        pub mod tnt {
            // PORT-STUB: the real `tnt.zig` port lives in `rosebed-bed-tnt`,
            // which is typed to its own `World` shim.
            use super::*;
            use crate::app::shim::*;

            pub fn markLit(_world: &mut World, _pos: BlockPos) {}

            pub fn isLit(meta: u8) -> bool {
                meta & 0x1 != 0
            }

            pub fn primeByPlayer(_world: &mut World, _pos: BlockPos) -> Result<()> {
                Ok(())
            }
        }

        pub mod block_update {
            // PORT-STUB: `rosebed-block-update` is typed to its own
            // `shims::world::World`/`shims::block::Block`, not the shared
            // `rosebed-world` types, so these stay inert adapters until that
            // crate accepts the real ones.
            use super::*;
            use crate::app::shim::*;

            pub struct Target {
                pub pos: BlockPos,
                pub face: Side,
            }

            pub fn toggleDoor(_world: &mut World, _pos: BlockPos) -> Result<()> {
                Ok(())
            }

            pub fn toggleTrapdoor(_world: &mut World, _pos: BlockPos) -> Result<()> {
                Ok(())
            }

            pub fn placementTarget(_world: &World, pos: BlockPos, face: Side) -> Target {
                let offset = match face {
                    Side::Down => BlockPos::new(0, -1, 0),
                    Side::Up => BlockPos::new(0, 1, 0),
                    Side::North => BlockPos::new(0, 0, -1),
                    Side::South => BlockPos::new(0, 0, 1),
                    Side::West => BlockPos::new(-1, 0, 0),
                    Side::East => BlockPos::new(1, 0, 0),
                };
                Target {
                    pos: pos.offset(offset.x, offset.y, offset.z),
                    face,
                }
            }

            pub fn canPlaceOnSide(_world: &World, _pos: BlockPos, _id: Block, _face: Side) -> bool {
                true
            }

            pub fn placementMetadata(
                _world: &World,
                _pos: BlockPos,
                _id: Block,
                _face: Side,
                block_meta: u8,
            ) -> u8 {
                block_meta
            }

            pub fn mergeSlabBelow(_world: &mut World, _pos: BlockPos) -> Result<bool> {
                Ok(false)
            }

            pub struct Pillow {
                pub at: [i32; 3],
                pub metadata: u8,
            }

            pub fn bedPillowAt(_world: &mut World, pos: BlockPos) -> Option<Pillow> {
                Some(Pillow {
                    at: [pos.x, pos.y, pos.z],
                    metadata: 0,
                })
            }

            pub fn bedRespawnSpot(_world: &mut World, _pos: BlockPos, _yaw: f32) -> Option<[i32; 3]> {
                None
            }

            pub fn setBedOccupied(_world: &mut World, _pos: BlockPos, _occupied: bool) -> Result<()> {
                Ok(())
            }
        }

        pub mod redstone {
            // PORT-STUB: `rosebed-redstone` is typed to its own `World` shim;
            // bridging it would copy the whole world state per call.
            use super::*;
            use crate::app::shim::*;

            pub fn activate(_world: &mut World, _pos: BlockPos) -> Result<bool> {
                Ok(false)
            }

            pub fn onBlockPlaced(
                _world: &mut World,
                _pos: BlockPos,
                _id: Block,
                _player: Vec3,
                _yaw: f32,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod portal {
            // PORT-STUB: `rosebed-nether::portal` is typed to its own `World`
            // shim; bridging it would copy the whole world state per call.
            use super::*;
            use crate::app::shim::*;

            pub fn placeInto(_world: &mut World, from: Vec3) -> Result<Vec3> {
                Ok(from)
            }

            pub fn spansX(_world: &World, _pos: BlockPos) -> bool {
                false
            }
        }

        // The chunk coordinate and the decoration step are the real
        // `rosebed-world` types now.
        pub use rosebed_world::world::{AuxSfx, ChestPair, ChunkCoord, DecorateStep};

        pub use jukebox::Jukebox;

        /// Convert a real world stack into the app's carried-stack type.
        pub fn toAppStack(stack: rosebed_world::stack_shim::Stack) -> Stack {
            Stack {
                id: match stack.id {
                    rosebed_world::stack_shim::Id::Block(id) => StackId::Block(id),
                    rosebed_world::stack_shim::Id::Item(id) => StackId::Item(id),
                },
                count: stack.count,
                meta: stack.meta,
            }
        }

        /// Convert an app stack into the real world stack type.
        pub fn fromAppStack(stack: Stack) -> rosebed_world::stack_shim::Stack {
            rosebed_world::stack_shim::Stack {
                id: match stack.id {
                    StackId::Block(id) => rosebed_world::stack_shim::Id::Block(id),
                    StackId::Item(id) => rosebed_world::stack_shim::Id::Item(id),
                },
                count: stack.count,
                meta: stack.meta,
            }
        }

        /// Convert a real world tile stack into the app's carried-stack type.
        pub fn toAppStacks<const N: usize>(
            items: &[Option<rosebed_world::stack_shim::Stack>; N],
        ) -> Vec<Option<Stack>> {
            items.iter().map(|stack| stack.map(toAppStack)).collect()
        }

        /// Zig-era method names over the real `World` API.
        pub trait WorldExt {
            fn getBlock(&self, pos: BlockPos) -> Block;
            fn getBlockMetadata(&self, pos: BlockPos) -> u8;
            fn setBlockWithNotify(&mut self, pos: BlockPos, id: Block) -> Result<()>;
            fn setBlockAndMetadataWithNotify(
                &mut self,
                pos: BlockPos,
                id: Block,
                meta: u8,
            ) -> Result<()>;
            fn setBlockMetadataWithNotify(&mut self, pos: BlockPos, meta: u8) -> Result<()>;
            fn getChunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk>;
            fn playSoundEffect(&mut self, at: Vec3, sound: assets::Sound, volume: f32, pitch: f32);
            fn playFizzAt(&mut self, pos: BlockPos);
            fn playAuxSfx(&mut self, effect: AuxSfx, pos: BlockPos, data: i32);
            fn onBlockHit(&mut self, pos: BlockPos, face: Side);
            fn removeSign(&mut self, pos: BlockPos) -> Option<sign::Sign>;
            fn removeNote(&mut self, pos: BlockPos) -> Option<note::Note>;
            fn removeFurnace(&mut self, pos: BlockPos) -> Option<furnace::Furnace>;
            fn removeDispenser(&mut self, pos: BlockPos) -> Option<dispenser::Dispenser>;
            fn removeJukebox(&mut self, pos: BlockPos) -> Option<Jukebox>;
            fn addFurnace(&mut self, pos: BlockPos) -> Result<&mut furnace::Furnace>;
            fn addDispenser(&mut self, pos: BlockPos) -> Result<&mut dispenser::Dispenser>;
            fn addChest(&mut self, pos: BlockPos) -> Result<&mut chest::Chest>;
            fn addSign(&mut self, pos: BlockPos) -> Result<&mut sign::Sign>;
            fn chestIsBlocked(&mut self, pos: BlockPos) -> bool;
            fn chestPairAt(&mut self, pos: BlockPos) -> ChestPair;
            fn chestAt(&mut self, pos: BlockPos) -> Option<&mut chest::Chest>;
            fn dispenserAt(&mut self, pos: BlockPos) -> Option<&mut dispenser::Dispenser>;
            fn furnaceAt(&mut self, pos: BlockPos) -> Option<&mut furnace::Furnace>;
            fn signAt(&mut self, pos: BlockPos) -> Option<&mut sign::Sign>;
            fn canPlaceChestAt(&mut self, pos: BlockPos) -> bool;
            fn saveDirtyMaps(&mut self) -> Result<()>;
            fn saveLoadedChunks(&mut self) -> Result<()>;
            fn beginSaveRound(&mut self);
            fn saveQueuedChunks(&mut self, limit: usize) -> Result<usize>;
            fn mapData(&mut self, id: i16) -> Result<&mut map::MapData>;
            fn nextMapId(&mut self) -> Result<i16>;
            fn setTime(&mut self, time: i64);
            fn celestialAngle(&self, partial: f32) -> f64;
            fn findTopSolidBlock(&self, x: i32, z: i32) -> i32;
            fn biomeAt(&self, x: i32, z: i32) -> rosebed_worldgen::biome::Biome;
            fn isDecorated(&self, chunk_x: i32, chunk_z: i32) -> bool;
            fn stepDecorate(
                &mut self,
                generator: &mut Generator,
                chunk_x: i32,
                chunk_z: i32,
            ) -> DecorateStep;
            fn ensureDecorated(&mut self, generator: &mut Generator, chunk_x: i32, chunk_z: i32);
            fn tick(&mut self);
        }

        impl WorldExt for World {
            fn getBlock(&self, pos: BlockPos) -> Block {
                self.get_block(pos)
            }

            fn getBlockMetadata(&self, pos: BlockPos) -> u8 {
                self.get_block_metadata(pos)
            }

            fn setBlockWithNotify(&mut self, pos: BlockPos, id: Block) -> Result<()> {
                self.set_block_with_notify(pos, id);
                Ok(())
            }

            fn setBlockAndMetadataWithNotify(
                &mut self,
                pos: BlockPos,
                id: Block,
                meta: u8,
            ) -> Result<()> {
                self.set_block_and_metadata_with_notify(pos, id, meta);
                Ok(())
            }

            fn setBlockMetadataWithNotify(&mut self, pos: BlockPos, meta: u8) -> Result<()> {
                self.set_block_metadata_with_notify(pos, meta);
                Ok(())
            }

            fn getChunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
                self.get_chunk(chunk_x, chunk_z)
            }

            fn playSoundEffect(&mut self, at: Vec3, sound: assets::Sound, volume: f32, pitch: f32) {
                self.play_sound_effect(
                    at,
                    rosebed_world::assets_shim::Sound { key: sound.0 },
                    volume,
                    pitch,
                );
            }

            fn playFizzAt(&mut self, pos: BlockPos) {
                self.play_fizz_at(pos);
            }

            fn playAuxSfx(&mut self, effect: AuxSfx, pos: BlockPos, data: i32) {
                self.play_aux_sfx(effect, pos, data);
            }

            fn onBlockHit(&mut self, pos: BlockPos, face: Side) {
                self.on_block_hit(pos, face);
            }

            fn removeSign(&mut self, pos: BlockPos) -> Option<sign::Sign> {
                self.remove_sign(pos)
            }

            fn removeNote(&mut self, pos: BlockPos) -> Option<note::Note> {
                self.remove_note(pos)
            }

            fn removeFurnace(&mut self, pos: BlockPos) -> Option<furnace::Furnace> {
                self.remove_furnace(pos)
            }

            fn removeDispenser(&mut self, pos: BlockPos) -> Option<dispenser::Dispenser> {
                self.remove_dispenser(pos)
            }

            fn removeJukebox(&mut self, pos: BlockPos) -> Option<Jukebox> {
                self.remove_jukebox(pos)
            }

            fn addFurnace(&mut self, pos: BlockPos) -> Result<&mut furnace::Furnace> {
                Ok(self.add_furnace(pos))
            }

            fn addDispenser(&mut self, pos: BlockPos) -> Result<&mut dispenser::Dispenser> {
                Ok(self.add_dispenser(pos))
            }

            fn addChest(&mut self, pos: BlockPos) -> Result<&mut chest::Chest> {
                Ok(self.add_chest(pos))
            }

            fn addSign(&mut self, pos: BlockPos) -> Result<&mut sign::Sign> {
                Ok(self.add_sign(pos))
            }

            fn chestIsBlocked(&mut self, pos: BlockPos) -> bool {
                self.chest_is_blocked(pos)
            }

            fn chestPairAt(&mut self, pos: BlockPos) -> ChestPair {
                self.chest_pair_at(pos)
            }

            fn chestAt(&mut self, pos: BlockPos) -> Option<&mut chest::Chest> {
                self.chest_at(pos)
            }

            fn dispenserAt(&mut self, pos: BlockPos) -> Option<&mut dispenser::Dispenser> {
                self.dispenser_at(pos)
            }

            fn furnaceAt(&mut self, pos: BlockPos) -> Option<&mut furnace::Furnace> {
                self.furnace_at(pos)
            }

            fn signAt(&mut self, pos: BlockPos) -> Option<&mut sign::Sign> {
                self.sign_at(pos)
            }

            fn canPlaceChestAt(&mut self, pos: BlockPos) -> bool {
                self.can_place_chest_at(pos)
            }

            fn saveDirtyMaps(&mut self) -> Result<()> {
                self.save_dirty_maps().map_err(|_| Error::Io)
            }

            fn saveLoadedChunks(&mut self) -> Result<()> {
                self.save_loaded_chunks().map_err(|_| Error::Io)
            }

            fn beginSaveRound(&mut self) {
                self.begin_save_round();
            }

            fn saveQueuedChunks(&mut self, limit: usize) -> Result<usize> {
                self.save_queued_chunks(limit).map_err(|_| Error::Io)
            }

            fn mapData(&mut self, id: i16) -> Result<&mut map::MapData> {
                Ok(self.map_data(id))
            }

            fn nextMapId(&mut self) -> Result<i16> {
                Ok(self.next_map_id())
            }

            fn setTime(&mut self, time: i64) {
                self.set_time(time);
            }

            fn celestialAngle(&self, partial: f32) -> f64 {
                self.celestial_angle(partial) as f64
            }

            fn findTopSolidBlock(&self, x: i32, z: i32) -> i32 {
                self.find_top_solid_block(x, z)
            }

            fn biomeAt(&self, x: i32, z: i32) -> rosebed_worldgen::biome::Biome {
                self.biome_at(x, z)
            }

            fn isDecorated(&self, chunk_x: i32, chunk_z: i32) -> bool {
                self.is_decorated(chunk_x, chunk_z)
            }

            fn stepDecorate(
                &mut self,
                generator: &mut Generator,
                chunk_x: i32,
                chunk_z: i32,
            ) -> DecorateStep {
                self.step_decorate(generator, chunk_x, chunk_z)
            }

            fn ensureDecorated(&mut self, generator: &mut Generator, chunk_x: i32, chunk_z: i32) {
                self.ensure_decorated(generator, chunk_x, chunk_z);
            }

            fn tick(&mut self) {
                self.tick_weather();
                self.tick_updates();
                self.tick_furnaces();
                self.tick_pistons();
            }
        }
    }

    /// Game facade.
    ///
    /// Real ports: `Level`/`LevelExt` entry points (`rosebed-level`),
    /// `Player` (`rosebed-player`), `Entity` (`rosebed-entity`), `Entities` and
    /// the per-kind entity handles (`rosebed-entities`), the mob registry
    /// (`rosebed-mobs`), `Difficulty` (`rosebed-world`) and
    /// `Inventory`/`ItemStack` (`rosebed-inventory`). The Zig-era names are
    /// kept by extension traits (`EntityExt`, `PlayerExt`, `EntitiesExt`,
    /// `MobExt`, `ParticleExt`, `MinecartExt`, `InventoryExt`).
    ///
    /// PORT-STUB: `achievements`, `stats`, `stats_file`, `options_file` and
    /// `Settings` - the real `rosebed-achievements`, `rosebed-stats` and
    /// `rosebed-settings` ports exist but their ids/keys are a superset with
    /// different names, and `Settings` is threaded through every UI screen, so
    /// they are kept as-is this round.
    pub mod game {
        use super::*;
        use crate::app::shim::*;

        /// The real entity id (`u32`) from `rosebed-entity`.
        pub use rosebed_entity::entity::Id as EntityId;

        // The world difficulty is the real `rosebed-world` enum; its `next`
        // cycles through all four values like the Zig port.
        pub use rosebed_world::world::Difficulty;

        /// The real `rosebed-entity` port of `src/game/Entity.zig`.
        pub use rosebed_entity::entity::Entity;

        /// Zig-era names over the real `Entity`. The data model, `init`,
        /// `bounding_box`, `light_sample_position`, `render_position` and the
        /// movement helpers are the real port; only the historical names the
        /// app code uses are mapped here.
        pub trait EntityExt {
            const no_id: EntityId;
            fn boundingBox(&self) -> rosebed_core::math::Aabb;
            fn renderPosition(&self, partial: f32) -> Vec3;
            fn lightSamplePosition(&self) -> [i32; 3];
        }

        impl EntityExt for Entity {
            const no_id: EntityId = rosebed_entity::entity::NO_ID;

            fn boundingBox(&self) -> rosebed_core::math::Aabb {
                self.bounding_box()
            }

            fn renderPosition(&self, partial: f32) -> Vec3 {
                self.render_position(partial)
            }

            fn lightSamplePosition(&self) -> [i32; 3] {
                self.light_sample_position()
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum PortalTick {
            none,
            trigger,
            travel,
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum SleepResult {
            ok,
            not_possible_now,
            other,
        }

        /// The real `rosebed-player` port of `src/game/Player.zig`.
        pub use rosebed_player::player::Player;

        /// Zig-era names over the real `Player`.
        ///
        /// The player itself (movement, inventory, health, sleeping, portals,
        /// camera matrices) is the real port; this trait only keeps the Zig
        /// spelling and adapts the handful of types that differ at the seam
        /// (the portal/sleep result enums and the achievement set).
        pub trait PlayerExt {
            const width: f64;
            const height: f64;
            const eye_height: f64;

            fn isMovementBlocked(&self) -> bool;
            fn isDead(&self) -> bool;
            fn tickRidden(&mut self, world_map: &mut World, strafe: f32, forward: f32);
            fn tickSwing(&mut self);
            fn tickSleep(&mut self);
            fn tickSleepWake(&mut self, world_map: &mut World) -> Result<bool>;
            fn tickPortal(&mut self) -> PortalTick;
            fn eyePosition(&self) -> Vec3;
            fn sleepInBedAt(
                &mut self,
                world_map: &mut World,
                dimension: Dimension,
                pos: BlockPos,
            ) -> SleepResult;
            fn hurtMatrix(&self, partial: f32) -> Mat4;
            fn bobMatrix(&self, partial: f32) -> Mat4;
            fn cameraRotation(&self, world_map: &World) -> Mat4;
            fn viewRotation(&self) -> Mat4;
            fn portalMatrix(&self, partial: f32, tick_count: u64) -> Mat4;
            fn thirdPersonDistance(&self, world_map: &World, partial: f32) -> f64;
            fn renderEyePosition(&self, partial: f32) -> Vec3;
            fn sleepEyePosition(&self, partial: f32) -> Vec3;
            fn moveDirection(&self, strafe: f32, forward: f32) -> [f32; 3];
            fn swingProgress(&self, partial: f32) -> f32;
            fn isSubmerged(&self, world_map: &World) -> bool;
            fn isEyeInLava(&self, world_map: &World) -> bool;
            fn isInsideOpaqueBlock(&self, world_map: &World) -> bool;
            fn portalOverlay(&self, partial: f32) -> f32;
            fn digSpeedFactor(&self, world_map: &World) -> f32;
            fn anchorY(&self) -> f64;
            fn swingItem(&mut self);
            fn takeEarned(&mut self) -> std::vec::IntoIter<achievements::Id>;
        }

        impl PlayerExt for Player {
            const width: f64 = rosebed_player::player::WIDTH;
            const height: f64 = rosebed_player::player::HEIGHT;
            const eye_height: f64 = rosebed_player::player::EYE_HEIGHT;

            fn isMovementBlocked(&self) -> bool {
                self.is_movement_blocked()
            }

            fn isDead(&self) -> bool {
                self.is_dead()
            }

            fn tickRidden(&mut self, world_map: &mut World, strafe: f32, forward: f32) {
                self.tick_ridden(world_map, strafe, forward)
            }

            fn tickSwing(&mut self) {
                self.tick_swing()
            }

            fn tickSleep(&mut self) {
                self.tick_sleep()
            }

            fn tickSleepWake(&mut self, world_map: &mut World) -> Result<bool> {
                self.tick_sleep_wake(world_map).map_err(|_| Error::Other)
            }

            fn tickPortal(&mut self) -> PortalTick {
                match self.tick_portal() {
                    rosebed_player::player::PortalStep::None => PortalTick::none,
                    rosebed_player::player::PortalStep::Trigger => PortalTick::trigger,
                    rosebed_player::player::PortalStep::Travel => PortalTick::travel,
                }
            }

            fn eyePosition(&self) -> Vec3 {
                self.eye_position()
            }

            fn sleepInBedAt(
                &mut self,
                world_map: &mut World,
                dimension: Dimension,
                pos: BlockPos,
            ) -> SleepResult {
                let dimension = match dimension {
                    Dimension::Overworld => rosebed_player::shims::world::Dimension::Overworld,
                    Dimension::Nether => rosebed_player::shims::world::Dimension::Nether,
                };
                match self.sleep_in_bed_at(world_map, dimension, pos) {
                    rosebed_player::player::SleepStatus::Ok => SleepResult::ok,
                    rosebed_player::player::SleepStatus::NotPossibleNow => {
                        SleepResult::not_possible_now
                    }
                    _ => SleepResult::other,
                }
            }

            fn hurtMatrix(&self, partial: f32) -> Mat4 {
                self.hurt_matrix(partial)
            }

            fn bobMatrix(&self, partial: f32) -> Mat4 {
                self.bob_matrix(partial)
            }

            fn cameraRotation(&self, world_map: &World) -> Mat4 {
                self.camera_rotation(world_map)
            }

            fn viewRotation(&self) -> Mat4 {
                self.view_rotation()
            }

            fn portalMatrix(&self, partial: f32, tick_count: u64) -> Mat4 {
                self.portal_matrix(partial, tick_count)
            }

            fn thirdPersonDistance(&self, world_map: &World, partial: f32) -> f64 {
                self.third_person_distance(world_map, partial)
            }

            fn renderEyePosition(&self, partial: f32) -> Vec3 {
                self.render_eye_position(partial)
            }

            fn sleepEyePosition(&self, partial: f32) -> Vec3 {
                self.sleep_eye_position(partial)
            }

            fn moveDirection(&self, strafe: f32, forward: f32) -> [f32; 3] {
                self.move_direction(strafe, forward)
            }

            fn swingProgress(&self, partial: f32) -> f32 {
                self.swing_progress(partial)
            }

            fn isSubmerged(&self, world_map: &World) -> bool {
                self.is_submerged(world_map)
            }

            fn isEyeInLava(&self, world_map: &World) -> bool {
                self.is_eye_in_lava(world_map)
            }

            fn isInsideOpaqueBlock(&self, world_map: &World) -> bool {
                self.is_inside_opaque_block(world_map)
            }

            fn portalOverlay(&self, partial: f32) -> f32 {
                self.portal_overlay(partial)
            }

            fn digSpeedFactor(&self, world_map: &World) -> f32 {
                self.dig_speed_factor(world_map)
            }

            fn anchorY(&self) -> f64 {
                self.anchor_y()
            }

            fn swingItem(&mut self) {
                self.swing_item()
            }

            fn takeEarned(&mut self) -> std::vec::IntoIter<achievements::Id> {
                // PORT-STUB: the real earned set is a fixed bit-set over the
                // full `rosebed-achievements` id list (no iterator), while the
                // client HUD/stats still key on the reduced local
                // `achievements::Id` enum. Map the ids that exist in both by
                // membership; the real player currently never records one.
                let earned = self.take_earned();
                let mut claimed = Vec::new();
                if earned.contains(rosebed_player::shims::achievements::Id::OpenInventory) {
                    claimed.push(achievements::Id::open_inventory);
                }
                if earned.contains(rosebed_player::shims::achievements::Id::MineWood) {
                    claimed.push(achievements::Id::getting_wood);
                }
                if earned.contains(rosebed_player::shims::achievements::Id::BuildWorkBench) {
                    claimed.push(achievements::Id::building_blocks);
                }
                if earned.contains(rosebed_player::shims::achievements::Id::OnARail) {
                    claimed.push(achievements::Id::on_a_rail);
                }
                if earned.contains(rosebed_player::shims::achievements::Id::FlyPig) {
                    claimed.push(achievements::Id::fly_pig);
                }
                if earned.contains(rosebed_player::shims::achievements::Id::KillEnemy) {
                    claimed.push(achievements::Id::kill_enemy);
                }
                claimed.into_iter()
            }
        }

        pub type ItemStack = world::Stack;

        // The carried inventory is the real `rosebed-inventory` port; the
        // Zig-era camelCase names the app calls stay in `InventoryExt`.
        pub use rosebed_inventory::inventory::{
            Inventory, armor_size, hotbar_size, max_stack_size, size,
        };

        pub trait InventoryExt {
            fn selectedStack(&self) -> Option<ItemStack>;
            fn addStack(&mut self, stack: Stack) -> u8;
            fn selectHotbar(&mut self, index: u8);
            fn cycleHotbar(&mut self, direction: i32);
            fn appendSaveEntries(
                &self,
                gpa: Gpa,
                entries: &mut Vec<world::save::InventoryEntry>,
            ) -> Result<()>;
            fn loadSaveEntries(&mut self, entries: &[world::save::InventoryEntry]);
        }

        impl InventoryExt for Inventory {
            fn selectedStack(&self) -> Option<ItemStack> {
                self.selected_stack()
            }

            fn addStack(&mut self, stack: Stack) -> u8 {
                self.add_stack(stack)
            }

            fn selectHotbar(&mut self, index: u8) {
                self.select_hotbar(index)
            }

            fn cycleHotbar(&mut self, direction: i32) {
                self.cycle_hotbar(direction)
            }

            fn appendSaveEntries(
                &self,
                _gpa: Gpa,
                entries: &mut Vec<world::save::InventoryEntry>,
            ) -> Result<()> {
                let mut real_entries = Vec::new();
                self.append_save_entries(&mut real_entries);
                for entry in real_entries {
                    entries.push(world::save::InventoryEntry {
                        slot: entry.slot,
                        id: entry.id,
                        count: entry.count,
                        damage: entry.damage,
                        key: entry.key,
                    });
                }
                Ok(())
            }

            fn loadSaveEntries(&mut self, entries: &[world::save::InventoryEntry]) {
                let real_entries: Vec<rosebed_inventory::inventory::InventoryEntry> = entries
                    .iter()
                    .map(|entry| rosebed_inventory::inventory::InventoryEntry {
                        slot: entry.slot,
                        id: entry.id,
                        count: entry.count,
                        damage: entry.damage,
                        key: entry.key,
                    })
                    .collect();
                self.load_save_entries(&real_entries);
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq, Default)]
        pub enum Click {
            #[default]
            left,
            right,
        }

        #[derive(Clone, Copy, PartialEq, Eq, Default)]
        pub enum SlotKind {
            #[default]
            normal,
            output,
            armor,
            craft_result,
        }

        #[derive(Default)]
        pub struct WindowSlot {
            pub stack: Option<ItemStack>,
            pub kind: SlotKind,
            pub armor: Option<world::item::ArmorSlot>,
        }

        pub struct AddSlot<'a> {
            pub stack: &'a Option<ItemStack>,
            pub kind: SlotKind,
            pub armor: Option<world::item::ArmorSlot>,
        }

        impl<'a> AddSlot<'a> {
            pub fn new(stack: &'a Option<ItemStack>) -> AddSlot<'a> {
                AddSlot {
                    stack,
                    kind: SlotKind::normal,
                    armor: None,
                }
            }

            pub fn kind(mut self, kind: SlotKind) -> AddSlot<'a> {
                self.kind = kind;
                self
            }

            pub fn armor(mut self, armor: world::item::ArmorSlot) -> AddSlot<'a> {
                self.armor = Some(armor);
                self
            }
        }

        #[derive(Default)]
        pub struct Outcome {
            pub thrown: Option<ItemStack>,
            pub crafted: Option<ItemStack>,
            pub smelted: Option<ItemStack>,
        }

        #[derive(Default)]
        pub struct Window {
            pub slots: Vec<WindowSlot>,
            pub grid: Vec<Option<ItemStack>>,
            pub grid_side: usize,
            pub store_count: usize,
            pub count: usize,
            pub minted_map: i16,
        }

        impl Window {
            pub const max_slots: usize = 90;
            pub const crafting_side: u8 = 2;
            pub const workbench_side: u8 = 3;

            pub fn add(&mut self, slot: AddSlot) {
                self.slots.push(WindowSlot {
                    stack: *slot.stack,
                    kind: slot.kind,
                    armor: slot.armor,
                });
                self.count = self.slots.len();
            }

            pub fn addStore(&mut self, store: &[Option<ItemStack>], _kind: world::block::Block) {
                self.store_count = store.len();
                for stack in store.iter() {
                    self.slots.push(WindowSlot {
                        stack: *stack,
                        kind: SlotKind::normal,
                        armor: None,
                    });
                }
                self.count = self.slots.len();
            }

            pub fn addGrid(&mut self, grid: &mut [Option<ItemStack>], side: u8) {
                self.grid = grid.to_vec();
                self.grid_side = side as usize;
            }

            pub fn addPlayer(&mut self, inventory: &Inventory) {
                for stack in inventory.slots.iter() {
                    self.slots.push(WindowSlot {
                        stack: *stack,
                        kind: SlotKind::normal,
                        armor: None,
                    });
                }
                self.count = self.slots.len();
            }

            pub fn stackAt(&self, index: usize) -> Option<ItemStack> {
                self.slots.get(index).and_then(|slot| slot.stack)
            }

            pub fn click(
                &mut self,
                index: i16,
                click_type: Click,
                shift: bool,
                held: &mut Option<ItemStack>,
            ) -> Outcome {
                let mut outcome = Outcome::default();
                if index < 0 || index as usize >= self.slots.len() {
                    return outcome;
                }
                let slot = &mut self.slots[index as usize];
                if shift {
                    if let Some(stack) = slot.stack.take() {
                        outcome.thrown = Some(stack);
                    }
                    return outcome;
                }
                match click_type {
                    Click::left => std::mem::swap(&mut slot.stack, held),
                    Click::right => {
                        if held.is_none() {
                            if let Some(mut stack) = slot.stack.take() {
                                stack.count = 1;
                                *held = Some(stack);
                            }
                        } else if let Some(mut stack) = *held {
                            if stack.count > 0 {
                                stack.count -= 1;
                                *held = if stack.count == 0 { None } else { Some(stack) };
                            }
                        }
                    }
                }
                if matches!(slot.kind, SlotKind::output | SlotKind::craft_result) {
                    outcome.crafted = slot.stack;
                }
                outcome
            }

            pub fn throwCarried(
                click_type: Click,
                held: &mut Option<ItemStack>,
            ) -> Option<ItemStack> {
                let mut stack = (*held)?;
                let thrown = match click_type {
                    Click::left => stack,
                    Click::right => {
                        stack.count = 1;
                        stack
                    }
                };
                stack.count -= thrown.count;
                *held = if stack.count == 0 { None } else { Some(stack) };
                Some(thrown)
            }
        }

        /// The real `rosebed-level` session hub.
        ///
        /// PORT-STUB: two of the hub's fields are the level crate's reduced
        /// local stubs - its `entities` manager only lists items/falling
        /// blocks/primed tnt/mobs/boats/minecarts/hooks, and its `generator`
        /// wrapper does not implement `rosebed_world`'s
        /// `generator_shim::Generator` which `stepDecorate`/`ensureDecorated`
        /// require. The app therefore keeps the real `rosebed-entities`
        /// manager and the terrain-generator adapter on `AppState` and drives
        /// those directly, while the hub owns the world, spawn, tick count and
        /// the session roster. Its occupants/roster are `Rc<RefCell<Player>>`
        /// refs, while the app owns one concrete `Player`, so `enter`/`leave`
        /// stay no-op adapters until that ownership is threaded through the
        /// client.
        pub use rosebed_level::level::Level;

        /// PORT-STUB: `Level.enter` takes `Rc<RefCell<Player>>` in the real
        /// hub; the app's single owned player cannot be handed in.
        pub fn enter_level(_level: &mut Level, _player: &mut Player) {}

        /// PORT-STUB: `Level.leave` takes a `PlayerRef` in the real hub.
        pub fn leave_level(_level: &mut Level, _player: &Player) {}

        /// The real `rosebed-mobs` registry, under the Zig-era lowercase ids.
        pub mod mob {
            pub use rosebed_mobs::mob::Id;

            /// `mob.zig`'s type id, spelled the way the app names it.
            pub type MobType = Id;

            pub const pig: Id = rosebed_mobs::mob::PIG;
            pub const cow: Id = rosebed_mobs::mob::COW;
            pub const sheep: Id = rosebed_mobs::mob::SHEEP;
            pub const chicken: Id = rosebed_mobs::mob::CHICKEN;
            pub const slime: Id = rosebed_mobs::mob::SLIME;
            pub const wolf: Id = rosebed_mobs::mob::WOLF;
            pub const ghast: Id = rosebed_mobs::mob::GHAST;
            pub const creeper: Id = rosebed_mobs::mob::CREEPER;
            pub const skeleton: Id = rosebed_mobs::mob::SKELETON;
            pub const spider: Id = rosebed_mobs::mob::SPIDER;
            pub const zombie: Id = rosebed_mobs::mob::ZOMBIE;
            pub const pig_zombie: Id = rosebed_mobs::mob::PIG_ZOMBIE;
            pub const squid: Id = rosebed_mobs::mob::SQUID;
            pub const giant: Id = rosebed_mobs::mob::GIANT;
        }

        /// The real `rosebed-entities` entity-manager types. The manager is
        /// built on the real `rosebed-entity`, `rosebed-animal`,
        /// `rosebed-vehicles`, `rosebed-projectiles` and `rosebed-entity-fx`
        /// ports; these are its public per-kind handles.
        pub use rosebed_entities::entities::shim::animal::Animal;
        pub use rosebed_entities::entities::Mob;

        /// Read-only access to a managed mob's heap-pinned body.
        pub trait MobExt {
            fn animal(&self) -> &Animal;
        }

        impl MobExt for Mob {
            fn animal(&self) -> &Animal {
                // SAFETY: the manager owns the boxed body for as long as the
                // entry stays in its list, and the app only reads it.
                unsafe { &*self.animal }
            }
        }

        // The per-kind entity handles of the real manager. Each is already the
        // real workspace port re-exported by `rosebed-entities`.
        pub use rosebed_entities::entities::shim::item_entity::ItemEntity;
        pub use rosebed_entities::entities::shim::pickup_fx::PickupFx;
        pub use rosebed_entities::entities::shim::falling_block::FallingBlock;
        pub use rosebed_entities::entities::shim::primed_tnt::PrimedTnt;
        pub use rosebed_entities::entities::shim::arrow::Arrow;
        pub use rosebed_entities::entities::shim::thrown::Thrown;
        pub use rosebed_entities::entities::shim::fireball::Fireball;
        pub use rosebed_entities::entities::shim::painting::Painting;
        pub use rosebed_entities::entities::shim::lightning::Lightning as LightningBolt;
        pub use rosebed_entities::entities::shim::boat::Boat;
        pub use rosebed_entities::entities::shim::minecart::Minecart;
        pub use rosebed_entities::entities::shim::fish_hook::{Angler, FishHook};

        /// The Zig-era `MinecartKind` names (`empty`/`chest`/`furnace`) are the
        /// real `rosebed_item::item::MinecartKind` variants.
        pub type MinecartKind = rosebed_item::item::MinecartKind;

        /// Minecart display constants the app reads off `Minecart`.
        ///
        /// PORT-STUB: `coal_fuel` mirrors `rosebed_vehicles::minecart::COAL_FUEL`
        /// (the vehicle crate is not a direct dependency here and
        /// `rosebed-entities` does not re-export it); the other two are the
        /// client-side window layout of the chest screen.
        pub trait MinecartExt {
            const inventory_name: &'static str;
            const chest_rows: u8;
            const coal_fuel: i32;
        }

        impl MinecartExt for Minecart {
            const inventory_name: &'static str = "Minecart";
            const chest_rows: u8 = 3;
            const coal_fuel: i32 = 1200;
        }


        pub use rosebed_entities::entities::shim::particle::Particle;
        pub type ParticleKind = rosebed_entities::entities::shim::particle::Kind;

        /// Zig-era constructor names over the real particle spawners.
        pub trait ParticleExt {
            fn spawnNote(at: Vec3, tone: f32, rand: &mut JavaRandom) -> Particle;
            fn spawnSmoke(at: Vec3, velocity: Vec3, rand: &mut JavaRandom) -> Particle;
            fn spawnRain(at: Vec3, rand: &mut JavaRandom) -> Particle;
            fn spawnLava(at: Vec3, rand: &mut JavaRandom) -> Particle;
        }

        impl ParticleExt for Particle {
            fn spawnNote(at: Vec3, tone: f32, rand: &mut JavaRandom) -> Particle {
                rosebed_entities::entities::shim::particle::spawn_note(at, tone, rand)
            }

            fn spawnSmoke(at: Vec3, velocity: Vec3, rand: &mut JavaRandom) -> Particle {
                rosebed_entities::entities::shim::particle::spawn_smoke(at, velocity, rand)
            }

            fn spawnRain(at: Vec3, rand: &mut JavaRandom) -> Particle {
                rosebed_entities::entities::shim::particle::spawn_rain(at, rand)
            }

            fn spawnLava(at: Vec3, rand: &mut JavaRandom) -> Particle {
                rosebed_entities::entities::shim::particle::spawn_lava(at, rand)
            }
        }

        /// The app's reduced interaction target.
        ///
        /// PORT-STUB: `rosebed-entities`' `Target` also carries a `Player`
        /// variant and is not `Copy`, while this one is copied through the
        /// interact path (`target.id()` is read before the variant match).
        /// [`EntitiesExt::mobAt`] converts it at the manager boundary.
        #[derive(Clone, Copy)]
        pub enum Target {
            Painting(EntityId),
            Minecart(EntityId),
            Boat(EntityId),
            Mob(EntityId),
        }

        impl Target {
            pub fn id(self) -> EntityId {
                match self {
                    Target::Painting(id)
                    | Target::Minecart(id)
                    | Target::Boat(id)
                    | Target::Mob(id) => id,
                }
            }
        }

        pub struct DamageSource {
            pub position: Vec3,
            pub player: EntityId,
        }

        /// The real `rosebed-entities` port of `src/game/Entities.zig`.
        pub use rosebed_entities::entities::Entities;

        /// Zig-era names over the real entity manager.
        ///
        /// Every method that the real manager implements against types this
        /// app also uses (world, stacks, entity ids, positions) forwards to
        /// it. The methods whose real signature takes `rosebed-entities`'
        /// local player shim cannot be called with the real `rosebed-player`
        /// `Player`; those keep the app-facing signature as adapters, marked
        /// `PORT-STUB`.
        pub trait EntitiesExt {
            fn minecartById(&mut self, id: EntityId) -> Option<&mut Minecart>;
            fn boatById(&mut self, id: EntityId) -> Option<&mut Boat>;
            fn mobById(&self, id: EntityId) -> Option<Mob>;
            fn mobAt(&self, target: Target) -> Option<Mob>;
            fn boardMinecart(&mut self, cart: EntityId, player: EntityId) -> bool;
            fn hurtTarget(
                &mut self,
                world_map: &mut World,
                target: Target,
                damage: i32,
                source: DamageSource,
            ) -> bool;
            fn spawnBlockHitParticle(
                &mut self,
                gpa: Gpa,
                pos: BlockPos,
                face: Side,
                bounds: rosebed_core::math::Aabb,
                tile: u32,
                tint: [u8; 3],
                rand: &mut JavaRandom,
            ) -> Result<()>;
            fn puffDispenserSmoke(
                &mut self,
                gpa: Gpa,
                at: Vec3,
                dx: f64,
                dz: f64,
                rand: &mut JavaRandom,
            ) -> Result<()>;
            fn spawnBlockDestroyParticles(
                &mut self,
                gpa: Gpa,
                pos: BlockPos,
                tile: u32,
                tint: [u8; 3],
                rand: &mut JavaRandom,
            ) -> Result<()>;
            fn ejectRecord(
                &mut self,
                gpa: Gpa,
                pos: BlockPos,
                stack: ItemStack,
                rand: &mut JavaRandom,
            ) -> Result<()>;
            fn throwFromPlayer(
                &mut self,
                gpa: Gpa,
                player: &mut Player,
                stack: ItemStack,
                rand: &mut JavaRandom,
            ) -> Result<()>;
            fn scatterFromPlayer(
                &mut self,
                gpa: Gpa,
                player: &mut Player,
                stack: ItemStack,
                rand: &mut JavaRandom,
            ) -> Result<()>;
            fn reelHook(
                &mut self,
                gpa: Gpa,
                player: &mut Player,
                rand: &mut JavaRandom,
            ) -> Result<Option<world::Item>>;
            fn castHook(
                &mut self,
                gpa: Gpa,
                player: &mut Player,
                rand: &mut JavaRandom,
            ) -> Result<()>;
            fn spawnWaterSplash(
                &mut self,
                gpa: Gpa,
                world_map: &mut World,
                base: Entity,
            ) -> Result<()>;
            fn spawnDrowningBubbles(
                &mut self,
                gpa: Gpa,
                eye: Vec3,
                motion: Vec3,
                rand: &mut JavaRandom,
            ) -> Result<()>;
            fn tickParticles(&mut self, gpa: Gpa, world_map: &mut World) -> Result<()>;
            fn tickPickups(&mut self);
            fn spawnPortalParticles(
                &mut self,
                gpa: Gpa,
                pos: BlockPos,
                spans_x: bool,
                rand: &mut JavaRandom,
            ) -> Result<()>;
            fn spawnFireParticles(
                &mut self,
                gpa: Gpa,
                world_map: &mut World,
                pos: BlockPos,
            ) -> Result<()>;
            fn spawnTorchParticles(
                &mut self,
                gpa: Gpa,
                pos: BlockPos,
                meta: u8,
                rand: &mut JavaRandom,
            ) -> Result<()>;
            fn spawnWireParticles(
                &mut self,
                gpa: Gpa,
                pos: BlockPos,
                meta: u8,
                rand: &mut JavaRandom,
            ) -> Result<()>;
            fn spawnRedstoneTorchParticles(
                &mut self,
                gpa: Gpa,
                pos: BlockPos,
                meta: u8,
                rand: &mut JavaRandom,
            ) -> Result<()>;
            fn spawnRepeaterParticles(
                &mut self,
                gpa: Gpa,
                pos: BlockPos,
                meta: u8,
                rand: &mut JavaRandom,
            ) -> Result<()>;
            fn spawnRedstoneOreParticles(
                &mut self,
                gpa: Gpa,
                world_map: &mut World,
                pos: BlockPos,
            ) -> Result<()>;
            fn spawnFurnaceParticles(
                &mut self,
                gpa: Gpa,
                pos: BlockPos,
                meta: u8,
                rand: &mut JavaRandom,
            ) -> Result<()>;
            fn spawnPig(&mut self, gpa: Gpa, position: Vec3) -> Result<()>;
            fn spawnCow(&mut self, gpa: Gpa, position: Vec3) -> Result<()>;
            fn spawnSheep(&mut self, gpa: Gpa, position: Vec3, rand: &mut JavaRandom) -> Result<()>;
            fn spawnChicken(&mut self, gpa: Gpa, position: Vec3, rand: &mut JavaRandom) -> Result<()>;
            fn spawnSlime(&mut self, gpa: Gpa, position: Vec3, rand: &mut JavaRandom) -> Result<()>;
            fn spawnWolf(&mut self, gpa: Gpa, position: Vec3, rand: &mut JavaRandom) -> Result<()>;
            fn spawnGhast(&mut self, gpa: Gpa, position: Vec3) -> Result<()>;
            fn spawnCreeper(&mut self, gpa: Gpa, position: Vec3) -> Result<()>;
            fn spawnSkeleton(&mut self, gpa: Gpa, position: Vec3) -> Result<()>;
            fn spawnSpider(&mut self, gpa: Gpa, position: Vec3) -> Result<()>;
            fn spawnZombie(&mut self, gpa: Gpa, position: Vec3) -> Result<()>;
            fn spawnPigZombie(&mut self, gpa: Gpa, position: Vec3) -> Result<()>;
            fn spawnSquid(&mut self, gpa: Gpa, position: Vec3, rand: &mut JavaRandom) -> Result<()>;
        }

        /// Convert the app's reduced target enum to the real one.
        fn toRealTarget(target: Target) -> rosebed_entities::entities::Target {
            match target {
                Target::Painting(id) => rosebed_entities::entities::Target::Painting(id),
                Target::Minecart(id) => rosebed_entities::entities::Target::Minecart(id),
                Target::Boat(id) => rosebed_entities::entities::Target::Boat(id),
                Target::Mob(id) => rosebed_entities::entities::Target::Mob(id),
            }
        }

        impl EntitiesExt for Entities {
            fn minecartById(&mut self, id: EntityId) -> Option<&mut Minecart> {
                self.minecart_by_id(id)
            }

            fn boatById(&mut self, id: EntityId) -> Option<&mut Boat> {
                self.boat_by_id(id)
            }

            fn mobById(&self, id: EntityId) -> Option<Mob> {
                self.mob_by_id(id)
            }

            fn mobAt(&self, target: Target) -> Option<Mob> {
                self.mob_at(&toRealTarget(target))
            }

            fn boardMinecart(&mut self, cart: EntityId, player: EntityId) -> bool {
                self.board_minecart(cart, player)
            }

            fn hurtTarget(
                &mut self,
                world_map: &mut World,
                target: Target,
                damage: i32,
                source: DamageSource,
            ) -> bool {
                let mut rand = world_map.rand.clone();
                let attacker = rosebed_entities::entities::shim::animal::Attacker {
                    position: source.position,
                    player: source.player,
                    ..Default::default()
                };
                let hit = self.hurt_target(
                    world_map,
                    &toRealTarget(target),
                    damage,
                    Some(attacker),
                    &mut rand,
                );
                world_map.rand = rand;
                hit
            }

            fn spawnBlockHitParticle(
                &mut self,
                _gpa: Gpa,
                pos: BlockPos,
                face: Side,
                bounds: rosebed_core::math::Aabb,
                tile: u32,
                tint: [u8; 3],
                rand: &mut JavaRandom,
            ) -> Result<()> {
                let bounds = rosebed_block::block::Bounds::new(
                    [bounds.min_x as f32, bounds.min_y as f32, bounds.min_z as f32],
                    [bounds.max_x as f32, bounds.max_y as f32, bounds.max_z as f32],
                );
                self.spawn_block_hit_particle(pos, face, bounds, tile as u8, tint, rand);
                Ok(())
            }

            fn puffDispenserSmoke(
                &mut self,
                _gpa: Gpa,
                at: Vec3,
                dx: f64,
                dz: f64,
                rand: &mut JavaRandom,
            ) -> Result<()> {
                self.puff_dispenser_smoke(at, dx, dz, rand);
                Ok(())
            }

            fn spawnBlockDestroyParticles(
                &mut self,
                _gpa: Gpa,
                pos: BlockPos,
                tile: u32,
                tint: [u8; 3],
                rand: &mut JavaRandom,
            ) -> Result<()> {
                self.spawn_block_destroy_particles(pos, tile as u8, tint, rand);
                Ok(())
            }

            fn ejectRecord(
                &mut self,
                _gpa: Gpa,
                pos: BlockPos,
                stack: ItemStack,
                rand: &mut JavaRandom,
            ) -> Result<()> {
                self.eject_record(pos, stack, rand);
                Ok(())
            }

            // PORT-STUB: the real `throw_from_player`/`scatter_from_player`/
            // `reel_hook`/`cast_hook` take `rosebed-entities`' reduced player
            // shim, not the real `rosebed-player` `Player`. These were no-ops
            // in the app shim before and stay no-ops.
            fn throwFromPlayer(
                &mut self,
                _gpa: Gpa,
                _player: &mut Player,
                _stack: ItemStack,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            fn scatterFromPlayer(
                &mut self,
                _gpa: Gpa,
                _player: &mut Player,
                _stack: ItemStack,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            fn reelHook(
                &mut self,
                _gpa: Gpa,
                _player: &mut Player,
                _rand: &mut JavaRandom,
            ) -> Result<Option<world::Item>> {
                Ok(None)
            }

            fn castHook(
                &mut self,
                _gpa: Gpa,
                _player: &mut Player,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            fn spawnWaterSplash(
                &mut self,
                _gpa: Gpa,
                world_map: &mut World,
                base: Entity,
            ) -> Result<()> {
                let mut rand = world_map.rand.clone();
                self.spawn_water_splash(world_map, &base, &mut rand);
                world_map.rand = rand;
                Ok(())
            }

            fn spawnDrowningBubbles(
                &mut self,
                _gpa: Gpa,
                eye: Vec3,
                motion: Vec3,
                rand: &mut JavaRandom,
            ) -> Result<()> {
                self.spawn_drowning_bubbles(eye, motion, rand);
                Ok(())
            }

            fn tickParticles(&mut self, _gpa: Gpa, world_map: &mut World) -> Result<()> {
                let mut rand = world_map.rand.clone();
                self.tick_particles(world_map, &mut rand);
                world_map.rand = rand;
                Ok(())
            }

            fn tickPickups(&mut self) {
                self.tick_pickups();
            }

            fn spawnPortalParticles(
                &mut self,
                _gpa: Gpa,
                pos: BlockPos,
                spans_x: bool,
                rand: &mut JavaRandom,
            ) -> Result<()> {
                self.spawn_portal_particles(pos, spans_x, rand);
                Ok(())
            }

            fn spawnFireParticles(
                &mut self,
                _gpa: Gpa,
                world_map: &mut World,
                pos: BlockPos,
            ) -> Result<()> {
                let mut rand = world_map.rand.clone();
                self.spawn_fire_particles(world_map, pos, &mut rand);
                world_map.rand = rand;
                Ok(())
            }

            fn spawnTorchParticles(
                &mut self,
                _gpa: Gpa,
                pos: BlockPos,
                meta: u8,
                rand: &mut JavaRandom,
            ) -> Result<()> {
                self.spawn_torch_particles(pos, meta, rand);
                Ok(())
            }

            fn spawnWireParticles(
                &mut self,
                _gpa: Gpa,
                pos: BlockPos,
                meta: u8,
                rand: &mut JavaRandom,
            ) -> Result<()> {
                self.spawn_wire_particles(pos, meta, rand);
                Ok(())
            }

            fn spawnRedstoneTorchParticles(
                &mut self,
                _gpa: Gpa,
                pos: BlockPos,
                meta: u8,
                rand: &mut JavaRandom,
            ) -> Result<()> {
                self.spawn_redstone_torch_particles(pos, meta, rand);
                Ok(())
            }

            fn spawnRepeaterParticles(
                &mut self,
                _gpa: Gpa,
                pos: BlockPos,
                meta: u8,
                rand: &mut JavaRandom,
            ) -> Result<()> {
                self.spawn_repeater_particles(pos, meta, rand);
                Ok(())
            }

            fn spawnRedstoneOreParticles(
                &mut self,
                _gpa: Gpa,
                world_map: &mut World,
                pos: BlockPos,
            ) -> Result<()> {
                let mut rand = world_map.rand.clone();
                self.spawn_redstone_ore_particles(world_map, pos, &mut rand);
                world_map.rand = rand;
                Ok(())
            }

            fn spawnFurnaceParticles(
                &mut self,
                _gpa: Gpa,
                pos: BlockPos,
                meta: u8,
                rand: &mut JavaRandom,
            ) -> Result<()> {
                self.spawn_furnace_particles(pos, meta, rand);
                Ok(())
            }

            fn spawnPig(&mut self, _gpa: Gpa, position: Vec3) -> Result<()> {
                self.spawn_pig(position);
                Ok(())
            }

            fn spawnCow(&mut self, _gpa: Gpa, position: Vec3) -> Result<()> {
                self.spawn_cow(position);
                Ok(())
            }

            fn spawnSheep(
                &mut self,
                _gpa: Gpa,
                position: Vec3,
                rand: &mut JavaRandom,
            ) -> Result<()> {
                self.spawn_sheep(position, rand);
                Ok(())
            }

            fn spawnChicken(
                &mut self,
                _gpa: Gpa,
                position: Vec3,
                rand: &mut JavaRandom,
            ) -> Result<()> {
                self.spawn_chicken(position, rand);
                Ok(())
            }

            fn spawnSlime(
                &mut self,
                _gpa: Gpa,
                position: Vec3,
                rand: &mut JavaRandom,
            ) -> Result<()> {
                self.spawn_slime(position, rand);
                Ok(())
            }

            fn spawnWolf(
                &mut self,
                _gpa: Gpa,
                position: Vec3,
                rand: &mut JavaRandom,
            ) -> Result<()> {
                self.spawn_wolf(position, rand);
                Ok(())
            }

            fn spawnGhast(&mut self, _gpa: Gpa, position: Vec3) -> Result<()> {
                self.spawn_ghast(position);
                Ok(())
            }

            fn spawnCreeper(&mut self, _gpa: Gpa, position: Vec3) -> Result<()> {
                self.spawn_creeper(position);
                Ok(())
            }

            fn spawnSkeleton(&mut self, _gpa: Gpa, position: Vec3) -> Result<()> {
                self.spawn_skeleton(position);
                Ok(())
            }

            fn spawnSpider(&mut self, _gpa: Gpa, position: Vec3) -> Result<()> {
                self.spawn_spider(position);
                Ok(())
            }

            fn spawnZombie(&mut self, _gpa: Gpa, position: Vec3) -> Result<()> {
                self.spawn_zombie(position);
                Ok(())
            }

            fn spawnPigZombie(&mut self, _gpa: Gpa, position: Vec3) -> Result<()> {
                self.spawn_pig_zombie(position);
                Ok(())
            }

            fn spawnSquid(
                &mut self,
                _gpa: Gpa,
                position: Vec3,
                rand: &mut JavaRandom,
            ) -> Result<()> {
                self.spawn_squid(position, rand);
                Ok(())
            }
        }

        /// PORT-STUB: the typed `Cow` body lives in `rosebed-animals`, which
        /// this hub does not depend on yet; milking stays the reduced helper
        /// the old shim had (it never produced a bucket here).
        pub mod cow {
            pub fn interact(held: super::world::Item) -> Option<super::world::Item> {
                let _ = held;
                None
            }
        }

        pub mod raycast {
            use super::*;
            use crate::app::shim::*;

            #[derive(Clone, Copy)]
            pub struct Hit {
                pub pos: BlockPos,
                pub face: Side,
                pub distance: f64,
            }

            impl Default for Hit {
                fn default() -> Hit {
                    Hit { pos: BlockPos::new(0, 0, 0), face: Side::Down, distance: 0.0 }
                }
            }
        }

        pub mod physics {
            use super::*;
            use crate::app::shim::*;

            #[derive(Clone, Copy, PartialEq, Eq)]
            pub enum Material {
                lava,
                water,
            }

            pub fn isBoxObstructed(
                _world: &World,
                _box: rosebed_core::math::Aabb,
            ) -> bool {
                false
            }

            pub fn isInsideWater(_world: &World, _x: f64, _y: f64, _z: f64) -> bool {
                false
            }

            pub fn isInsideMaterial(
                _world: &World,
                _material: Material,
                _x: f64,
                _y: f64,
                _z: f64,
            ) -> bool {
                false
            }

            pub fn stepIsJumpable(
                _world: &World,
                _box: rosebed_core::math::Aabb,
                _direction: [f32; 3],
            ) -> bool {
                false
            }
        }

        #[derive(Clone, Copy)]
        pub struct Freecam {
            pub active: bool,
            pub position: Vec3,
            pub yaw: f32,
            pub pitch: f32,
            pub prev_yaw: f32,
            pub prev_pitch: f32,
        }

        impl Default for Freecam {
            fn default() -> Freecam {
                Freecam {
                    active: false,
                    position: Vec3::ZERO,
                    yaw: 0.0,
                    pitch: 0.0,
                    prev_yaw: 0.0,
                    prev_pitch: 0.0,
                }
            }
        }

        impl Freecam {
            pub fn enter(&mut self, eye: Vec3, yaw: f32, pitch: f32) {
                self.active = true;
                self.position = eye;
                self.yaw = yaw;
                self.pitch = pitch;
                self.prev_yaw = yaw;
                self.prev_pitch = pitch;
            }

            pub fn leave(&mut self) {
                self.active = false;
            }

            pub fn beginTick(&mut self) {
                self.prev_yaw = self.yaw;
                self.prev_pitch = self.pitch;
            }

            pub fn r#move(&mut self, x: f32, y: f32, z: f32) {
                let yaw = self.yaw * std::f32::consts::PI / 180.0;
                let pitch = self.pitch * std::f32::consts::PI / 180.0;
                let speed = 0.5f64;
                let forward = Vec3::new(
                    -(math_util::sin(yaw) as f64) * (math_util::cos(pitch) as f64),
                    -(math_util::sin(pitch) as f64),
                    (math_util::cos(yaw) as f64) * (math_util::cos(pitch) as f64),
                );
                self.position = self.position.add(forward.scale(z as f64 * speed));
                self.position.y += y as f64 * speed;
            }

            pub fn turn(&mut self, dx: f32, dy: f32, sensitivity: f32, invert_mouse: bool) {
                let scale = sensitivity * 0.6;
                self.yaw -= dx * scale;
                self.pitch += dy * scale * if invert_mouse { -1.0 } else { 1.0 };
                self.pitch = self.pitch.clamp(-90.0, 90.0);
            }

            pub fn renderPosition(&self, partial: f32) -> Vec3 {
                self.position
                    .lerp(self.position, partial as f64)
            }

            pub fn rotationMatrix(&self, partial: f32) -> Mat4 {
                let yaw = self.prev_yaw + (self.yaw - self.prev_yaw) * partial;
                let pitch = self.prev_pitch + (self.pitch - self.prev_pitch) * partial;
                Mat4::rotation_x(-pitch * std::f32::consts::PI / 180.0)
                    .mul(Mat4::rotation_y(-yaw * std::f32::consts::PI / 180.0))
            }
        }

        pub mod achievements {
            use super::*;
            use crate::app::shim::*;

            #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
            pub enum Id {
                #[default]
                taking_inventory,
                open_inventory,
                getting_wood,
                building_blocks,
                on_a_rail,
                fly_pig,
                kill_enemy,
                mine_stone,
            }

            impl Id {
                pub fn values() -> &'static [Id] {
                    &[
                        Id::taking_inventory,
                        Id::open_inventory,
                        Id::getting_wood,
                        Id::building_blocks,
                        Id::on_a_rail,
                        Id::fly_pig,
                        Id::kill_enemy,
                        Id::mine_stone,
                    ]
                }

                pub fn def(self) -> AchievementDef {
                    AchievementDef { parent: None }
                }

                pub fn descendsFrom(self, other: Id) -> bool {
                    self == other
                }
            }

            pub struct AchievementDef {
                pub parent: Option<Id>,
            }

            pub fn forCrafted(_id: world::StackId) -> Option<Id> {
                None
            }

            pub fn forSmelted(_id: world::StackId) -> Option<Id> {
                None
            }
        }

        pub mod stats {
            use super::*;
            use crate::app::shim::*;

            #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
            pub enum General {
                damage_dealt,
                drop,
                deaths,
                minutes_played,
                jump,
                damage_taken,
                distance_fallen,
                distance_dove,
                distance_swum,
                distance_walked,
                distance_flown,
                distance_by_minecart,
                distance_by_boat,
                distance_by_pig,
                fish_caught,
                leave_game,
                create_world,
                load_world,
                start_game,
                open_inventory,
            }

            #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
            pub enum Stat {
                General(General),
            }

            pub fn general(value: General) -> Stat {
                Stat::General(value)
            }

            #[derive(Default)]
            pub struct Stats {
                pub dirty: bool,
                general: std::collections::HashMap<General, i32>,
                achievements: std::collections::HashSet<achievements::Id>,
            }

            impl Stats {
                pub fn add(&mut self, _gpa: Gpa, stat: Stat, amount: i32) -> Result<()> {
                    match stat {
                        Stat::General(value) => {
                            *self.general.entry(value).or_insert(0) += amount;
                        }
                    }
                    self.dirty = true;
                    Ok(())
                }

                pub fn mine(&mut self, _gpa: Gpa, _block: Block) -> Result<()> {
                    Ok(())
                }

                pub fn use_(&mut self, _gpa: Gpa, _id: world::StackId) -> Result<()> {
                    Ok(())
                }

                pub fn craft(&mut self, _gpa: Gpa, _id: world::StackId, _count: u8) -> Result<()> {
                    Ok(())
                }

                pub fn award(&mut self, _gpa: Gpa, id: achievements::Id) -> Result<bool> {
                    self.dirty = true;
                    Ok(self.achievements.insert(id))
                }

                pub fn hasAchievement(&self, id: achievements::Id) -> bool {
                    self.achievements.contains(&id)
                }

                pub fn revoke(&mut self, id: achievements::Id) -> bool {
                    self.dirty = true;
                    self.achievements.remove(&id)
                }

                pub fn deinit(&mut self, _gpa: Gpa) {}
            }
        }

        pub mod stats_file {
            use super::*;
            use crate::app::shim::*;

            pub const default_username: &str = "Player";

            pub fn load(_gpa: Gpa, _io: Io, _dir: Dir, _username: &str) -> Result<stats::Stats> {
                Ok(stats::Stats::default())
            }

            pub fn save(
                _gpa: Gpa,
                _io: Io,
                _dir: Dir,
                _username: &str,
                _stats: &stats::Stats,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod options_file {
            use super::*;
            use crate::app::shim::*;

            pub const file_name: &str = "options.txt";

            pub fn load(_gpa: Gpa, _io: Io, _dir: Dir) -> Settings {
                Settings::default()
            }

            pub fn save(_gpa: Gpa, _io: Io, _dir: Dir, _settings: &Settings) -> Result<()> {
                Ok(())
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Binding {
            forward,
            left,
            back,
            right,
            jump,
            sneak,
            drop,
            inventory,
            chat,
            fog,
        }

        impl Binding {
            pub const COUNT: usize = 10;

            pub fn backingInt(self) -> usize {
                match self {
                    Binding::forward => 0,
                    Binding::left => 1,
                    Binding::back => 2,
                    Binding::right => 3,
                    Binding::jump => 4,
                    Binding::sneak => 5,
                    Binding::drop => 6,
                    Binding::inventory => 7,
                    Binding::chat => 8,
                    Binding::fog => 9,
                }
            }

            pub fn label(self) -> &'static str {
                match self {
                    Binding::forward => "Forward",
                    Binding::left => "Left",
                    Binding::back => "Back",
                    Binding::right => "Right",
                    Binding::jump => "Jump",
                    Binding::sneak => "Sneak",
                    Binding::drop => "Drop",
                    Binding::inventory => "Inventory",
                    Binding::chat => "Chat",
                    Binding::fog => "Toggle Fog",
                }
            }

            /// The `rosebed-settings` binding the ported screens use.
            pub fn ported(self) -> rosebed_settings::settings::Binding {
                use rosebed_settings::settings::Binding as Ported;
                match self {
                    Binding::forward => Ported::Forward,
                    Binding::left => Ported::Left,
                    Binding::back => Ported::Back,
                    Binding::right => Ported::Right,
                    Binding::jump => Ported::Jump,
                    Binding::sneak => Ported::Sneak,
                    Binding::drop => Ported::Drop,
                    Binding::inventory => Ported::Inventory,
                    Binding::chat => Ported::Chat,
                    Binding::fog => Ported::Fog,
                }
            }

            pub fn from_ported(binding: rosebed_settings::settings::Binding) -> Binding {
                use rosebed_settings::settings::Binding as Ported;
                match binding {
                    Ported::Forward => Binding::forward,
                    Ported::Left => Binding::left,
                    Ported::Back => Binding::back,
                    Ported::Right => Binding::right,
                    Ported::Jump => Binding::jump,
                    Ported::Sneak => Binding::sneak,
                    Ported::Drop => Binding::drop,
                    Ported::Inventory => Binding::inventory,
                    Ported::Chat => Binding::chat,
                    Ported::Fog => Binding::fog,
                }
            }
        }

        #[derive(Clone)]
        pub struct KeyBindings {
            keys: [u32; Binding::COUNT],
        }

        impl KeyBindings {
            pub fn init(defaults: [(Binding, u32); Binding::COUNT]) -> KeyBindings {
                let mut keys = [0u32; Binding::COUNT];
                for (binding, value) in defaults {
                    keys[binding.backingInt()] = value;
                }
                KeyBindings { keys }
            }

            pub fn get(&self, binding: Binding) -> u32 {
                self.keys[binding.backingInt()]
            }

            pub fn set(&mut self, binding: Binding, value: u32) {
                self.keys[binding.backingInt()] = value;
            }
        }

        #[derive(Clone)]
        pub struct Name {
            bytes: [u8; 128],
            len: usize,
        }

        impl Default for Name {
            fn default() -> Name {
                Name {
                    bytes: [0; 128],
                    len: 0,
                }
            }
        }

        impl Name {
            pub fn init(value: &[u8]) -> Name {
                let mut name = Name::default();
                name.set(value);
                name
            }

            pub fn text(&self) -> &[u8] {
                &self.bytes[..self.len]
            }

            pub fn set(&mut self, value: &[u8]) {
                self.len = value.len().min(self.bytes.len());
                self.bytes[..self.len].copy_from_slice(&value[..self.len]);
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum RenderDistance {
            tiny,
            short,
            normal,
            far,
        }

        impl RenderDistance {
            /// The ordinal of `rosebed-settings`' `RenderDistance`
            /// (`Far = 0, Normal = 1, Short = 2, Tiny = 3`): the real render
            /// code (chunk radius, sky visibility, fog) reads it this way.
            pub fn backingInt(self) -> i32 {
                match self {
                    RenderDistance::tiny => 3,
                    RenderDistance::short => 2,
                    RenderDistance::normal => 1,
                    RenderDistance::far => 0,
                }
            }

            pub fn limit(self) -> f32 {
                match self {
                    RenderDistance::tiny => 2.0,
                    RenderDistance::short => 4.0,
                    RenderDistance::normal => 8.0,
                    RenderDistance::far => 16.0,
                }
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum GuiScale {
            auto,
            small,
            normal,
            large,
        }

        impl GuiScale {
            pub fn limit(self) -> f32 {
                match self {
                    GuiScale::auto => 2.0,
                    GuiScale::small => 1.0,
                    GuiScale::normal => 2.0,
                    GuiScale::large => 3.0,
                }
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum FramerateLimit {
            max,
            balanced,
            power_saver,
        }

        impl FramerateLimit {
            pub fn fpsCap(self, refresh_rate: Option<f32>) -> Option<f32> {
                match self {
                    FramerateLimit::max => None,
                    FramerateLimit::balanced => Some(refresh_rate.unwrap_or(60.0)),
                    FramerateLimit::power_saver => Some(40.0),
                }
            }

            pub fn rebuildDeadlineNs(self, started_ns: u64) -> u64 {
                match self {
                    FramerateLimit::max => 0,
                    FramerateLimit::balanced => started_ns.wrapping_add(1_000_000_000 / 120),
                    FramerateLimit::power_saver => started_ns.wrapping_add(1_000_000_000 / 40),
                }
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum TextureFiltering {
            off,
            mipmaps,
            anisotropic_4x,
            anisotropic_16x,
        }

        impl TextureFiltering {
            pub fn usesMipmaps(self) -> bool {
                !matches!(self, TextureFiltering::off)
            }

            pub fn anisotropy(self) -> u8 {
                match self {
                    TextureFiltering::off | TextureFiltering::mipmaps => 1,
                    TextureFiltering::anisotropic_4x => 4,
                    TextureFiltering::anisotropic_16x => 16,
                }
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum TouchScheme {
            joystick,
            floating,
            dpad,
        }

        impl TouchScheme {
            pub fn next(self) -> TouchScheme {
                match self {
                    TouchScheme::joystick => TouchScheme::floating,
                    TouchScheme::floating => TouchScheme::dpad,
                    TouchScheme::dpad => TouchScheme::joystick,
                }
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum TouchButtons {
            full,
            minimal,
        }

        impl TouchButtons {
            pub fn next(self) -> TouchButtons {
                match self {
                    TouchButtons::full => TouchButtons::minimal,
                    TouchButtons::minimal => TouchButtons::full,
                }
            }
        }

        #[derive(Clone)]
        pub struct Settings {
            pub music_volume: f32,
            pub sound_volume: f32,
            pub sensitivity: f32,
            pub invert_mouse: bool,
            pub difficulty: Difficulty,
            pub fancy_graphics: bool,
            pub render_distance: RenderDistance,
            pub ambient_occlusion: bool,
            pub framerate_limit: FramerateLimit,
            pub anaglyph: bool,
            pub view_bobbing: bool,
            pub gui_scale: GuiScale,
            pub advanced_opengl: bool,
            pub texture_filtering: TextureFiltering,
            pub fullscreen: bool,
            pub auto_jump: bool,
            pub touch_scheme: TouchScheme,
            pub touch_buttons: TouchButtons,
            pub skin: Name,
            pub last_server: Name,
            pub keys: KeyBindings,
        }

        impl Default for Settings {
            fn default() -> Settings {
                Settings {
                    music_volume: 1.0,
                    sound_volume: 1.0,
                    sensitivity: 0.5,
                    invert_mouse: false,
                    difficulty: Difficulty::Normal,
                    fancy_graphics: true,
                    render_distance: RenderDistance::far,
                    ambient_occlusion: true,
                    framerate_limit: FramerateLimit::balanced,
                    anaglyph: false,
                    view_bobbing: true,
                    gui_scale: GuiScale::auto,
                    advanced_opengl: false,
                    texture_filtering: TextureFiltering::off,
                    fullscreen: false,
                    auto_jump: TOUCH_UI,
                    touch_scheme: TouchScheme::joystick,
                    touch_buttons: TouchButtons::full,
                    skin: Name::init(b"Default"),
                    last_server: Name::default(),
                    keys: KeyBindings::init([
                        (Binding::forward, b'w' as u32),
                        (Binding::left, b'a' as u32),
                        (Binding::back, b's' as u32),
                        (Binding::right, b'd' as u32),
                        (Binding::jump, b' ' as u32),
                        (Binding::sneak, (1 << 30) | 225),
                        (Binding::drop, b'q' as u32),
                        (Binding::inventory, b'e' as u32),
                        (Binding::chat, b't' as u32),
                        (Binding::fog, b'f' as u32),
                    ]),
                }
            }
        }

        impl Settings {
            /// Bridges this model to `rosebed-settings`' `Settings`, which the
            /// ported option screens draw from. The app still owns the values;
            /// this is only the view the real `draw` reads.
            pub fn ported(&self) -> rosebed_settings::settings::Settings {
                use rosebed_settings::settings as real;

                let mut keys = real::KeyBindings::default();
                for (local, ported) in [
                    (Binding::forward, real::Binding::Forward),
                    (Binding::left, real::Binding::Left),
                    (Binding::back, real::Binding::Back),
                    (Binding::right, real::Binding::Right),
                    (Binding::jump, real::Binding::Jump),
                    (Binding::sneak, real::Binding::Sneak),
                    (Binding::drop, real::Binding::Drop),
                    (Binding::inventory, real::Binding::Inventory),
                    (Binding::chat, real::Binding::Chat),
                    (Binding::fog, real::Binding::Fog),
                ] {
                    keys.set(ported, self.keys.get(local));
                }

                real::Settings {
                    music_volume: self.music_volume,
                    sound_volume: self.sound_volume,
                    sensitivity: self.sensitivity,
                    invert_mouse: self.invert_mouse,
                    difficulty: self.difficulty,
                    fancy_graphics: self.fancy_graphics,
                    render_distance: match self.render_distance {
                        RenderDistance::far => real::RenderDistance::Far,
                        RenderDistance::normal => real::RenderDistance::Normal,
                        RenderDistance::short => real::RenderDistance::Short,
                        RenderDistance::tiny => real::RenderDistance::Tiny,
                    },
                    ambient_occlusion: self.ambient_occlusion,
                    framerate_limit: match self.framerate_limit {
                        FramerateLimit::max => real::FramerateLimit::Max,
                        FramerateLimit::balanced => real::FramerateLimit::Balanced,
                        FramerateLimit::power_saver => real::FramerateLimit::PowerSaver,
                    },
                    anaglyph: self.anaglyph,
                    view_bobbing: self.view_bobbing,
                    gui_scale: match self.gui_scale {
                        GuiScale::auto => real::GuiScale::Auto,
                        GuiScale::small => real::GuiScale::Small,
                        GuiScale::normal => real::GuiScale::Normal,
                        GuiScale::large => real::GuiScale::Large,
                    },
                    advanced_opengl: self.advanced_opengl,
                    texture_filtering: match self.texture_filtering {
                        TextureFiltering::off => real::TextureFiltering::Off,
                        TextureFiltering::mipmaps => real::TextureFiltering::Mipmaps,
                        TextureFiltering::anisotropic_4x => real::TextureFiltering::Anisotropic4x,
                        TextureFiltering::anisotropic_16x => {
                            real::TextureFiltering::Anisotropic16x
                        }
                    },
                    fullscreen: self.fullscreen,
                    auto_jump: self.auto_jump,
                    touch_scheme: match self.touch_scheme {
                        TouchScheme::joystick => real::TouchScheme::Joystick,
                        TouchScheme::floating => real::TouchScheme::Floating,
                        TouchScheme::dpad => real::TouchScheme::Dpad,
                    },
                    touch_buttons: match self.touch_buttons {
                        TouchButtons::full => real::TouchButtons::Full,
                        TouchButtons::minimal => real::TouchButtons::Minimal,
                    },
                    skin: real::Name::init(self.skin.text()),
                    last_server: real::Name::init(self.last_server.text()),
                    keys,
                }
            }
        }

        pub mod interact {
            use super::*;
            use crate::app::shim::*;

            pub struct Context<'a> {
                pub gpa: Gpa,
                pub frame: Gpa,
                pub level: &'a mut Level,
                pub player: &'a mut Player,
                pub stats: &'a mut stats::Stats,
                pub dimension: Dimension,
            }

            impl<'a> Context<'a> {
                pub fn pickedBlock(&mut self) -> Option<raycast::Hit> {
                    None
                }

                pub fn pickedEntity(&mut self) -> Result<Option<Target>> {
                    Ok(None)
                }

                pub fn applyBlockChanges(&mut self) -> Result<()> {
                    self.level.apply_block_changes();
                    Ok(())
                }

                pub fn consumeSelectedStack(&mut self) {
                    let selected = self.player.inventory.selected as usize;
                    if let Some(stack) = &mut self.player.inventory.slots[selected] {
                        stack.count -= 1;
                        if stack.count == 0 {
                            self.player.inventory.slots[selected] = None;
                        }
                    }
                }

                pub fn damageHeldItem(&mut self, _cost: u16) -> Result<()> {
                    Ok(())
                }

                pub fn wearHeldItem(&mut self, _destroyed: Block) -> Result<()> {
                    Ok(())
                }

                pub fn spawnDroppedItem(&mut self, _pos: BlockPos, _stack: ItemStack) -> Result<()> {
                    Ok(())
                }

                pub fn holdStack(&mut self, _held: world::Item) {}

                pub fn dismount(&mut self) {
                    self.player.riding = Entity::no_id;
                }
            }

            pub fn eatCakeSlice(_context: Context, _pos: BlockPos) -> Result<()> {
                Ok(())
            }

            pub fn lightRedstoneOre(_context: Context, _pos: BlockPos) -> Result<()> {
                Ok(())
            }

            pub fn breakPainting(_context: Context, _id: EntityId) -> Result<()> {
                Ok(())
            }

            pub fn interactWithPig(
                _context: Context,
                _animal: &Animal,
                _held: Option<world::Item>,
            ) -> Result<bool> {
                Ok(false)
            }

            pub fn interactWithWolf(
                _context: Context,
                _animal: &Animal,
                _held: Option<world::Item>,
            ) -> Result<bool> {
                Ok(false)
            }

            pub fn interactWithSheep(
                _context: Context,
                _animal: &Animal,
                _held: Option<world::Item>,
            ) -> Result<bool> {
                Ok(false)
            }

            pub fn ejectJukeboxRecord(_context: Context, _pos: BlockPos) -> Result<bool> {
                Ok(false)
            }

            pub fn useBucket(_context: Context, _held: world::Item, _fill: u8) -> Result<bool> {
                Ok(false)
            }

            pub fn strikeFlintAtTarget(_context: Context) -> Result<bool> {
                Ok(false)
            }

            pub fn plantSeedsAtTarget(_context: Context) -> Result<bool> {
                Ok(false)
            }

            pub fn applyBoneMeal(_context: Context) -> Result<bool> {
                Ok(false)
            }

            pub fn tillWithHoe(_context: Context, _held: world::Item) -> Result<bool> {
                Ok(false)
            }

            pub fn hangPaintingAtTarget(_context: Context) -> Result<bool> {
                Ok(false)
            }

            pub fn placeBedAtTarget(_context: Context) -> Result<bool> {
                Ok(false)
            }

            pub fn placeBoatAtTarget(_context: Context) -> Result<bool> {
                Ok(false)
            }

            pub fn insertRecordAtTarget(_context: Context, _held: world::Item) -> Result<bool> {
                Ok(false)
            }

            pub fn placeMinecartAtTarget(_context: Context, _kind: MinecartKind) -> Result<bool> {
                Ok(false)
            }

            pub fn placeDoorAtTarget(_context: Context, _held: world::Item) -> Result<bool> {
                Ok(false)
            }

            pub fn useHeldItem(_context: Context) -> Result<()> {
                Ok(())
            }
        }

        pub mod commands {
            use super::*;
            use crate::app::shim::*;

            pub const max_count: u8 = 64;
            pub const max_fill_volume: u32 = 32768;

            #[derive(Clone, Copy, PartialEq, Eq)]
            pub enum Mob {
                pig,
                cow,
                sheep,
                chicken,
                slime,
                wolf,
                ghast,
                creeper,
                skeleton,
                spider,
                zombie,
                pigzombie,
                squid,
            }

            impl Mob {
                pub fn tagName(self) -> &'static str {
                    match self {
                        Mob::pig => "pig",
                        Mob::cow => "cow",
                        Mob::sheep => "sheep",
                        Mob::chicken => "chicken",
                        Mob::slime => "slime",
                        Mob::wolf => "wolf",
                        Mob::ghast => "ghast",
                        Mob::creeper => "creeper",
                        Mob::skeleton => "skeleton",
                        Mob::spider => "spider",
                        Mob::zombie => "zombie",
                        Mob::pigzombie => "pigzombie",
                        Mob::squid => "squid",
                    }
                }
            }

            #[derive(Clone, Copy, PartialEq, Eq)]
            pub enum AchievementMethod {
                grant,
                revoke,
            }

            #[derive(Clone, Copy)]
            pub enum AchievementTarget {
                everything,
                one(achievements::Id),
            }

            #[derive(Clone, Copy)]
            pub struct Achievement {
                pub method: AchievementMethod,
                pub target: AchievementTarget,
            }

            #[derive(Clone, Copy)]
            pub struct Fill {
                pub from: BlockPos,
                pub to: BlockPos,
                pub id: Block,
            }

            #[derive(Clone, Copy)]
            pub struct Give {
                pub id: world::StackId,
                pub count: u8,
            }

            #[derive(Clone, Copy)]
            pub struct Seed {
                pub copy: bool,
            }

            #[derive(Clone, Copy)]
            pub struct Spawn {
                pub mob: Mob,
                pub count: u8,
            }

            #[derive(Clone, Copy, PartialEq, Eq)]
            pub enum TimeMethod {
                add,
                set,
            }

            #[derive(Clone, Copy)]
            pub struct Time {
                pub method: TimeMethod,
                pub amount: i64,
            }

            #[derive(Clone, Copy)]
            pub struct Tp {
                pub x: f64,
                pub y: f64,
                pub z: f64,
            }

            #[derive(Clone, Copy, PartialEq, Eq)]
            pub enum Sky {
                clear,
                rain,
                thunder,
            }

            impl Sky {
                pub fn tagName(self) -> &'static str {
                    match self {
                        Sky::clear => "clear",
                        Sky::rain => "rain",
                        Sky::thunder => "thunder",
                    }
                }
            }

            #[derive(Clone, Copy)]
            pub struct Weather {
                pub sky: Sky,
                pub duration: Option<i32>,
            }

            pub enum Command {
                nothing,
                help,
                freecam,
                fly,
                kill,
                clear,
                achievement(Achievement),
                fill(Fill),
                seed(Seed),
                give(Give),
                spawn(Spawn),
                time(Time),
                tp(Tp),
                weather(Weather),
                missing_item(u32),
                missing_block(String),
                missing_achievement(String),
                missing_mob(String),
                too_many_blocks(u128),
                unparsed(String),
                unparsed_item(String),
                unknown_method(String),
                unknown(String),
            }

            pub const help_lines: &[&str] = &[
                "Commands:",
                "- help: shows this message",
                "- achievement <grant|revoke> <name|everything>: grants or revokes an achievement",
                "- clear: empties your inventory, armor and all",
                "- freecam: detaches the camera from the player",
                "- fill <x1> <y1> <z1> <x2> <y2> <z2> <id|name>: fills a box of blocks, corner to corner",
                "- fly: lets the player fly, free of gravity",
                "- give <id|name> [num]: gives the player a resource",
                "- kill: kills the player",
                "- spawn <mob> [num]: spawns a mob where you look",
                "- seed <|copy>: shows world seed",
                "- time <add|set> <amount>: adds to or sets the world time (0-24000)",
                "- tp <x> <y> <z>: teleports player to position in world",
                "- weather <clear|rain|thunder> [duration]: sets the sky, for a while or until it turns",
            ];

            pub const unknown_command_line: &str = "Unknown command. Type /help for a list.";
            pub const kill_line: &str = "Ouch. That look like it hurt.";
            pub const freecam_on_line: &str = "Freecam on. The camera flies, your body stays.";
            pub const freecam_off_line: &str = "Freecam off.";
            pub const fly_on_line: &str = "Flying on. Jump to rise, sneak to sink.";
            pub const fly_off_line: &str = "Flying off.";
            pub const no_sky_line: &str = "There is no sky here to change.";
            pub const set_weather_line: &str = "Set the weather to {s}";

            pub fn applyWeather(sky: &mut world::Weather, asked: Weather) {
                sky.raining = asked.sky != Sky::clear;
                sky.thundering = asked.sky == Sky::thunder;
                sky.rain_time = asked.duration.unwrap_or(0);
                sky.thunder_time = asked.duration.unwrap_or(0);
            }

            fn number<T: std::str::FromStr + Copy>(text: Option<&str>, fallback: T) -> T {
                text.and_then(|value| value.parse().ok()).unwrap_or(fallback)
            }

            pub fn parse(line: &[u8]) -> Command {
                let text = String::from_utf8_lossy(line);
                let trimmed = text.trim();
                let without_slash = trimmed.strip_prefix('/').unwrap_or(trimmed);
                let mut parts = without_slash.split_whitespace();
                let verb = parts.next().unwrap_or("");
                match verb {
                    "" => Command::nothing,
                    "help" => Command::help,
                    "freecam" => Command::freecam,
                    "fly" => Command::fly,
                    "kill" => Command::kill,
                    "clear" => Command::clear,
                    "achievement" => {
                        let method = match parts.next() {
                            Some("revoke") => AchievementMethod::revoke,
                            _ => AchievementMethod::grant,
                        };
                        let target = match parts.next() {
                            Some("everything") | None => AchievementTarget::everything,
                            Some(_) => AchievementTarget::one(achievements::Id::taking_inventory),
                        };
                        Command::achievement(Achievement { method, target })
                    }
                    "fill" => {
                        let from = BlockPos::new(
                            number(parts.next(), 0),
                            number(parts.next(), 0),
                            number(parts.next(), 0),
                        );
                        let to = BlockPos::new(
                            number(parts.next(), 0),
                            number(parts.next(), 0),
                            number(parts.next(), 0),
                        );
                        let id = number(parts.next(), 0);
                        Command::fill(Fill {
                            from,
                            to,
                            id: Block::fromId(id),
                        })
                    }
                    "seed" => Command::seed(Seed {
                        copy: parts.next() == Some("copy"),
                    }),
                    "give" => Command::give(Give {
                        id: world::StackId::Item(world::Item::from_raw(number(parts.next(), 0))),
                        count: number(parts.next(), 1).min(max_count),
                    }),
                    "spawn" => Command::spawn(Spawn {
                        mob: Mob::pig,
                        count: number(parts.next(), 1).min(max_count),
                    }),
                    "time" => {
                        let method = match parts.next() {
                            Some("set") => TimeMethod::set,
                            _ => TimeMethod::add,
                        };
                        Command::time(Time {
                            method,
                            amount: number(parts.next(), 0),
                        })
                    }
                    "tp" => Command::tp(Tp {
                        x: number(parts.next(), 0.0),
                        y: number(parts.next(), 0.0),
                        z: number(parts.next(), 0.0),
                    }),
                    "weather" => {
                        let sky = match parts.next() {
                            Some("rain") => Sky::rain,
                            Some("thunder") => Sky::thunder,
                            _ => Sky::clear,
                        };
                        Command::weather(Weather {
                            sky,
                            duration: parts.next().and_then(|text| text.parse().ok()),
                        })
                    }
                    other => Command::unknown(other.to_owned()),
                }
            }
        }

        pub mod crafting {
            use super::*;
            use crate::app::shim::*;

            pub const player_grid_size: u8 = 2;
            pub const workbench_grid_size: u8 = 3;

            pub struct Recipe {
                pub id: world::StackId,
            }

            pub fn findMatch(_grid: &[Option<ItemStack>], _side: usize) -> Option<Recipe> {
                None
            }
        }

        pub mod bed {
            use super::*;
            use crate::app::shim::*;

            pub const occupied_line: &str = "This bed is occupied";
            pub const no_sleep_line: &str = "You can only sleep at night";

            pub fn blowUp(_gpa: Gpa, _level: &mut Level, _pillow: [i32; 3], _metadata: u8) -> Result<()> {
                Ok(())
            }
        }
    }

    /// Client rendering and UI drawing. The self-contained modules are the
    /// real ports (`MeshBuilder`, `Uniform`, `Filtering`, the sky math,
    /// anaglyph, item lighting, mob models, chunk mesher, weather, lightning,
    /// held item, selection, colorizer and parts of map render / texture
    /// packs / touch / hud / chat / gui / signs). The core handle chain is
    /// real too: `Atlas` (`rosebed-atlas`), `Textures` (`rosebed-textures`),
    /// `Font` (`rosebed-font`) and `Ui` (`rosebed-gui`), with their GL calls
    /// routed through the `gl::with` bridge. `GpuMesh` and `ChunkRenderer`
    /// (`rosebed-chunk-renderer`), `SkyRenderer` (`rosebed-sky`) and the
    /// screens whose drawing only needs the real `Ui` (`rosebed-screens-*`)
    /// are real as well, including the title and texture-pack screens from
    /// `rosebed-screens-misc`. What remains adapted here is the shader
    /// handle, and the screens still typed to the app's own
    /// `Settings`/`Stats`/`Inventory`/sign models, each marked `PORT-STUB`
    /// with its reason.
    pub mod render {
        use super::*;

        // The texture chain is the real port now: `Atlas` comes from
        // `rosebed-atlas`, the glyph table from `rosebed-font`, the atlas set
        // from `rosebed-textures` and the UI context from `rosebed-gui`.
        // Their GL entry points take `&mut dyn Gl`, reached through the app's
        // `gl::with` bridge (loaded once in `init`).
        pub use rosebed_atlas::atlas::{Atlas, Filtering, TileSet};
        pub use rosebed_font::font::Font;
        pub use rosebed_gui::gui::Ui;
        pub use rosebed_textures::textures::Textures;

        /// A single texture handle (the Zig name for one atlas).
        pub type Texture = Atlas;

        /// An atlas with no GL texture behind it.
        pub fn empty_atlas() -> Atlas {
            Atlas {
                texture: 0,
                free_tiles: TileSet::EMPTY,
                mip_levels: 0,
            }
        }

        /// Zig-era helpers over the real `Atlas`; every GL call goes through
        /// the app's `gl::with` bridge.
        pub trait AtlasExt {
            fn bind_gl(&self);
            fn deinit_gl(self);
            fn applyFiltering(&self, filtering: Filtering);
        }

        impl AtlasExt for Atlas {
            fn bind_gl(&self) {
                gl::with(|gl| self.bind(gl));
            }

            fn deinit_gl(self) {
                gl::with(|gl| self.deinit(gl));
            }

            fn applyFiltering(&self, filtering: Filtering) {
                gl::with(|gl| self.apply_filtering(gl, filtering));
            }
        }

        /// Load one atlas through the real uploader.
        pub fn load_atlas(bytes: &[u8], anaglyph: bool) -> Result<Atlas> {
            match gl::with(|gl| {
                let mut surfaces = rosebed_atlas::atlas::Sdl3SurfaceSource;
                rosebed_atlas::atlas::load(gl, &mut surfaces, bytes, anaglyph)
            }) {
                Some(Ok(atlas)) => Ok(atlas),
                // PORT-STUB: PNG decoding is `rosebed-atlas`'s `SurfaceSource`
                // adapter, which needs `rosebed_sdl3::surface::Surface`
                // (rosebed-sdl3's `runtime` feature). The workspace no-link
                // build reports `PngDecodeUnavailable`, so the app keeps the
                // empty handle it had as a shim; with real decoding the
                // uploader above loads the texture.
                Some(Err(rosebed_atlas::atlas::AtlasError::PngDecodeUnavailable)) | None => {
                    Ok(empty_atlas())
                }
                Some(Err(_)) => Err(Error::Other),
            }
        }

        pub use rosebed_render_core::mesh_builder::{MeshBuilder, Vertex};

        /// `MeshBuilder.at(origin)` from the Zig source: the real builder has no
        /// constructor taking an origin, so the app keeps its call shape through
        /// this extension trait (in scope through `use shim::*`).
        pub trait MeshBuilderExt {
            fn at(origin: Vec3) -> Self;
        }

        impl MeshBuilderExt for MeshBuilder {
            fn at(origin: Vec3) -> MeshBuilder {
                MeshBuilder {
                    origin,
                    ..MeshBuilder::default()
                }
            }
        }

        // The GPU mesh is the real port; its GL calls go through the app's
        // `gl::with` bridge.
        pub use rosebed_chunk_renderer::gpu_mesh::GpuMesh;

        /// Zig-era helpers over the real `GpuMesh`. In a headless build no GL
        /// backend is loaded, so uploads fall back to the default handle and
        /// draws/deletes are no-ops.
        pub trait GpuMeshExt {
            fn upload_gl(mesh: &MeshBuilder) -> GpuMesh;
            fn upload_lines_gl(mesh: &MeshBuilder) -> GpuMesh;
            fn draw_gl(&self);
            fn deinit_gl(self);
        }

        impl GpuMeshExt for GpuMesh {
            fn upload_gl(mesh: &MeshBuilder) -> GpuMesh {
                gl::with(|gl| rosebed_chunk_renderer::gpu_mesh::GpuMesh::upload(gl, mesh))
                    .unwrap_or_default()
            }

            fn upload_lines_gl(mesh: &MeshBuilder) -> GpuMesh {
                gl::with(|gl| rosebed_chunk_renderer::gpu_mesh::GpuMesh::upload_lines(gl, mesh))
                    .unwrap_or_default()
            }

            fn draw_gl(&self) {
                gl::with(|gl| rosebed_chunk_renderer::gpu_mesh::GpuMesh::draw(self, gl));
            }

            fn deinit_gl(self) {
                gl::with(|gl| rosebed_chunk_renderer::gpu_mesh::GpuMesh::deinit(&self, gl));
            }
        }

        /// An empty font handle (no glyph texture uploaded yet).
        pub fn empty_font() -> Font {
            Font {
                texture: 0,
                char_width: [0; 256],
            }
        }

        /// Bridges the font's SDL surface seam to the atlas surface source, so
        /// PNG decoding lives in one place (`rosebed-atlas`).
        struct AtlasSdl(rosebed_atlas::atlas::Sdl3SurfaceSource);

        struct AtlasFontSurface(rosebed_atlas::atlas::Surface);

        impl rosebed_font::font::Surface for AtlasFontSurface {
            fn convert_format(
                &self,
                format: rosebed_sdl3::surface::PixelFormat,
            ) -> std::result::Result<
                Box<dyn rosebed_font::font::Surface>,
                rosebed_font::font::SdlError,
            > {
                let converted = self
                    .0
                    .convert_format(format)
                    .map_err(|err| rosebed_font::font::SdlError::new(err.to_string()))?;
                Ok(Box::new(AtlasFontSurface(converted)))
            }

            fn get_width(&self) -> usize {
                self.0.get_width() as usize
            }

            fn get_height(&self) -> usize {
                self.0.get_height() as usize
            }

            fn get_pixels(&mut self) -> Option<&mut [u8]> {
                self.0.get_pixels()
            }

            fn deinit(&mut self) {}
        }

        impl rosebed_font::font::Sdl for AtlasSdl {
            fn init_from_png_io(
                &mut self,
                data: &[u8],
                _close_io: bool,
            ) -> std::result::Result<
                Box<dyn rosebed_font::font::Surface>,
                rosebed_font::font::SdlError,
            > {
                use rosebed_atlas::atlas::SurfaceSource as _;
                let surface = self
                    .0
                    .init_from_png_io(data)
                    .map_err(|err| rosebed_font::font::SdlError::new(err.to_string()))?;
                Ok(Box::new(AtlasFontSurface(surface)))
            }
        }

        /// Zig-era helpers over the real `Font`.
        pub trait FontExt {
            fn bind_gl(&self);
            fn deinit_gl(&self);
        }

        impl FontExt for Font {
            fn bind_gl(&self) {
                gl::with(|gl| self.bind(gl));
            }

            fn deinit_gl(&self) {
                gl::with(|gl| self.deinit(gl));
            }
        }

        /// Load the bitmap font through the real uploader.
        pub fn load_font(png: &[u8], anaglyph: bool) -> Result<Font> {
            let loaded = gl::with(|gl| {
                let mut sdl = AtlasSdl(rosebed_atlas::atlas::Sdl3SurfaceSource);
                Font::load(gl, &mut sdl, png, anaglyph)
            });
            match loaded {
                Some(Ok(font)) => Ok(font),
                // PORT-STUB: the SDL surface source cannot decode PNG in the
                // no-link build, so the app keeps the empty font handle
                // instead of failing startup (the old shim never failed).
                Some(Err(_)) | None => Ok(empty_font()),
            }
        }

        pub use rosebed_render_gl::shader::Uniform;

        /// PORT-STUB: the app calls shader methods from free functions that do
        /// not thread a `Gl` value, so this keeps the Zig call shape around the
        /// real `rosebed_render_gl::shader::Shader`. It holds the real program
        /// once a GL context is loaded and no-ops in headless builds; the
        /// `Option` is only `None` before `terrain_shader.init`/without GL.
        #[derive(Clone, Copy, Default)]
        pub struct Shader(Option<rosebed_render_gl::shader::Shader>);

        impl Shader {
            pub const default_alpha_cutoff: f32 = rosebed_render_gl::shader::DEFAULT_ALPHA_CUTOFF;

            /// The real shader once `terrain_shader.init` has run.
            pub fn real(&self) -> Option<rosebed_render_gl::shader::Shader> {
                self.0
            }

            pub fn deinit(self) {
                if let Some(shader) = self.0 {
                    gl::with(|gl| shader.deinit(gl));
                }
            }

            pub fn use_(&self) {
                if let Some(shader) = self.0 {
                    gl::with(|gl| shader.use_program(gl));
                }
            }

            pub fn setInt(&self, uniform: Uniform, value: i32) {
                if let Some(shader) = self.0 {
                    gl::with(|gl| shader.set_int(gl, uniform, value));
                }
            }

            pub fn setFloat(&self, uniform: Uniform, value: f32) {
                if let Some(shader) = self.0 {
                    gl::with(|gl| shader.set_float(gl, uniform, value));
                }
            }

            pub fn setVec3(&self, uniform: Uniform, value: [f32; 3]) {
                if let Some(shader) = self.0 {
                    gl::with(|gl| shader.set_vec3(gl, uniform, value));
                }
            }

            pub fn setVec4(&self, uniform: Uniform, value: [f32; 4]) {
                if let Some(shader) = self.0 {
                    gl::with(|gl| shader.set_vec4(gl, uniform, value));
                }
            }

            pub fn setMat4(&self, uniform: Uniform, value: [f32; 16]) {
                if let Some(shader) = self.0 {
                    gl::with(|gl| shader.set_mat4(gl, uniform, value));
                }
            }
        }

        pub mod terrain_shader {
            use super::*;

            pub fn init() -> Result<Shader> {
                match gl::with(rosebed_render_gl::terrain_shader::init) {
                    Some(Ok(shader)) => Ok(Shader(Some(shader))),
                    Some(Err(_)) => Err(Error::GlInitFailed),
                    None => Ok(Shader::default()),
                }
            }
        }

        /// Anything `draw_map_pass` can bind before drawing its mesh: an
        /// atlas, the font, or the map surface. The method name is distinct
        /// from the concrete `bind_gl` helpers so both traits can stay in
        /// scope together.
        pub trait Bindable {
            fn bind_for_draw(&self);
        }

        impl Bindable for Atlas {
            fn bind_for_draw(&self) {
                self.bind_gl();
            }
        }

        impl Bindable for Font {
            fn bind_for_draw(&self) {
                self.bind_gl();
            }
        }

        impl Bindable for map_render::Surface {
            fn bind_for_draw(&self) {
                gl::with(|gl| self.bind(gl));
            }
        }

        /// An empty texture set: every atlas has no GL texture yet.
        ///
        /// The real `Textures` has no `Default` (every field is a GL-backed
        /// atlas), so the headless fallback spells the field list out once.
        pub fn empty_textures() -> Textures {
            Textures {
                terrain: empty_atlas(),
                gui: empty_atlas(),
                icons: empty_atlas(),
                items: empty_atlas(),
                inventory: empty_atlas(),
                crafting: empty_atlas(),
                furnace: empty_atlas(),
                container: empty_atlas(),
                trap: empty_atlas(),
                slot: empty_atlas(),
                dirt: empty_atlas(),
                logo: empty_atlas(),
                mojang: empty_atlas(),
                particles: empty_atlas(),
                art: empty_atlas(),
                achievement: empty_atlas(),
                arrows: empty_atlas(),
                boat: empty_atlas(),
                cart: empty_atlas(),
                sign: empty_atlas(),
                pig: empty_atlas(),
                saddle: empty_atlas(),
                sheep: empty_atlas(),
                sheep_fur: empty_atlas(),
                cow: empty_atlas(),
                chicken: empty_atlas(),
                slime: empty_atlas(),
                squid: empty_atlas(),
                ghast: empty_atlas(),
                ghast_fire: empty_atlas(),
                wolf: empty_atlas(),
                wolf_tame: empty_atlas(),
                wolf_angry: empty_atlas(),
                creeper: empty_atlas(),
                skeleton: empty_atlas(),
                spider: empty_atlas(),
                spider_eyes: empty_atlas(),
                zombie: empty_atlas(),
                pig_zombie: empty_atlas(),
                char: empty_atlas(),
                armor_cloth_1: empty_atlas(),
                armor_cloth_2: empty_atlas(),
                armor_chain_1: empty_atlas(),
                armor_chain_2: empty_atlas(),
                armor_iron_1: empty_atlas(),
                armor_iron_2: empty_atlas(),
                armor_diamond_1: empty_atlas(),
                armor_diamond_2: empty_atlas(),
                armor_gold_1: empty_atlas(),
                armor_gold_2: empty_atlas(),
                sun: empty_atlas(),
                moon: empty_atlas(),
                clouds: empty_atlas(),
                rain: empty_atlas(),
                snow: empty_atlas(),
                water: empty_atlas(),
                map_background: empty_atlas(),
                map_icons: empty_atlas(),
                pumpkin_blur: empty_atlas(),
                shadow: empty_atlas(),
            }
        }

        /// Zig-era helpers over the real `Textures`.
        pub trait TexturesExt {
            fn openArchive(gpa: Gpa, io: Io, packs_dir: Dir, skin: &[u8]) -> Option<Vec<u8>>;
            fn byName(&self, name: &str) -> Atlas;
            fn deinit_gl(self);
        }

        impl TexturesExt for Textures {
            fn openArchive(_gpa: Gpa, _io: Io, _packs_dir: Dir, _skin: &[u8]) -> Option<Vec<u8>> {
                // PORT-STUB: `Dir` is the empty filesystem stand-in with no
                // path behind it, so the real
                // `Textures::open_archive(path, pack_name)` cannot be called
                // here until the app carries a real packs directory.
                None
            }

            fn byName(&self, name: &str) -> Atlas {
                match name {
                    "wolf" => self.wolf,
                    "wolf_tame" => self.wolf_tame,
                    "wolf_angry" => self.wolf_angry,
                    "ghast" => self.ghast,
                    "ghast_fire" => self.ghast_fire,
                    _ => empty_atlas(),
                }
            }

            fn deinit_gl(self) {
                gl::with(|gl| self.deinit(gl));
            }
        }

        /// Load every atlas through the real `rosebed-textures` loader.
        pub fn load_textures(_gpa: Gpa, archive: Option<&[u8]>, anaglyph: bool) -> Result<Textures> {
            match gl::with(|gl| Textures::load(gl, archive, anaglyph)) {
                Some(Ok(textures)) => Ok(textures),
                // PORT-STUB: same PNG decode seam as `load_atlas`; the no-link
                // build keeps the empty set (the shim's old default) instead
                // of failing startup.
                Some(Err(rosebed_atlas::atlas::AtlasError::PngDecodeUnavailable)) | None => {
                    Ok(empty_textures())
                }
                Some(Err(_)) => Err(Error::Other),
            }
        }

        pub use rosebed_render_gl::colorizer::{Colorizer, UNTINTED};

        pub mod sky {
            pub use rosebed_sky::sky::*;
        }

        pub mod anaglyph {
            pub use rosebed_weather_render::anaglyph::*;
        }

        pub use rosebed_sky::sky_renderer::{
            draw_clouds, visible_at, void_plane_color, Clouds, Frame, SkyRenderer,
        };

        /// An empty sky handle: every mesh at its default GL name, used before
        /// a GL context exists (headless builds never draw it).
        pub fn empty_sky_renderer() -> SkyRenderer {
            SkyRenderer {
                dome: GpuMesh::default(),
                void_plane: GpuMesh::default(),
                stars: GpuMesh::default(),
                sun: GpuMesh::default(),
                moon: GpuMesh::default(),
            }
        }

        /// Zig-era helpers over the real `SkyRenderer`; GL goes through the
        /// app's `gl::with` bridge.
        pub trait SkyRendererExt {
            fn init_gl(gpa: Gpa) -> Result<SkyRenderer>;
            fn deinit_gl(self);
            fn visibleAt(render_distance: i32) -> bool;
        }

        impl SkyRendererExt for SkyRenderer {
            fn init_gl(_gpa: Gpa) -> Result<SkyRenderer> {
                Ok(gl::with(SkyRenderer::init).unwrap_or_else(empty_sky_renderer))
            }

            fn deinit_gl(self) {
                gl::with(|gl| self.deinit(gl));
            }

            fn visibleAt(render_distance: i32) -> bool {
                visible_at(render_distance.clamp(0, 31) as u8)
            }
        }

        // The animated texture set is the real port; its GL upload goes
        // through the app's `gl::with` bridge.
        pub use rosebed_textures::texture_fx::{FIRE_TILE as fire_tile, TextureFx};

        /// Zig-era upload helper over the real `TextureFx`.
        pub trait TextureFxExt {
            fn upload_gl(&self, terrain: Atlas, items: Atlas, anaglyph: bool);
        }

        impl TextureFxExt for TextureFx {
            fn upload_gl(&self, terrain: Atlas, items: Atlas, anaglyph: bool) {
                gl::with(|gl| self.upload(gl, terrain, items, anaglyph));
            }
        }

        pub struct FlushOptions {
            pub smooth: bool,
            pub fancy: bool,
            pub anaglyph: bool,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Origin {
            pub x: f32,
            pub y: f32,
            pub z: f32,
        }

        // The chunk renderer is the real port; every GL entry point goes
        // through the app's `gl::with` bridge.
        pub use rosebed_chunk_renderer::chunk_renderer::{radius_for, ChunkRenderer, Eye};

        /// Zig-era helpers over the real `ChunkRenderer`. The methods that
        /// share a name with an inherent method carry a `_gl` suffix, because
        /// Rust always resolves inherent methods first.
        pub trait ChunkRendererExt {
            fn loadedCount(&self) -> usize;
            fn hasMesh(&self, chunk_x: i32, chunk_z: i32) -> bool;
            fn markDirty(&mut self, gpa: Gpa, chunk_x: i32, chunk_z: i32) -> Result<()>;
            fn markAllDirty(&mut self, gpa: Gpa) -> Result<()>;
            fn markBlockDirty(&mut self, gpa: Gpa, x: i32, z: i32) -> Result<()>;
            fn flush_gl(
                &mut self,
                gpa: Gpa,
                world: &mut World,
                colorizer: &Colorizer,
                options: FlushOptions,
                x: f64,
                z: f64,
                deadline_ns: u64,
            ) -> Result<u32>;
            fn drawSolid(
                &mut self,
                frame: Gpa,
                shader: Shader,
                frustum: Frustum,
                origin: Origin,
                advanced_opengl: bool,
                cloud_offset: u64,
            ) -> Result<u32>;
            fn drawTranslucent(
                &mut self,
                frame: Gpa,
                shader: Shader,
                frustum: Frustum,
                origin: Origin,
            ) -> Result<()>;
            fn deinit_gl(&mut self, gpa: Gpa);
            fn radiusFor(render_distance: i32) -> i32;
        }

        impl ChunkRendererExt for ChunkRenderer {
            fn loadedCount(&self) -> usize {
                self.loaded_count()
            }

            fn hasMesh(&self, chunk_x: i32, chunk_z: i32) -> bool {
                self.has_mesh(chunk_x, chunk_z)
            }

            fn markDirty(&mut self, _gpa: Gpa, chunk_x: i32, chunk_z: i32) -> Result<()> {
                self.mark_dirty(chunk_x, chunk_z);
                Ok(())
            }

            fn markAllDirty(&mut self, _gpa: Gpa) -> Result<()> {
                self.mark_all_dirty();
                Ok(())
            }

            fn markBlockDirty(&mut self, _gpa: Gpa, x: i32, z: i32) -> Result<()> {
                self.mark_block_dirty(x, z);
                Ok(())
            }

            fn flush_gl(
                &mut self,
                _gpa: Gpa,
                world: &mut World,
                colorizer: &Colorizer,
                options: FlushOptions,
                x: f64,
                z: f64,
                deadline_ns: u64,
            ) -> Result<u32> {
                let options = rosebed_chunk_mesher::chunk_mesher::Options {
                    smooth: options.smooth,
                    fancy: options.fancy,
                    anaglyph: options.anaglyph,
                    ..Default::default()
                };
                match gl::with(|gl| self.flush(gl, world, colorizer, options, x, z, deadline_ns)) {
                    Some(Ok(rebuilt)) => Ok(rebuilt),
                    Some(Err(_)) => Err(Error::Other),
                    None => Ok(0),
                }
            }

            fn drawSolid(
                &mut self,
                _frame: Gpa,
                shader: Shader,
                frustum: Frustum,
                origin: Origin,
                advanced_opengl: bool,
                cloud_offset: u64,
            ) -> Result<u32> {
                let Some(shader) = shader.real() else {
                    return Ok(0);
                };
                let eye = Eye {
                    x: origin.x as f64,
                    y: origin.y as f64,
                    z: origin.z as f64,
                };
                Ok(gl::with(|gl| {
                    self.draw_solid(gl, &shader, &frustum, eye, advanced_opengl, cloud_offset)
                })
                .unwrap_or(0))
            }

            fn drawTranslucent(
                &mut self,
                _frame: Gpa,
                shader: Shader,
                frustum: Frustum,
                origin: Origin,
            ) -> Result<()> {
                let Some(shader) = shader.real() else {
                    return Ok(());
                };
                let eye = Eye {
                    x: origin.x as f64,
                    y: origin.y as f64,
                    z: origin.z as f64,
                };
                gl::with(|gl| self.draw_translucent(gl, &shader, &frustum, eye));
                Ok(())
            }

            fn deinit_gl(&mut self, _gpa: Gpa) {
                gl::with(|gl| self.deinit(gl));
            }

            fn radiusFor(render_distance: i32) -> i32 {
                radius_for(render_distance.clamp(0, 31) as u8)
            }
        }

        pub mod gui {
            pub use rosebed_gui::gui::{scaled_resolution, Backdrop, Scaled};
        }

        pub mod item_lighting {
            pub use rosebed_render_core::item_lighting::*;
        }

        pub mod mob_model {
            pub use rosebed_mob_model::mob_model::*;
        }

        pub mod held_item {
            pub use rosebed_held_item::held_item::*;
        }

        pub mod chunk_mesher {
            pub use rosebed_chunk_mesher::chunk_mesher::block_tint;
        }

        pub mod map_render {
            use super::*;

            pub use rosebed_map_render::map_render::{
                append_background, append_face, append_markers, arm_matrix, base_matrix,
                board_matrix, ARM_SIDES, BOARD_NORMAL,
            };

            // The GL-backed map surface is the real port; its calls go
            // through the app's `gl::with` bridge (see `SurfaceExt`).
            pub use rosebed_map_render::map_render::Surface;

            /// Zig-era helpers over the real `Surface`.
            pub trait SurfaceExt {
                fn upload_gl(&mut self, colors: &[u8], anaglyph: bool);
            }

            impl SurfaceExt for Surface {
                fn upload_gl(&mut self, colors: &[u8], anaglyph: bool) {
                    gl::with(|gl| self.upload(gl, colors, anaglyph));
                }
            }

            // The label helpers are the real map-render port now; only the
            // Zig allocator handle stays in the signature.
            pub fn appendLabel(
                mesh: &mut MeshBuilder,
                _frame: Gpa,
                font: Font,
                text: &str,
            ) -> Result<()> {
                rosebed_map_render::map_render::append_label(mesh, &font, text.as_bytes());
                Ok(())
            }

            pub fn labelText<'a>(name: &'a mut [u8; 16], id: i16) -> &'a str {
                let text = rosebed_map_render::map_render::label_text(name, id);
                std::str::from_utf8(text).unwrap_or("")
            }
        }

        pub mod chat {
            use super::*;

            pub use rosebed_chat_hud::chat::{
                is_allowed, line_alpha, FADE_TICKS, MAX_LINES, MAX_MESSAGE_LENGTH, WRAP_WIDTH,
            };

            // PORT-STUB: the real `chat.State` lives in `rosebed-chat-hud`,
            // whose draw takes that crate's own `gui_shim::Ui` (not
            // `rosebed-gui`'s); the app's chat model is string-backed here.
            #[derive(Default)]
            pub struct State {
                pub open: bool,
                input: String,
                history: Vec<String>,
                scroll: i32,
                messages: Vec<String>,
            }

            impl State {
                pub fn openInput(&mut self) {
                    self.open = true;
                }

                pub fn closeInput(&mut self) {
                    self.open = false;
                    self.input.clear();
                }

                pub fn message(&self) -> &str {
                    &self.input
                }

                pub fn addMessage(&mut self, _font: Font, text: impl AsRef<[u8]>) {
                    self.messages
                        .push(String::from_utf8_lossy(text.as_ref()).into_owned());
                }

                pub fn pushHistory(&mut self, text: &str) {
                    if !text.is_empty() {
                        self.history.push(text.to_owned());
                    }
                }

                pub fn tick(&mut self) {}

                pub fn typeText(&mut self, text: &[u8]) {
                    for &c in text {
                        if is_allowed(c) && self.input.len() < MAX_MESSAGE_LENGTH {
                            self.input.push(c as char);
                        }
                    }
                }

                pub fn backspace(&mut self, whole_word: bool) {
                    if whole_word {
                        while self.input.ends_with(' ') {
                            self.input.pop();
                        }
                        while let Some(c) = self.input.chars().last() {
                            if c == ' ' {
                                break;
                            }
                            self.input.pop();
                        }
                    } else {
                        self.input.pop();
                    }
                }

                pub fn setTextFromHistory(&mut self, direction: i32) {
                    let _ = direction;
                }

                pub fn scrollBy(&mut self, amount: i32) {
                    self.scroll = (self.scroll + amount).max(0);
                }

                pub fn clear(&mut self) {
                    self.messages.clear();
                    self.scroll = 0;
                }
            }

            pub fn draw(_ui: Ui, _state: &mut State) -> Result<()> {
                Ok(())
            }
        }

        pub mod screenshot {
            use super::*;

            pub const max_name_len: usize = 40;
            pub const saved_prefix: &str = "Saved screenshot as ";
            pub const failed_prefix: &str = "Could not save screenshot: ";

            pub fn save(
                _gpa: Gpa,
                _io: Io,
                _dir: Dir,
                _width: u32,
                _height: u32,
                _name_buf: &mut [u8; max_name_len],
            ) -> Result<&'static str> {
                Err(Error::NotSupported)
            }
        }

        pub mod texture_pack {
            use super::*;

            pub use rosebed_textures::texture_pack::{
                index_of, is_default, Pack, DEFAULT_NAME, FOLDER_NAME,
            };

            // PORT-STUB: the real `open`/`scan` take a `std::path::Path`, but
            // the app's filesystem is still the empty `Io`/`Dir` stand-in with
            // no path behind it. `deinitAll` goes with the local `scan`.
            pub fn open(_io: Io, _base: Dir) -> Result<Dir> {
                Ok(Dir)
            }

            pub fn scan(_gpa: Gpa, _io: Io, _packs_dir: Dir) -> Result<Vec<Pack>> {
                Ok(Vec::new())
            }

            pub fn deinitAll(_gpa: Gpa, _packs: Vec<Pack>) {}
        }

        pub mod entity_render {
            use super::*;

            #[derive(Clone, Copy, Default)]
            pub struct CameraBasis;

            impl CameraBasis {
                pub fn fromLook(_yaw: f32, _pitch: f32) -> CameraBasis {
                    CameraBasis
                }
            }

            pub const shadow_opacity: f32 = 0.5;

            pub fn mobShadowSize(_type_id: game::mob::MobType) -> f32 {
                0.5
            }

            pub fn appendItem(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _item: &game::ItemEntity,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendItemShadow(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _item: &game::ItemEntity,
                _camera_eye: Vec3,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendEntityShadow(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _base: &game::Entity,
                _size: f32,
                _opacity: f32,
                _camera_eye: Vec3,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendFallingBlock(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _block: &game::FallingBlock,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPrimedTnt(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _lit: &game::PrimedTnt,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPrimedTntFlash(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _lit: &game::PrimedTnt,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendMovingPiston(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _colorizer: &Colorizer,
                _pos: &BlockPos,
                _piston: &world::piston::Moving,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendParticle(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _particle: &game::Particle,
                _basis: CameraBasis,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendFishHook(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _hook: &game::FishHook,
                _basis: CameraBasis,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendFireball(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _fireball: &game::Fireball,
                _basis: CameraBasis,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendEntityFire(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _base: &game::Entity,
                _basis: CameraBasis,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendThrown(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _projectile: &game::Thrown,
                _basis: CameraBasis,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPlayer(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _player: &game::Player,
                _holding_item: bool,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPlayerHeadBlock(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _player: &game::Player,
                _holding_item: bool,
                _partial: f32,
                _id: Block,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPlayerArmor(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _player: &game::Player,
                _holding_item: bool,
                _partial: f32,
                _layer: mob_model::ArmorLayer,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendMinecart(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _cart: &game::Minecart,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendMinecartCargo(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _cart: &game::Minecart,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendBoat(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _boat: &game::Boat,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPig(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _pig: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPigSaddle(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _pig: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendCow(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _cow: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendChicken(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _chicken: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSheep(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _sheep: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSheepFur(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _sheep: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSlime(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _slime: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSlimeShell(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _slime: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSquid(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _squid: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendGhast(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _ghast: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendWolf(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _wolf: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSpider(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _spider: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSpiderEyes(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _spider: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSkeleton(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _skeleton: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSkeletonBow(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _skeleton: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendCreeper(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _creeper: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendZombie(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _zombie: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendGiant(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _giant: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPigZombie(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _pig_zombie: &game::Mob,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPainting(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _painting: &game::Painting,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendArrow(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _arrow: &game::Arrow,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendItemIcon(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _item: &game::ItemEntity,
                _yaw: f32,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendFishLine(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _hook: &game::FishHook,
                _angler: game::Angler,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod hud {
            use super::*;

            pub use rosebed_chat_hud::hud::{air_bubbles, blinking, AirBubbles, HOTBAR_HEIGHT};

            pub fn draw(
                ui: Ui,
                inventory: &game::Inventory,
                player: &game::Player,
                submerged: bool,
                tick: i64,
            ) -> Result<()> {
                gl::with(|gl| {
                    rosebed_chat_hud::hud::draw(
                        gl,
                        ui,
                        inventory,
                        player,
                        submerged,
                        tick as i32,
                    )
                });
                Ok(())
            }

            pub fn drawCursor(ui: Ui) -> Result<()> {
                gl::with(|gl| rosebed_chat_hud::hud::draw_cursor(gl, ui));
                Ok(())
            }

            pub fn hotbarSlotAt(gx: f32, gy: f32, res: gui::Scaled) -> Option<u8> {
                rosebed_chat_hud::hud::hotbar_slot_at(gx, gy, res)
            }
        }

        pub mod touch {
            use super::*;

            pub use rosebed_touch::touch::{control_at, move_at, Control, Held, DEAD_ZONE};

            pub fn scheme(scheme: game::TouchScheme) -> rosebed_touch::touch::Scheme {
                match scheme {
                    game::TouchScheme::joystick => rosebed_touch::touch::Scheme::Joystick,
                    game::TouchScheme::floating => rosebed_touch::touch::Scheme::Floating,
                    game::TouchScheme::dpad => rosebed_touch::touch::Scheme::Dpad,
                }
            }

            pub fn buttons(buttons: game::TouchButtons) -> rosebed_touch::touch::Buttons {
                match buttons {
                    game::TouchButtons::full => rosebed_touch::touch::Buttons::Full,
                    game::TouchButtons::minimal => rosebed_touch::touch::Buttons::Minimal,
                }
            }

            pub struct DrawOptions {
                pub scheme: game::TouchScheme,
                pub buttons: game::TouchButtons,
                pub origin: Option<[f32; 2]>,
                pub move_: Option<[f32; 2]>,
                pub held: Held,
            }

            // The real `rosebed-touch` overlay takes the same gui `Ui` and
            // atlas the app already has, so this forwards to it directly.
            pub fn draw(ui: Ui, state: DrawOptions, atlas: Atlas) -> Result<()> {
                let state = rosebed_touch::touch::State {
                    scheme: scheme(state.scheme),
                    buttons: buttons(state.buttons),
                    origin: state.origin,
                    move_: state.move_,
                    held: state.held,
                };
                gl::with(|gl| rosebed_touch::touch::draw(gl, ui, state, &atlas));
                Ok(())
            }
        }

        pub mod underwater {
            use super::*;

            pub fn draw(
                _frame: Gpa,
                _shader: Shader,
                _texture: Texture,
                _yaw: f32,
                _pitch: f32,
                _brightness: f32,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod pumpkin_blur {
            use super::*;

            pub fn draw(_frame: Gpa, _shader: Shader, _texture: Texture) -> Result<()> {
                Ok(())
            }
        }

        pub mod portal_overlay {
            use super::*;

            pub fn draw(_frame: Gpa, _shader: Shader, _texture: Texture, _amount: f32) -> Result<()> {
                Ok(())
            }
        }

        pub mod weather {
            pub use rosebed_weather_render::weather::*;
        }

        pub mod selection {
            pub use rosebed_held_item::selection::{append_crack, append_outline};
        }

        pub mod sign_render {
            use super::*;

            pub use rosebed_held_item::sign_render::{append_board, append_board_at};

            // PORT-STUB: `rosebed-held-item`'s `append_text` is typed to its
            // own `world_sign::Sign` shim, not the app's world sign type.
            pub fn appendText(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _font: Font,
                _id: Block,
                _meta: u8,
                _pos: BlockPos,
                _sign: &world::sign::Sign,
                _scale: Option<f32>,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod lightning {
            pub use rosebed_weather_render::lightning::append;
        }

        pub mod menu {
            use super::*;

            pub use rosebed_gui::menu::{action_at, saving_color, Action};

            /// Thin call-shape adapter over the real menu draw: the app's
            /// free-function site has no `Gl`, so it goes through `gl::with`.
            pub fn draw(ui: Ui, saving: bool, ticks: u32, partial: f32) -> Result<()> {
                gl::with(|gl| rosebed_gui::menu::draw(gl, ui, saving, ticks, partial));
                Ok(())
            }
        }

        pub mod debug_graph {
            use super::*;

            pub use rosebed_debug_render::debug_graph::{Samples, SAMPLE_COUNT};

            // PORT-STUB: the real `draw` takes the real `Shader` from
            // `rosebed-render-gl`; the app's shader is still a local handle.
            pub fn draw(
                _frame: Gpa,
                _shader: Shader,
                _samples: &mut Samples,
                _width: f32,
                _height: f32,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod debug_overlay {
            use super::*;

            pub use rosebed_debug_render::debug_overlay::Stats;

            // PORT-STUB: the real `rosebed-debug-render` overlay builds its
            // own `gui::Ui` from the window size; the app draws its debug
            // screens elsewhere, so this adapter stays inert.
            pub fn draw(_ui: Ui, _stats: Stats) -> Result<()> {
                Ok(())
            }
        }

        pub mod achievement_toast {
            use super::*;

            #[derive(Default, Clone, Copy)]
            pub struct State;

            impl State {
                pub fn announce(&mut self, _id: game::achievements::Id, _now: f32) {}

                pub fn hint(&mut self, _id: game::achievements::Id, _now: f32) {}
            }

            pub fn draw(_ui: Ui, _state: State, _now: f32, _key: &str) -> Result<()> {
                Ok(())
            }
        }

        pub mod screen {
            use super::*;

            pub mod container {
                pub use rosebed_screens_container::container::*;
            }

            pub mod options {
                use super::*;

                pub use super::super::gui::Backdrop;
                // The real hit-testing, drawing and slider math only need the
                // gui resolution and the ported settings view, which the app
                // already has.
                pub use rosebed_screens_menu::options::{hit_at, slider_value_at, Hit, Slider};

                pub fn draw(
                    ui: Ui,
                    settings: &game::Settings,
                    backdrop: Backdrop,
                ) -> Result<()> {
                    gl::with(|gl| {
                        rosebed_screens_menu::options::draw(gl, ui, settings.ported(), backdrop)
                    });
                    Ok(())
                }
            }

            pub mod video_settings {
                use super::*;

                pub use super::options::Backdrop;
                pub use rosebed_screens_menu::video_settings::{hit_at, order, Hit};

                // PORT-STUB: the real `cycle` takes `rosebed-settings`'
                // `Settings`; this keeps the app's settings model. The `Hit`
                // set and the hit-testing above are the real ones.
                pub fn cycle(settings: &mut game::Settings, hit: Hit) {
                    match hit {
                        Hit::Graphics => settings.fancy_graphics = !settings.fancy_graphics,
                        Hit::RenderDistance => {
                            settings.render_distance = match settings.render_distance {
                                game::RenderDistance::tiny => game::RenderDistance::short,
                                game::RenderDistance::short => game::RenderDistance::normal,
                                game::RenderDistance::normal => game::RenderDistance::far,
                                game::RenderDistance::far => game::RenderDistance::tiny,
                            }
                        }
                        Hit::AmbientOcclusion => {
                            settings.ambient_occlusion = !settings.ambient_occlusion
                        }
                        Hit::FramerateLimit => {
                            settings.framerate_limit = match settings.framerate_limit {
                                game::FramerateLimit::max => game::FramerateLimit::balanced,
                                game::FramerateLimit::balanced => game::FramerateLimit::power_saver,
                                game::FramerateLimit::power_saver => game::FramerateLimit::max,
                            }
                        }
                        Hit::Anaglyph => settings.anaglyph = !settings.anaglyph,
                        Hit::ViewBobbing => settings.view_bobbing = !settings.view_bobbing,
                        Hit::GuiScale => {
                            settings.gui_scale = match settings.gui_scale {
                                game::GuiScale::auto => game::GuiScale::small,
                                game::GuiScale::small => game::GuiScale::normal,
                                game::GuiScale::normal => game::GuiScale::large,
                                game::GuiScale::large => game::GuiScale::auto,
                            }
                        }
                        Hit::AdvancedOpengl => {
                            settings.advanced_opengl = !settings.advanced_opengl
                        }
                        Hit::TextureFiltering => {
                            settings.texture_filtering = match settings.texture_filtering {
                                game::TextureFiltering::off => game::TextureFiltering::mipmaps,
                                game::TextureFiltering::mipmaps => {
                                    game::TextureFiltering::anisotropic_4x
                                }
                                game::TextureFiltering::anisotropic_4x => {
                                    game::TextureFiltering::anisotropic_16x
                                }
                                game::TextureFiltering::anisotropic_16x => {
                                    game::TextureFiltering::off
                                }
                            }
                        }
                        Hit::Fullscreen => settings.fullscreen = !settings.fullscreen,
                        Hit::Done => {}
                    }
                }

                // PORT-STUB: the real `draw` takes `rosebed-settings`'
                // `Settings`; the app still carries its own model.
                pub fn draw(
                    ui: Ui,
                    settings: &game::Settings,
                    backdrop: Backdrop,
                ) -> Result<()> {
                    gl::with(|gl| {
                        rosebed_screens_menu::video_settings::draw(
                            gl,
                            ui,
                            settings.ported(),
                            backdrop,
                        )
                    });
                    Ok(())
                }
            }

            pub mod controls {
                use super::*;

                pub use super::options::Backdrop;

                #[derive(Clone, Copy, PartialEq, Eq)]
                pub enum Hit {
                    binding(game::Binding),
                    done,
                }

                pub fn hitAt(mouse_x: f32, mouse_y: f32, res: gui::Scaled) -> Option<Hit> {
                    match rosebed_screens_misc::controls::hit_at(mouse_x, mouse_y, res)? {
                        rosebed_screens_misc::controls::Hit::Binding(binding) => {
                            Some(Hit::binding(game::Binding::from_ported(binding)))
                        }
                        rosebed_screens_misc::controls::Hit::Done => Some(Hit::done),
                    }
                }

                pub fn keyName(key: u32) -> &'static str {
                    rosebed_screens_misc::controls::key_name(key)
                }

                pub fn draw(
                    ui: Ui,
                    settings: &game::Settings,
                    backdrop: Backdrop,
                    rebinding: Option<game::Binding>,
                ) -> Result<()> {
                    gl::with(|gl| {
                        rosebed_screens_misc::controls::draw(
                            gl,
                            &ui,
                            &settings.ported(),
                            backdrop,
                            rebinding.map(game::Binding::ported),
                        )
                    });
                    Ok(())
                }
            }

            pub use rosebed_screens_world::create_world;

            pub use rosebed_screens_world::multiplayer;

            pub mod achievements {
                use super::*;

                pub use rosebed_screens_menu::achievements::hit_at;

                #[derive(Default, Clone)]
                pub struct State {
                    scroll: f32,
                }

                impl State {
                    pub fn tick(&mut self) {}

                    pub fn drag(&mut self, _mouse_x: f32, _mouse_y: f32, _res: gui::Scaled, grabbing: bool) {
                        if !grabbing {
                            self.scroll = self.scroll.max(0.0);
                        }
                    }
                }

                // PORT-STUB: the real `draw` needs `rosebed-stats`' `Stats`
                // and the real achievements `State`; the app keeps its own
                // stats model and a minimal view state.
                pub fn draw(
                    _ui: Ui,
                    _state: &State,
                    _stats: &game::stats::Stats,
                    _progress: f32,
                    _now: f32,
                    _key: &str,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod stats {
                use super::*;

                #[derive(Clone, Copy, PartialEq, Eq, Default)]
                pub enum Tab {
                    #[default]
                    general,
                    blocks,
                    items,
                }

                impl Tab {
                    pub fn index(self) -> usize {
                        match self {
                            Tab::general => 0,
                            Tab::blocks => 1,
                            Tab::items => 2,
                        }
                    }
                }

                #[derive(Clone, Copy)]
                pub struct Sort {
                    pub column: usize,
                    pub ascending: bool,
                }

                #[derive(Default)]
                pub struct Scroll([f32; 3]);

                impl Scroll {
                    pub fn set(&mut self, tab: Tab, value: f32) {
                        self.0[tab.index()] = value;
                    }

                    pub fn get(&self, tab: Tab) -> f32 {
                        self.0[tab.index()]
                    }
                }

                #[derive(Default)]
                pub struct State {
                    pub tab: Tab,
                    pub scroll: Scroll,
                    pub sort: [Option<Sort>; 3],
                    pub pressed: Option<usize>,
                    blocks: Vec<u8>,
                    items: Vec<u8>,
                }

                impl State {
                    pub fn init(_gpa: Gpa, _source: &game::stats::Stats) -> Result<State> {
                        Ok(State::default())
                    }

                    pub fn deinit(&mut self, _gpa: Gpa) {
                        self.blocks.clear();
                        self.items.clear();
                    }

                    pub fn scrollOf(&self) -> f32 {
                        self.scroll.get(self.tab)
                    }
                }

                #[derive(Clone, Copy)]
                pub enum Hit {
                    done,
                    tab(Tab),
                    header(usize),
                }

                pub fn hitAt(
                    _mouse_x: f32,
                    _mouse_y: f32,
                    _res: gui::Scaled,
                    _state: &State,
                ) -> Option<Hit> {
                    None
                }

                pub fn draw(
                    _ui: Ui,
                    _state: &State,
                    _stats: &game::stats::Stats,
                ) -> Result<()> {
                    Ok(())
                }

                pub fn applySort(
                    state: &mut State,
                    _stats: &mut game::stats::Stats,
                    column: usize,
                ) {
                    state.sort[state.tab.index()] = Some(Sort {
                        column,
                        ascending: true,
                    });
                }

                pub fn clampScroll(_res: gui::Scaled, _state: &State, scroll: f32) -> f32 {
                    scroll.max(0.0)
                }

                pub fn dragScroll(_res: gui::Scaled, _state: &State, dy: f32) -> f32 {
                    -dy
                }

                pub fn scrollStep(_tab: Tab) -> f32 {
                    12.0
                }

                pub fn scrollbarAt(
                    _mouse_x: f32,
                    _mouse_y: f32,
                    _res: gui::Scaled,
                    _state: &State,
                ) -> bool {
                    false
                }
            }

            pub use rosebed_screens_simple::edit_sign;

            pub mod furnace {
                use super::*;

                pub use rosebed_screens_container::furnace::slots;

                // PORT-STUB: `draw` still takes the app's `game::Inventory`,
                // `world::furnace::Furnace` and stack types; the real draw is
                // typed to `rosebed-inventory`/`rosebed-tiles`.
                pub fn draw(
                    _ui: Ui,
                    _inventory: &game::Inventory,
                    _furnace: &world::furnace::Furnace,
                    _held: Option<game::ItemStack>,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod chest {
                use super::*;

                pub use rosebed_screens_container::chest::{
                    height, slot_count, slots, MAX_ROWS as max_rows,
                    MAX_SLOT_COUNT as max_slot_count,
                };

                // PORT-STUB: `draw`/`drawCargo` still take the app's
                // `game::Inventory`, `world::chest::Chest` and stack types;
                // the real draws are typed to `rosebed-inventory`/`rosebed-tiles`.
                pub fn draw(
                    _ui: Ui,
                    _inventory: &game::Inventory,
                    _upper: &world::chest::Chest,
                    _lower: Option<&world::chest::Chest>,
                    _held: Option<game::ItemStack>,
                ) -> Result<()> {
                    Ok(())
                }

                pub fn drawCargo(
                    _ui: Ui,
                    _inventory: &game::Inventory,
                    _items: &[Option<game::ItemStack>],
                    _name: &str,
                    _held: Option<game::ItemStack>,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod dispenser {
                use super::*;

                pub use rosebed_screens_container::dispenser::slots;

                // PORT-STUB: `draw` still takes the app's `game::Inventory`,
                // `world::dispenser::Dispenser` and stack types.
                pub fn draw(
                    _ui: Ui,
                    _inventory: &game::Inventory,
                    _open: &world::dispenser::Dispenser,
                    _held: Option<game::ItemStack>,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod crafting {
                use super::*;

                pub use rosebed_screens_container::crafting::slots;

                // PORT-STUB: `draw` still takes the app's `game::Inventory`
                // and stack types.
                pub fn draw(
                    _ui: Ui,
                    _inventory: &game::Inventory,
                    _grid: [Option<game::ItemStack>; 9],
                    _held: Option<game::ItemStack>,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod inventory {
                use super::*;

                pub use rosebed_screens_container::inventory::slots;

                // PORT-STUB: `draw` still takes the app's `game::Inventory`,
                // `mob_model::Model` and stack types.
                pub fn draw(
                    _ui: Ui,
                    _biped: mob_model::Model,
                    _inventory: &game::Inventory,
                    _grid: [Option<game::ItemStack>; 4],
                    _held: Option<game::ItemStack>,
                ) -> Result<()> {
                    Ok(())
                }
            }

            // The simple screens are the real ports: they draw with the
            // app's real `Ui` and the GL calls go through `gl::with`.
            pub use rosebed_screens_simple::{confirm, death, loading, mojang};

            // The title screen is the real port in `rosebed-screens-misc`;
            // this adapter keeps the app's enum names and routes the GL draw
            // through `gl::with`.
            pub mod title {
                use super::*;

                #[derive(Clone, Copy, Debug, PartialEq, Eq)]
                pub enum Action {
                    singleplayer,
                    multiplayer,
                    texture_packs,
                    options,
                    quit,
                    github,
                }

                impl From<rosebed_screens_misc::title::Action> for Action {
                    fn from(action: rosebed_screens_misc::title::Action) -> Action {
                        use rosebed_screens_misc::title::Action as Ported;
                        match action {
                            Ported::Singleplayer => Action::singleplayer,
                            Ported::Multiplayer => Action::multiplayer,
                            Ported::TexturePacks => Action::texture_packs,
                            Ported::Options => Action::options,
                            Ported::Quit => Action::quit,
                            Ported::Github => Action::github,
                        }
                    }
                }

                pub fn actionAt(mouse_x: f32, mouse_y: f32, res: gui::Scaled) -> Option<Action> {
                    rosebed_screens_misc::title::action_at(mouse_x, mouse_y, res).map(Action::from)
                }

                pub fn draw(
                    ui: Ui,
                    splash: &str,
                    now_ms: u64,
                    github_icon: Option<Atlas>,
                ) -> Result<()> {
                    gl::with(|gl| {
                        rosebed_screens_misc::title::draw(
                            gl,
                            &ui,
                            splash.as_bytes(),
                            now_ms,
                            github_icon,
                        )
                    });
                    Ok(())
                }
            }
            pub use rosebed_screens_world::select_world;

            // The texture-pack list is the real port in
            // `rosebed-screens-misc`; this adapter keeps the app's hit names
            // and routes the GL draw through `gl::with`.
            pub mod texture_packs {
                use super::*;

                #[derive(Clone, Copy)]
                pub enum Hit {
                    entry(usize),
                    open_folder,
                    done,
                }

                impl From<rosebed_screens_misc::texture_packs::Hit> for Hit {
                    fn from(hit: rosebed_screens_misc::texture_packs::Hit) -> Hit {
                        use rosebed_screens_misc::texture_packs::Hit as Ported;
                        match hit {
                            Ported::Entry(index) => Hit::entry(index),
                            Ported::OpenFolder => Hit::open_folder,
                            Ported::Done => Hit::done,
                        }
                    }
                }

                pub const entry_height: f32 =
                    rosebed_screens_misc::texture_packs::ENTRY_HEIGHT;

                pub fn scrollbarAt(
                    mouse_x: f32,
                    mouse_y: f32,
                    res: gui::Scaled,
                    count: usize,
                ) -> bool {
                    rosebed_screens_misc::texture_packs::scrollbar_at(mouse_x, mouse_y, res, count)
                }

                pub fn clampScroll(res: gui::Scaled, count: usize, scroll: f32) -> f32 {
                    rosebed_screens_misc::texture_packs::clamp_scroll(res, count, scroll)
                }

                pub fn dragScroll(
                    res: gui::Scaled,
                    count: usize,
                    scroll: f32,
                    dy: f32,
                ) -> f32 {
                    rosebed_screens_misc::texture_packs::drag_scroll(res, count, scroll, dy)
                }

                pub fn hitAt(
                    mouse_x: f32,
                    mouse_y: f32,
                    res: gui::Scaled,
                    count: usize,
                    scroll: f32,
                ) -> Option<Hit> {
                    rosebed_screens_misc::texture_packs::hit_at(
                        mouse_x, mouse_y, res, count, scroll,
                    )
                    .map(Hit::from)
                }

                pub fn draw(
                    ui: Ui,
                    packs: &[texture_pack::Pack],
                    thumbnails: &[Atlas],
                    selected: Option<usize>,
                    scroll: f32,
                ) -> Result<()> {
                    gl::with(|gl| {
                        rosebed_screens_misc::texture_packs::draw(
                            gl,
                            &ui,
                            packs,
                            thumbnails,
                            selected,
                            scroll,
                        )
                    });
                    Ok(())
                }
            }

        }
    }
}

// === APP PORT ===

const ticks_per_second: f32 = 20.0;
const screen_width: i32 = 854;
const screen_height: i32 = 480;
const init_flags: sdl3::InitFlags = sdl3::InitFlags {
    video: true,
    audio: true,
    gamepad: true,
};
const fov_y_radians: f32 = 70.0 * std::f32::consts::PI / 180.0;
const near_plane: f32 = 0.05;
const far_plane: f32 = 1000.0;
const chunk_load_budget_ns: u64 = 8 * 1_000_000;
const chunk_stream_budget_ns: u64 = 4 * 1_000_000;
const spawn_position: Vec3 = Vec3::new(8.0, 90.0, 8.0);
const touch_dig_delay_ms: u64 = 180;
const touch_drag_slop: f32 = 12.0;
const max_touches: usize = 4;
const touch_split_hold_ms: u64 = 350;
const pad_dead_zone: f32 = 0.25;
const pad_trigger_press: f32 = 0.5;
const pad_trigger_release: f32 = 0.3;
const pad_look_speed: f32 = 1000.0;
const pad_cursor_speed: f32 = 1.2;
const pad_scroll_speed: f32 = 8.0;

// PORT-STUB: embedded image assets (icon/github/touch). The generated
// `rosebed-assets` tree has no `icon.png`, `github.png` or touch art, so these
// stay empty until those files join the assets set; everything else the app
// embeds comes from `rosebed-assets` through the `assets` adapter above.
const icon_png: &[u8] = include_bytes!("../../../../web/favicon-96x96.png");
const github_png: &[u8] = include_bytes!("../../../../web/github.png");
const touch_png: &[u8] = include_bytes!("../../../../android/hud.png");

fn splashes() -> &'static [String] {
    static SPLASHES: OnceLock<Vec<String>> = OnceLock::new();
    SPLASHES.get_or_init(|| {
        let text = String::from_utf8_lossy(assets::title::splashes_txt::bytes);
        text.split(['\r', '\n'])
            .map(|line| line.trim_matches([' ', '\t']).to_owned())
            .filter(|line| !line.is_empty())
            .collect()
    })
}

fn pick_splash(rand: &mut JavaRandom) -> &'static str {
    let list = splashes();
    let chosen = list[rand.next_int_bound(list.len() as i32) as usize].as_str();
    let now = match sdl3::time::Time::get_current() {
        Ok(now) => now,
        Err(_) => return chosen,
    };
    let date = match sdl3::time::DateTime::from_time(now, true) {
        Ok(date) => date,
        Err(_) => return chosen,
    };
    let month = date.month as i32;
    if month == 11 && date.day == 9 {
        return "Happy birthday, ez!";
    }
    if month == 6 && date.day == 1 {
        return "Happy birthday, Notch!";
    }
    if month == 12 && date.day == 24 {
        return "Merry X-mas!";
    }
    if month == 1 && date.day == 1 {
        return "Happy new year!";
    }
    chosen
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum TouchRole {
    #[default]
    none,
    r#move,
    button,
    world,
}

#[derive(Clone, Copy)]
struct Touch {
    id: u64,
    role: TouchRole,
    control: render::touch::Control,
    still_since_ms: u64,
    travel: f32,
    digging: bool,
}

impl Default for Touch {
    fn default() -> Touch {
        Touch {
            id: 0,
            role: TouchRole::none,
            control: render::touch::Control::Move,
            still_since_ms: 0,
            travel: 0.0,
            digging: false,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct SlotPaint(u128);

impl SlotPaint {
    fn empty() -> SlotPaint {
        SlotPaint(0)
    }

    fn set(&mut self, index: usize) {
        self.0 |= 1 << index;
    }

    fn isSet(self, index: usize) -> bool {
        self.0 & (1 << index) != 0
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Keys {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    jump: bool,
    sneak: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Screen {
    #[default]
    title,
    select_world,
    create_world,
    multiplayer,
    texture_packs,
    confirm_delete,
    loading,
    playing,
}

const name_buffer_len: usize = 64;

struct NameBuffer {
    bytes: [u8; name_buffer_len],
    len: usize,
}

impl Default for NameBuffer {
    fn default() -> NameBuffer {
        NameBuffer {
            bytes: [0; name_buffer_len],
            len: 0,
        }
    }
}

impl NameBuffer {
    fn text(&self) -> &[u8] {
        &self.bytes[..self.len]
    }

    fn set(&mut self, value: &[u8]) {
        self.len = value.len().min(self.bytes.len());
        self.bytes[..self.len].copy_from_slice(&value[..self.len]);
    }
}

#[derive(Clone, Copy)]
struct Loading {
    done: usize,
    total: usize,
    next: i32,
    center: [i32; 2],
    title: &'static str,
}

impl Default for Loading {
    fn default() -> Loading {
        Loading {
            done: 0,
            total: 0,
            next: 0,
            center: [0, 0],
            title: "Loading level",
        }
    }
}

const spawn_load_radius: i32 = 3;
const autosave_interval_ticks: u32 = 40;
const save_chunks_per_pass: usize = 24;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum OptionsParent {
    #[default]
    title,
    pause,
}

#[derive(Clone, Copy)]
struct Digging {
    pos: BlockPos,
    progress: f32,
    sound_ticks: u32,
}

pub struct AppState {
    gpa: Gpa,
    frame: Gpa,
    fps_capper: sdl3::extras::FramerateCapper,
    window: sdl3::video::Window,
    gl_context: sdl3::video::gl::Context,
    textures: render::Textures,
    map_surface: render::map_render::Surface,
    texture_fx: render::TextureFx,
    sound: Option<audio::Manager>,
    colorizer: render::Colorizer<'static>,
    sky: render::SkyRenderer,
    font: render::Font,
    shader: render::Shader,
    level: game::Level,
    /// Terrain generator the world decoration pipeline drives (the hub's own
    /// generator is a reduced stub; see `game::Level`).
    generator: world::Generator,
    /// The real entity manager (the hub's own list is a reduced stub; see
    /// `game::Level`).
    entities: game::Entities,
    chunks: render::ChunkRenderer,
    timer: Timer,
    frame_started_ns: u64,
    chunk_stream_deadline_ns: u64,
    chunk_stream_cost_ns: u64,
    chunk_streamed_this_frame: bool,
    cloud_offset: u64,
    fog_brightness: f32,
    prev_fog_brightness: f32,
    chunks_drawn: u32,
    equip: render::held_item::Equip,
    player: game::Player,
    touches: [Touch; max_touches],
    touch_move: Option<[f32; 2]>,
    touch_origin: Option<[f32; 2]>,
    slot_press_since_ms: Option<u64>,
    slot_paint: Option<SlotPaint>,
    pad: Pad,
    keys: Keys,
    mouse_left_down: bool,
    last_held_swing_tick: u64,
    missed_click_cooldown: u32,
    digging: Option<Digging>,
    mouse_x: f32,
    mouse_y: f32,
    screen: Screen,
    splash: &'static str,
    github_icon: Option<render::Atlas>,
    touch_atlas: Option<render::Atlas>,
    mojang_until_ms: u64,
    inventory_open: bool,
    sign_edit: Option<render::screen::edit_sign::State>,
    workbench_open: bool,
    furnace_open: Option<BlockPos>,
    chest_open: Option<BlockPos>,
    dispenser_open: Option<BlockPos>,
    minecart_open: game::EntityId,
    paused: bool,
    dead: bool,
    options_open: bool,
    video_open: bool,
    controls_open: bool,
    rebinding: Option<game::Binding>,
    show_debug: bool,
    hide_gui: bool,
    screenshot_pending: bool,
    debug_graph: render::debug_graph::Samples,
    anaglyph_pass: render::anaglyph::Pass,
    third_person: bool,
    freecam: game::Freecam,
    frames_this_second: u32,
    chunk_updates_this_second: u32,
    debug_fps: u32,
    debug_chunk_updates: u32,
    debug_latched_ms: u64,
    options_parent: OptionsParent,
    dragging_slider: Option<render::screen::options::Slider>,
    dragging_scrollbar: bool,
    settings: game::Settings,
    held_stack: Option<game::ItemStack>,
    crafting_grid: [Option<game::ItemStack>; 4],
    workbench_grid: [Option<game::ItemStack>; 9],
    io: Io,
    base_path: String,
    base_dir: Dir,
    saves_dir: std::path::PathBuf,
    packs_dir: Dir,
    packs: Vec<render::texture_pack::Pack>,
    pack_thumbnails: Vec<render::Atlas>,
    pack_scroll: f32,
    save_handle: Option<world::save::Save>,
    open_folder: NameBuffer,
    open_name: NameBuffer,
    summaries: Vec<world::save::Summary>,
    selected_world: Option<usize>,
    last_list_click_ms: u64,
    list_scroll: f32,
    create_state: render::screen::create_world::State,
    multiplayer_state: render::screen::multiplayer::State,
    loading: Loading,
    dimension: world::Dimension,
    needs_spawn: bool,
    pending_portal: bool,
    ticks_since_save: u32,
    rain_sound_ticks: u32,
    pause_save_frames: u32,
    pause_ticks: u32,
    pause_saving: bool,
    link: Option<Box<Link>>,
    stats: game::stats::Stats,
    stats_sync_cooldown: i32,
    stats_open: bool,
    achievements_open: bool,
    achievements_view: render::screen::achievements::State,
    achievements_grabbing: bool,
    achievement_toast: render::achievement_toast::State,
    stats_view: render::screen::stats::State,
    chat: render::chat::State,
}

fn player_at_spawn() -> game::Player {
    let mut player = game::Player::spawn(spawn_position);
    player.inventory = starter_inventory();
    player
}

fn starter_inventory() -> game::Inventory {
    game::Inventory::default()
}

fn debug_stats(app_state: &AppState) -> render::debug_overlay::Stats {
    let loaded: u32 = app_state.chunks.loadedCount() as u32;
    let entities: u32 = app_state.entities.count() as u32;
    let memory = core::process::sample();
    render::debug_overlay::Stats {
        fps: app_state.debug_fps,
        chunk_updates: app_state.debug_chunk_updates,
        renderers_rendered: app_state.chunks_drawn,
        renderers_loaded: loaded,
        entities_rendered: entities,
        entities_total: entities,
        particles: (app_state.entities.particles.len()
            + app_state.entities.pickups.len()) as u32,
        chunk_cache: app_state.level.world_map.chunks.len() as u32,
        x: app_state.player.base.position.x,
        y: app_state.player.base.position.y,
        z: app_state.player.base.position.z,
        yaw: app_state.player.yaw,
        used_memory: memory.used,
        allocated_memory: memory.allocated,
        max_memory: memory.max,
    }
}

fn player_chunk_coord(app_state: &AppState) -> world::ChunkCoord {
    let centre = if app_state.freecam.active {
        app_state.freecam.position
    } else {
        app_state.player.base.position
    };
    let x: i32 = math_util::floor_double(centre.x);
    let z: i32 = math_util::floor_double(centre.z);
    world::ChunkCoord {
        x: x.div_euclid(world::chunk::width),
        z: z.div_euclid(world::chunk::width),
    }
}

fn view_radius(app_state: &AppState) -> i32 {
    render::ChunkRenderer::radiusFor(app_state.settings.render_distance.backingInt())
}

struct Pending {
    coord: world::ChunkCoord,
    distance: i64,
}

impl Pending {
    fn nearest_first(a: &Pending, b: &Pending) -> bool {
        a.distance < b.distance
    }
}

fn ensure_chunks_around_player(app_state: &mut AppState) -> Result<()> {
    let center = player_chunk_coord(app_state);
    let radius = view_radius(app_state);

    let mut pending: Vec<Pending> = Vec::new();

    let mut cx = center.x - radius - 1;
    while cx <= center.x + radius + 1 {
        let mut cz = center.z - radius - 1;
        while cz <= center.z + radius + 1 {
            if app_state.level.world_map.isDecorated(cx, cz) {
                if !app_state.chunks.hasMesh(cx, cz)
                    && neighborhood_decorated(&app_state.level.world_map, cx, cz)
                {
                    app_state.chunks.markDirty(app_state.gpa, cx, cz)?;
                }
                cz += 1;
                continue;
            }
            if app_state.link.is_some() {
                cz += 1;
                continue;
            }
            let dx: i64 = (cx - center.x) as i64;
            let dz: i64 = (cz - center.z) as i64;
            pending.push(Pending {
                coord: world::ChunkCoord { x: cx, z: cz },
                distance: dx * dx + dz * dz,
            });
            cz += 1;
        }
        cx += 1;
    }

    pending.sort_unstable_by(|a, b| {
        if Pending::nearest_first(a, b) {
            std::cmp::Ordering::Less
        } else if Pending::nearest_first(b, a) {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    });

    for entry in pending {
        loop {
            let started = sdl3::timer::get_nanoseconds_since_init();
            if app_state.chunk_streamed_this_frame
                && started.wrapping_add(app_state.chunk_stream_cost_ns)
                    > app_state.chunk_stream_deadline_ns
            {
                return Ok(());
            }

            let step = app_state.level.world_map.stepDecorate(
                &mut app_state.generator,
                entry.coord.x,
                entry.coord.z,
            );

            app_state.chunk_stream_cost_ns =
                sdl3::timer::get_nanoseconds_since_init().wrapping_sub(started);
            app_state.chunk_streamed_this_frame = true;
            if step != world::DecorateStep::Generated {
                break;
            }
        }
        mark_meshable_around(app_state, entry.coord)?;
    }
    Ok(())
}

fn neighborhood_decorated(world_map: &world::World, chunk_x: i32, chunk_z: i32) -> bool {
    for dx in -1..=1 {
        for dz in -1..=1 {
            if !world_map.isDecorated(chunk_x + dx, chunk_z + dz) {
                return false;
            }
        }
    }
    true
}

fn mark_meshable_around(app_state: &mut AppState, coord: world::ChunkCoord) -> Result<()> {
    for dx in -1..=1 {
        for dz in -1..=1 {
            let cx = coord.x + dx;
            let cz = coord.z + dz;
            if app_state.chunks.hasMesh(cx, cz)
                || neighborhood_decorated(&app_state.level.world_map, cx, cz)
            {
                app_state.chunks.markDirty(app_state.gpa, cx, cz)?;
            }
        }
    }
    Ok(())
}

const persist_root: &str = "/rosebed";
const repository_url: &str = "https://github.com/mdmrk/rosebed";

#[cfg(target_arch = "wasm32")]
unsafe extern "C" {
    fn rosebed_persist();
}

fn persist() {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        rosebed_persist();
    }
}

fn internal_storage_path() -> Result<String> {
    let path = match sdl3::platform::android_internal_storage_path() {
        Ok(Some(path)) => path,
        _ => return Err(Error::NoInternalStorage),
    };
    Ok(path.to_string_lossy().into_owned())
}

fn set_icon(window: &mut sdl3::video::Window) -> Result<()> {
    let stream = sdl3::iostream::Stream::from_const_mem(icon_png)?;
    let icon = sdl3::surface::Surface::from_png_io(stream, true)?;
    window.set_icon(&icon)?;
    Ok(())
}

pub fn init(_init_data: sdl3::Init) -> Result<(AppState, sdl3::AppResult)> {
    if ANDROID {
        sdl3::hints::set(sdl3::hints::Hint::JoystickHidapi, "0")?;
    }
    sdl3::init::init(init_flags)?;
    log_line("rosebed: phase sdl init ok");

    if ANDROID || IOS {
        sdl3::hints::set(
            sdl3::hints::Hint::Orientations,
            "LandscapeLeft LandscapeRight",
        )?;
    }
    if ANDROID {
        sdl3::hints::set(sdl3::hints::Hint::AndroidTrapBackButton, "1")?;
    }

    sdl3::video::gl::set_attribute(sdl3::video::gl::Attr::DepthSize, 24)?;
    sdl3::video::gl::set_attribute(sdl3::video::gl::Attr::ContextMajorVersion, 3)?;
    sdl3::video::gl::set_attribute(
        sdl3::video::gl::Attr::ContextMinorVersion,
        if GLES { 0 } else { 3 },
    )?;
    sdl3::video::gl::set_attribute(
        sdl3::video::gl::Attr::ContextProfileMask,
        if GLES {
            sdl3::video::gl::Profile::Es.value()
        } else {
            sdl3::video::gl::Profile::Core.value()
        },
    )?;

    let mut window = sdl3::video::Window::new(
        "Rosebed",
        screen_width as u32,
        screen_height as u32,
        sdl3::video::WindowOptions {
            open_gl: true,
            resizable: true,
            fill_document: WASM,
            fullscreen: ANDROID || IOS,
        },
    )?;

    if !WASM && !ANDROID && !IOS {
        if let Err(err) = set_icon(&mut window) {
            eprintln!("could not set the window icon: {err:?}");
        }
    }

    let mut gl_context = sdl3::video::gl::Context::init(&window)?;
    gl::load().map_err(|_| Error::GlInitFailed)?;
    log_line("rosebed: phase gl loaded");

    sdl3::mouse::set_window_relative_mode(&mut window, false)?;

    let gpa = Gpa;
    let frame_arena = Arena::init(gpa);
    let io_threaded = ThreadedIo::init(gpa);
    let io = io_threaded.io();
    let base_path = if WASM {
        persist_root.to_owned()
    } else if ANDROID {
        internal_storage_path()?
    } else if IOS {
        sdl3::filesystem::get_pref_path("mdmrk", "rosebed")?
            .to_string_lossy()
            .into_owned()
    } else {
        sdl3::filesystem::get_base_path()?.to_string_lossy().into_owned()
    };
    let base_dir = Dir;
    let saves_dir = world::save::openSavesDir(std::path::Path::new(&base_path))?;
    let packs_dir = render::texture_pack::open(io, base_dir)?;
    log_line(&format!("rosebed: phase paths ok ({base_path})"));

    let mut app_state = AppState {
        gpa,
        frame: frame_arena.allocator(),
        fps_capper: sdl3::extras::FramerateCapper::new(sdl3::extras::Mode::Unlimited),
        window,
        gl_context,
        textures: render::empty_textures(),
        map_surface: render::map_render::Surface::default(),
        texture_fx: render::TextureFx::init(
            sdl3::timer::get_nanoseconds_since_init() as i64,
        ),
        sound: None,
        colorizer: render::UNTINTED,
        sky: render::empty_sky_renderer(),
        font: render::empty_font(),
        shader: render::Shader::default(),
        level: game::Level::init(rosebed_level::level::world::Generator::init(
            world::Dimension::Overworld,
            0,
        )),
        generator: world::Generator::default(),
        entities: game::Entities::default(),
        chunks: render::ChunkRenderer::default(),
        timer: Timer::new(ticks_per_second, sdl3::timer::get_nanoseconds_since_init()),
        frame_started_ns: 0,
        chunk_stream_deadline_ns: 0,
        chunk_stream_cost_ns: 0,
        chunk_streamed_this_frame: false,
        cloud_offset: 0,
        fog_brightness: 0.0,
        prev_fog_brightness: 0.0,
        chunks_drawn: 0,
        equip: render::held_item::Equip::default(),
        player: player_at_spawn(),
        touches: [Touch::default(); max_touches],
        touch_move: None,
        touch_origin: None,
        slot_press_since_ms: None,
        slot_paint: None,
        pad: Pad::default(),
        keys: Keys::default(),
        mouse_left_down: false,
        last_held_swing_tick: 0,
        missed_click_cooldown: 0,
        digging: None,
        mouse_x: 0.0,
        mouse_y: 0.0,
        screen: Screen::title,
        splash: splashes()[0].as_str(),
        github_icon: None,
        touch_atlas: None,
        mojang_until_ms: 0,
        inventory_open: false,
        sign_edit: None,
        workbench_open: false,
        furnace_open: None,
        chest_open: None,
        dispenser_open: None,
        minecart_open: game::Entity::no_id,
        paused: false,
        dead: false,
        options_open: false,
        video_open: false,
        controls_open: false,
        rebinding: None,
        show_debug: false,
        hide_gui: false,
        screenshot_pending: false,
        debug_graph: render::debug_graph::Samples::default(),
        anaglyph_pass: None,
        third_person: false,
        freecam: game::Freecam::default(),
        frames_this_second: 0,
        chunk_updates_this_second: 0,
        debug_fps: 0,
        debug_chunk_updates: 0,
        debug_latched_ms: 0,
        options_parent: OptionsParent::title,
        dragging_slider: None,
        dragging_scrollbar: false,
        settings: game::Settings::default(),
        held_stack: None,
        crafting_grid: [None; 4],
        workbench_grid: [None; 9],
        io,
        base_path,
        base_dir,
        saves_dir,
        packs_dir,
        packs: Vec::new(),
        pack_thumbnails: Vec::new(),
        pack_scroll: 0.0,
        save_handle: None,
        open_folder: NameBuffer::default(),
        open_name: NameBuffer::default(),
        summaries: Vec::new(),
        selected_world: None,
        last_list_click_ms: 0,
        list_scroll: 0.0,
        create_state: render::screen::create_world::init(render::screen::create_world::Mode::Create),
        multiplayer_state: render::screen::multiplayer::State::default(),
        loading: Loading::default(),
        dimension: world::Dimension::Overworld,
        needs_spawn: false,
        pending_portal: false,
        ticks_since_save: 0,
        rain_sound_ticks: 0,
        pause_save_frames: 0,
        pause_ticks: 0,
        pause_saving: false,
        link: None,
        stats: game::stats::Stats::default(),
        stats_sync_cooldown: 0,
        stats_open: false,
        achievements_open: false,
        achievements_view: render::screen::achievements::State::default(),
        achievements_grabbing: false,
        achievement_toast: render::achievement_toast::State::default(),
        stats_view: render::screen::stats::State::default(),
        chat: render::chat::State::default(),
    };
    log_line("rosebed: phase state built");
    app_state.settings = game::options_file::load(gpa, io, base_dir);
    if app_state.settings.fullscreen {
        apply_fullscreen(&mut app_state);
    }
    gl::DepthFunc(gl::LEQUAL);

    app_state.stats =
        game::stats_file::load(gpa, io, base_dir, game::stats_file::default_username)?;
    log_line("rosebed: phase stats ok");

    app_state
        .level
        .world_map
        .rand
        .set_seed(sdl3::timer::get_nanoseconds_since_init() as i64);
    app_state.splash = pick_splash(&mut app_state.level.world_map.rand);

    let startup_pack = render::Textures::openArchive(
        gpa,
        io,
        packs_dir,
        app_state.settings.skin.text(),
    );
    app_state.textures = render::load_textures(
        gpa,
        startup_pack.as_deref(),
        app_state.settings.anaglyph,
    )?;
    apply_texture_filtering(&mut app_state);
    log_line(&format!(
        "rosebed: textures terrain={} gui={} dirt={} logo={} mojang={} particles={}",
        app_state.textures.terrain.texture,
        app_state.textures.gui.texture,
        app_state.textures.dirt.texture,
        app_state.textures.logo.texture,
        app_state.textures.mojang.texture,
        app_state.textures.particles.texture,
    ));
    log_line("rosebed: phase textures ok");
    app_state.map_surface =
        gl::with(rosebed_map_render::map_render::Surface::init).unwrap_or_default();
    log_line("rosebed: phase map surface ok");

    if WASM {
        app_state.github_icon = Some(render::load_atlas(github_png, app_state.settings.anaglyph)?);
    }

    if TOUCH_UI {
        app_state.touch_atlas = Some(render::load_atlas(touch_png, app_state.settings.anaglyph)?);
    }

    app_state.colorizer = match rosebed_render_gl::colorizer::load() {
        Ok(colorizer) => colorizer,
        Err(error) => {
            log_line(&format!("rosebed: colorizer load failed: {error:?}"));
            return Err(Error::Other);
        }
    };

    log_line("rosebed: phase colorizer ok");
    app_state.font = render::load_font(
        assets::font::default_png::bytes,
        app_state.settings.anaglyph,
    )?;
    log_line(&format!(
        "rosebed: font tex={} widths A={} a={} i={} space={} W={}",
        app_state.font.texture,
        app_state.font.char_width[b'A' as usize],
        app_state.font.char_width[b'a' as usize],
        app_state.font.char_width[b'i' as usize],
        app_state.font.char_width[b' ' as usize],
        app_state.font.char_width[b'W' as usize],
    ));

    // PORT-STUB: sprite decoding goes through the atlas PNG surface, which
    // needs rosebed-sdl3's `runtime` feature; in the no-link build the
    // compass/clock sprites stay blank but the app keeps running.
    if let Err(err) = app_state.texture_fx.load_sprites(
        assets::gui::items_png::bytes,
        assets::misc::dial_png::bytes,
    ) {
        eprintln!("could not load the animated texture sprites: {err}");
    }

    app_state.shader = render::terrain_shader::init()?;
    log_line(&format!(
        "rosebed: shader program={}",
        app_state.shader.real().map(|shader| shader.program).unwrap_or(0)
    ));
    log_line("rosebed: phase shader ok");

    {
        let px = drawable_size(&app_state);
        let gui = gui_size(&app_state);
        log_line(&format!(
            "rosebed: window px={}x{} gui={}x{} factor={}",
            px.w, px.h, gui.width, gui.height, gui.factor
        ));
    }

    gl::with(|gl| render::screen::mojang::draw(gl, ui_context(&app_state, gui_size(&app_state))));
    sdl3::video::gl::swap_window(&mut app_state.window)?;
    log_line("rosebed: phase swap ok");
    app_state.mojang_until_ms =
        sdl3::timer::get_milliseconds_since_init() + render::screen::mojang::hold_ms;

    app_state.sky = render::SkyRenderer::init_gl(gpa)?;
    log_line("rosebed: phase sky ok");

    app_state.sound =
        audio::Manager::init(gpa, sdl3::timer::get_nanoseconds_since_init()).ok();
    if let Some(sound) = &mut app_state.sound {
        let resources = format!("{}/{}", app_state.base_path, audio::Manager::folder_name);
        sound.loadResources(gpa, io, &resources)?;
        sound.setVolumes(app_state.settings.sound_volume, app_state.settings.music_volume)?;
        log_line("rosebed: phase sound ok");
    }

    app_state.generator =
        world::Generator::init(gpa, world::Dimension::Overworld, 0)?;
    log_line("rosebed: phase generator ok");

    Ok((app_state, sdl3::AppResult::Run))
}

const missed_click_ticks: u32 = 10;

fn attack_entity(app_state: &mut AppState, target: game::Target) -> Result<()> {
    let mut damage: i32 = 1;
    if let Some(stack) = app_state.player.inventory.selectedStack() {
        damage = match stack.id {
            world::StackId::Item(held) => held.damageVsEntity(),
            world::StackId::Block(_) => 1,
        };
    }
    if damage <= 0 {
        return Ok(());
    }
    if app_state.player.base.motion.y < 0.0 {
        damage += 1;
    }

    if let Some(link) = app_state.link.as_mut() {
        let id = target.id();
        return link.connection.reportUse(app_state.gpa, id, true);
    }

    if let game::Target::Painting(painting) = target {
        return game::interact::breakPainting(interact_context(app_state), painting);
    }

    let _ = app_state.entities.hurtTarget(
        &mut app_state.level.world_map,
        target,
        damage,
        game::DamageSource {
            position: app_state.player.base.position,
            player: app_state.player.base.id,
        },
    );
    app_state.stats.add(
        app_state.gpa,
        game::stats::Stat::General(game::stats::General::damage_dealt),
        damage,
    )?;
    Ok(())
}

fn click_left(app_state: &mut AppState) -> Result<()> {
    if app_state.freecam.active {
        return Ok(());
    }
    if app_state.missed_click_cooldown > 0 {
        return Ok(());
    }
    swing_arm(app_state);
    if let Some(target) = picked_entity(app_state)? {
        attack_entity(app_state, target)?;
        return Ok(());
    }
    let hit = match picked_block(app_state) {
        Some(hit) => hit,
        None => {
            app_state.missed_click_cooldown = missed_click_ticks;
            return Ok(());
        }
    };
    if app_state.digging.is_some() {
        return Ok(());
    }
    match app_state.level.world_map.getBlock(hit.pos) {
        Block::DOOR_WOOD => {
            world::block_update::toggleDoor(&mut app_state.level.world_map, hit.pos)?;
            apply_block_changes(app_state)?;
        }
        Block::TRAPDOOR => {
            world::block_update::toggleTrapdoor(&mut app_state.level.world_map, hit.pos)?;
            apply_block_changes(app_state)?;
        }
        Block::CAKE => game::interact::eatCakeSlice(interact_context(app_state), hit.pos)?,
        Block::LEVER | Block::BUTTON => {
            let _ = world::redstone::activate(&mut app_state.level.world_map, hit.pos)?;
            apply_block_changes(app_state)?;
        }
        Block::ORE_REDSTONE | Block::ORE_REDSTONE_GLOWING => {
            game::interact::lightRedstoneOre(interact_context(app_state), hit.pos)?
        }
        _ => {}
    }
    Ok(())
}

fn dig_step(app_state: &mut AppState) -> Result<()> {
    if !app_state.mouse_left_down {
        app_state.digging = None;
        return Ok(());
    }
    if app_state.missed_click_cooldown > 0 {
        return Ok(());
    }

    let hit = match picked_block(app_state) {
        Some(hit) => hit,
        None => {
            app_state.digging = None;
            return Ok(());
        }
    };

    let restart = match app_state.digging {
        Some(digging) => digging.pos != hit.pos,
        None => true,
    };
    if restart {
        app_state.digging = Some(Digging {
            pos: hit.pos,
            progress: 0.0,
            sound_ticks: 0,
        });
        start_digging(app_state, hit)?;
    }

    let block_id = app_state.level.world_map.getBlock(hit.pos);
    let strength = world::block::strength(
        block_id,
        app_state.player.inventory.selectedStack(),
        app_state.player.digSpeedFactor(&app_state.level.world_map),
    );
    if strength <= 0.0 {
        return Ok(());
    }
    if strength >= 1.0 {
        break_block(app_state, hit.pos, block_id)?;
        apply_block_changes(app_state)?;
        return Ok(());
    }

    if let Some(digging) = &mut app_state.digging {
        digging.progress += strength;
    }
    let sound_ticks = app_state.digging.map(|digging| digging.sound_ticks).unwrap_or(0);
    if sound_ticks % 4 == 0 {
        let step_sound = block_id.stepSound();
        app_state.level.world_map.playSoundEffect(
            hit.pos.center(),
            step_sound.walk(),
            (step_sound.volume() + 1.0) / 8.0,
            step_sound.pitch() * 0.5,
        );
    }
    if let Some(digging) = &mut app_state.digging {
        digging.sound_ticks += 1;
    }
    let bounds = block_id.selectionBounds(app_state.level.world_map.getBlockMetadata(hit.pos));
    let tile = block_id.particleTile(app_state.level.world_map.getBlockMetadata(hit.pos));
    let tint = particle_tint(app_state, block_id, hit.pos);
    app_state.entities.spawnBlockHitParticle(
        app_state.gpa,
        hit.pos,
        hit.face,
        bounds,
        tile,
        tint,
        &mut app_state.level.world_map.rand,
    )?;
    if app_state.digging.map(|digging| digging.progress >= 1.0).unwrap_or(false) {
        break_block(app_state, hit.pos, block_id)?;
        apply_block_changes(app_state)?;
    }
    Ok(())
}

fn particle_tint(app_state: &AppState, id: world::Block, pos: BlockPos) -> [u8; 3] {
    if id == Block::GRASS {
        return [255, 255, 255];
    }
    let width = world::chunk::width;
    let chunk = match app_state
        .level
        .world_map
        .getChunk(pos.x.div_euclid(width), pos.z.div_euclid(width))
    {
        Some(chunk) => chunk,
        None => return [255, 255, 255],
    };
    let lx: u32 = pos.x.rem_euclid(width) as u32;
    let lz: u32 = pos.z.rem_euclid(width) as u32;
    render::chunk_mesher::block_tint(
        &app_state.colorizer,
        id,
        app_state.level.world_map.getBlockMetadata(pos),
        world::Side::Up,
        chunk.getTemperature(lx, lz) as f64,
        chunk.getHumidity(lx, lz) as f64,
    )
}

fn mark_block_needs_update(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    app_state.chunks.markBlockDirty(app_state.gpa, pos.x, pos.z)
}

fn update_all_renderers(app_state: &mut AppState) -> Result<()> {
    app_state.chunks.markAllDirty(app_state.gpa)
}

fn play_note(
    app_state: &mut AppState,
    pos: BlockPos,
    _instrument: world::note::Instrument,
    pitch: u8,
) {
    let at = Vec3::new(
        pos.x as f64 + 0.5,
        pos.y as f64 + note_particle_lift,
        pos.z as f64 + 0.5,
    );
    let tone = pitch as f32 / note_tone_span;
    let particle = game::Particle::spawnNote(at, tone, &mut app_state.level.world_map.rand);
    app_state.entities.particles.push(particle);
}

const note_particle_lift: f64 = 1.2;
const note_tone_span: f32 = 24.0;

fn click_sound(app_state: &mut AppState) {
    if let Some(sound) = &mut app_state.sound {
        let _ = sound.playSoundFx(assets::sounds::random::click, 1.0, 1.0);
    }
}

fn portal_sound(app_state: &mut AppState, name: assets::Sound) {
    let pitch = app_state.player.hurt_rand.next_float() * 0.4 + 0.8;
    if let Some(sound) = &mut app_state.sound {
        let _ = sound.playSoundFx(name, 1.0, pitch);
    }
}

fn play_aux_sfx(app_state: &mut AppState, effect: world::AuxSfx, pos: BlockPos, data: i32) {
    let world_map = &mut app_state.level.world_map;

    match effect {
        world::AuxSfx::DispenserDispense => {
            world_map.playSoundEffect(pos.to_vec3(), assets::sounds::random::click, 1.0, 1.0)
        }
        world::AuxSfx::DispenserFail => {
            world_map.playSoundEffect(pos.to_vec3(), assets::sounds::random::click, 1.0, 1.2)
        }
        world::AuxSfx::DispenserLaunch => {
            world_map.playSoundEffect(pos.to_vec3(), assets::sounds::random::bow, 1.0, 1.2)
        }
        world::AuxSfx::DoorToggle => {
            let sound = if world_map.rand.next_double() < 0.5 {
                assets::sounds::random::door_open
            } else {
                assets::sounds::random::door_close
            };
            let pitch = world_map.rand.next_float() * 0.1 + 0.9;
            world_map.playSoundEffect(pos.center(), sound, 1.0, pitch);
        }
        world::AuxSfx::Fizz => world_map.playFizzAt(pos),
        world::AuxSfx::RecordPlay => {
            let record: Option<world::Item> = if data > 0 && data <= u16::MAX as i32 {
                Some(world::Item::from_raw(data as u16))
            } else {
                None
            };
            let name = record.and_then(|id| id.recordName());
            if let Some(sound) = &mut app_state.sound {
                let _ = sound.playStreaming(name, pos.to_vec3(), 1.0);
            }
        }
        world::AuxSfx::DispenserSmoke => {
            let dx: f64 = (data.rem_euclid(3) - 1) as f64;
            let dz: f64 = ((data / 3).rem_euclid(3) - 1) as f64;
            let muzzle = Vec3::new(
                pos.x as f64 + dx * 0.6 + 0.5,
                pos.y as f64 + 0.5,
                pos.z as f64 + dz * 0.6 + 0.5,
            );
            let _ = app_state.entities.puffDispenserSmoke(
                app_state.gpa,
                muzzle,
                dx,
                dz,
                &mut app_state.level.world_map.rand,
            );
        }
        world::AuxSfx::BlockBreak => {
            let _ = break_effect(app_state, pos, data);
        }
    }
}

fn break_effect(app_state: &mut AppState, pos: BlockPos, data: i32) -> Result<()> {
    let broken: world::Block = world::Block::fromId(data as u8);
    let meta: u8 = (((data as u32) >> 8) & 0xF) as u8;
    if broken == world::Block::AIR {
        return Ok(());
    }

    let step_sound = broken.stepSound();
    app_state.level.world_map.playSoundEffect(
        pos.center(),
        step_sound.destroy(),
        (step_sound.volume() + 1.0) / 2.0,
        step_sound.pitch() * 0.8,
    );
    let tint = particle_tint(app_state, broken, pos);
    app_state.entities.spawnBlockDestroyParticles(
        app_state.gpa,
        pos,
        broken.particleTile(meta),
        tint,
        &mut app_state.level.world_map.rand,
    )?;
    Ok(())
}

fn sound_sink_removed() {}

fn within_earshot(at: Vec3, listener: Vec3, volume: f32) -> bool {
    let radius: f64 = audio::Manager::fade_distance as f64
        * (if volume > 1.0 { volume } else { 1.0 }) as f64;
    at.distance_squared_to(listener) < radius * radius
}

fn play_sound(
    app_state: &mut AppState,
    sound: assets::Sound,
    at: Vec3,
    volume: f32,
    pitch: f32,
) {
    if !within_earshot(at, listener_position(app_state), volume) {
        return;
    }
    if let Some(device) = &mut app_state.sound {
        let _ = device.playSound(sound, at, volume, pitch);
    }
}

fn play_record(app_state: &mut AppState, name: Option<&str>, pos: BlockPos) {
    if let Some(sound) = &mut app_state.sound {
        let _ = sound.playStreaming(name, pos.to_vec3(), 1.0);
    }
}

fn face_index(face: world::Side) -> u8 {
    match face {
        world::Side::Down => 0,
        world::Side::Up => 1,
        world::Side::North => 2,
        world::Side::South => 3,
        world::Side::West => 4,
        world::Side::East => 5,
    }
}

fn start_digging(app_state: &mut AppState, hit: game::raycast::Hit) -> Result<()> {
    if let Some(link) = app_state.link.as_mut() {
        return link
            .connection
            .reportDigStart(app_state.gpa, hit.pos, face_index(hit.face));
    }
    app_state.level.world_map.onBlockHit(hit.pos, hit.face);

    let punched = app_state.level.world_map.getBlock(hit.pos);
    if punched == world::Block::TNT && holding_flint_and_steel(app_state) {
        world::tnt::markLit(&mut app_state.level.world_map, hit.pos);
        return Ok(());
    }
    if punched != world::Block::NOTE_BLOCK {
        return Ok(());
    }
    world::note::onPunched(&mut app_state.level.world_map, hit.pos)
}

fn holding_flint_and_steel(app_state: &AppState) -> bool {
    let stack = match app_state.player.inventory.selectedStack() {
        Some(stack) => stack,
        None => return false,
    };
    stack.id.eql(world::StackId::Item(world::Item::FLINT_AND_STEEL))
}

fn break_effect_data(world_map: &world::World, pos: BlockPos, block_id: world::Block) -> i32 {
    let meta: u32 = world_map.getBlockMetadata(pos) as u32;
    (block_id.id() as u32 | meta << 8) as i32
}

fn break_block(app_state: &mut AppState, pos: BlockPos, block_id: world::Block) -> Result<()> {
    let effect_data = break_effect_data(&app_state.level.world_map, pos, block_id);
    app_state
        .level
        .world_map
        .playAuxSfx(world::AuxSfx::BlockBreak, pos, effect_data);

    if let Some(link) = app_state.link.as_mut() {
        link.connection.reportDig(app_state.gpa, pos, 1)?;
        app_state.digging = None;
        wear_held_item(app_state, block_id)?;
        return Ok(());
    }

    let meta = app_state.level.world_map.getBlockMetadata(pos);
    let held = app_state.player.inventory.selectedStack();
    let harvested = block_id.harvestableWith(held);
    let lit_tnt = block_id == world::Block::TNT && world::tnt::isLit(meta);
    app_state
        .level
        .world_map
        .setBlockWithNotify(pos, world::Block::AIR)?;
    if lit_tnt {
        world::tnt::primeByPlayer(&mut app_state.level.world_map, pos)?;
    }
    spill_furnace(app_state, pos)?;
    spill_dispenser(app_state, pos)?;
    eject_broken_jukebox(app_state, pos)?;
    close_broken_chest(app_state, pos)?;
    let _ = app_state.level.world_map.removeSign(pos);
    let _ = app_state.level.world_map.removeNote(pos);
    app_state.digging = None;
    wear_held_item(app_state, block_id)?;

    if harvested {
        app_state.stats.mine(app_state.gpa, block_id)?;
        let dropped = if lit_tnt {
            None
        } else {
            block_id.harvestDrop(meta, held, &mut app_state.level.world_map.rand)
        };
        if let Some(dropped) = dropped {
            spawn_dropped_item(
                app_state,
                pos,
                game::ItemStack::withMeta(dropped.id, dropped.count, dropped.meta),
            )?;
        }
        if !lit_tnt {
            let mut extra: [world::Stack; 3] =
                [world::Stack::new(world::StackId::Block(Block::air), 0); 3];
            let drops: Vec<world::Stack> = block_id
                .bonusDrops(meta, &mut app_state.level.world_map.rand, &mut extra)
                .to_vec();
            for dropped in drops {
                spawn_dropped_item(
                    app_state,
                    pos,
                    game::ItemStack::withMeta(dropped.id, dropped.count, dropped.meta),
                )?;
            }
        }
    }
    Ok(())
}

fn spill_furnace(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    let mut removed = match app_state.level.world_map.removeFurnace(pos) {
        Some(furnace) => furnace,
        None => return Ok(()),
    };

    if let Some(open) = app_state.furnace_open {
        if open.x == pos.x && open.y == pos.y && open.z == pos.z {
            close_container(app_state)?;
        }
    }

    for index in 0..world::furnace::slot_count {
        let stack = match removed.slot(index) {
            Some(stack) => *stack,
            None => continue,
        };
        spawn_dropped_item(app_state, pos, world::toAppStack(stack))?;
    }
    Ok(())
}

fn spill_dispenser(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    let mut removed = match app_state.level.world_map.removeDispenser(pos) {
        Some(dispenser) => dispenser,
        None => return Ok(()),
    };

    if let Some(open) = app_state.dispenser_open {
        if open.x == pos.x && open.y == pos.y && open.z == pos.z {
            close_container(app_state)?;
        }
    }

    for index in 0..world::dispenser::slot_count {
        let stack = match removed.slot(index) {
            Some(stack) => *stack,
            None => continue,
        };
        spawn_dropped_item(app_state, pos, world::toAppStack(stack))?;
    }
    Ok(())
}

fn eject_broken_jukebox(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    let removed = match app_state.level.world_map.removeJukebox(pos) {
        Some(removed) => removed,
        None => return Ok(()),
    };
    let record = match removed.record {
        Some(record) => record,
        None => return Ok(()),
    };
    app_state.entities.ejectRecord(
        app_state.gpa,
        pos,
        game::ItemStack::new(world::StackId::Item(record), 1),
        &mut app_state.level.world_map.rand,
    )
}

fn close_broken_chest(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    let open = match app_state.chest_open {
        Some(open) => open,
        None => return Ok(()),
    };
    if pos.y != open.y {
        return Ok(());
    }
    let reach = (pos.x - open.x).abs() + (pos.z - open.z).abs();
    if reach > 1 {
        return Ok(());
    }
    close_container(app_state)
}

fn drop_selected_item(app_state: &mut AppState) -> Result<()> {
    let selected = app_state.player.inventory.selected;
    let mut stack = match app_state.player.inventory.slots[selected as usize] {
        Some(stack) => stack,
        None => return Ok(()),
    };
    app_state.entities.throwFromPlayer(
        app_state.gpa,
        &mut app_state.player,
        game::ItemStack::withMeta(stack.id, 1, stack.meta),
        &mut app_state.level.world_map.rand,
    )?;
    stack.count -= 1;
    app_state.player.inventory.slots[selected as usize] = if stack.count == 0 {
        None
    } else {
        Some(stack)
    };
    app_state.stats.add(
        app_state.gpa,
        game::stats::Stat::General(game::stats::General::drop),
        1,
    )
}

fn drop_held_stack(app_state: &mut AppState, click_type: game::Click) -> Result<()> {
    let thrown = match game::Window::throwCarried(click_type, &mut app_state.held_stack) {
        Some(thrown) => thrown,
        None => return Ok(()),
    };
    app_state.entities.throwFromPlayer(
        app_state.gpa,
        &mut app_state.player,
        thrown,
        &mut app_state.level.world_map.rand,
    )?;
    if app_state.link.is_none() {
        app_state.stats.add(
            app_state.gpa,
            game::stats::Stat::General(game::stats::General::drop),
            1,
        )?;
    }
    Ok(())
}

/// The minecart's chest contents as the app's carried-stack type.
///
/// `rosebed-vehicles` stores `rosebed-block`'s stack pair; the inventory
/// window and the app carry `rosebed-inventory`'s. Both name the same real
/// block/item ids, so only the id enum is rebuilt.
fn minecart_store(cart: &game::Minecart) -> Vec<Option<game::ItemStack>> {
    cart.items
        .iter()
        .map(|entry| {
            entry.map(|stack| game::ItemStack {
                id: match stack.id {
                    rosebed_block::block::Id::Block(block) => world::StackId::Block(block),
                    rosebed_block::block::Id::Item(item) => {
                        world::StackId::Item(world::Item::from_raw(item.numeric()))
                    }
                },
                count: stack.count,
                meta: stack.meta as u16,
            })
        })
        .collect()
}

fn current_window(app_state: &mut AppState) -> game::Window {
    let mut window: game::Window = game::Window::default();

    if let Some(fire) = opened_furnace(app_state) {
        let input = fire.input.map(world::toAppStack);
        let fuel = fire.fuel.map(world::toAppStack);
        let output = fire.output.map(world::toAppStack);
        window.add(game::AddSlot::new(&input));
        window.add(game::AddSlot::new(&fuel));
        window.add(game::AddSlot::new(&output).kind(game::SlotKind::output));
        window.store_count = window.count;
    } else if let Some(open) = opened_chest(app_state) {
        window.addStore(&world::toAppStacks(&open.upper.items), world::Block::CHEST);
        if let Some(lower) = open.lower {
            window.addStore(&world::toAppStacks(&lower.items), world::Block::CHEST);
        }
    } else if let Some(trap) = opened_dispenser(app_state) {
        window.addStore(&world::toAppStacks(&trap.items), world::Block::CHEST);
    } else if let Some(cart) = opened_minecart(app_state) {
        window.addStore(&minecart_store(&cart), world::Block::CHEST);
    } else if app_state.workbench_open {
        window.addGrid(&mut app_state.workbench_grid, game::Window::workbench_side);
    } else {
        window.addGrid(&mut app_state.crafting_grid, game::Window::crafting_side);
        for piece in 0..game::armor_size {
            window.add(
                game::AddSlot::new(&app_state.player.inventory.armor[piece])
                    .kind(game::SlotKind::armor)
                    .armor(world::item::ArmorSlot::fromBackingInt(piece as u8)),
            );
        }
    }

    window.addPlayer(&app_state.player.inventory);
    window
}

fn mint_crafted_map(app_state: &mut AppState, window: &mut game::Window) -> Result<()> {
    if app_state.link.is_some() {
        return Ok(());
    }
    if window.grid.is_empty() {
        return Ok(());
    }

    let result = match game::crafting::findMatch(&window.grid, window.grid_side) {
        Some(result) => result,
        None => return Ok(()),
    };
    if !result.id.eql(world::StackId::Item(world::Item::MAP)) {
        return Ok(());
    }

    let id = app_state.level.world_map.nextMapId()?;
    window.minted_map = id;

    let data = app_state.level.world_map.mapData(id)?;
    data.center_x = math_util::floor_double(app_state.player.base.position.x);
    data.center_z = math_util::floor_double(app_state.player.base.position.z);
    data.scale = world::map::default_scale;
    data.dimension = world::map::mapDimension(app_state.dimension);
    data.markDirty();
    Ok(())
}

fn container_click_at(
    app_state: &mut AppState,
    aimed: i16,
    click_type: game::Click,
    shift: bool,
) -> Result<()> {
    if aimed == no_window_slot {
        return Ok(());
    }

    let mut window = current_window(app_state);
    if window.count == 0 {
        return Ok(());
    }
    mint_crafted_map(app_state, &mut window)?;

    let outcome = window.click(aimed, click_type, shift, &mut app_state.held_stack);

    if let Some(stack) = outcome.thrown {
        app_state.entities.throwFromPlayer(
            app_state.gpa,
            &mut app_state.player,
            stack,
            &mut app_state.level.world_map.rand,
        )?;
        if app_state.link.is_none() {
            app_state.stats.add(
                app_state.gpa,
                game::stats::Stat::General(game::stats::General::drop),
                1,
            )?;
        }
    }

    if let Some(made) = outcome.crafted {
        if app_state.link.is_none() {
            app_state.stats.craft(app_state.gpa, made.id, made.count)?;
        }
        if let Some(earned) = game::achievements::forCrafted(made.id) {
            award_achievement(app_state, earned)?;
        }
    }

    if let Some(made) = outcome.smelted {
        app_state.stats.craft(app_state.gpa, made.id, made.count)?;
        if let Some(earned) = game::achievements::forSmelted(made.id) {
            award_achievement(app_state, earned)?;
        }
    }
    Ok(())
}

fn shift_held() -> bool {
    let mods = sdl3::keyboard::get_mod_state();
    mods.left_shift() || mods.right_shift()
}

fn open_container_click_at(app_state: &mut AppState, click_type: game::Click) -> Result<()> {
    let shift = shift_held();
    let aimed = aimed_open_slot(app_state);
    container_click_at(app_state, aimed, click_type, shift)?;
    report_window_click(app_state, aimed, click_type, shift)
}

fn aimed_open_slot(app_state: &mut AppState) -> i16 {
    if app_state.furnace_open.is_some() {
        let layout = render::screen::furnace::slots();
        return aimed_window_slot(app_state, &layout, render::screen::container::HEIGHT);
    } else if let Some(open) = opened_chest(app_state) {
        let rows = open.rows();
        let mut buffer =
            [render::screen::container::Slot::default(); render::screen::chest::max_slot_count];
        let layout = render::screen::chest::slots(
            rows,
            &mut buffer,
            render::screen::container::SlotKind::Chest,
        );
        let aimed = aimed_window_slot(app_state, layout, render::screen::chest::height(rows));
        return aimed;
    } else if opened_dispenser(app_state).is_some() {
        let layout = render::screen::dispenser::slots();
        return aimed_window_slot(app_state, &layout, render::screen::container::HEIGHT);
    } else if opened_minecart(app_state).is_some() {
        let mut buffer =
            [render::screen::container::Slot::default(); render::screen::chest::max_slot_count];
        let layout = render::screen::chest::slots(
            game::Minecart::chest_rows,
            &mut buffer,
            render::screen::container::SlotKind::Minecart,
        );
        let aimed =
            aimed_window_slot(app_state, layout, render::screen::chest::height(game::Minecart::chest_rows));
        return aimed;
    } else if app_state.workbench_open {
        let layout = render::screen::crafting::slots();
        return aimed_window_slot(app_state, &layout, render::screen::container::HEIGHT);
    } else {
        let layout = render::screen::inventory::slots();
        return aimed_window_slot(app_state, &layout, render::screen::container::HEIGHT);
    }
}

fn aimed_window_slot(
    app_state: &AppState,
    slots: &[render::screen::container::Slot],
    box_height: f32,
) -> i16 {
    let gui = gui_size(app_state);
    if let Some(index) =
        render::screen::container::slot_at(slots, app_state.mouse_x, app_state.mouse_y, gui, box_height)
    {
        return index as i16;
    }
    if render::screen::container::is_outside(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        box_height,
    ) {
        return remote::Connection::outside_slot;
    }
    no_window_slot
}

const no_window_slot: i16 = i16::MIN;

fn report_window_click(
    app_state: &mut AppState,
    slot: i16,
    click_type: game::Click,
    shift: bool,
) -> Result<()> {
    if slot == no_window_slot {
        return Ok(());
    }
    let link = match app_state.link.as_mut() {
        Some(link) => link,
        None => return Ok(()),
    };
    link.connection.reportWindowClick(
        app_state.gpa,
        slot,
        click_type == game::Click::right,
        shift,
        app_state.held_stack,
    )?;
    link.connection.carried = app_state.held_stack;
    link.connection.crafting = app_state.crafting_grid;
    link.connection.workbench = app_state.workbench_grid;
    Ok(())
}

fn adopt_server_window(app_state: &mut AppState) {
    let link = match app_state.link.as_mut() {
        Some(link) => link,
        None => return,
    };
    app_state.held_stack = link.connection.carried;
    app_state.crafting_grid = link.connection.crafting;
    app_state.workbench_grid = link.connection.workbench;
}

fn drop_grid(app_state: &mut AppState, grid: &mut [Option<game::ItemStack>]) -> Result<()> {
    for index in 0..grid.len() {
        let stack = match grid[index] {
            Some(stack) => stack,
            None => continue,
        };
        app_state.entities.throwFromPlayer(
            app_state.gpa,
            &mut app_state.player,
            stack,
            &mut app_state.level.world_map.rand,
        )?;
        grid[index] = None;
        app_state.stats.add(
            app_state.gpa,
            game::stats::Stat::General(game::stats::General::drop),
            1,
        )?;
    }
    Ok(())
}

fn container_open(app_state: &AppState) -> bool {
    app_state.inventory_open
        || app_state.workbench_open
        || app_state.furnace_open.is_some()
        || app_state.chest_open.is_some()
        || app_state.dispenser_open.is_some()
        || app_state.minecart_open != game::Entity::no_id
        || app_state.sign_edit.is_some()
}

fn open_sign_editor(app_state: &mut AppState, pos: BlockPos) {
    app_state.sign_edit = Some(render::screen::edit_sign::State {
        pos,
        ..Default::default()
    });
    let _ = sdl3::keyboard::start_text_input(&mut app_state.window);
    let _ = update_mouse_mode(app_state);
}

fn close_sign_editor(app_state: &mut AppState) -> Result<()> {
    if app_state.link.is_some() {
        if let Some(open) = app_state.sign_edit {
            let post = app_state.level.world_map.signAt(open.pos).cloned();
            if let Some(post) = post {
                if let Some(link) = app_state.link.as_mut() {
                    let _ = link.connection.reportSign(app_state.gpa, open.pos, &post);
                }
            }
        }
    }
    app_state.sign_edit = None;
    sdl3::keyboard::stop_text_input(&mut app_state.window)?;
    update_mouse_mode(app_state)
}

fn edited_sign(app_state: &mut AppState) -> Option<&mut world::sign::Sign> {
    let open = match app_state.sign_edit {
        Some(open) => open,
        None => return None,
    };
    app_state.level.world_map.signAt(open.pos)
}

fn world_focused(app_state: &AppState) -> bool {
    app_state.screen == Screen::playing
        && !container_open(app_state)
        && !app_state.paused
        && !app_state.dead
        && !app_state.options_open
        && !app_state.chat.open
}

fn update_mouse_mode(app_state: &mut AppState) -> Result<()> {
    let relative = !TOUCH_UI && world_focused(app_state);
    sdl3::mouse::set_window_relative_mode(&mut app_state.window, relative)?;
    Ok(())
}

fn close_container(app_state: &mut AppState) -> Result<()> {
    if app_state.link.is_some() {
        if let Some(link) = app_state.link.as_mut() {
            let _ = link.connection.reportCloseWindow(app_state.gpa);
        }
        app_state.inventory_open = false;
        app_state.workbench_open = false;
        app_state.furnace_open = None;
        app_state.chest_open = None;
        app_state.dispenser_open = None;
        app_state.minecart_open = game::Entity::no_id;
        return update_mouse_mode(app_state);
    }

    app_state.inventory_open = false;
    app_state.workbench_open = false;
    app_state.furnace_open = None;
    app_state.chest_open = None;
    app_state.dispenser_open = None;
    app_state.minecart_open = game::Entity::no_id;
    update_mouse_mode(app_state)?;
    drop_held_stack(app_state, game::Click::left)?;
    let mut crafting_grid = app_state.crafting_grid;
    drop_grid(app_state, &mut crafting_grid)?;
    app_state.crafting_grid = crafting_grid;
    let mut workbench_grid = app_state.workbench_grid;
    drop_grid(app_state, &mut workbench_grid)?;
    app_state.workbench_grid = workbench_grid;
    Ok(())
}

fn open_workbench(app_state: &mut AppState) -> Result<()> {
    app_state.workbench_open = true;
    update_mouse_mode(app_state)
}

fn open_furnace(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    let _ = app_state.level.world_map.addFurnace(pos);
    app_state.furnace_open = Some(pos);
    update_mouse_mode(app_state)
}

fn opened_furnace(app_state: &mut AppState) -> Option<world::furnace::Furnace> {
    let pos = app_state.furnace_open?;
    app_state.level.world_map.furnaceAt(pos).cloned()
}

fn opened_minecart(app_state: &mut AppState) -> Option<game::Minecart> {
    if app_state.minecart_open == game::Entity::no_id {
        return None;
    }
    app_state.entities.minecartById(app_state.minecart_open).cloned()
}

fn open_dispenser(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    let _ = app_state.level.world_map.addDispenser(pos);
    app_state.dispenser_open = Some(pos);
    update_mouse_mode(app_state)
}

fn opened_dispenser(app_state: &mut AppState) -> Option<world::dispenser::Dispenser> {
    let pos = app_state.dispenser_open?;
    if app_state.level.world_map.getBlock(pos) != Block::DISPENSER {
        return None;
    }
    app_state.level.world_map.dispenserAt(pos).cloned()
}

fn open_chest(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    if app_state.level.world_map.chestIsBlocked(pos) {
        return Ok(());
    }

    let pair = app_state.level.world_map.chestPairAt(pos);
    let _ = app_state.level.world_map.addChest(pair.upper);
    if let Some(lower) = pair.lower {
        let _ = app_state.level.world_map.addChest(lower);
    }

    app_state.chest_open = Some(pos);
    update_mouse_mode(app_state)
}

pub struct OpenChest {
    pub upper: world::chest::Chest,
    pub lower: Option<world::chest::Chest>,
}

impl OpenChest {
    fn rows(&self) -> u8 {
        if self.lower.is_none() {
            world::chest::rows
        } else {
            world::chest::rows * 2
        }
    }
}

fn opened_chest(app_state: &mut AppState) -> Option<OpenChest> {
    let pos = app_state.chest_open?;
    let world_map = &mut app_state.level.world_map;
    if world_map.getBlock(pos) != Block::CHEST {
        return None;
    }

    let pair = world_map.chestPairAt(pos);
    let upper = world_map.chestAt(pair.upper).cloned()?;
    let half = match pair.lower {
        Some(half) => half,
        None => {
            return Some(OpenChest { upper, lower: None });
        }
    };
    let lower = world_map.chestAt(half).cloned()?;
    Some(OpenChest {
        upper,
        lower: Some(lower),
    })
}

fn toggle_inventory(app_state: &mut AppState) -> Result<()> {
    if container_open(app_state) {
        close_container(app_state)?;
        return Ok(());
    }
    app_state.inventory_open = true;
    award_achievement(app_state, game::achievements::Id::open_inventory)?;
    update_mouse_mode(app_state)
}

fn toggle_pause(app_state: &mut AppState) -> Result<()> {
    app_state.paused = !app_state.paused;
    if app_state.paused {
        app_state.pause_save_frames = 0;
        app_state.pause_ticks = 0;
        app_state.pause_saving = true;
    }
    update_mouse_mode(app_state)
}

fn step_pause_save(app_state: &mut AppState) -> Result<()> {
    if app_state.save_handle.is_none() {
        app_state.pause_saving = false;
        return Ok(());
    }
    if app_state.pause_save_frames == 0 {
        save_level(app_state)?;
        app_state.level.world_map.beginSaveRound();
    }
    app_state.pause_save_frames += 1;
    app_state.pause_saving = app_state
        .level
        .world_map
        .saveQueuedChunks(save_chunks_per_pass)?
        > 0;
    Ok(())
}

fn kill_player(app_state: &mut AppState) -> Result<()> {
    app_state.dead = true;
    app_state.level.set_occupant_active(false);
    if container_open(app_state) {
        close_container(app_state)?;
    }
    app_state.keys = Keys::default();
    app_state.mouse_left_down = false;
    app_state.digging = None;
    update_mouse_mode(app_state)?;

    if app_state.link.is_some() {
        return Ok(());
    }
    drop_inventory_on_death(app_state)?;
    app_state.stats.add(
        app_state.gpa,
        game::stats::Stat::General(game::stats::General::deaths),
        1,
    )?;
    Ok(())
}

fn drop_inventory_on_death(app_state: &mut AppState) -> Result<()> {
    for index in 0..app_state.player.inventory.slots.len() {
        let stack = app_state.player.inventory.slots[index];
        app_state.player.inventory.slots[index] = scatter_slot_on_death(app_state, stack)?;
    }
    for index in 0..game::armor_size {
        let stack = app_state.player.inventory.armor[index];
        app_state.player.inventory.armor[index] = scatter_slot_on_death(app_state, stack)?;
    }
    Ok(())
}

fn scatter_slot_on_death(
    app_state: &mut AppState,
    stack: Option<game::ItemStack>,
) -> Result<Option<game::ItemStack>> {
    let stack = match stack {
        Some(stack) => stack,
        None => return Ok(None),
    };
    app_state.entities.scatterFromPlayer(
        app_state.gpa,
        &mut app_state.player,
        stack,
        &mut app_state.level.world_map.rand,
    )?;
    Ok(None)
}

fn respawn_player(app_state: &mut AppState) -> Result<()> {
    if app_state.link.is_some() {
        if let Some(link) = app_state.link.as_mut() {
            link.connection.reportRespawn(app_state.gpa)?;
        }
        app_state.dead = false;
        app_state.level.set_occupant_active(true);
        return update_mouse_mode(app_state);
    }

    if let Some(bed) = app_state.player.spawn_point {
        if let Some(spot) = world::block_update::bedRespawnSpot(
            &mut app_state.level.world_map,
            BlockPos::new(bed[0], bed[1], bed[2]),
            0.0,
        ) {
            let placement = spawn_placement(&app_state.level.world_map, spot);
            app_state.player.respawn(placement);
            app_state.dead = false;
            app_state.level.set_occupant_active(true);
            return update_mouse_mode(app_state);
        }
        app_state.chat.addMessage(app_state.font, bed_not_valid_line);
        app_state.player.spawn_point = None;
    }

    adjust_spawn_location(app_state)?;
    let placement = spawn_placement(&app_state.level.world_map, app_state.level.spawn);
    app_state.player.respawn(placement);
    app_state.dead = false;
    app_state.level.set_occupant_active(true);
    update_mouse_mode(app_state)
}

fn death_screen_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    let action = match render::screen::death::action_at(app_state.mouse_x, app_state.mouse_y, gui) {
        Some(action) => action,
        None => return Ok(()),
    };
    click_sound(app_state);
    match action {
        render::screen::death::Action::Respawn => respawn_player(app_state),
        render::screen::death::Action::TitleMenu => quit_to_title(app_state),
    }
}

fn open_chat(app_state: &mut AppState) -> Result<()> {
    app_state.chat.openInput();
    app_state.keys = Keys::default();
    sdl3::keyboard::start_text_input(&mut app_state.window)?;
    update_mouse_mode(app_state)
}

fn close_chat(app_state: &mut AppState) -> Result<()> {
    app_state.chat.closeInput();
    sdl3::keyboard::stop_text_input(&mut app_state.window)?;
    update_mouse_mode(app_state)
}

fn send_chat(app_state: &mut AppState) -> Result<()> {
    let trimmed = app_state.chat.message().trim_matches(' ').to_owned();
    if !trimmed.is_empty() {
        if trimmed.starts_with('/') {
            run_command(app_state, trimmed.as_bytes())?;
        } else if app_state.link.is_some() {
            if let Some(link) = app_state.link.as_mut() {
                link.connection.say(app_state.gpa, &trimmed)?;
            }
        } else {
            let line = format!("<{}> {}", game::stats_file::default_username, trimmed);
            app_state.chat.addMessage(app_state.font, line);
        }
        app_state.chat.pushHistory(&trimmed);
    }
    close_chat(app_state)
}

fn resource_name(stack: world::Stack) -> &'static str {
    let named = stack.displayName();
    if !named.is_empty() {
        return named;
    }
    stack.id.key()
}

fn reply(app_state: &mut AppState, message: String) {
    app_state.chat.addMessage(app_state.font, message);
}

fn take_screenshot(app_state: &mut AppState, width: gl::sizei, height: gl::sizei) {
    let mut name_buf = [0u8; render::screenshot::max_name_len];
    match render::screenshot::save(
        app_state.gpa,
        app_state.io,
        app_state.base_dir,
        width as u32,
        height as u32,
        &mut name_buf,
    ) {
        Ok(name) => reply(
            app_state,
            format!("{}{}", render::screenshot::saved_prefix, name),
        ),
        Err(err) => reply(
            app_state,
            format!("{}{:?}", render::screenshot::failed_prefix, err),
        ),
    }
}

fn looked_at_position(app_state: &mut AppState) -> Vec3 {
    let hit = match picked_block(app_state) {
        Some(hit) => hit,
        None => return app_state.player.base.position,
    };

    let target =
        world::block_update::placementTarget(&app_state.level.world_map, hit.pos, hit.face);
    Vec3::new(
        target.pos.x as f64 + 0.5,
        target.pos.y as f64,
        target.pos.z as f64 + 0.5,
    )
}

fn run_command(app_state: &mut AppState, line: &[u8]) -> Result<()> {
    match game::commands::parse(line) {
        game::commands::Command::nothing => {}
        game::commands::Command::help => {
            for help_line in game::commands::help_lines {
                app_state.chat.addMessage(app_state.font, *help_line);
            }
        }
        game::commands::Command::freecam => {
            if app_state.freecam.active {
                app_state.freecam.leave();
                app_state
                    .chat
                    .addMessage(app_state.font, game::commands::freecam_off_line);
            } else {
                let eye = app_state.player.eyePosition();
                app_state
                    .freecam
                    .enter(eye, app_state.player.yaw, app_state.player.pitch);
                app_state.digging = None;
                app_state.mouse_left_down = false;
                app_state
                    .chat
                    .addMessage(app_state.font, game::commands::freecam_on_line);
            }
        }
        game::commands::Command::fly => {
            app_state.player.flying = !app_state.player.flying;
            app_state.chat.addMessage(
                app_state.font,
                if app_state.player.flying {
                    game::commands::fly_on_line
                } else {
                    game::commands::fly_off_line
                },
            );
        }
        game::commands::Command::kill => {
            app_state.player.kill();
            app_state
                .chat
                .addMessage(app_state.font, game::commands::kill_line);
        }
        game::commands::Command::clear => {
            let mut removed = app_state.player.inventory.clear();
            if let Some(stack) = app_state.held_stack {
                removed += stack.count as u32;
                app_state.held_stack = None;
            }
            reply(app_state, format!("Cleared {removed} items"));
        }
        game::commands::Command::achievement(asked) => {
            let mut touched: u32 = 0;
            match asked.method {
                game::commands::AchievementMethod::grant => match asked.target {
                    game::commands::AchievementTarget::everything => {
                        for id in game::achievements::Id::values() {
                            touched += grant_achievement(app_state, *id)?;
                        }
                    }
                    game::commands::AchievementTarget::one(id) => {
                        touched += grant_achievement(app_state, id)?;
                    }
                },
                game::commands::AchievementMethod::revoke => match asked.target {
                    game::commands::AchievementTarget::everything => {
                        for id in game::achievements::Id::values() {
                            if app_state.stats.revoke(*id) {
                                touched += 1;
                            }
                        }
                    }
                    game::commands::AchievementTarget::one(id) => {
                        for other in game::achievements::Id::values() {
                            if *other != id && !other.descendsFrom(id) {
                                continue;
                            }
                            if app_state.stats.revoke(*other) {
                                touched += 1;
                            }
                        }
                    }
                },
            }
            reply(
                app_state,
                format!(
                    "{} {touched} achievements",
                    if asked.method == game::commands::AchievementMethod::grant {
                        "Granted"
                    } else {
                        "Revoked"
                    }
                ),
            );
        }
        game::commands::Command::fill(box_) => {
            let mut placed: u32 = 0;
            for y in box_.from.y..=box_.to.y {
                if y < 0 || y >= world::chunk::height {
                    continue;
                }
                for x in box_.from.x..=box_.to.x {
                    for z in box_.from.z..=box_.to.z {
                        let pos = BlockPos::new(x, y, z);
                        if app_state.level.world_map.getBlock(pos) == box_.id {
                            continue;
                        }
                        app_state.level.world_map.setBlockWithNotify(pos, box_.id)?;
                        placed += 1;
                    }
                }
            }
            reply(
                app_state,
                format!(
                    "Filled {placed} blocks with {}",
                    resource_name(world::Stack::new(world::StackId::Block(box_.id), 1))
                ),
            );
        }
        game::commands::Command::seed(seed) => {
            let world_seed = app_state.generator.worldSeed().to_string();
            let copy_msg = if seed.copy { " (Copied to clipboard)" } else { "" };

            if seed.copy {
                sdl3::clipboard::set_text(&world_seed)?;
            }
            reply(app_state, format!("{world_seed}{copy_msg}"));
        }
        game::commands::Command::give(give) => {
            let stack: world::Stack = world::Stack::new(give.id, give.count);
            let leftover = app_state.player.inventory.addStack(stack);
            if leftover > 0 {
                app_state.entities.throwFromPlayer(
                    app_state.gpa,
                    &mut app_state.player,
                    game::ItemStack::new(give.id, leftover),
                    &mut app_state.level.world_map.rand,
                )?;
            }
            reply(
                app_state,
                format!("Giving you some {}", resource_name(stack)),
            );
        }
        game::commands::Command::spawn(spawn) => {
            let position = looked_at_position(app_state);
            for _ in 0..spawn.count {
                match spawn.mob {
                    game::commands::Mob::pig => {
                        app_state.entities.spawnPig(app_state.gpa, position)?
                    }
                    game::commands::Mob::cow => {
                        app_state.entities.spawnCow(app_state.gpa, position)?
                    }
                    game::commands::Mob::sheep => app_state.entities.spawnSheep(
                        app_state.gpa,
                        position,
                        &mut app_state.level.world_map.rand,
                    )?,
                    game::commands::Mob::chicken => app_state.entities.spawnChicken(
                        app_state.gpa,
                        position,
                        &mut app_state.level.world_map.rand,
                    )?,
                    game::commands::Mob::slime => app_state.entities.spawnSlime(
                        app_state.gpa,
                        position,
                        &mut app_state.level.world_map.rand,
                    )?,
                    game::commands::Mob::wolf => app_state.entities.spawnWolf(
                        app_state.gpa,
                        position,
                        &mut app_state.level.world_map.rand,
                    )?,
                    game::commands::Mob::ghast => {
                        app_state.entities.spawnGhast(app_state.gpa, position)?
                    }
                    game::commands::Mob::creeper => {
                        app_state.entities.spawnCreeper(app_state.gpa, position)?
                    }
                    game::commands::Mob::skeleton => {
                        app_state.entities.spawnSkeleton(app_state.gpa, position)?
                    }
                    game::commands::Mob::spider => {
                        app_state.entities.spawnSpider(app_state.gpa, position)?
                    }
                    game::commands::Mob::zombie => {
                        app_state.entities.spawnZombie(app_state.gpa, position)?
                    }
                    game::commands::Mob::pigzombie => {
                        app_state.entities.spawnPigZombie(app_state.gpa, position)?
                    }
                    game::commands::Mob::squid => app_state.entities.spawnSquid(
                        app_state.gpa,
                        position,
                        &mut app_state.level.world_map.rand,
                    )?,
                }
            }
            reply(
                app_state,
                format!("Spawning {} {}", spawn.count, spawn.mob.tagName()),
            );
        }
        game::commands::Command::time(time) => match time.method {
            game::commands::TimeMethod::add => {
                let now = app_state.level.world_map.time;
                app_state.level.world_map.setTime(now + time.amount);
                reply(app_state, format!("Added {} to time", time.amount));
            }
            game::commands::TimeMethod::set => {
                app_state.level.world_map.setTime(time.amount);
                reply(app_state, format!("Set time to {}", time.amount));
            }
        },
        game::commands::Command::tp(tp) => {
            app_state
                .player
                .tp(Vec3::new(tp.x, tp.y, tp.z));
        }
        game::commands::Command::weather(asked) => {
            if app_state.link.is_some() {
                let message = String::from_utf8_lossy(line).into_owned();
                if let Some(link) = app_state.link.as_mut() {
                    link.connection.say(app_state.gpa, &message)?;
                }
                return Ok(());
            }
            if !app_state.dimension.hasSky() {
                reply(app_state, game::commands::no_sky_line.to_owned());
                return Ok(());
            }
            game::commands::applyWeather(&mut app_state.level.world_map.weather, asked);
            reply(
                app_state,
                game::commands::set_weather_line.replace("{s}", asked.sky.tagName()),
            );
        }
        game::commands::Command::unparsed_item(text) => {
            reply(app_state, format!("There's no item with id {text}"))
        }
        game::commands::Command::missing_item(raw) => {
            reply(app_state, format!("There's no item with id {raw}"))
        }
        game::commands::Command::missing_block(text) => {
            reply(app_state, format!("There's no block called {text}"))
        }
        game::commands::Command::missing_achievement(text) => {
            reply(app_state, format!("There's no achievement called {text}"))
        }
        game::commands::Command::too_many_blocks(volume) => reply(
            app_state,
            format!(
                "That's {volume} blocks, more than the {} allowed",
                game::commands::max_fill_volume
            ),
        ),
        game::commands::Command::missing_mob(name) => {
            reply(app_state, format!("There's no mob called {name}"))
        }
        game::commands::Command::unparsed(text) => {
            reply(app_state, format!("Unable to parse value, {text}"))
        }
        game::commands::Command::unknown_method(text) => {
            reply(app_state, format!("Unknown method, use {text}"))
        }
        game::commands::Command::unknown(_) => {
            app_state
                .chat
                .addMessage(app_state.font, game::commands::unknown_command_line);
        }
    }
    Ok(())
}

fn quit_to_title(app_state: &mut AppState) -> Result<()> {
    app_state.stats.add(
        app_state.gpa,
        game::stats::Stat::General(game::stats::General::leave_game),
        1,
    )?;
    let _ = game::stats_file::save(
        app_state.gpa,
        app_state.io,
        app_state.base_dir,
        game::stats_file::default_username,
        &app_state.stats,
    );
    if app_state.save_handle.is_some() {
        save_world(app_state)?;
    }
    persist();
    close_world(app_state);
    app_state.chat.clear();
    app_state.screen = Screen::title;
    app_state.paused = false;
    app_state.dead = false;
    app_state.level.set_occupant_active(true);
    app_state.splash = pick_splash(&mut app_state.level.world_map.rand);
    update_mouse_mode(app_state)
}

fn refresh_world_list(app_state: &mut AppState) -> Result<()> {
    app_state.summaries = world::save::list(&app_state.saves_dir)?;
    app_state.selected_world = None;
    app_state.list_scroll = 0.0;
    Ok(())
}

fn open_select_world(app_state: &mut AppState) -> Result<()> {
    refresh_world_list(app_state)?;
    app_state.screen = Screen::select_world;
    update_mouse_mode(app_state)
}

fn free_texture_packs(app_state: &mut AppState) {
    for thumbnail in &app_state.pack_thumbnails {
        thumbnail.deinit_gl();
    }
    app_state.pack_thumbnails.clear();

    let packs = std::mem::take(&mut app_state.packs);
    render::texture_pack::deinitAll(app_state.gpa, packs);
}

fn open_repository() {
    if let Err(err) = sdl3::platform::open_url(repository_url) {
        eprintln!("could not open {repository_url}: {err:?}");
    }
}

fn open_multiplayer(app_state: &mut AppState) -> Result<()> {
    let last_server = app_state.settings.last_server.text().to_vec();
    app_state.multiplayer_state = render::screen::multiplayer::init(&last_server);
    app_state.screen = Screen::multiplayer;
    sdl3::keyboard::start_text_input(&mut app_state.window)?;
    Ok(())
}

fn close_multiplayer(app_state: &mut AppState) -> Result<()> {
    sdl3::keyboard::stop_text_input(&mut app_state.window)?;
    app_state.screen = Screen::title;
    Ok(())
}

fn connect_to_server(app_state: &mut AppState) -> Result<()> {
    if !app_state.multiplayer_state.can_connect() {
        return Ok(());
    }

    let mut stored = [0u8; 128];
    let typed = app_state.multiplayer_state.address.text().to_owned();
    let stored_name =
        render::screen::multiplayer::stored_name(&typed, &mut stored).to_vec();
    app_state.settings.last_server.set(&stored_name);
    save_options(app_state);

    let address = render::screen::multiplayer::parse_address(&typed);

    close_world(app_state);
    // PORT-STUB: the real world's `access`/`sound_sink`/`note_sink`/`aux_sfx_sink`
    // are raw function-pointer hooks; storing callbacks that capture
    // `&mut AppState` in them is not expressible in safe Rust, so they stay
    // unset (the app's sound and mesh updates run from its own tick code).

    app_state.player = player_at_spawn();
    game::enter_level(&mut app_state.level, &mut app_state.player);

    app_state.link = match Link::connect(
        app_state.gpa,
        app_state.io,
        std::str::from_utf8(address.host).unwrap_or(""),
        address.port,
        game::stats_file::default_username,
    ) {
        Ok(link) => Some(link),
        Err(err) => {
            reply(app_state, format!("Could not reach {}: {err:?}", String::from_utf8_lossy(&typed)));
            close_world(app_state);
            return Ok(());
        }
    };

    app_state.dead = false;
    app_state.needs_spawn = false;
    app_state.ticks_since_save = 0;
    sdl3::keyboard::stop_text_input(&mut app_state.window)?;
    app_state.screen = Screen::playing;
    update_mouse_mode(app_state)
}

fn multiplayer_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    let hit = match render::screen::multiplayer::hit_at(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        &app_state.multiplayer_state,
    ) {
        Some(hit) => hit,
        None => return Ok(()),
    };

    match hit {
        render::screen::multiplayer::Hit::AddressField => {}
        _ => click_sound(app_state),
    }

    match hit {
        render::screen::multiplayer::Hit::AddressField => {
            app_state.multiplayer_state.address.focused = true
        }
        render::screen::multiplayer::Hit::Connect => connect_to_server(app_state)?,
        render::screen::multiplayer::Hit::Cancel => close_multiplayer(app_state)?,
    }
    Ok(())
}

fn open_texture_packs(app_state: &mut AppState) -> Result<()> {
    free_texture_packs(app_state);

    app_state.packs =
        render::texture_pack::scan(app_state.gpa, app_state.io, app_state.packs_dir)?;

    let mut thumbnails = Vec::with_capacity(app_state.packs.len());
    for pack in &app_state.packs {
        let fallback: &[u8] = if render::texture_pack::is_default(pack) {
            assets::pack_png::bytes
        } else {
            assets::gui::unknown_pack_png::bytes
        };
        let thumbnail = match render::load_atlas(
            pack.thumbnail.as_deref().unwrap_or(fallback),
            app_state.settings.anaglyph,
        ) {
            Ok(thumbnail) => thumbnail,
            Err(_) => render::load_atlas(
                assets::gui::unknown_pack_png::bytes,
                app_state.settings.anaglyph,
            )?,
        };
        thumbnails.push(thumbnail);
    }
    app_state.pack_thumbnails = thumbnails;

    app_state.pack_scroll = 0.0;
    app_state.screen = Screen::texture_packs;
    update_mouse_mode(app_state)
}

fn apply_fullscreen(app_state: &mut AppState) {
    if let Err(err) = app_state
        .window
        .set_fullscreen(app_state.settings.fullscreen)
    {
        eprintln!("could not change the fullscreen state: {err:?}");
        app_state.settings.fullscreen = !app_state.settings.fullscreen;
    }
}

fn save_options(app_state: &mut AppState) {
    if let Err(err) = game::options_file::save(
        app_state.gpa,
        app_state.io,
        app_state.base_dir,
        &app_state.settings,
    ) {
        eprintln!(
            "could not save {}: {err:?}",
            game::options_file::file_name
        );
    }
}

fn apply_texture_filtering(app_state: &mut AppState) {
    let filtering = app_state.settings.texture_filtering;
    app_state.textures.terrain.applyFiltering(render::Filtering {
        mipmaps: filtering.usesMipmaps(),
        anisotropy: f32::from(filtering.anisotropy()),
    });
}

fn refresh_textures(app_state: &mut AppState) -> Result<()> {
    let archive = render::Textures::openArchive(
        app_state.gpa,
        app_state.io,
        app_state.packs_dir,
        app_state.settings.skin.text(),
    );

    let reloaded = render::load_textures(
        app_state.gpa,
        archive.as_deref(),
        app_state.settings.anaglyph,
    )?;
    app_state.textures.deinit_gl();
    app_state.textures = reloaded;
    apply_texture_filtering(app_state);

    let font =
        render::load_font(assets::font::default_png::bytes, app_state.settings.anaglyph)?;
    app_state.font.deinit_gl();
    app_state.font = font;

    app_state.chunks.markAllDirty(app_state.gpa)
}

fn select_texture_pack(app_state: &mut AppState, index: usize) -> Result<()> {
    let name = app_state.packs[index].name.clone();
    if name.as_slice() == app_state.settings.skin.text() {
        return Ok(());
    }

    let archive = render::Textures::openArchive(
        app_state.gpa,
        app_state.io,
        app_state.packs_dir,
        &name,
    );

    let reloaded = render::load_textures(
        app_state.gpa,
        archive.as_deref(),
        app_state.settings.anaglyph,
    )?;
    app_state.textures.deinit_gl();
    app_state.textures = reloaded;
    apply_texture_filtering(app_state);
    app_state.settings.skin.set(&name);
    save_options(app_state);
    Ok(())
}

fn texture_packs_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    if render::screen::texture_packs::scrollbarAt(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        app_state.packs.len(),
    ) {
        app_state.dragging_scrollbar = true;
        return Ok(());
    }

    let hit = match render::screen::texture_packs::hitAt(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        app_state.packs.len(),
        app_state.pack_scroll,
    ) {
        Some(hit) => hit,
        None => return Ok(()),
    };

    match hit {
        render::screen::texture_packs::Hit::entry(_) => {}
        _ => click_sound(app_state),
    }

    match hit {
        render::screen::texture_packs::Hit::entry(index) => {
            select_texture_pack(app_state, index)?
        }
        render::screen::texture_packs::Hit::open_folder => open_texture_pack_folder(app_state),
        render::screen::texture_packs::Hit::done => {
            free_texture_packs(app_state);
            app_state.screen = Screen::title;
            update_mouse_mode(app_state)?;
        }
    }
    Ok(())
}

fn open_texture_pack_folder(app_state: &mut AppState) {
    let url = format!(
        "file://{}{}",
        app_state.base_path,
        render::texture_pack::FOLDER_NAME
    );
    let _ = sdl3::platform::open_url(&url);
}

fn open_create_world(app_state: &mut AppState) -> Result<()> {
    app_state.create_state =
        render::screen::create_world::init(render::screen::create_world::Mode::Create);
    app_state.create_state.name.set_text(b"New World");
    update_create_folder(app_state);
    app_state.screen = Screen::create_world;
    sdl3::keyboard::start_text_input(&mut app_state.window)?;
    update_mouse_mode(app_state)
}

fn update_create_folder(app_state: &mut AppState) {
    let mut buffer = [0u8; world::save::max_name_len];
    let name = app_state.create_state.name.text().to_vec();
    let sanitized = world::save::sanitizeFolderName(&mut buffer, &name).to_vec();
    app_state.create_state.set_folder_name(&sanitized);
}

fn player_state(
    app_state: &mut AppState,
    entries: &mut Vec<world::save::InventoryEntry>,
) -> Result<world::save::PlayerState> {
    app_state
        .player
        .inventory
        .appendSaveEntries(app_state.gpa, entries)?;
    let position = app_state.player.base.position;
    Ok(world::save::PlayerState {
        pos: position,
        motion: app_state.player.base.motion,
        yaw: app_state.player.yaw,
        pitch: app_state.player.pitch,
        dimension: world::save::toGeneratorDimension(app_state.dimension),
        fall_distance: app_state.player.fall_distance,
        fire: app_state.player.fire as i16,
        air: app_state.player.air as i16,
        on_ground: app_state.player.base.on_ground,
        health: app_state.player.health as i16,
        hurt_time: app_state.player.hurt_time as i16,
        death_time: app_state.player.death_time as i16,
        attack_time: 0,
        spawn: app_state.player.spawn_point,
        sleeping: app_state.player.sleeping,
        sleep_timer: app_state.player.sleep_timer as i16,
        inventory: std::mem::take(entries),
    })
}

fn apply_player_state(app_state: &mut AppState, state: world::save::PlayerState) {
    app_state.player.base.position = state.pos;
    app_state.player.base.motion = state.motion;
    app_state.player.base.prev_position = app_state.player.base.position;
    app_state.player.yaw = state.yaw;
    app_state.player.pitch = state.pitch;
    app_state.player.prev_yaw = state.yaw;
    app_state.player.prev_pitch = state.pitch;
    app_state.player.render_yaw = state.yaw;
    app_state.player.prev_render_yaw = state.yaw;
    app_state.player.base.on_ground = state.on_ground;
    app_state.player.fall_distance = state.fall_distance;
    app_state.player.fire = state.fire as i32;
    app_state.player.air = state.air as i32;
    app_state.player.health = state.health as i32;
    app_state.player.prev_health = state.health as i32;
    app_state.player.hurt_time = state.hurt_time as i32;
    app_state.player.death_time = state.death_time as i32;
    app_state.player.spawn_point = state.spawn;
    app_state.player.sleep_timer = state.sleep_timer as i32;
    if state.sleeping {
        app_state.player.sleeping = true;
        app_state.player.wake_pending = true;
        app_state.player.bed = Some([
            math_util::floor_double(app_state.player.base.position.x),
            math_util::floor_double(app_state.player.anchorY()),
            math_util::floor_double(app_state.player.base.position.z),
        ]);
    }

    app_state.player.inventory.loadSaveEntries(&state.inventory);
}

fn save_world(app_state: &mut AppState) -> Result<()> {
    if app_state.save_handle.is_none() {
        return Ok(());
    }
    app_state.level.world_map.saveDirtyMaps()?;
    app_state.level.world_map.saveLoadedChunks()?;
    save_level(app_state)?;
    persist();
    Ok(())
}

fn save_level(app_state: &mut AppState) -> Result<()> {
    if app_state.save_handle.is_none() {
        return Ok(());
    }

    let mut entries: Vec<world::save::InventoryEntry> = Vec::new();
    let player = player_state(app_state, &mut entries)?;

    let name = app_state.open_name.text().to_vec();
    let size_on_disk = app_state
        .save_handle
        .as_ref()
        .map(|handle| handle.disk_size() as i64)
        .unwrap_or(0);
    let info: world::save::LevelInfo = world::save::LevelInfo {
        seed: app_state.generator.worldSeed(),
        spawn: app_state.level.spawn,
        time: app_state.level.world_map.time,
        raining: app_state.level.world_map.weather.raining,
        rain_time: app_state.level.world_map.weather.rain_time,
        thundering: app_state.level.world_map.weather.thundering,
        thunder_time: app_state.level.world_map.weather.thunder_time,
        last_played: world::RegionFile::unixMilliseconds(app_state.io),
        size_on_disk,
        name,
        player: Some(player),
    };
    if let Some(handle) = app_state.save_handle.as_mut() {
        handle.write_level(&info)?;
    }
    Ok(())
}

fn drop_link(app_state: &mut AppState) {
    let link = match app_state.link.take() {
        Some(link) => link,
        None => return,
    };
    link.deinit();
}

fn close_world(app_state: &mut AppState) {
    drop_link(app_state);
    app_state.level.world_map.remote = false;
    app_state.freecam.leave();
    app_state.dimension = world::Dimension::Overworld;
    app_state.pending_portal = false;
    if let Some(handle) = app_state.save_handle.as_mut() {
        handle.close();
    }
    app_state.save_handle = None;
    app_state.entities = game::Entities::default();
    app_state.chunks.deinit_gl(app_state.gpa);
    app_state.chunks = render::ChunkRenderer::default();
}

fn start_world(
    app_state: &mut AppState,
    folder: &[u8],
    name: &[u8],
    seed: Option<i64>,
) -> Result<()> {
    close_world(app_state);

    app_state.open_folder.set(folder);
    app_state.open_name.set(name);

    let folder = String::from_utf8_lossy(folder).into_owned();
    app_state.save_handle = Some(world::save::open(&app_state.saves_dir, &folder)?);

    let mut stored = app_state
        .save_handle
        .as_mut()
        .and_then(|handle| handle.read_level().ok());
    let stored_player = stored.as_mut().and_then(|info| info.player.take());

    let level_seed = match &stored {
        Some(info) => info.seed,
        None => match seed {
            Some(seed) => seed,
            None => app_state.level.world_map.rand.next_long(),
        },
    };

    app_state.generator =
        world::Generator::init(app_state.gpa, world::Dimension::Overworld, level_seed)?;
    app_state
        .level
        .reseed(world::Dimension::Overworld, level_seed);

    // PORT-STUB: `rosebed-world`'s persistence handle is a raw `*mut Save` owned
    // by the world; the app's save UI still uses its own `world::save` shim, so
    // no handle is stored here this round.

    // PORT-STUB: the real world's `access`/`sound_sink`/`note_sink`/`aux_sfx_sink`
    // are raw function-pointer hooks; storing callbacks that capture
    // `&mut AppState` in them is not expressible in safe Rust, so they stay
    // unset (the app's sound and mesh updates run from its own tick code).

    app_state.player = player_at_spawn();
    game::enter_level(&mut app_state.level, &mut app_state.player);

    app_state.stats.add(
        app_state.gpa,
        game::stats::Stat::General(if stored.is_none() {
            game::stats::General::create_world
        } else {
            game::stats::General::load_world
        }),
        1,
    )?;
    app_state.stats.add(
        app_state.gpa,
        game::stats::Stat::General(game::stats::General::start_game),
        1,
    )?;

    app_state.needs_spawn = true;
    if let Some(info) = &stored {
        app_state.open_name.set(&info.name);
        app_state.level.world_map.time = info.time;
        app_state.level.world_map.weather = Weather {
            raining: info.raining,
            rain_time: info.rain_time,
            thundering: info.thundering,
            thunder_time: info.thunder_time,
            ..Weather::default()
        };
        app_state.level.world_map.weather.settle();
        app_state.level.spawn = info.spawn;
    } else {
        app_state.level.world_map.time = 0;
        app_state.level.spawn = find_initial_spawn(app_state)?;
    }

    if let Some(player) = stored_player {
        let dimension = world::save::fromGeneratorDimension(player.dimension);
        apply_player_state(app_state, player);
        app_state.needs_spawn = false;
        if dimension != world::Dimension::Overworld {
            enter_saved_dimension(app_state, dimension)?;
        }
    }

    let load_center: [i32; 2] = if app_state.needs_spawn {
        [app_state.level.spawn[0], app_state.level.spawn[2]]
    } else {
        [
            math_util::floor_double(app_state.player.base.position.x),
            math_util::floor_double(app_state.player.base.position.z),
        ]
    };

    app_state.loading = Loading {
        done: 0,
        total: ((spawn_load_radius * 2 + 1) * (spawn_load_radius * 2 + 1)) as usize,
        next: 0,
        center: load_center,
        title: if stored.is_none() {
            "Generating level"
        } else {
            "Loading level"
        },
    };
    app_state.screen = Screen::loading;
    app_state.ticks_since_save = 0;
    update_mouse_mode(app_state)
}

fn enter_saved_dimension(app_state: &mut AppState, target: world::Dimension) -> Result<()> {
    game::leave_level(&mut app_state.level, &app_state.player);
    let seed = app_state.generator.worldSeed();
    app_state.generator = world::Generator::init(app_state.gpa, target, seed)?;
    app_state.level.reseed(target, seed);
    app_state.dimension = target;

    if app_state.save_handle.is_some() {
        if let Some(handle) = app_state.save_handle.as_mut() {
            handle.use_dimension(world::save::toGeneratorDimension(target))?;
        }
        // PORT-STUB: `rosebed-world`'s persistence handle is a raw `*mut Save` owned
    // by the world; the app's save UI still uses its own `world::save` shim, so
    // no handle is stored here this round.

    }
    app_state.level.world_map.brightness = world::light::brightnessTable(target.ambientLight());
    app_state.level.world_map.has_sky = target.hasSky();
    game::enter_level(&mut app_state.level, &mut app_state.player);
    Ok(())
}

fn loading_chunk_coord(app_state: &AppState, index: i32) -> world::ChunkCoord {
    let side = spawn_load_radius * 2 + 1;
    let center_x = app_state.loading.center[0].div_euclid(world::chunk::width);
    let center_z = app_state.loading.center[1].div_euclid(world::chunk::width);
    world::ChunkCoord {
        x: center_x + index.rem_euclid(side) - spawn_load_radius,
        z: center_z + index.div_euclid(side) - spawn_load_radius,
    }
}

fn step_loading(app_state: &mut AppState) -> Result<()> {
    let started = sdl3::timer::get_nanoseconds_since_init();

    while app_state.loading.done < app_state.loading.total {
        let coord = loading_chunk_coord(app_state, app_state.loading.next);
        app_state
            .level
            .world_map
            .ensureDecorated(&mut app_state.generator, coord.x, coord.z);
        app_state.loading.next += 1;
        app_state.loading.done += 1;
        if sdl3::timer::get_nanoseconds_since_init().wrapping_sub(started) >= chunk_load_budget_ns {
            return Ok(());
        }
    }

    finish_loading(app_state)
}

fn first_uncovered_block(app_state: &mut AppState, x: i32, z: i32) -> Result<world::Block> {
    let width = world::chunk::width;
    app_state.level.world_map.ensureDecorated(
        &mut app_state.generator,
        x.div_euclid(width),
        z.div_euclid(width),
    );

    let mut y: i32 = 63;
    while app_state
        .level
        .world_map
        .getBlock(BlockPos::new(x, y + 1, z))
        != Block::AIR
    {
        y += 1;
    }
    Ok(app_state.level.world_map.getBlock(BlockPos::new(x, y, z)))
}

fn find_initial_spawn(app_state: &mut AppState) -> Result<[i32; 3]> {
    let mut x: i32 = 0;
    let mut z: i32 = 0;
    while first_uncovered_block(app_state, x, z)? != Block::SAND {
        let rand = &mut app_state.level.world_map.rand;
        let dx = rand.next_int_bound(64) - rand.next_int_bound(64);
        let dz = rand.next_int_bound(64) - rand.next_int_bound(64);
        x += dx;
        z += dz;
    }
    Ok([x, 64, z])
}

fn adjust_spawn_location(app_state: &mut AppState) -> Result<()> {
    if app_state.level.spawn[1] <= 0 {
        app_state.level.spawn[1] = 64;
    }
    while first_uncovered_block(
        app_state,
        app_state.level.spawn[0],
        app_state.level.spawn[2],
    )? == Block::AIR
    {
        let rand = &mut app_state.level.world_map.rand;
        let dx = rand.next_int_bound(8) - rand.next_int_bound(8);
        let dz = rand.next_int_bound(8) - rand.next_int_bound(8);
        app_state.level.spawn[0] += dx;
        app_state.level.spawn[2] += dz;
    }
    Ok(())
}

fn spawn_placement(world_map: &world::World, spawn: [i32; 3]) -> Vec3 {
    let mut position = Vec3::new(
        spawn[0] as f64 + 0.5,
        (spawn[1] + 1) as f64 - game::Player::eye_height,
        spawn[2] as f64 + 0.5,
    );
    while position.y + game::Player::eye_height > 0.0 {
        let entity = game::Entity::init(position, game::Player::width, game::Player::height);
        let box_ = entity.boundingBox();
        if !game::physics::isBoxObstructed(world_map, box_) {
            break;
        }
        position.y += 1.0;
    }
    position
}

fn place_player_at(app_state: &mut AppState, x: f64, y: f64, z: f64) {
    let player = &mut app_state.player;
    player.base.position = Vec3::new(x, y, z);
    player.base.prev_position = player.base.position;
    player.base.motion = Vec3::ZERO;
    player.base.on_ground = false;
}

fn use_portal(app_state: &mut AppState) -> Result<()> {
    let target = app_state.dimension.other();
    let scale = world::Dimension::Nether.coordinateScale();

    let from = app_state.player.base.position;
    let x = if target == world::Dimension::Nether {
        from.x / scale
    } else {
        from.x * scale
    };
    let z = if target == world::Dimension::Nether {
        from.z / scale
    } else {
        from.z * scale
    };

    switch_dimension(app_state, target, x, from.y, z)
}

fn switch_dimension(
    app_state: &mut AppState,
    target: world::Dimension,
    x: f64,
    y: f64,
    z: f64,
) -> Result<()> {
    save_world(app_state)?;

    app_state.entities = game::Entities::default();
    app_state.chunks.deinit_gl(app_state.gpa);
    app_state.chunks = render::ChunkRenderer::default();

    let seed = app_state.generator.worldSeed();
    app_state.generator = world::Generator::init(app_state.gpa, target, seed)?;
    app_state.level.reseed(target, seed);
    app_state.dimension = target;

    if app_state.save_handle.is_some() {
        if let Some(handle) = app_state.save_handle.as_mut() {
            handle.use_dimension(world::save::toGeneratorDimension(target))?;
        }
        // PORT-STUB: `rosebed-world`'s persistence handle is a raw `*mut Save` owned
    // by the world; the app's save UI still uses its own `world::save` shim, so
    // no handle is stored here this round.

    }
    // PORT-STUB: the real world's `access`/`sound_sink`/`note_sink`/`aux_sfx_sink`
    // are raw function-pointer hooks; storing callbacks that capture
    // `&mut AppState` in them is not expressible in safe Rust, so they stay
    // unset (the app's sound and mesh updates run from its own tick code).

    app_state.level.world_map.brightness = world::light::brightnessTable(target.ambientLight());
    app_state.level.world_map.has_sky = target.hasSky();

    place_player_at(app_state, x, y, z);
    game::enter_level(&mut app_state.level, &mut app_state.player);

    app_state.pending_portal = true;
    app_state.needs_spawn = false;
    app_state.loading = Loading {
        done: 0,
        total: ((spawn_load_radius * 2 + 1) * (spawn_load_radius * 2 + 1)) as usize,
        next: 0,
        center: [math_util::floor_double(x), math_util::floor_double(z)],
        title: if target == world::Dimension::Nether {
            "Entering the Nether"
        } else {
            "Leaving the Nether"
        },
    };
    app_state.screen = Screen::loading;
    update_mouse_mode(app_state)
}

fn finish_loading(app_state: &mut AppState) -> Result<()> {
    if app_state.pending_portal {
        app_state.pending_portal = false;
        let landed = world::portal::placeInto(
            &mut app_state.level.world_map,
            app_state.player.base.position,
        )?;
        place_player_at(app_state, landed.x, landed.y, landed.z);
        apply_block_changes(app_state)?;
    }

    if app_state.needs_spawn {
        app_state.player.base.position =
            spawn_placement(&app_state.level.world_map, app_state.level.spawn);
        app_state.player.base.prev_position = app_state.player.base.position;
        app_state.needs_spawn = false;
    }

    app_state.chunks.markAllDirty(app_state.gpa)?;
    app_state.screen = Screen::playing;
    save_world(app_state)?;
    update_mouse_mode(app_state)
}

fn open_options(app_state: &mut AppState, parent: OptionsParent) -> Result<()> {
    app_state.options_open = true;
    app_state.options_parent = parent;
    update_mouse_mode(app_state)
}

fn close_options(app_state: &mut AppState) -> Result<()> {
    save_options(app_state);
    app_state.options_open = false;
    app_state.video_open = false;
    app_state.controls_open = false;
    app_state.rebinding = None;
    app_state.dragging_slider = None;
    update_mouse_mode(app_state)
}

fn select_world_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    if render::screen::select_world::scrollbar_at(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        app_state.summaries.len(),
    ) {
        app_state.dragging_scrollbar = true;
        return Ok(());
    }

    let hit = match render::screen::select_world::hit_at(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        app_state.summaries.len(),
        app_state.list_scroll,
        app_state.selected_world.is_some(),
    ) {
        Some(hit) => hit,
        None => return Ok(()),
    };

    match hit {
        render::screen::select_world::Hit::Entry(_) => {}
        _ => click_sound(app_state),
    }

    match hit {
        render::screen::select_world::Hit::Entry(index) => {
            let now = sdl3::timer::get_milliseconds_since_init();
            let double = render::screen::select_world::is_double_click(
                app_state.selected_world,
                index,
                now,
                app_state.last_list_click_ms,
            );
            app_state.selected_world = Some(index);
            app_state.last_list_click_ms = now;
            if double {
                play_selected_world(app_state)?;
            }
        }
        render::screen::select_world::Hit::Select => play_selected_world(app_state)?,
        render::screen::select_world::Hit::Rename => open_rename_world(app_state)?,
        render::screen::select_world::Hit::Delete => app_state.screen = Screen::confirm_delete,
        render::screen::select_world::Hit::Create => open_create_world(app_state)?,
        render::screen::select_world::Hit::Cancel => {
            app_state.screen = Screen::title;
            update_mouse_mode(app_state)?;
        }
    }
    Ok(())
}

fn play_selected_world(app_state: &mut AppState) -> Result<()> {
    let index = match app_state.selected_world {
        Some(index) => index,
        None => return Ok(()),
    };
    let folder = app_state.summaries[index].folder.clone();
    let name = app_state.summaries[index].name.clone();
    start_world(app_state, folder.as_bytes(), &name, None)
}

fn open_rename_world(app_state: &mut AppState) -> Result<()> {
    let index = match app_state.selected_world {
        Some(index) => index,
        None => return Ok(()),
    };
    app_state.create_state =
        render::screen::create_world::init(render::screen::create_world::Mode::Rename);
    let name = app_state.summaries[index].name.clone();
    app_state
        .create_state
        .name
        .set_text(&name);
    app_state.screen = Screen::create_world;
    sdl3::keyboard::start_text_input(&mut app_state.window)?;
    Ok(())
}

fn create_world_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    let hit = match render::screen::create_world::hit_at(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        &app_state.create_state,
    ) {
        Some(hit) => hit,
        None => return Ok(()),
    };
    match hit {
        render::screen::create_world::Hit::NameField
        | render::screen::create_world::Hit::SeedField => {}
        _ => click_sound(app_state),
    }

    match hit {
        render::screen::create_world::Hit::NameField
        | render::screen::create_world::Hit::SeedField => app_state.create_state.focus(hit),
        render::screen::create_world::Hit::Confirm => confirm_create_world(app_state)?,
        render::screen::create_world::Hit::Cancel => {
            sdl3::keyboard::stop_text_input(&mut app_state.window)?;
            open_select_world(app_state)?;
        }
    }
    Ok(())
}

fn confirm_create_world(app_state: &mut AppState) -> Result<()> {
    let name = app_state.create_state.name.text().to_owned();
    if name.is_empty() {
        return Ok(());
    }
    sdl3::keyboard::stop_text_input(&mut app_state.window)?;

    match app_state.create_state.mode {
        render::screen::create_world::Mode::Create => {
            let folder = world::save::unusedFolderName(
                &app_state.saves_dir,
                &name,
            )?;

            let random_seed = app_state.level.world_map.rand.next_long();
            let seed = render::screen::create_world::seed_from_text(
                app_state.create_state.seed.text(),
                random_seed,
            );
            start_world(app_state, &folder, &name, Some(seed))
        }
        render::screen::create_world::Mode::Rename => {
            let index = match app_state.selected_world {
                Some(index) => index,
                None => return Ok(()),
            };
            let folder = app_state.summaries[index].folder.clone();
            let mut handle = world::save::open(&app_state.saves_dir, &folder)?;

            let mut info = handle.read_level()?;

            info.name = name;
            handle.write_level(&info)?;
            handle.close();

            open_select_world(app_state)
        }
    }
}

fn confirm_delete_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    let hit = match render::screen::confirm::hit_at(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        b"Delete",
    ) {
        Some(hit) => hit,
        None => return Ok(()),
    };
    click_sound(app_state);
    match hit {
        render::screen::confirm::Hit::Confirm => {
            if let Some(index) = app_state.selected_world {
                let folder = app_state.summaries[index].folder.clone();
                world::save::deleteWorld(&app_state.saves_dir, &folder)?;
            }
            open_select_world(app_state)?;
        }
        render::screen::confirm::Hit::Cancel => app_state.screen = Screen::select_world,
    }
    Ok(())
}

fn set_slider(
    app_state: &mut AppState,
    which: render::screen::options::Slider,
    value: f32,
) {
    match which {
        render::screen::options::Slider::Music => app_state.settings.music_volume = value,
        render::screen::options::Slider::Sound => app_state.settings.sound_volume = value,
        render::screen::options::Slider::Sensitivity => app_state.settings.sensitivity = value,
    }
    if let Some(sound) = &mut app_state.sound {
        let _ = sound.setVolumes(
            app_state.settings.sound_volume,
            app_state.settings.music_volume,
        );
    }
}

fn drag_scrollbar(app_state: &mut AppState, dy_pixels: f32) {
    let gui = gui_size(app_state);
    let dy = dy_pixels / gui.factor;

    if app_state.stats_open {
        let value = render::screen::stats::dragScroll(gui, &app_state.stats_view, dy);
        let tab = app_state.stats_view.tab;
        app_state.stats_view.scroll.set(tab, value);
    } else if app_state.screen == Screen::select_world {
        app_state.list_scroll = render::screen::select_world::drag_scroll(
            gui,
            app_state.summaries.len(),
            app_state.list_scroll,
            dy,
        );
    } else if app_state.screen == Screen::texture_packs {
        app_state.pack_scroll = render::screen::texture_packs::dragScroll(
            gui,
            app_state.packs.len(),
            app_state.pack_scroll,
            dy,
        );
    }
}

fn pause_menu_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    let action = match render::menu::action_at(app_state.mouse_x, app_state.mouse_y, gui) {
        Some(action) => action,
        None => return Ok(()),
    };
    click_sound(app_state);
    match action {
        render::menu::Action::ResumeGame => toggle_pause(app_state)?,
        render::menu::Action::Achievements => open_achievements(app_state)?,
        render::menu::Action::Statistics => open_stats(app_state)?,
        render::menu::Action::Options => open_options(app_state, OptionsParent::pause)?,
        render::menu::Action::QuitToTitle => quit_to_title(app_state)?,
    }
    Ok(())
}

fn open_stats(app_state: &mut AppState) -> Result<()> {
    app_state.stats_view.deinit(app_state.gpa);
    let view = render::screen::stats::State::init(app_state.gpa, &app_state.stats)?;
    app_state.stats_view = view;
    app_state.stats_open = true;
    Ok(())
}

fn open_achievements(app_state: &mut AppState) -> Result<()> {
    app_state.achievements_view = render::screen::achievements::State::default();
    app_state.achievements_open = true;
    Ok(())
}

fn close_achievements(app_state: &mut AppState) {
    app_state.achievements_open = false;
}

fn achievements_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    if render::screen::achievements::hit_at(app_state.mouse_x, app_state.mouse_y, gui).is_none() {
        return Ok(());
    }
    click_sound(app_state);
    close_achievements(app_state);
    toggle_pause(app_state)
}

fn close_stats(app_state: &mut AppState) {
    app_state.stats_view.deinit(app_state.gpa);
    app_state.stats_open = false;
}

fn stats_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    if render::screen::stats::scrollbarAt(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        &app_state.stats_view,
    ) {
        app_state.dragging_scrollbar = true;
        return Ok(());
    }

    let hit = match render::screen::stats::hitAt(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        &app_state.stats_view,
    ) {
        Some(hit) => hit,
        None => return Ok(()),
    };
    click_sound(app_state);
    match hit {
        render::screen::stats::Hit::done => close_stats(app_state),
        render::screen::stats::Hit::tab(tab) => app_state.stats_view.tab = tab,
        render::screen::stats::Hit::header(column) => {
            app_state.stats_view.pressed = Some(column);
            render::screen::stats::applySort(
                &mut app_state.stats_view,
                &mut app_state.stats,
                column,
            );
        }
    }
    Ok(())
}

fn options_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    let hit = match render::screen::options::hit_at(app_state.mouse_x, app_state.mouse_y, gui) {
        Some(hit) => hit,
        None => return Ok(()),
    };
    click_sound(app_state);
    match hit {
        render::screen::options::Hit::Slider(slider) => {
            app_state.dragging_slider = Some(slider);
            let value = render::screen::options::slider_value_at(
                slider,
                app_state.mouse_x,
                gui,
            );
            set_slider(app_state, slider, value);
        }
        render::screen::options::Hit::ToggleInvert => {
            app_state.settings.invert_mouse = !app_state.settings.invert_mouse;
            save_options(app_state);
        }
        render::screen::options::Hit::ToggleAutoJump => {
            app_state.settings.auto_jump = !app_state.settings.auto_jump;
            save_options(app_state);
        }
        render::screen::options::Hit::CycleTouchScheme => {
            app_state.settings.touch_scheme = app_state.settings.touch_scheme.next();
            save_options(app_state);
        }
        render::screen::options::Hit::CycleTouchButtons => {
            app_state.settings.touch_buttons = app_state.settings.touch_buttons.next();
            save_options(app_state);
        }
        render::screen::options::Hit::CycleDifficulty => {
            app_state.settings.difficulty = app_state.settings.difficulty.next();
            save_options(app_state);
        }
        render::screen::options::Hit::Video => app_state.video_open = true,
        render::screen::options::Hit::Controls => app_state.controls_open = true,
        render::screen::options::Hit::Done => close_options(app_state)?,
    }
    Ok(())
}

fn video_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    let hit = match render::screen::video_settings::hit_at(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
    ) {
        Some(hit) => hit,
        None => return Ok(()),
    };
    click_sound(app_state);
    if hit == render::screen::video_settings::Hit::Done {
        app_state.video_open = false;
    } else {
        render::screen::video_settings::cycle(&mut app_state.settings, hit);
        match hit {
            render::screen::video_settings::Hit::AmbientOcclusion
            | render::screen::video_settings::Hit::Graphics => {
                app_state.chunks.markAllDirty(app_state.gpa)?
            }
            render::screen::video_settings::Hit::Anaglyph => refresh_textures(app_state)?,
            render::screen::video_settings::Hit::TextureFiltering => {
                apply_texture_filtering(app_state)
            }
            render::screen::video_settings::Hit::Fullscreen => apply_fullscreen(app_state),
            _ => {}
        }
        save_options(app_state);
    }
    Ok(())
}

fn controls_click(app_state: &mut AppState) {
    let gui = gui_size(app_state);
    let hit = match render::screen::controls::hitAt(app_state.mouse_x, app_state.mouse_y, gui) {
        Some(hit) => hit,
        None => return,
    };
    click_sound(app_state);
    match hit {
        render::screen::controls::Hit::binding(binding) => {
            app_state.rebinding = Some(binding)
        }
        render::screen::controls::Hit::done => {
            app_state.controls_open = false;
            app_state.rebinding = None;
        }
    }
}

fn interact_context(app_state: &mut AppState) -> game::interact::Context<'_> {
    game::interact::Context {
        gpa: app_state.gpa,
        frame: app_state.frame,
        level: &mut app_state.level,
        player: &mut app_state.player,
        stats: &mut app_state.stats,
        dimension: app_state.dimension,
    }
}

fn picked_block(app_state: &mut AppState) -> Option<game::raycast::Hit> {
    interact_context(app_state).pickedBlock()
}

fn peer_players(app_state: &mut AppState) -> Result<Vec<&mut game::Player>> {
    let link = match app_state.link.as_mut() {
        Some(link) => link,
        None => return Ok(Vec::new()),
    };
    let mut others = Vec::with_capacity(link.connection.peers.len());
    for peer in link.connection.peers.iter_mut() {
        others.push(&mut peer.player);
    }
    Ok(others)
}

fn picked_entity(app_state: &mut AppState) -> Result<Option<game::Target>> {
    interact_context(app_state).pickedEntity()
}

fn apply_block_changes(app_state: &mut AppState) -> Result<()> {
    interact_context(app_state).applyBlockChanges()
}

fn consume_selected_stack(app_state: &mut AppState) {
    interact_context(app_state).consumeSelectedStack();
}

fn damage_held_item(app_state: &mut AppState, cost: u16) -> Result<()> {
    interact_context(app_state).damageHeldItem(cost)
}

fn wear_held_item(app_state: &mut AppState, destroyed: world::Block) -> Result<()> {
    interact_context(app_state).wearHeldItem(destroyed)
}

fn spawn_dropped_item(
    app_state: &mut AppState,
    pos: BlockPos,
    stack: game::ItemStack,
) -> Result<()> {
    interact_context(app_state).spawnDroppedItem(pos, stack)
}

fn hold_stack(app_state: &mut AppState, held: world::Item) {
    interact_context(app_state).holdStack(held);
}

fn dismount(app_state: &mut AppState) {
    interact_context(app_state).dismount();
}

fn use_block_or_place(app_state: &mut AppState) -> Result<bool> {
    if let Some(target) = picked_entity(app_state)? {
        return interact_with_entity(app_state, target);
    }
    if app_state.link.is_some() {
        return use_block_remote(app_state);
    }
    if let Some(hit) = picked_block(app_state) {
        match app_state.level.world_map.getBlock(hit.pos) {
            Block::WORKBENCH => {
                open_workbench(app_state)?;
                return Ok(true);
            }
            Block::FURNACE | Block::BURNING_FURNACE => {
                open_furnace(app_state, hit.pos)?;
                return Ok(true);
            }
            Block::CHEST => {
                open_chest(app_state, hit.pos)?;
                return Ok(true);
            }
            Block::DISPENSER => {
                open_dispenser(app_state, hit.pos)?;
                return Ok(true);
            }
            Block::DOOR_WOOD => {
                world::block_update::toggleDoor(&mut app_state.level.world_map, hit.pos)?;
                apply_block_changes(app_state)?;
                return Ok(true);
            }
            Block::DOOR_IRON => return Ok(true),
            Block::TRAPDOOR => {
                world::block_update::toggleTrapdoor(&mut app_state.level.world_map, hit.pos)?;
                apply_block_changes(app_state)?;
                return Ok(true);
            }
            Block::CAKE => {
                game::interact::eatCakeSlice(interact_context(app_state), hit.pos)?;
                return Ok(true);
            }
            Block::BED => {
                sleep_in_bed(app_state, hit.pos)?;
                return Ok(true);
            }
            Block::LEVER | Block::BUTTON | Block::REPEATER_OFF | Block::REPEATER_ON => {
                let _ = world::redstone::activate(&mut app_state.level.world_map, hit.pos)?;
                apply_block_changes(app_state)?;
                return Ok(true);
            }
            Block::NOTE_BLOCK => {
                let _ = world::note::onActivated(
                    &mut app_state.level.world_map,
                    hit.pos,
                    Block::NOTE_BLOCK,
                )?;
                apply_block_changes(app_state)?;
                return Ok(true);
            }
            Block::JUKEBOX => {
                if game::interact::ejectJukeboxRecord(interact_context(app_state), hit.pos)? {
                    return Ok(true);
                }
            }
            Block::ORE_REDSTONE | Block::ORE_REDSTONE_GLOWING => {
                game::interact::lightRedstoneOre(interact_context(app_state), hit.pos)?
            }
            id => {
                if let Some(hook) = id.def().on_activated {
                    if hook(&mut app_state.level.world_map, hit.pos, id) {
                        apply_block_changes(app_state)?;
                        return Ok(true);
                    }
                }
            }
        }
    }
    place_block_at_target(app_state)
}

const bed_not_valid_line: &str = "Your home bed was missing or obstructed";

fn sleep_in_bed(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    let found = match world::block_update::bedPillowAt(&mut app_state.level.world_map, pos) {
        Some(found) => found,
        None => return Ok(()),
    };
    let pillow = found.at;

    if app_state.dimension == world::Dimension::Nether {
        game::bed::blowUp(app_state.gpa, &mut app_state.level, pillow, found.metadata)?;
        return apply_block_changes(app_state);
    }

    if world::block::bedIsOccupied(found.metadata) {
        if app_state.player.sleeping && app_state.player.bed == Some(pillow) {
            app_state
                .chat
                .addMessage(app_state.font, game::bed::occupied_line);
            return Ok(());
        }
        world::block_update::setBedOccupied(
            &mut app_state.level.world_map,
            BlockPos::new(pillow[0], pillow[1], pillow[2]),
            false,
        )?;
    }

    match app_state.player.sleepInBedAt(
        &mut app_state.level.world_map,
        app_state.dimension,
        BlockPos::new(pillow[0], pillow[1], pillow[2]),
    ) {
        game::SleepResult::ok => {
            world::block_update::setBedOccupied(
                &mut app_state.level.world_map,
                BlockPos::new(pillow[0], pillow[1], pillow[2]),
                true,
            )?;
            apply_block_changes(app_state)?;
        }
        game::SleepResult::not_possible_now => {
            app_state
                .chat
                .addMessage(app_state.font, game::bed::no_sleep_line);
        }
        game::SleepResult::other => {}
    }
    Ok(())
}

fn interact_with_entity(app_state: &mut AppState, target: game::Target) -> Result<bool> {
    if app_state.link.is_some() {
        let id = target.id();
        if let game::Target::Minecart(id) = target {
            if let Some(link) = app_state.link.as_mut() {
                link.connection.aimAtMinecart(id);
            }
        }
        if let Some(link) = app_state.link.as_mut() {
            link.connection.reportUse(app_state.gpa, id, false)?;
        }
        return Ok(true);
    }
    if let game::Target::Boat(boat_id) = target {
        let boat = match app_state.entities.boatById(boat_id) {
            Some(boat) => boat,
            None => return Ok(false),
        };
        app_state.player.riding = boat.base.id;
        return Ok(true);
    }
    if let game::Target::Minecart(id) = target {
        return interact_with_minecart(app_state, id);
    }
    let entry = match app_state.entities.mobAt(target) {
        Some(entry) => entry.clone(),
        None => return Ok(false),
    };
    let held: Option<world::Item> = match app_state.player.inventory.selectedStack() {
        Some(stack) => match stack.id {
            world::StackId::Item(id) => Some(id),
            world::StackId::Block(_) => None,
        },
        None => None,
    };

    if entry.type_id == game::mob::pig {
        return game::interact::interactWithPig(interact_context(app_state), entry.animal(), held);
    }
    if entry.type_id == game::mob::wolf {
        return game::interact::interactWithWolf(interact_context(app_state), entry.animal(), held);
    }
    if entry.type_id == game::mob::sheep {
        return game::interact::interactWithSheep(interact_context(app_state), entry.animal(), held);
    }
    if entry.type_id != game::mob::cow {
        return Ok(false);
    }

    let held_item = match held {
        Some(held) => held,
        None => return Ok(false),
    };
    let milked = match game::cow::interact(held_item) {
        Some(milked) => milked,
        None => return Ok(false),
    };
    hold_stack(app_state, milked);
    app_state
        .stats
        .use_(app_state.gpa, world::StackId::Item(held_item))?;
    Ok(true)
}

fn interact_with_minecart(app_state: &mut AppState, id: game::EntityId) -> Result<bool> {
    let kind = match app_state.entities.minecartById(id) {
        Some(cart) => cart.kind,
        None => return Ok(false),
    };
    match kind {
        game::MinecartKind::Empty => {
            let cart_id = match app_state.entities.minecartById(id) {
                Some(cart) => cart.base.id,
                None => return Ok(false),
            };
            let player_id = app_state.player.base.id;
            if !app_state.entities.boardMinecart(cart_id, player_id) {
                return Ok(true);
            }
            app_state.player.riding = cart_id;
        }
        game::MinecartKind::Chest => {
            let cart_id = match app_state.entities.minecartById(id) {
                Some(cart) => cart.base.id,
                None => return Ok(false),
            };
            app_state.minecart_open = cart_id;
            update_mouse_mode(app_state)?;
        }
        game::MinecartKind::Furnace => {
            let held = app_state.player.inventory.selectedStack();
            let mut add_fuel = false;
            if let Some(stack) = held {
                if stack.id.eql(world::StackId::Item(world::Item::COAL)) {
                    consume_selected_stack(app_state);
                    add_fuel = true;
                }
            }
            let player_position = app_state.player.base.position;
            if let Some(cart) = app_state.entities.minecartById(id) {
                if add_fuel {
                    cart.fuel += game::Minecart::coal_fuel;
                }
                cart.push = Vec3::new(
                    cart.base.position.x - player_position.x,
                    0.0,
                    cart.base.position.z - player_position.z,
                );
            }
        }
    }
    Ok(true)
}

fn place_sign_at_target(app_state: &mut AppState) -> Result<bool> {
    let hit = match picked_block(app_state) {
        Some(hit) => hit,
        None => return Ok(false),
    };
    if hit.face == world::Side::Down {
        return Ok(false);
    }
    if !app_state
        .level
        .world_map
        .getBlock(hit.pos)
        .material()
        .isSolid()
    {
        return Ok(false);
    }

    let target =
        world::block_update::placementTarget(&app_state.level.world_map, hit.pos, hit.face);
    if target.pos.y < 0 || target.pos.y >= world::chunk::height {
        return Ok(false);
    }
    if !app_state
        .level
        .world_map
        .getBlock(target.pos)
        .isReplaceable()
    {
        return Ok(false);
    }

    if hit.face == world::Side::Up {
        let facing = world::block::signPostFacingFromYaw(app_state.player.yaw);
        app_state
            .level
            .world_map
            .setBlockAndMetadataWithNotify(target.pos, Block::SIGN_POST, facing)?;
    } else {
        app_state.level.world_map.setBlockAndMetadataWithNotify(
            target.pos,
            Block::WALL_SIGN,
            hit.face.backingInt(),
        )?;
    }

    let _ = app_state.level.world_map.addSign(target.pos)?;
    app_state
        .stats
        .use_(app_state.gpa, world::StackId::Item(world::Item::SIGN))?;
    consume_selected_stack(app_state);
    apply_block_changes(app_state)?;
    open_sign_editor(app_state, target.pos);
    Ok(true)
}

fn use_fishing_rod(app_state: &mut AppState) -> Result<bool> {
    let caught = app_state.entities.reelHook(
        app_state.gpa,
        &mut app_state.player,
        &mut app_state.level.world_map.rand,
    )?;

    if let Some(what) = caught {
        if what == world::Item::FISH {
            app_state.stats.add(
                app_state.gpa,
                game::stats::Stat::General(game::stats::General::fish_caught),
                1,
            )?;
        }
        damage_held_item(app_state, what.backingInt())?;
        swing_arm(app_state);
        return Ok(true);
    }

    app_state.entities.castHook(
        app_state.gpa,
        &mut app_state.player,
        &mut app_state.level.world_map.rand,
    )?;
    swing_arm(app_state);
    Ok(true)
}

fn use_block_remote(app_state: &mut AppState) -> Result<bool> {
    let held: Option<net::packet::Stack> =
        match app_state.player.inventory.selectedStack() {
            Some(stack) => Some(net::packet::Stack {
                id: stack.id.numeric() as i16,
                count: stack.count as i8,
                damage: stack.meta as i16,
            }),
            None => None,
        };

    let hit = picked_block(app_state);

    {
        let link = match app_state.link.as_mut() {
            Some(link) => link,
            None => return Ok(false),
        };
        match hit {
            Some(hit) => {
                link.connection
                    .reportPlace(app_state.gpa, hit.pos, face_index(hit.face), held)?
            }
            None => link.connection.reportUseInAir(app_state.gpa, held)?,
        }
    }
    if let Some(hit) = hit {
        open_remote_sign_editor(app_state, hit)?;
    }
    Ok(true)
}

fn enter_server_dimension(app_state: &mut AppState, target: world::Dimension) -> Result<()> {
    app_state.entities = game::Entities::default();
    app_state.chunks.deinit_gl(app_state.gpa);
    app_state.chunks = render::ChunkRenderer::default();

    let seed = app_state.generator.worldSeed();
    app_state.generator = world::Generator::init(app_state.gpa, target, seed)?;
    app_state.level.reseed(target, seed);
    app_state.dimension = target;
    // PORT-STUB: the real world's `access`/`sound_sink`/`note_sink`/`aux_sfx_sink`
    // are raw function-pointer hooks; storing callbacks that capture
    // `&mut AppState` in them is not expressible in safe Rust, so they stay
    // unset (the app's sound and mesh updates run from its own tick code).

    app_state.level.world_map.brightness = world::light::brightnessTable(target.ambientLight());
    app_state.level.world_map.has_sky = target.hasSky();

    game::enter_level(&mut app_state.level, &mut app_state.player);
    app_state.held_stack = None;
    close_container(app_state)
}

fn adopt_server_screen(app_state: &mut AppState) -> Result<()> {
    let opened = match app_state.link.as_mut() {
        Some(link) => link.connection.opened,
        None => None,
    };
    let open = match opened {
        Some(open) => open,
        None => {
            if !container_open(app_state) {
                return Ok(());
            }
            if app_state.sign_edit.is_some() {
                return Ok(());
            }
            app_state.inventory_open = false;
            app_state.workbench_open = false;
            app_state.furnace_open = None;
            app_state.chest_open = None;
            app_state.dispenser_open = None;
            app_state.minecart_open = game::Entity::no_id;
            return update_mouse_mode(app_state);
        }
    };

    match open.kind {
        remote::WindowKind::workbench => {
            if app_state.workbench_open {
                return Ok(());
            }
            app_state.workbench_open = true;
        }
        remote::WindowKind::furnace => {
            if app_state.furnace_open.is_some() {
                return Ok(());
            }
            app_state.furnace_open = Some(BlockPos::new(open.at[0], open.at[1], open.at[2]));
        }
        remote::WindowKind::dispenser => {
            if app_state.dispenser_open.is_some() {
                return Ok(());
            }
            app_state.dispenser_open = Some(BlockPos::new(open.at[0], open.at[1], open.at[2]));
        }
        remote::WindowKind::chest => {
            if open.cart != game::Entity::no_id {
                if app_state.minecart_open == open.cart {
                    return Ok(());
                }
                app_state.minecart_open = open.cart;
            } else {
                if app_state.chest_open.is_some() {
                    return Ok(());
                }
                app_state.chest_open = Some(BlockPos::new(open.at[0], open.at[1], open.at[2]));
            }
        }
        _ => return Ok(()),
    }
    app_state.inventory_open = false;
    update_mouse_mode(app_state)
}

fn open_remote_sign_editor(app_state: &mut AppState, hit: game::raycast::Hit) -> Result<()> {
    let stack = match app_state.player.inventory.selectedStack() {
        Some(stack) => stack,
        None => return Ok(()),
    };
    if !stack.id.eql(world::StackId::Item(world::Item::SIGN)) {
        return Ok(());
    }
    if hit.face == world::Side::Down {
        return Ok(());
    }

    let target =
        world::block_update::placementTarget(&app_state.level.world_map, hit.pos, hit.face);
    if target.pos.y < 0 || target.pos.y >= world::chunk::height {
        return Ok(());
    }
    let _ = app_state.level.world_map.addSign(target.pos)?;
    open_sign_editor(app_state, target.pos);
    Ok(())
}

fn place_block_at_target(app_state: &mut AppState) -> Result<bool> {
    let stack = match app_state.player.inventory.selectedStack() {
        Some(stack) => stack,
        None => return Ok(false),
    };
    let placed = match stack.id {
        world::StackId::Block(block) => block,
        world::StackId::Item(held) => {
            if let Some(fill) = held.bucketFill() {
                return game::interact::useBucket(interact_context(app_state), held, fill);
            }
            if held == world::Item::FLINT_AND_STEEL {
                return game::interact::strikeFlintAtTarget(interact_context(app_state));
            }
            if held == world::Item::SEEDS {
                return game::interact::plantSeedsAtTarget(interact_context(app_state));
            }
            if held == world::Item::DYE && stack.meta == world::item::dye_meta_bone {
                if game::interact::applyBoneMeal(interact_context(app_state))? {
                    return Ok(true);
                }
            }
            if let Some(tool) = held.tool() {
                if tool.kind == world::ToolKind::Hoe {
                    return game::interact::tillWithHoe(interact_context(app_state), held);
                }
            }
            if held == world::Item::PAINTING {
                return game::interact::hangPaintingAtTarget(interact_context(app_state));
            }
            if held == world::Item::BED {
                return game::interact::placeBedAtTarget(interact_context(app_state));
            }
            if held == world::Item::SIGN {
                return place_sign_at_target(app_state);
            }
            if held == world::Item::BOAT {
                return game::interact::placeBoatAtTarget(interact_context(app_state));
            }
            if held == world::Item::FISHING_ROD {
                return use_fishing_rod(app_state);
            }
            if held.recordName().is_some() {
                return game::interact::insertRecordAtTarget(interact_context(app_state), held);
            }
            if let Some(kind) = held.minecartKind() {
                return game::interact::placeMinecartAtTarget(interact_context(app_state), kind);
            }
            match held.placedBlock() {
                Some(block) => block,
                None => {
                    if let Some(hook) = held.def().on_use {
                        if let Some(hit) = picked_block(app_state) {
                            let mut hook_world = rosebed_item::item::World;
                            if hook(
                                &mut hook_world,
                                hit.pos,
                                world::item::side_from_block(hit.face),
                                held,
                                stack.meta as u16,
                            )
                            .unwrap_or(false)
                            {
                                apply_block_changes(app_state)?;
                                return Ok(true);
                            }
                        }
                    }
                    return game::interact::placeDoorAtTarget(interact_context(app_state), held);
                }
            }
        }
    };
    let hit = match picked_block(app_state) {
        Some(hit) => hit,
        None => return Ok(false),
    };

    if app_state.link.is_some() {
        let packet = net::packet::Stack {
            id: stack.id.numeric() as i16,
            count: stack.count as i8,
            damage: stack.meta as i16,
        };
        if let Some(link) = app_state.link.as_mut() {
            link.connection
                .reportPlace(app_state.gpa, hit.pos, face_index(hit.face), Some(packet))?;
        }
        consume_selected_stack(app_state);
        return Ok(true);
    }

    let target =
        world::block_update::placementTarget(&app_state.level.world_map, hit.pos, hit.face);
    let px = target.pos.x;
    let py = target.pos.y;
    let pz = target.pos.z;
    if py < 0 || py >= world::chunk::height {
        return Ok(false);
    }
    if !app_state
        .level
        .world_map
        .getBlock(BlockPos::new(px, py, pz))
        .isReplaceable()
    {
        return Ok(false);
    }
    if !world::block_update::canPlaceOnSide(
        &app_state.level.world_map,
        BlockPos::new(px, py, pz),
        placed,
        target.face,
    ) {
        return Ok(false);
    }
    if placed == Block::CHEST
        && !app_state
            .level
            .world_map
            .canPlaceChestAt(BlockPos::new(px, py, pz))
    {
        return Ok(false);
    }
    let meta = world::block_update::placementMetadata(
        &app_state.level.world_map,
        BlockPos::new(px, py, pz),
        placed,
        target.face,
        stack.block_meta(),
    );
    app_state
        .level
        .world_map
        .setBlockAndMetadataWithNotify(BlockPos::new(px, py, pz), placed, meta)?;
    let step_sound = placed.stepSound();
    app_state.level.world_map.playSoundEffect(
        BlockPos::new(px, py, pz).center(),
        step_sound.walk(),
        (step_sound.volume() + 1.0) / 2.0,
        step_sound.pitch() * 0.8,
    );
    if placed == Block::FURNACE {
        let facing = world::block::furnaceFacingFromYaw(app_state.player.yaw);
        app_state
            .level
            .world_map
            .setBlockMetadataWithNotify(BlockPos::new(px, py, pz), facing)?;
        let _ = app_state
            .level
            .world_map
            .addFurnace(BlockPos::new(px, py, pz));
    }
    if placed == Block::CHEST {
        let _ = app_state
            .level
            .world_map
            .addChest(BlockPos::new(px, py, pz));
    }
    if placed == Block::DISPENSER {
        let facing = world::block::dispenserFacingFromYaw(app_state.player.yaw);
        app_state
            .level
            .world_map
            .setBlockMetadataWithNotify(BlockPos::new(px, py, pz), facing)?;
        let _ = app_state
            .level
            .world_map
            .addDispenser(BlockPos::new(px, py, pz));
    }
    if placed.isStairs() {
        let facing = world::block::stairsFacingFromYaw(app_state.player.yaw);
        app_state
            .level
            .world_map
            .setBlockMetadataWithNotify(BlockPos::new(px, py, pz), facing)?;
    }
    if placed == Block::PUMPKIN || placed == Block::JACK_O_LANTERN {
        let facing = world::block::pumpkinFacingFromYaw(app_state.player.yaw);
        app_state
            .level
            .world_map
            .setBlockMetadataWithNotify(BlockPos::new(px, py, pz), facing)?;
    }
    world::redstone::onBlockPlaced(
        &mut app_state.level.world_map,
        BlockPos::new(px, py, pz),
        placed,
        app_state.player.base.position,
        app_state.player.yaw,
    )?;
    let _ = world::block_update::mergeSlabBelow(
        &mut app_state.level.world_map,
        BlockPos::new(px, py, pz),
    )?;
    app_state.stats.use_(app_state.gpa, stack.id)?;
    consume_selected_stack(app_state);
    apply_block_changes(app_state)?;
    Ok(true)
}

fn centimetres(value: f64) -> i32 {
    ((value as f32) * 100.0).round() as i32
}

const stats_sync_ticks: i32 = 100;

fn sync_stats(app_state: &mut AppState) {
    if app_state.stats.dirty && app_state.stats_sync_cooldown <= 0 {
        let _ = game::stats_file::save(
            app_state.gpa,
            app_state.io,
            app_state.base_dir,
            game::stats_file::default_username,
            &app_state.stats,
        );
        app_state.stats_sync_cooldown = stats_sync_ticks;
    }
    if app_state.stats_sync_cooldown > 0 {
        app_state.stats_sync_cooldown -= 1;
    }
}

fn award_achievement(app_state: &mut AppState, id: game::achievements::Id) -> Result<()> {
    if !app_state.stats.award(app_state.gpa, id)? {
        return Ok(());
    }
    app_state
        .achievement_toast
        .announce(id, sdl3::timer::get_milliseconds_since_init() as f32);
    Ok(())
}

fn grant_achievement(app_state: &mut AppState, id: game::achievements::Id) -> Result<u32> {
    let mut granted: u32 = 0;
    if let Some(parent) = id.def().parent {
        granted += grant_achievement(app_state, parent)?;
    }
    if app_state.stats.hasAchievement(id) {
        return Ok(granted);
    }
    award_achievement(app_state, id)?;
    Ok(granted + 1)
}

fn drain_earned_achievements(app_state: &mut AppState) -> Result<()> {
    let mut claimed = app_state.player.takeEarned();
    while let Some(id) = claimed.next() {
        award_achievement(app_state, id)?;
    }
    Ok(())
}

fn inventory_key_name(app_state: &AppState) -> &'static str {
    render::screen::controls::keyName(app_state.settings.keys.get(game::Binding::inventory))
}

fn record_mounted_movement(
    app_state: &mut AppState,
    dx: f64,
    dy: f64,
    dz: f64,
) -> Result<()> {
    let gpa = app_state.gpa;
    let travelled = centimetres((dx * dx + dy * dy + dz * dz).sqrt());
    if travelled <= 0 {
        return Ok(());
    }

    let mount = app_state.player.riding;
    if app_state.entities.minecartById(mount).is_some() {
        app_state.stats.add(
            gpa,
            game::stats::Stat::General(game::stats::General::distance_by_minecart),
            travelled,
        )?;
        let at = [
            math_util::floor_double(app_state.player.base.position.x),
            math_util::floor_double(app_state.player.base.position.y),
            math_util::floor_double(app_state.player.base.position.z),
        ];
        if let Some(start) = app_state.player.minecart_start {
            if block_distance(start, at) >= minecart_ride_reach {
                award_achievement(app_state, game::achievements::Id::on_a_rail)?;
            }
        } else {
            app_state.player.minecart_start = Some(at);
        }
    } else if app_state.entities.boatById(mount).is_some() {
        app_state.stats.add(
            gpa,
            game::stats::Stat::General(game::stats::General::distance_by_boat),
            travelled,
        )?;
    } else if let Some(entry) = app_state.entities.mobById(mount) {
        if entry.type_id == game::mob::pig {
            app_state.stats.add(
                gpa,
                game::stats::Stat::General(game::stats::General::distance_by_pig),
                travelled,
            )?;
        }
    }
    Ok(())
}

const minecart_ride_reach: f64 = 1000.0;

fn block_distance(from: [i32; 3], to: [i32; 3]) -> f64 {
    let dx: f64 = (from[0] - to[0]) as f64;
    let dy: f64 = (from[1] - to[1]) as f64;
    let dz: f64 = (from[2] - to[2]) as f64;
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn record_player_tick(app_state: &mut AppState, before: Vec3) -> Result<()> {
    let gpa = app_state.gpa;

    app_state.stats.add(
        gpa,
        game::stats::Stat::General(game::stats::General::minutes_played),
        1,
    )?;
    if app_state.player.jumped {
        app_state.stats.add(
            gpa,
            game::stats::Stat::General(game::stats::General::jump),
            1,
        )?;
    }
    if app_state.player.damage_taken > 0 {
        app_state.stats.add(
            gpa,
            game::stats::Stat::General(game::stats::General::damage_taken),
            app_state.player.damage_taken,
        )?;
        app_state.player.damage_taken = 0;
    }
    if app_state.player.distance_fallen > 0.0 {
        app_state.stats.add(
            gpa,
            game::stats::Stat::General(game::stats::General::distance_fallen),
            centimetres(app_state.player.distance_fallen as f64),
        )?;
        app_state.player.distance_fallen = 0.0;
    }

    let dx = app_state.player.base.position.x - before.x;
    let dy = app_state.player.base.position.y - before.y;
    let dz = app_state.player.base.position.z - before.z;
    let horizontal = centimetres((dx * dx + dz * dz).sqrt());

    if app_state.player.riding != game::Entity::no_id {
        record_mounted_movement(app_state, dx, dy, dz)?;
    } else {
        app_state.player.minecart_start = None;
        if app_state.player.isSubmerged(&app_state.level.world_map) {
            let travelled = centimetres((dx * dx + dy * dy + dz * dz).sqrt());
            if travelled > 0 {
                app_state.stats.add(
                    gpa,
                    game::stats::Stat::General(game::stats::General::distance_dove),
                    travelled,
                )?;
            }
        } else if app_state.player.base.in_water {
            if horizontal > 0 {
                app_state.stats.add(
                    gpa,
                    game::stats::Stat::General(game::stats::General::distance_swum),
                    horizontal,
                )?;
            }
        } else if app_state.player.base.on_ground {
            if horizontal > 0 {
                app_state.stats.add(
                    gpa,
                    game::stats::Stat::General(game::stats::General::distance_walked),
                    horizontal,
                )?;
            }
        } else if horizontal > 25 {
            app_state.stats.add(
                gpa,
                game::stats::Stat::General(game::stats::General::distance_flown),
                horizontal,
            )?;
        }
    }

    record_flying_pig(app_state)?;
    drain_earned_achievements(app_state)?;
    if !app_state
        .stats
        .hasAchievement(game::achievements::Id::open_inventory)
    {
        app_state
            .achievement_toast
            .hint(game::achievements::Id::open_inventory, sdl3::timer::get_milliseconds_since_init() as f32);
    }
    Ok(())
}

fn record_flying_pig(app_state: &mut AppState) -> Result<()> {
    let entry = match app_state.entities.mobById(app_state.player.riding) {
        Some(entry) => entry.clone(),
        None => return Ok(()),
    };
    if entry.type_id != game::mob::pig {
        return Ok(());
    }
    if entry.animal().last_fall <= pig_flight_drop {
        return Ok(());
    }
    award_achievement(app_state, game::achievements::Id::fly_pig)
}

const pig_flight_drop: f32 = 5.0;

fn swing_arm(app_state: &mut AppState) {
    app_state.player.swingItem();
    let link = match app_state.link.as_mut() {
        Some(link) => link,
        None => return,
    };
    let _ = link.connection.reportSwing(app_state.gpa);
}

enum RemoteStep {
    Continue,
    Dimension(world::Dimension),
}

fn tick_remote(app_state: &mut AppState) -> Result<()> {
    let step: RemoteStep = 'remote: {
        let link = match app_state.link.as_mut() {
            Some(link) => link,
            None => return Ok(()),
        };
        link.pump(&mut app_state.level)?;

        let lines = link.connection.takeChat(app_state.gpa)?;
        for line in &lines {
            app_state.chat.addMessage(app_state.font, line.text());
        }

        let awards = link.connection.takeAwards(app_state.gpa)?;
        for given in &awards {
            app_state
                .stats
                .add(app_state.gpa, given.stat, given.amount)?;
        }

        if let Some(target) = link.connection.takeDimensionChange() {
            break 'remote RemoteStep::Dimension(target);
        }

        // adoptServerWindow: the connection fields are copied back into the
        // app state (disjoint from the `link` borrow).
        app_state.held_stack = link.connection.carried;
        app_state.crafting_grid = link.connection.crafting;
        app_state.workbench_grid = link.connection.workbench;
        RemoteStep::Continue
    };

    if let RemoteStep::Dimension(target) = step {
        enter_server_dimension(app_state, target)?;
        return Ok(());
    }

    adopt_server_window(app_state);
    adopt_server_screen(app_state)?;

    {
        let link = match app_state.link.as_mut() {
            Some(link) => link,
            None => return Ok(()),
        };
        app_state.level.tick_count += 1;
        link.connection.tickBodies(app_state.gpa, &mut app_state.level)?;
        app_state.level.apply_block_changes();

        link.connection
            .reportSneak(app_state.gpa, app_state.player.base.sneaking)?;
        link.connection
            .reportHeldSlot(app_state.gpa, app_state.player.inventory.selected)?;
        if link.connection.placed {
            link.connection
                .reportPosition(app_state.gpa, &app_state.player)?;
        }
        link.flush()?;
    }

    if app_state
        .link
        .as_ref()
        .map(|link| !link.isOpen())
        .unwrap_or(false)
    {
        leave_server(app_state)?;
    }
    Ok(())
}

fn leave_server(app_state: &mut AppState) -> Result<()> {
    let link = match app_state.link.take() {
        Some(link) => link,
        None => return Ok(()),
    };
    let reason = link.disconnectReason().map(|text| text.to_owned());
    if let Some(text) = reason {
        app_state.chat.addMessage(app_state.font, text);
    }

    link.deinit();

    close_world(app_state);
    app_state.screen = Screen::title;
    update_mouse_mode(app_state)
}

fn tick_sleep(app_state: &mut AppState) -> Result<()> {
    app_state.player.tickSleep();
    if app_state.link.is_some() {
        return Ok(());
    }
    if !app_state.player.tickSleepWake(&mut app_state.level.world_map)? {
        return Ok(());
    }
    apply_block_changes(app_state)
}

fn held_map_data(
    app_state: &mut AppState,
    stack: game::ItemStack,
) -> Result<Option<world::map::MapData>> {
    if !stack.id.eql(world::StackId::Item(world::Item::MAP)) {
        return Ok(None);
    }
    Ok(Some(
        app_state.level.world_map.mapData(stack.meta as i16)?.clone(),
    ))
}

fn tick_carried_maps(app_state: &mut AppState) -> Result<()> {
    if app_state.link.is_some() {
        return Ok(());
    }

    let viewers = [world::map::ViewerState {
        id: app_state.player.base.id,
        x: app_state.player.base.position.x,
        z: app_state.player.base.position.z,
        dimension: app_state.dimension,
        alive: !app_state.player.isDead(),
        holding: true,
    }];

    let yaw = app_state.player.yaw;
    let selected = app_state.player.inventory.selected as usize;
    let position = app_state.player.base.position;
    let dimension = app_state.dimension;
    let gpa = app_state.gpa;
    for slot in 0..app_state.player.inventory.slots.len() {
        let stack = match app_state.player.inventory.slots[slot] {
            Some(stack) => stack,
            None => continue,
        };
        let mut data = match held_map_data(app_state, stack)? {
            Some(data) => data,
            None => continue,
        };
        data.updateMarkers(gpa, yaw, &viewers)?;
        if slot == selected {
            data.updateColors(&app_state.level.world_map, dimension, position.x, position.z);
        }
        *app_state.level.world_map.mapData(stack.meta as i16)? = data;
    }
    Ok(())
}

fn auto_jump(app_state: &AppState, strafe: f32, forward: f32) -> bool {
    if !app_state.settings.auto_jump {
        return false;
    }
    if !app_state.player.base.on_ground || app_state.keys.sneak {
        return false;
    }
    if !app_state.player.base.blocked_horizontally {
        return false;
    }
    if strafe == 0.0 && forward == 0.0 {
        return false;
    }

    game::physics::stepIsJumpable(
        &app_state.level.world_map,
        app_state.player.base.boundingBox(),
        app_state.player.moveDirection(strafe, forward),
    )
}

fn tick(app_state: &mut AppState) -> Result<()> {
    step_fog_brightness(app_state);
    if TOUCH_UI {
        touch_tick(app_state)?;
    }
    if let Some(sound) = &mut app_state.sound {
        let _ = sound.playRandomMusicIfReady();
    }
    app_state.chat.tick();
    if let Some(open) = &mut app_state.sign_edit {
        open.tick();
    }

    tick_sleep(app_state)?;
    if app_state.freecam.active {
        app_state.freecam.beginTick();
        let x = (if app_state.keys.left { 1.0 } else { 0.0 })
            - (if app_state.keys.right { 1.0 } else { 0.0 });
        let y = (if app_state.keys.forward { 1.0 } else { 0.0 })
            - (if app_state.keys.back { 1.0 } else { 0.0 });
        let z = (if app_state.keys.jump { 1.0 } else { 0.0 })
            - (if app_state.keys.sneak { 1.0 } else { 0.0 });
        app_state.freecam.r#move(x, y, z);
    }
    let moving_allowed = !container_open(app_state)
        && !app_state.dead
        && !app_state.player.isMovementBlocked()
        && !app_state.freecam.active;
    let forward: f32 = if !moving_allowed {
        0.0
    } else {
        (if app_state.keys.forward { 1.0 } else { 0.0 })
            - (if app_state.keys.back { 1.0 } else { 0.0 })
    };
    let strafe: f32 = if !moving_allowed {
        0.0
    } else {
        (if app_state.keys.left { 1.0 } else { 0.0 })
            - (if app_state.keys.right { 1.0 } else { 0.0 })
    };
    let jumping = (moving_allowed && app_state.keys.jump) || auto_jump(app_state, strafe, forward);
    let before_move = app_state.player.base.position;
    let was_in_water = app_state.player.base.in_water;
    if app_state.player.riding != game::Entity::no_id {
        app_state
            .player
            .tickRidden(&mut app_state.level.world_map, strafe, forward);
        if moving_allowed && app_state.keys.sneak {
            dismount(app_state);
        }
    } else {
        app_state.player.tick(
            &mut app_state.level.world_map,
            strafe,
            forward,
            jumping,
            moving_allowed && app_state.keys.sneak,
        );
    }
    record_player_tick(app_state, before_move)?;
    if app_state.player.isDead() && !app_state.dead {
        kill_player(app_state)?;
    }
    if !was_in_water && app_state.player.base.in_water && app_state.level.tick_count > 0 {
        app_state.entities.spawnWaterSplash(
            app_state.gpa,
            &mut app_state.level.world_map,
            app_state.player.base.clone(),
        )?;
    }
    if app_state.player.drowned {
        app_state.entities.spawnDrowningBubbles(
            app_state.gpa,
            app_state.player.eyePosition(),
            app_state.player.base.motion,
            &mut app_state.level.world_map.rand,
        )?;
    }
    if app_state.missed_click_cooldown > 0 {
        app_state.missed_click_cooldown -= 1;
    }
    if app_state.mouse_left_down
        && app_state.level.tick_count - app_state.last_held_swing_tick >= 5
    {
        click_left(app_state)?;
        app_state.last_held_swing_tick = app_state.level.tick_count;
    }
    app_state.player.tickSwing();
    tick_carried_maps(app_state)?;
    app_state.equip.tick(app_state.player.inventory.selectedStack());
    dig_step(app_state)?;

    app_state.level.world_map.difficulty = if app_state.link.is_some() {
        game::Difficulty::Hard
    } else {
        app_state.settings.difficulty
    };

    if app_state.link.is_some() {
        app_state.level.stand_in_portals();
        if app_state.player.tickPortal() == game::PortalTick::trigger {
            portal_sound(app_state, assets::sounds::portal::trigger);
        }
        tick_remote(app_state)?;
    } else {
        app_state.level.tick_count += 1;
        app_state.level.world_map.tick();
        match app_state.player.tickPortal() {
            game::PortalTick::none => {}
            game::PortalTick::trigger => portal_sound(app_state, assets::sounds::portal::trigger),
            game::PortalTick::travel => {
                portal_sound(app_state, assets::sounds::portal::travel);
                use_portal(app_state)?;
                return Ok(());
            }
        }
    }

    app_state.cloud_offset += 1;

    app_state.entities.tickParticles(
        app_state.gpa,
        &mut app_state.level.world_map,
    )?;
    app_state.entities.tickPickups();
    spawn_display_particles(app_state)?;
    spawn_rain_particles(app_state)?;
    ensure_chunks_around_player(app_state)?;

    if app_state.link.is_some() {
        return Ok(());
    }

    app_state.ticks_since_save += 1;
    if app_state.ticks_since_save >= autosave_interval_ticks {
        app_state.ticks_since_save = 0;
        app_state.level.world_map.saveDirtyMaps()?;
        save_level(app_state)?;
        app_state.level.world_map.beginSaveRound();
        let _ = app_state
            .level
            .world_map
            .saveQueuedChunks(save_chunks_per_pass)?;
    }
    Ok(())
}

const display_particle_samples: usize = 1000;
const display_particle_range: i32 = 16;

const rain_particle_reach: i32 = 10;
const rain_particle_samples: f32 = 100.0;
const rain_sound_near: f32 = 0.2;
const rain_sound_far: f32 = 0.1;

fn spawn_rain_particles(app_state: &mut AppState) -> Result<()> {
    if !app_state.dimension.hasSky() {
        return Ok(());
    }

    let mut strength = app_state.level.world_map.weather.rain_strength(1.0);
    if !app_state.settings.fancy_graphics {
        strength /= 2.0;
    }
    if strength <= 0.0 {
        return Ok(());
    }

    let feet = app_state.player.base.position;
    let px = math_util::floor_double(feet.x);
    let py = math_util::floor_double(feet.y);
    let pz = math_util::floor_double(feet.z);

    let mut heard: u32 = 0;
    let mut loudest = Vec3::new(0.0, 0.0, 0.0);

    let attempts: usize = (rain_particle_samples * strength * strength) as usize;
    for _ in 0..attempts {
        let world_map = &mut app_state.level.world_map;
        let a = world_map.rand.next_int_bound(rain_particle_reach);
        let b = world_map.rand.next_int_bound(rain_particle_reach);
        let x = px + a - b;
        let c = world_map.rand.next_int_bound(rain_particle_reach);
        let d = world_map.rand.next_int_bound(rain_particle_reach);
        let z = pz + c - d;
        let top = world_map.findTopSolidBlock(x, z);
        if top > py + rain_particle_reach || top < py - rain_particle_reach {
            continue;
        }
        if !world_map.biomeAt(x, z).can_spawn_lightning_bolt() {
            continue;
        }

        let under = world_map.getBlock(BlockPos::new(x, top - 1, z));
        if under == Block::AIR {
            continue;
        }

        let fx = world_map.rand.next_float();
        let fz = world_map.rand.next_float();
        let at = Vec3::new(x as f64 + fx as f64, top as f64 + 0.1, z as f64 + fz as f64);

        if under == Block::FLOWING_LAVA || under == Block::STATIONARY_LAVA {
            let smoke = game::Particle::spawnSmoke(
                at,
                Vec3::new(0.0, 0.0, 0.0),
                &mut app_state.level.world_map.rand,
            );
            app_state.entities.particles.push(smoke);
            continue;
        }

        heard += 1;
        if app_state.level.world_map.rand.next_int_bound(heard as i32) == 0 {
            loudest = at;
        }
        let rain = game::Particle::spawnRain(at, &mut app_state.level.world_map.rand);
        app_state.entities.particles.push(rain);
    }

    if heard == 0 {
        return Ok(());
    }
    if app_state.level.world_map.rand.next_int_bound(3) >= app_state.rain_sound_ticks as i32 {
        app_state.rain_sound_ticks += 1;
        return Ok(());
    }
    app_state.rain_sound_ticks = 0;

    let overhead = loudest.y > feet.y + 1.0
        && app_state.level.world_map.findTopSolidBlock(px, pz) > py;
    app_state.level.world_map.playSoundEffect(
        loudest,
        assets::sounds::ambient::weather::rain,
        if overhead { rain_sound_far } else { rain_sound_near },
        if overhead { 0.5 } else { 1.0 },
    );
    Ok(())
}

const fire_sound_chance: i32 = 24;
const portal_sound_chance: i32 = 100;
const water_sound_chance: i32 = 64;

fn spawn_display_particles(app_state: &mut AppState) -> Result<()> {
    let px = math_util::floor_double(app_state.player.base.position.x);
    let py = math_util::floor_double(app_state.player.base.position.y);
    let pz = math_util::floor_double(app_state.player.base.position.z);
    for _ in 0..display_particle_samples {
        let world_map = &mut app_state.level.world_map;
        let a = world_map.rand.next_int_bound(display_particle_range);
        let b = world_map.rand.next_int_bound(display_particle_range);
        let x = px + a - b;
        let c = world_map.rand.next_int_bound(display_particle_range);
        let d = world_map.rand.next_int_bound(display_particle_range);
        let y = py + c - d;
        let e = world_map.rand.next_int_bound(display_particle_range);
        let f = world_map.rand.next_int_bound(display_particle_range);
        let z = pz + e - f;
        match app_state.level.world_map.getBlock(BlockPos::new(x, y, z)) {
            Block::FLOWING_LAVA | Block::STATIONARY_LAVA => {
                if app_state
                    .level
                    .world_map
                    .getBlock(BlockPos::new(x, y + 1, z))
                    != Block::AIR
                {
                    continue;
                }
                if app_state.level.world_map.rand.next_int_bound(100) != 0 {
                    continue;
                }
                let fx = app_state.level.world_map.rand.next_float();
                let fz = app_state.level.world_map.rand.next_float();
                let position = Vec3::new(
                    x as f64 + fx as f64,
                    y as f64 + 1.0,
                    z as f64 + fz as f64,
                );
                let lava = game::Particle::spawnLava(
                    position,
                    &mut app_state.level.world_map.rand,
                );
                app_state.entities.particles.push(lava);
            }
            Block::PORTAL => {
                if app_state.level.world_map.rand.next_int_bound(portal_sound_chance) == 0 {
                    let pitch = app_state.level.world_map.rand.next_float() * 0.4 + 0.8;
                    app_state.level.world_map.playSoundEffect(
                        BlockPos::new(x, y, z).center(),
                        assets::sounds::portal::portal,
                        1.0,
                        pitch,
                    );
                }
                let spans_x = world::portal::spansX(&app_state.level.world_map, BlockPos::new(x, y, z));
                app_state.entities.spawnPortalParticles(
                    app_state.gpa,
                    BlockPos::new(x, y, z),
                    spans_x,
                    &mut app_state.level.world_map.rand,
                )?;
            }
            Block::FLOWING_WATER | Block::STATIONARY_WATER => {
                if app_state.level.world_map.rand.next_int_bound(water_sound_chance) != 0 {
                    continue;
                }
                let meta = app_state
                    .level
                    .world_map
                    .getBlockMetadata(BlockPos::new(x, y, z));
                if meta == 0 || meta >= 8 {
                    continue;
                }
                let volume = app_state.level.world_map.rand.next_float() * 0.25 + 12.0 / 16.0;
                let pitch = app_state.level.world_map.rand.next_float() * 1.0 + 0.5;
                app_state.level.world_map.playSoundEffect(
                    BlockPos::new(x, y, z).center(),
                    assets::sounds::liquid::water,
                    volume,
                    pitch,
                );
            }
            Block::FIRE => {
                if app_state.level.world_map.rand.next_int_bound(fire_sound_chance) == 0 {
                    let volume = 1.0 + app_state.level.world_map.rand.next_float();
                    let pitch = app_state.level.world_map.rand.next_float() * 0.7 + 0.3;
                    app_state.level.world_map.playSoundEffect(
                        BlockPos::new(x, y, z).center(),
                        assets::sounds::fire::fire,
                        volume,
                        pitch,
                    );
                }
                app_state.entities.spawnFireParticles(
                    app_state.gpa,
                    &mut app_state.level.world_map,
                    BlockPos::new(x, y, z),
                )?;
            }
            Block::TORCH => app_state.entities.spawnTorchParticles(
                app_state.gpa,
                BlockPos::new(x, y, z),
                app_state
                    .level
                    .world_map
                    .getBlockMetadata(BlockPos::new(x, y, z)),
                &mut app_state.level.world_map.rand,
            )?,
            Block::REDSTONE_WIRE => app_state.entities.spawnWireParticles(
                app_state.gpa,
                BlockPos::new(x, y, z),
                app_state
                    .level
                    .world_map
                    .getBlockMetadata(BlockPos::new(x, y, z)),
                &mut app_state.level.world_map.rand,
            )?,
            Block::TORCH_REDSTONE_ON => app_state.entities.spawnRedstoneTorchParticles(
                app_state.gpa,
                BlockPos::new(x, y, z),
                app_state
                    .level
                    .world_map
                    .getBlockMetadata(BlockPos::new(x, y, z)),
                &mut app_state.level.world_map.rand,
            )?,
            Block::REPEATER_ON => app_state.entities.spawnRepeaterParticles(
                app_state.gpa,
                BlockPos::new(x, y, z),
                app_state
                    .level
                    .world_map
                    .getBlockMetadata(BlockPos::new(x, y, z)),
                &mut app_state.level.world_map.rand,
            )?,
            Block::ORE_REDSTONE_GLOWING => app_state.entities.spawnRedstoneOreParticles(
                app_state.gpa,
                &mut app_state.level.world_map,
                BlockPos::new(x, y, z),
            )?,
            Block::BURNING_FURNACE => app_state.entities.spawnFurnaceParticles(
                app_state.gpa,
                BlockPos::new(x, y, z),
                app_state
                    .level
                    .world_map
                    .getBlockMetadata(BlockPos::new(x, y, z)),
                &mut app_state.level.world_map.rand,
            )?,
            _ => {}
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Drawable {
    w: gl::sizei,
    h: gl::sizei,
}

fn drawable_size(app_state: &AppState) -> Drawable {
    let s = match app_state.window.size_in_pixels() {
        Ok(s) => s,
        Err(_) => {
            return Drawable {
                w: screen_width,
                h: screen_height,
            }
        }
    };
    Drawable {
        w: (s.0 as i32).max(1) as gl::sizei,
        h: (s.1 as i32).max(1) as gl::sizei,
    }
}

fn refresh_rate(app_state: &AppState) -> Option<f32> {
    let display = match app_state.window.display_for_window() {
        Ok(display) => display,
        Err(_) => return None,
    };
    let mode = match display.current_mode() {
        Ok(mode) => mode,
        Err(_) => return None,
    };
    mode.refresh_rate
}

fn gui_size(app_state: &AppState) -> render::gui::Scaled {
    let px = drawable_size(app_state);
    render::gui::scaled_resolution(
        px.w as f32,
        px.h as f32,
        app_state.settings.gui_scale.limit(),
    )
}

fn ui_context(app_state: &AppState, res: render::gui::Scaled) -> render::Ui {
    // The real `Ui` holds the real shader; the app's `Shader` adapter is only
    // empty before `terrain_shader.init`, which every caller runs after.
    let shader = app_state
        .shader
        .real()
        .expect("ui_context needs an initialised GL shader");
    render::Ui {
        shader,
        textures: app_state.textures,
        font: app_state.font,
        mouse_x: app_state.mouse_x,
        mouse_y: app_state.mouse_y,
        res,
    }
}

fn draw_entity_mesh(mesh: &render::MeshBuilder) {
    if mesh.vertices.is_empty() {
        return;
    }
    let mut gpu = render::GpuMesh::upload_gl(mesh);
    gpu.draw_gl();
    gpu.deinit_gl();
}

const underwater_fog_color: render::sky::Color = [0.02, 0.02, 0.2];
const underwater_fog_density: f32 = 0.1;
const underwater_fov_degrees: f32 = 60.0;
const lava_fog_color: render::sky::Color = [0.6, 0.1, 0.0];
const lava_fog_density: f32 = 2.0;

fn camera_submerged(app_state: &AppState) -> bool {
    if app_state.freecam.active {
        let eye = app_state.freecam.position;
        return game::physics::isInsideWater(&app_state.level.world_map, eye.x, eye.y, eye.z);
    }
    app_state.player.isSubmerged(&app_state.level.world_map)
}

fn camera_in_lava(app_state: &AppState) -> bool {
    if app_state.freecam.active {
        let eye = app_state.freecam.position;
        return game::physics::isInsideMaterial(
            &app_state.level.world_map,
            game::physics::Material::lava,
            eye.x,
            eye.y,
            eye.z,
        );
    }
    app_state.player.isEyeInLava(&app_state.level.world_map)
}

fn camera_fog_density(app_state: &AppState) -> Option<f32> {
    if camera_submerged(app_state) {
        return Some(underwater_fog_density);
    }
    if camera_in_lava(app_state) {
        return Some(lava_fog_density);
    }
    None
}

fn fog_brightness(app_state: &AppState) -> f32 {
    let partial = app_state.timer.render_partial_ticks;
    app_state.prev_fog_brightness
        + (app_state.fog_brightness - app_state.prev_fog_brightness) * partial
}

fn step_fog_brightness(app_state: &mut AppState) {
    let position = app_state.player.base.position;
    let light = world::light::brightnessAt(
        &app_state.level.world_map,
        BlockPos::new(
            math_util::floor_double(position.x),
            math_util::floor_double(position.y),
            math_util::floor_double(position.z),
        ),
        0,
    );
    let target =
        render::sky::fog_brightness_target(light, app_state.settings.render_distance.backingInt() as u8);

    app_state.prev_fog_brightness = app_state.fog_brightness;
    app_state.fog_brightness += (target - app_state.fog_brightness) * render::sky::FOG_BRIGHTNESS_STEP;
}

fn compass_angle(app_state: &AppState) -> f64 {
    if app_state.screen != Screen::playing {
        return 0.0;
    }
    let to_spawn_x = app_state.level.spawn[0] as f64 - app_state.player.base.position.x;
    let to_spawn_z = app_state.level.spawn[2] as f64 - app_state.player.base.position.z;
    (app_state.player.yaw - 90.0) as f64 * std::f64::consts::PI / 180.0 - to_spawn_z.atan2(to_spawn_x)
}

fn clock_angle(app_state: &AppState) -> f64 {
    if app_state.screen != Screen::playing {
        return 0.0;
    }
    -(app_state.level.world_map.celestialAngle(1.0)) * std::f64::consts::PI * 2.0
}

fn horizon_color(app_state: &AppState) -> render::sky::Color {
    let near = if camera_submerged(app_state) {
        underwater_fog_color
    } else if camera_in_lava(app_state) {
        lava_fog_color
    } else if !app_state.dimension.hasSky() {
        app_state.dimension.fogColor()
    } else {
        let temperature: f32 = app_state.generator.temperatureAt(
            math_util::floor_double(app_state.player.base.position.x),
            math_util::floor_double(app_state.player.base.position.z),
        ) as f32;
        let render_distance = app_state.settings.render_distance.backingInt();
        let partial = app_state.timer.render_partial_ticks;
        let angle = app_state.level.world_map.celestialAngle(partial);
        render::sky::weathered_fog_color(
            render::sky::blended_fog_color(
                render::sky::sky_color(temperature, angle as f32),
                render::sky::fog_color(angle as f32),
                render_distance as u8,
            ),
            app_state.level.world_map.weather.rain_strength(partial),
            app_state.level.world_map.weather.thunder_strength(partial),
        )
    };

    render::anaglyph::color(
        app_state.settings.anaglyph,
        render::sky::dimmed(near, fog_brightness(app_state)),
    )
}

fn setup_fog(app_state: &AppState, horizon: render::sky::Color) {
    app_state
        .shader
        .setInt(render::Uniform::UFogEnabled, 1);
    app_state
        .shader
        .setVec3(render::Uniform::UFogColor, horizon);

    if let Some(density) = camera_fog_density(app_state) {
        app_state
            .shader
            .setInt(render::Uniform::UFogExponential, 1);
        app_state
            .shader
            .setFloat(render::Uniform::UFogDensity, density);
        return;
    }

    let far = render::sky::far_plane_distance(app_state.settings.render_distance.backingInt() as u8);
    app_state
        .shader
        .setInt(render::Uniform::UFogExponential, 0);
    app_state.shader.setFloat(
        render::Uniform::UFogStart,
        if app_state.dimension.hasSky() {
            far * 0.25
        } else {
            0.0
        },
    );
    app_state.shader.setFloat(render::Uniform::UFogEnd, far);
}

fn listener_position(app_state: &AppState) -> Vec3 {
    if app_state.freecam.active {
        return app_state.freecam.position;
    }
    app_state.player.base.position
}

fn update_listener(app_state: &mut AppState) {
    if app_state.sound.is_none() {
        return;
    }
    let partial = app_state.timer.render_partial_ticks;
    if app_state.freecam.active {
        let camera = app_state.freecam.renderPosition(partial);
        let camera_yaw = app_state.freecam.prev_yaw
            + (app_state.freecam.yaw - app_state.freecam.prev_yaw) * partial;
        if let Some(sound) = &mut app_state.sound {
            let _ = sound.setListener(Vec3::new(camera.x, camera.y, camera.z), camera_yaw);
        }
        return;
    }
    let position = app_state.player.base.renderPosition(partial);
    let yaw = app_state.player.prev_yaw + (app_state.player.yaw - app_state.player.prev_yaw) * partial;
    if let Some(sound) = &mut app_state.sound {
        let _ = sound.setListener(
            Vec3::new(position.x, position.y + game::Player::eye_height, position.z),
            yaw,
        );
    }
}

fn render_world(app_state: &mut AppState, horizon: render::sky::Color) -> Result<()> {
    let pass = app_state.anaglyph_pass;
    update_listener(app_state);
    if pass.is_none() || pass == Some(0) {
        let deadline = app_state
            .settings
            .framerate_limit
            .rebuildDeadlineNs(app_state.frame_started_ns);
        app_state.chunk_updates_this_second += app_state.chunks.flush_gl(
            app_state.gpa,
            &mut app_state.level.world_map,
            &app_state.colorizer,
            render::FlushOptions {
                smooth: app_state.settings.ambient_occlusion,
                fancy: app_state.settings.fancy_graphics,
                anaglyph: app_state.settings.anaglyph,
            },
            app_state.player.base.position.x,
            app_state.player.base.position.z,
            deadline,
        )?;
    }

    let px = drawable_size(app_state);
    let aspect: f32 = px.w as f32 / px.h as f32;
    let fov = if camera_submerged(app_state) {
        underwater_fov_degrees * std::f32::consts::PI / 180.0
    } else {
        fov_y_radians
    };
    let proj = render::anaglyph::projection(
        pass,
        Mat4::perspective(fov, aspect, near_plane, far_plane),
    );
    let partial = app_state.timer.render_partial_ticks;
    let eye_rotation = app_state.player.viewRotation();
    let camera = if app_state.freecam.active {
        app_state.freecam.rotationMatrix(partial)
    } else if app_state.player.sleeping {
        app_state.player.cameraRotation(&app_state.level.world_map)
    } else if app_state.third_person {
        let distance =
            app_state
                .player
                .thirdPersonDistance(&app_state.level.world_map, partial);
        Mat4::translation(0.0, 0.0, -distance as f32).mul(eye_rotation)
    } else {
        eye_rotation
    };
    let hurt = app_state.player.hurtMatrix(partial);
    let warp = portal_warp(app_state, partial);
    let view = render::anaglyph::view(
        pass,
        if app_state.freecam.active {
            camera
        } else if app_state.settings.view_bobbing {
            hurt.mul(app_state.player.bobMatrix(partial))
                .mul(warp)
                .mul(camera)
        } else {
            hurt.mul(warp).mul(camera)
        },
    );
    let view_proj = proj.mul(view);
    let camera_eye = if app_state.freecam.active {
        app_state.freecam.renderPosition(partial)
    } else if app_state.player.sleeping {
        app_state.player.sleepEyePosition(partial)
    } else {
        app_state.player.renderEyePosition(partial)
    };

    app_state.shader.use_();
    draw_sky(app_state, proj, partial, horizon)?;

    app_state
        .shader
        .setMat4(render::Uniform::UViewProj, view_proj.m);
    app_state
        .shader
        .setVec3(render::Uniform::UModelOffset, [0.0, 0.0, 0.0]);
    setup_fog(app_state, horizon);
    gl::ActiveTexture(gl::TEXTURE0);
    app_state.textures.terrain.bind_gl();
    app_state.shader.setInt(render::Uniform::UAtlas, 0);
    app_state.shader.setInt(render::Uniform::UAlphaTest, 1);
    app_state.shader.setInt(render::Uniform::UTextured, 1);
    app_state
        .shader
        .setVec4(render::Uniform::UTint, [1.0, 1.0, 1.0, 1.0]);
    let frustum = Frustum::from_view_projection(view_proj);
    gl::Enable(gl::CULL_FACE);
    app_state.chunks_drawn = app_state.chunks.drawSolid(
        app_state.frame,
        app_state.shader,
        frustum,
        render::Origin {
            x: camera_eye.x as f32,
            y: camera_eye.y as f32,
            z: camera_eye.z as f32,
        },
        app_state.settings.advanced_opengl && pass.is_none(),
        app_state.cloud_offset,
    )?;

    let mut atlas_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut shadow_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for item in &app_state.entities.items {
        render::entity_render::appendItem(
            &mut atlas_mesh,
            app_state.frame,
            &app_state.level.world_map,
            item,
            partial,
        )?;
        if app_state.settings.fancy_graphics {
            render::entity_render::appendItemShadow(
                &mut shadow_mesh,
                app_state.frame,
                &app_state.level.world_map,
                item,
                camera_eye,
                partial,
            )?;
        }
    }
    if app_state.settings.fancy_graphics {
        for mob in &app_state.entities.mobs {
            render::entity_render::appendEntityShadow(
                &mut shadow_mesh,
                app_state.frame,
                &app_state.level.world_map,
                &mob.animal().base,
                render::entity_render::mobShadowSize(mob.type_id),
                render::entity_render::shadow_opacity,
                camera_eye,
                partial,
            )?;
        }
    }
    for fx in &app_state.entities.pickups {
        let swallowed = fx.swallowed(&app_state.player, partial);
        // The pickup effect yields `rosebed-entity-fx`'s reduced item
        // snapshot; lift it back onto the manager's item entity.
        let item = game::ItemEntity {
            base: swallowed.base,
            stack: swallowed.stack,
            ..Default::default()
        };
        render::entity_render::appendItem(
            &mut atlas_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &item,
            partial,
        )?;
    }
    for block in &app_state.entities.falling_blocks {
        render::entity_render::appendFallingBlock(
            &mut atlas_mesh,
            app_state.frame,
            &app_state.level.world_map,
            block,
            partial,
        )?;
    }
    for lit in &app_state.entities.primed {
        render::entity_render::appendPrimedTnt(
            &mut atlas_mesh,
            app_state.frame,
            &app_state.level.world_map,
            lit,
            partial,
        )?;
    }
    for (pos, piston) in &app_state.level.world_map.pistons {
        render::entity_render::appendMovingPiston(
            &mut atlas_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &app_state.colorizer,
            pos,
            piston,
            partial,
        )?;
    }
    let basis = render::entity_render::CameraBasis::fromLook(
        app_state.player.yaw,
        app_state.player.pitch,
    );
    let mut particle_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut item_particle_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for particle in &app_state.entities.particles {
        let target = match particle.kind {
            game::ParticleKind::Digging => &mut atlas_mesh,
            game::ParticleKind::Slime => &mut item_particle_mesh,
            _ => &mut particle_mesh,
        };
        render::entity_render::appendParticle(
            target,
            app_state.frame,
            &app_state.level.world_map,
            particle,
            basis,
            partial,
        )?;
    }
    for hook in &app_state.entities.hooks {
        if hook.dead {
            continue;
        }
        render::entity_render::appendFishHook(
            &mut particle_mesh,
            app_state.frame,
            &app_state.level.world_map,
            hook,
            basis,
            partial,
        )?;
    }
    let mut item_billboard_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for fireball in &app_state.entities.fireballs {
        if fireball.dead {
            continue;
        }
        render::entity_render::appendFireball(
            &mut item_billboard_mesh,
            app_state.frame,
            fireball,
            basis,
            partial,
        )?;
        render::entity_render::appendEntityFire(
            &mut atlas_mesh,
            app_state.frame,
            &fireball.base,
            basis,
            partial,
        )?;
    }
    for projectile in &app_state.entities.thrown {
        if projectile.dead {
            continue;
        }
        render::entity_render::appendThrown(
            &mut item_billboard_mesh,
            app_state.frame,
            projectile,
            basis,
            partial,
        )?;
    }
    for mob in &app_state.entities.mobs {
        if mob.animal().fire <= 0 {
            continue;
        }
        render::entity_render::appendEntityFire(
            &mut atlas_mesh,
            app_state.frame,
            &mob.animal().base,
            basis,
            partial,
        )?;
    }
    draw_entity_mesh(&atlas_mesh);
    if !shadow_mesh.vertices.is_empty() {
        app_state.textures.shadow.bind_gl();
        gl::Enable(gl::BLEND);
        gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
        gl::DepthMask(gl::FALSE);
        draw_entity_mesh(&shadow_mesh);
        gl::DepthMask(gl::TRUE);
        gl::Disable(gl::BLEND);
        app_state.textures.terrain.bind_gl();
    }
    draw_primed_tnt_flash(app_state, camera_eye, partial)?;
    if !particle_mesh.vertices.is_empty() {
        app_state.textures.particles.bind_gl();
        draw_entity_mesh(&particle_mesh);
        app_state.textures.terrain.bind_gl();
    }
    if !item_particle_mesh.vertices.is_empty() {
        app_state.textures.items.bind_gl();
        draw_entity_mesh(&item_particle_mesh);
        app_state.textures.terrain.bind_gl();
    }
    if !item_billboard_mesh.vertices.is_empty() {
        app_state.textures.items.bind_gl();
        draw_entity_mesh(&item_billboard_mesh);
        app_state.textures.terrain.bind_gl();
    }

    let mut cart_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut cargo_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for cart in &app_state.entities.minecarts {
        if cart.dead {
            continue;
        }
        render::entity_render::appendMinecart(
            &mut cart_mesh,
            app_state.frame,
            &app_state.level.world_map,
            cart,
            partial,
        )?;
        render::entity_render::appendMinecartCargo(
            &mut cargo_mesh,
            app_state.frame,
            &app_state.level.world_map,
            cart,
            partial,
        )?;
    }

    let mut boat_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for boat in &app_state.entities.boats {
        if boat.dead {
            continue;
        }
        render::entity_render::appendBoat(
            &mut boat_mesh,
            app_state.frame,
            &app_state.level.world_map,
            boat,
            partial,
        )?;
    }

    let mut pig_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut pigs = app_state.entities.of(game::mob::pig);
    while let Some(pig) = pigs.next() {
        render::entity_render::appendPig(
            &mut pig_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &pig,
            partial,
        )?;
        // PORT-STUB: `saddled` lives on `rosebed-animals`' typed Pig body,
        // which this hub does not depend on yet; the saddle pass stays out.
    }
    let mut cow_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut cows = app_state.entities.of(game::mob::cow);
    while let Some(cow) = cows.next() {
        render::entity_render::appendCow(
            &mut cow_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &cow,
            partial,
        )?;
    }
    let mut chicken_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut chickens = app_state.entities.of(game::mob::chicken);
    while let Some(chicken) = chickens.next() {
        render::entity_render::appendChicken(
            &mut chicken_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &chicken,
            partial,
        )?;
    }
    let mut sheep_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut fleece_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut flock = app_state.entities.of(game::mob::sheep);
    while let Some(sheep) = flock.next() {
        render::entity_render::appendSheep(
            &mut sheep_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &sheep,
            partial,
        )?;
        // PORT-STUB: `sheared` lives on `rosebed-animals`' typed Sheep body,
        // so the fleece pass always runs.
        render::entity_render::appendSheepFur(
            &mut fleece_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &sheep,
            partial,
        )?;
    }
    let mut slime_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut slime_shell_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut slimes = app_state.entities.of(game::mob::slime);
    while let Some(slime) = slimes.next() {
        render::entity_render::appendSlime(
            &mut slime_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &slime,
            partial,
        )?;
        render::entity_render::appendSlimeShell(
            &mut slime_shell_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &slime,
            partial,
        )?;
    }
    let mut squid_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut shoal = app_state.entities.of(game::mob::squid);
    while let Some(squid) = shoal.next() {
        render::entity_render::appendSquid(
            &mut squid_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &squid,
            partial,
        )?;
    }
    let mut ghast_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut ghasts = app_state.entities.of(game::mob::ghast);
    while let Some(ghast) = ghasts.next() {
        // PORT-STUB: the charging face is typed Ghast state, not on `Animal`.
        render::entity_render::appendGhast(
            &mut ghast_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &ghast,
            partial,
        )?;
    }
    let mut wolf_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut pack = app_state.entities.of(game::mob::wolf);
    while let Some(wolf) = pack.next() {
        // PORT-STUB: tamed/angry coats are typed Wolf state, not on `Animal`.
        render::entity_render::appendWolf(
            &mut wolf_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &wolf,
            partial,
        )?;
    }
    let mut spider_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut spider_eyes_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut spiders = app_state.entities.of(game::mob::spider);
    while let Some(spider) = spiders.next() {
        render::entity_render::appendSpider(
            &mut spider_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &spider,
            partial,
        )?;
        render::entity_render::appendSpiderEyes(
            &mut spider_eyes_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &spider,
            partial,
        )?;
    }
    let mut skeleton_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut bow_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut skeletons = app_state.entities.of(game::mob::skeleton);
    while let Some(skeleton) = skeletons.next() {
        render::entity_render::appendSkeleton(
            &mut skeleton_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &skeleton,
            partial,
        )?;
        render::entity_render::appendSkeletonBow(
            &mut bow_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &skeleton,
            partial,
        )?;
    }
    let mut creeper_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut creepers = app_state.entities.of(game::mob::creeper);
    while let Some(creeper) = creepers.next() {
        render::entity_render::appendCreeper(
            &mut creeper_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &creeper,
            partial,
        )?;
    }
    let mut zombie_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut shamblers = app_state.entities.of(game::mob::zombie);
    while let Some(zombie) = shamblers.next() {
        render::entity_render::appendZombie(
            &mut zombie_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &zombie,
            partial,
        )?;
    }
    let mut giants = app_state.entities.of(game::mob::giant);
    while let Some(giant) = giants.next() {
        render::entity_render::appendGiant(
            &mut zombie_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &giant,
            partial,
        )?;
    }
    let mut pig_zombie_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut horde = app_state.entities
        .of(game::mob::pig_zombie);
    while let Some(pig_zombie) = horde.next() {
        render::entity_render::appendPigZombie(
            &mut pig_zombie_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &pig_zombie,
            partial,
        )?;
    }
    let mut painting_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for painting in &app_state.entities.paintings {
        render::entity_render::appendPainting(
            &mut painting_mesh,
            app_state.frame,
            &app_state.level.world_map,
            painting,
        )?;
    }
    if !painting_mesh.vertices.is_empty() {
        app_state.textures.art.bind_gl();
        draw_entity_mesh(&painting_mesh);
        app_state.textures.terrain.bind_gl();
    }

    let mut arrow_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for arrow in &app_state.entities.arrows {
        render::entity_render::appendArrow(
            &mut arrow_mesh,
            app_state.frame,
            &app_state.level.world_map,
            arrow,
            partial,
        )?;
    }
    if !arrow_mesh.vertices.is_empty() {
        app_state.textures.arrows.bind_gl();
        draw_entity_mesh(&arrow_mesh);
        app_state.textures.terrain.bind_gl();
    }

    let mut sign_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut sign_text_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for (pos, sign) in &app_state.level.world_map.signs {
        let id = app_state.level.world_map.getBlock(*pos);
        if !id.isSign() {
            continue;
        }
        let meta = app_state.level.world_map.getBlockMetadata(*pos);
        render::sign_render::append_board(
            &mut sign_mesh,
            &app_state.level.world_map,
            id,
            meta,
            *pos,
        );
        render::sign_render::appendText(
            &mut sign_text_mesh,
            app_state.frame,
            app_state.font,
            id,
            meta,
            *pos,
            sign,
            None,
        )?;
    }
    if !sign_mesh.vertices.is_empty() {
        app_state.textures.sign.bind_gl();
        draw_entity_mesh(&sign_mesh);
        app_state.textures.terrain.bind_gl();
    }
    if !sign_text_mesh.vertices.is_empty() {
        app_state.font.bind_gl();
        gl::Disable(gl::CULL_FACE);
        gl::DepthMask(gl::FALSE);
        draw_entity_mesh(&sign_text_mesh);
        gl::DepthMask(gl::TRUE);
        gl::Enable(gl::CULL_FACE);
        app_state.textures.terrain.bind_gl();
    }

    let mut icon_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for item in &app_state.entities.items {
        render::entity_render::appendItemIcon(
            &mut icon_mesh,
            app_state.frame,
            &app_state.level.world_map,
            item,
            app_state.player.yaw,
            partial,
        )?;
    }
    for fx in &app_state.entities.pickups {
        let swallowed = fx.swallowed(&app_state.player, partial);
        let item = game::ItemEntity {
            base: swallowed.base,
            stack: swallowed.stack,
            ..Default::default()
        };
        render::entity_render::appendItemIcon(
            &mut icon_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &item,
            app_state.player.yaw,
            partial,
        )?;
    }
    if !icon_mesh.vertices.is_empty() {
        app_state.textures.items.bind_gl();
        draw_entity_mesh(&icon_mesh);
        app_state.textures.terrain.bind_gl();
    }

    if !boat_mesh.vertices.is_empty() {
        app_state.textures.boat.bind_gl();
        draw_entity_mesh(&boat_mesh);
    }
    if !cargo_mesh.vertices.is_empty() {
        app_state.textures.terrain.bind_gl();
        draw_entity_mesh(&cargo_mesh);
    }
    if !cart_mesh.vertices.is_empty() {
        app_state.textures.cart.bind_gl();
        draw_entity_mesh(&cart_mesh);
        app_state.textures.terrain.bind_gl();
    }
    gl::Disable(gl::CULL_FACE);
    if !pig_mesh.vertices.is_empty() {
        app_state.textures.pig.bind_gl();
        draw_entity_mesh(&pig_mesh);
        app_state.textures.terrain.bind_gl();
    }

    if !sheep_mesh.vertices.is_empty() {
        app_state.textures.sheep.bind_gl();
        draw_entity_mesh(&sheep_mesh);
        app_state.textures.terrain.bind_gl();
    }

    if !fleece_mesh.vertices.is_empty() {
        app_state.textures.sheep_fur.bind_gl();
        draw_entity_mesh(&fleece_mesh);
        app_state.textures.terrain.bind_gl();
    }

    if !cow_mesh.vertices.is_empty() {
        app_state.textures.cow.bind_gl();
        draw_entity_mesh(&cow_mesh);
        app_state.textures.terrain.bind_gl();
    }

    if !chicken_mesh.vertices.is_empty() {
        app_state.textures.chicken.bind_gl();
        draw_entity_mesh(&chicken_mesh);
        app_state.textures.terrain.bind_gl();
    }

    if !wolf_mesh.vertices.is_empty() {
        app_state.textures.byName("wolf").bind_gl();
        draw_entity_mesh(&wolf_mesh);
        app_state.textures.terrain.bind_gl();
    }

    if !squid_mesh.vertices.is_empty() {
        app_state.textures.squid.bind_gl();
        draw_entity_mesh(&squid_mesh);
        app_state.textures.terrain.bind_gl();
    }

    if !ghast_mesh.vertices.is_empty() {
        app_state.textures.byName("ghast").bind_gl();
        draw_entity_mesh(&ghast_mesh);
        app_state.textures.terrain.bind_gl();
    }

    if !spider_mesh.vertices.is_empty() {
        app_state.textures.spider.bind_gl();
        draw_entity_mesh(&spider_mesh);
        app_state.textures.spider_eyes.bind_gl();
        gl::Enable(gl::BLEND);
        gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
        draw_entity_mesh(&spider_eyes_mesh);
        gl::Disable(gl::BLEND);
        app_state.textures.terrain.bind_gl();
    }

    if !skeleton_mesh.vertices.is_empty() {
        app_state.textures.skeleton.bind_gl();
        draw_entity_mesh(&skeleton_mesh);
        app_state.textures.terrain.bind_gl();
    }

    if !bow_mesh.vertices.is_empty() {
        app_state.textures.items.bind_gl();
        draw_entity_mesh(&bow_mesh);
        app_state.textures.terrain.bind_gl();
    }

    if !creeper_mesh.vertices.is_empty() {
        app_state.textures.creeper.bind_gl();
        draw_entity_mesh(&creeper_mesh);
        app_state.textures.terrain.bind_gl();
    }

    if !zombie_mesh.vertices.is_empty() {
        app_state.textures.zombie.bind_gl();
        draw_entity_mesh(&zombie_mesh);
        app_state.textures.terrain.bind_gl();
    }

    if !pig_zombie_mesh.vertices.is_empty() {
        app_state.textures.pig_zombie.bind_gl();
        draw_entity_mesh(&pig_zombie_mesh);
        app_state.textures.terrain.bind_gl();
    }

    if !slime_mesh.vertices.is_empty() {
        app_state.textures.slime.bind_gl();
        draw_entity_mesh(&slime_mesh);
        gl::Enable(gl::BLEND);
        gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
        draw_entity_mesh(&slime_shell_mesh);
        gl::Disable(gl::BLEND);
        app_state.textures.terrain.bind_gl();
    }

    draw_peers(app_state, camera_eye, partial)?;
    if app_state.third_person || app_state.player.sleeping || app_state.freecam.active {
        draw_player(app_state, camera_eye, partial)?;
    }
    gl::Enable(gl::CULL_FACE);
    draw_fish_lines(app_state, camera_eye, partial)?;

    draw_selection_outline(app_state, camera_eye)?;
    draw_breaking_crack(app_state, camera_eye)?;

    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    gl::Disable(gl::CULL_FACE);
    app_state.shader.setInt(render::Uniform::UAlphaTest, 0);
    app_state.chunks.drawTranslucent(
        app_state.frame,
        app_state.shader,
        frustum,
        render::Origin {
            x: camera_eye.x as f32,
            y: camera_eye.y as f32,
            z: camera_eye.z as f32,
        },
    )?;
    app_state.shader.setInt(render::Uniform::UAlphaTest, 1);
    gl::Disable(gl::BLEND);

    draw_lightning(app_state, view_proj, camera_eye)?;
    draw_weather(app_state, view_proj, camera_eye, partial)?;
    draw_clouds(app_state, proj, partial)?;
    if !app_state.third_person && !app_state.player.sleeping && !app_state.freecam.active {
        if !app_state.hide_gui {
            draw_held_item(app_state, proj, partial)?;
        }
        if app_state.player.fire > 0 {
            draw_fire_overlay(app_state, proj)?;
        }
    }
    Ok(())
}

fn draw_fire_overlay(app_state: &mut AppState, proj: Mat4) -> Result<()> {
    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    app_state.shader.setInt(render::Uniform::UFogEnabled, 0);
    app_state.shader.setInt(render::Uniform::UAlphaTest, 0);
    app_state.shader.setInt(render::Uniform::UTextured, 1);
    app_state
        .shader
        .setVec4(render::Uniform::UTint, [1.0, 1.0, 1.0, 1.0]);
    app_state
        .shader
        .setVec3(render::Uniform::UModelOffset, [0.0, 0.0, 0.0]);
    gl::ActiveTexture(gl::TEXTURE0);
    app_state.shader.setInt(render::Uniform::UAtlas, 0);
    app_state.textures.terrain.bind_gl();

    for quad in 0..render::held_item::FIRE_QUADS {
        let mut mesh: render::MeshBuilder = render::MeshBuilder::default();

        let tile: u8 =
            render::fire_tile + quad as u8 * rosebed_atlas::atlas::TILES_PER_ROW as u8;
        render::held_item::append_fire(&mut mesh, tile);
        let view = render::anaglyph::view(
            app_state.anaglyph_pass,
            render::held_item::fire_matrix(quad),
        );
        app_state
            .shader
            .setMat4(render::Uniform::UViewProj, proj.mul(view).m);

        let mut gpu = render::GpuMesh::upload_gl(&mesh);
        gpu.draw_gl();
        gpu.deinit_gl();
    }

    app_state.shader.setInt(render::Uniform::UAlphaTest, 1);
    gl::Disable(gl::BLEND);
    Ok(())
}

fn draw_peers(app_state: &mut AppState, origin: Vec3, partial: f32) -> Result<()> {
    if app_state.link.is_none() {
        return Ok(());
    }
    if app_state
        .link
        .as_ref()
        .map(|link| link.connection.peers.is_empty())
        .unwrap_or(true)
    {
        return Ok(());
    }

    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);
    let mut heads: render::MeshBuilder = render::MeshBuilder::at(origin);
    {
        let link = match app_state.link.as_mut() {
            Some(link) => link,
            None => return Ok(()),
        };
        for peer in link.connection.peers.iter_mut() {
            render::entity_render::appendPlayer(
                &mut mesh,
                app_state.frame,
                &app_state.level.world_map,
                &peer.player,
                false,
                partial,
            )?;
            if let Some(id) = worn_block(&peer.player) {
                render::entity_render::appendPlayerHeadBlock(
                    &mut heads,
                    app_state.frame,
                    &app_state.level.world_map,
                    &peer.player,
                    false,
                    partial,
                    id,
                )?;
            }
        }
    }

    app_state.textures.char.bind_gl();
    draw_entity_mesh(&mesh);
    app_state.textures.terrain.bind_gl();
    draw_entity_mesh(&heads);
    Ok(())
}

fn draw_player(app_state: &mut AppState, origin: Vec3, partial: f32) -> Result<()> {
    let holding_item = app_state.player.inventory.selectedStack().is_some();

    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);
    render::entity_render::appendPlayer(
        &mut mesh,
        app_state.frame,
        &app_state.level.world_map,
        &app_state.player,
        holding_item,
        partial,
    )?;
    app_state.textures.char.bind_gl();
    draw_entity_mesh(&mesh);

    for index in 0..game::armor_size {
        let worn = match app_state.player.inventory.armor[index] {
            Some(worn) => worn,
            None => continue,
        };
        let piece = match worn.id {
            world::StackId::Item(item) => match item.armor() {
                Some(piece) => piece,
                None => continue,
            },
            world::StackId::Block(_) => continue,
        };
        let layer = render::mob_model::biped_armor(match piece.slot {
            world::item::ArmorSlot::Helmet => render::mob_model::ArmorSlot::Helmet,
            world::item::ArmorSlot::Chestplate => render::mob_model::ArmorSlot::Chestplate,
            world::item::ArmorSlot::Leggings => render::mob_model::ArmorSlot::Leggings,
            world::item::ArmorSlot::Boots => render::mob_model::ArmorSlot::Boots,
        });

        let mut armor_mesh: render::MeshBuilder = render::MeshBuilder::at(origin);
        render::entity_render::appendPlayerArmor(
            &mut armor_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &app_state.player,
            holding_item,
            partial,
            layer,
        )?;
        app_state
            .textures
            .armor(piece.material, layer.second_texture)
            .bind_gl();
        draw_entity_mesh(&armor_mesh);
    }

    app_state.textures.terrain.bind_gl();

    if let Some(id) = worn_block(&app_state.player) {
        let mut head_mesh: render::MeshBuilder = render::MeshBuilder::at(origin);
        render::entity_render::appendPlayerHeadBlock(
            &mut head_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &app_state.player,
            holding_item,
            partial,
            id,
        )?;
        draw_entity_mesh(&head_mesh);
    }
    Ok(())
}

fn worn_block(player: &game::Player) -> Option<world::Block> {
    let worn = match player.inventory.armor[world::ArmorSlot::Helmet.backingInt() as usize] {
        Some(worn) => worn,
        None => return None,
    };
    match worn.id {
        world::StackId::Block(id) => {
            if id == Block::AIR {
                None
            } else {
                Some(id)
            }
        }
        world::StackId::Item(_) => None,
    }
}

fn draw_map_pass(mesh: &mut render::MeshBuilder, texture: &impl render::Bindable) {
    if mesh.vertices.is_empty() {
        return;
    }
    texture.bind_for_draw();
    let mut gpu = render::GpuMesh::upload_gl(mesh);
    gpu.draw_gl();
    gpu.deinit_gl();
}

fn hand_brightness(app_state: &AppState) -> f32 {
    let eye = app_state.player.base.position;
    world::light::brightnessAt(
        &app_state.level.world_map,
        BlockPos::new(
            math_util::floor_double(eye.x),
            math_util::floor_double(eye.y + game::Player::eye_height),
            math_util::floor_double(eye.z),
        ),
        0,
    )
}

fn hand_light_rotation(player: &game::Player, partial: f32) -> Mat4 {
    let degrees = std::f32::consts::PI / 180.0;
    let pitch = player.prev_pitch + (player.pitch - player.prev_pitch) * partial;
    let yaw = player.prev_yaw + (player.yaw - player.prev_yaw) * partial;
    Mat4::rotation_y(-yaw * degrees).mul(Mat4::rotation_x(-pitch * degrees))
}

fn draw_held_map(
    app_state: &mut AppState,
    proj: Mat4,
    partial: f32,
    stack: game::ItemStack,
) -> Result<()> {
    let brightness = hand_brightness(app_state);
    let data = app_state.level.world_map.mapData(stack.meta as i16)?.clone();

    let bob = if app_state.settings.view_bobbing {
        app_state.player.bobMatrix(partial)
    } else {
        Mat4::IDENTITY
    };
    let swing = app_state.player.swingProgress(partial);
    let equipped = app_state.equip.interpolated(partial);
    let pitch = app_state.player.prev_pitch
        + (app_state.player.pitch - app_state.player.prev_pitch) * partial;

    let placed = render::anaglyph::view(
        app_state.anaglyph_pass,
        app_state
            .player
            .hurtMatrix(partial)
            .mul(bob)
            .mul(render::map_render::base_matrix(swing, equipped, pitch)),
    );
    let base = proj.mul(placed);
    let lit = hand_light_rotation(&app_state.player, partial).mul(placed);

    gl::Clear(gl::DEPTH_BUFFER_BIT);
    app_state
        .shader
        .setVec3(render::Uniform::UModelOffset, [0.0, 0.0, 0.0]);
    app_state.shader.setInt(render::Uniform::UFogEnabled, 0);
    app_state.shader.setInt(render::Uniform::UAlphaTest, 1);
    app_state.shader.setInt(render::Uniform::UTextured, 1);
    app_state.shader.setVec4(
        render::Uniform::UTint,
        [brightness, brightness, brightness, 1.0],
    );
    gl::ActiveTexture(gl::TEXTURE0);
    app_state.shader.setInt(render::Uniform::UAtlas, 0);

    for side in render::map_render::ARM_SIDES {
        let mut arm: render::MeshBuilder = render::MeshBuilder::default();
        let arm_matrix = render::map_render::arm_matrix(side);
        render::held_item::append_arm(
            &mut arm,
            1.0,
            render::item_lighting::orient_of(lit.mul(arm_matrix)),
        );
        app_state
            .shader
            .setMat4(render::Uniform::UViewProj, base.mul(arm_matrix).m);
        draw_map_pass(&mut arm, &app_state.textures.char);
    }

    let board_matrix = render::map_render::board_matrix(swing);
    let board_shade = render::item_lighting::shade(render::item_lighting::normalized(
        render::item_lighting::turned(
            render::item_lighting::orient_of(lit.mul(board_matrix)),
            render::map_render::BOARD_NORMAL,
        ),
    ));
    let board_tint = (brightness * board_shade).min(1.0);
    app_state.shader.setVec4(
        render::Uniform::UTint,
        [board_tint, board_tint, board_tint, 1.0],
    );
    app_state
        .shader
        .setMat4(render::Uniform::UViewProj, base.mul(board_matrix).m);
    gl::Disable(gl::CULL_FACE);

    let mut background: render::MeshBuilder = render::MeshBuilder::default();
    render::map_render::append_background(&mut background);
    draw_map_pass(&mut background, &app_state.textures.map_background);

    app_state
        .map_surface
        .upload_gl(&data.colors, app_state.settings.anaglyph);
    let mut face: render::MeshBuilder = render::MeshBuilder::default();
    render::map_render::append_face(&mut face);
    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    app_state.shader.setInt(render::Uniform::UAlphaTest, 0);
    draw_map_pass(&mut face, &app_state.map_surface);
    app_state.shader.setInt(render::Uniform::UAlphaTest, 1);
    gl::Disable(gl::BLEND);

    let mut markers: render::MeshBuilder = render::MeshBuilder::default();
    render::map_render::append_markers(&mut markers, &data.markers);
    draw_map_pass(&mut markers, &app_state.textures.map_icons);

    let mut label: render::MeshBuilder = render::MeshBuilder::default();
    let mut name = [0u8; 16];
    render::map_render::appendLabel(
        &mut label,
        app_state.frame,
        app_state.font,
        render::map_render::labelText(&mut name, data.id),
    )?;
    draw_map_pass(&mut label, &app_state.font);

    app_state.textures.terrain.bind_gl();
    Ok(())
}

fn draw_held_item(app_state: &mut AppState, proj: Mat4, partial: f32) -> Result<()> {
    let brightness = hand_brightness(app_state);

    let mut mesh: render::MeshBuilder = render::MeshBuilder::default();

    let bob = if app_state.settings.view_bobbing {
        app_state.player.bobMatrix(partial)
    } else {
        Mat4::IDENTITY
    };
    let swing = app_state.player.swingProgress(partial);
    let equipped = app_state.equip.interpolated(partial);
    if let Some(shown) = app_state.equip.shown {
        if shown.id.eql(world::StackId::Item(world::Item::MAP)) {
            return draw_held_map(app_state, proj, partial, shown);
        }
    }
    let shape = render::held_item::held_shape(app_state.equip.shown);

    let placed = render::anaglyph::view(
        app_state.anaglyph_pass,
        app_state.player.hurtMatrix(partial).mul(bob),
    );
    let lamps = hand_light_rotation(&app_state.player, partial).mul(placed);
    let mut transform = proj.mul(placed);
    match shape {
        Some(held) => {
            let mut held_matrix = render::held_item::hand_matrix(swing, equipped);
            if render::held_item::turns_around_in_hand(app_state.equip.shown) {
                held_matrix = held_matrix.mul(Mat4::rotation_y(std::f32::consts::PI));
            }
            transform = transform.mul(held_matrix);
            let material = render::item_lighting::material(brightness, [1.0, 1.0, 1.0]);
            match held {
                render::held_item::Held::Cube(id) => {
                    render::held_item::append_block(
                        &mut mesh,
                        id,
                        render::item_lighting::Lit {
                            orient: render::item_lighting::orient_of(lamps.mul(held_matrix)),
                            material,
                        },
                    );
                }
                render::held_item::Held::Sprite { tile, .. } => {
                    let sprite_matrix = render::held_item::sprite_matrix();
                    render::held_item::append_sprite(
                        &mut mesh,
                        tile,
                        render::item_lighting::Lit {
                            orient: render::item_lighting::orient_of(
                                lamps.mul(held_matrix).mul(sprite_matrix),
                            ),
                            material,
                        },
                    );
                    transform = transform.mul(sprite_matrix);
                }
            }
        }
        None => {
            let arm_matrix = render::held_item::arm_matrix(swing, equipped);
            transform = transform.mul(arm_matrix);
            render::held_item::append_arm(
                &mut mesh,
                brightness,
                render::item_lighting::orient_of(lamps.mul(arm_matrix)),
            );
        }
    }

    gl::Clear(gl::DEPTH_BUFFER_BIT);
    app_state
        .shader
        .setMat4(render::Uniform::UViewProj, transform.m);
    app_state
        .shader
        .setVec3(render::Uniform::UModelOffset, [0.0, 0.0, 0.0]);
    app_state.shader.setInt(render::Uniform::UFogEnabled, 0);
    app_state.shader.setInt(render::Uniform::UAlphaTest, 1);
    app_state.shader.setInt(render::Uniform::UTextured, 1);
    app_state
        .shader
        .setVec4(render::Uniform::UTint, [1.0, 1.0, 1.0, 1.0]);
    gl::ActiveTexture(gl::TEXTURE0);
    app_state.shader.setInt(render::Uniform::UAtlas, 0);
    match shape {
        Some(held) => match held {
            render::held_item::Held::Cube(_) => app_state.textures.terrain.bind_gl(),
            render::held_item::Held::Sprite { atlas, .. } => match atlas {
                render::held_item::Atlas::Terrain => app_state.textures.terrain.bind_gl(),
                render::held_item::Atlas::Items => app_state.textures.items.bind_gl(),
            },
        },
        None => app_state.textures.char.bind_gl(),
    }

    let mut gpu = render::GpuMesh::upload_gl(&mesh);
    gpu.draw_gl();
    gpu.deinit_gl();
    app_state.textures.terrain.bind_gl();
    Ok(())
}

fn draw_primed_tnt_flash(app_state: &mut AppState, origin: Vec3, partial: f32) -> Result<()> {
    if app_state.entities.primed.is_empty() {
        return Ok(());
    }

    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);
    for lit in &app_state.entities.primed {
        render::entity_render::appendPrimedTntFlash(&mut mesh, app_state.frame, lit, partial)?;
    }
    if mesh.vertices.is_empty() {
        return Ok(());
    }

    app_state.shader.setInt(render::Uniform::UTextured, 0);
    app_state.shader.setInt(render::Uniform::UAlphaTest, 0);
    app_state
        .shader
        .setVec4(render::Uniform::UTint, [1.0, 1.0, 1.0, 1.0]);
    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::DST_ALPHA);

    draw_entity_mesh(&mesh);

    gl::Disable(gl::BLEND);
    app_state.shader.setInt(render::Uniform::UTextured, 1);
    app_state.shader.setInt(render::Uniform::UAlphaTest, 1);
    Ok(())
}

fn draw_lightning(app_state: &mut AppState, view_proj: Mat4, origin: Vec3) -> Result<()> {
    if app_state.entities.bolts.is_empty() {
        return Ok(());
    }

    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);

    for bolt in &app_state.entities.bolts {
        if !bolt.is_visible() {
            continue;
        }
        render::lightning::append(&mut mesh, bolt.base.position, 0);
    }
    if mesh.vertices.is_empty() {
        return Ok(());
    }

    app_state
        .shader
        .setMat4(render::Uniform::UViewProj, view_proj.m);
    app_state.shader.setInt(render::Uniform::UTextured, 0);
    app_state.shader.setInt(render::Uniform::UAlphaTest, 0);
    app_state
        .shader
        .setVec4(render::Uniform::UTint, [1.0, 1.0, 1.0, 1.0]);
    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE);
    gl::Disable(gl::CULL_FACE);
    gl::DepthMask(gl::FALSE);

    let mut gpu = render::GpuMesh::upload_gl(&mesh);
    gpu.draw_gl();
    gpu.deinit_gl();

    gl::DepthMask(gl::TRUE);
    gl::Disable(gl::BLEND);
    app_state.shader.setInt(render::Uniform::UTextured, 1);
    app_state.shader.setInt(render::Uniform::UAlphaTest, 1);
    app_state.textures.terrain.bind_gl();
    Ok(())
}

fn draw_weather(
    app_state: &mut AppState,
    view_proj: Mat4,
    origin: Vec3,
    partial: f32,
) -> Result<()> {
    if !app_state.dimension.hasSky() {
        return Ok(());
    }

    let strength = app_state.level.world_map.weather.rain_strength(partial);
    if strength <= 0.0 {
        return Ok(());
    }

    let eye = app_state.player.base.renderPosition(partial);
    let view: render::weather::View<'_> = render::weather::View {
        world_map: &app_state.level.world_map,
        eye: Vec3::new(eye.x, eye.y + game::Player::eye_height, eye.z),
        tick_count: app_state.level.tick_count as i64,
        partial_ticks: partial,
        strength,
        fancy: app_state.settings.fancy_graphics,
    };

    app_state
        .shader
        .setMat4(render::Uniform::UViewProj, view_proj.m);
    app_state.shader.setInt(render::Uniform::UAlphaTest, 1);
    app_state
        .shader
        .setFloat(render::Uniform::UAlphaCutoff, render::weather::ALPHA_CUTOFF);
    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    gl::Disable(gl::CULL_FACE);

    draw_weather_layer(
        app_state,
        view,
        origin,
        &app_state.textures.snow,
        render::weather::append_snow,
    )?;
    draw_weather_layer(
        app_state,
        view,
        origin,
        &app_state.textures.rain,
        render::weather::append_rain,
    )?;

    gl::Disable(gl::BLEND);
    app_state
        .shader
        .setFloat(render::Uniform::UAlphaCutoff, render::Shader::default_alpha_cutoff);
    app_state.textures.terrain.bind_gl();
    Ok(())
}

fn draw_weather_layer(
    app_state: &AppState,
    view: render::weather::View<'_>,
    origin: Vec3,
    atlas: &render::Atlas,
    append: fn(&mut render::MeshBuilder, render::weather::View<'_>),
) -> Result<()> {
    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);

    append(&mut mesh, view);
    if mesh.vertices.is_empty() {
        return Ok(());
    }

    atlas.bind_gl();
    let mut gpu = render::GpuMesh::upload_gl(&mesh);
    gpu.draw_gl();
    gpu.deinit_gl();
    Ok(())
}

fn draw_clouds(app_state: &mut AppState, proj: Mat4, partial: f32) -> Result<()> {
    if !app_state.dimension.hasSky() {
        return Ok(());
    }

    let angle = app_state.level.world_map.celestialAngle(partial);
    let player_eye = app_state.player.base.renderPosition(partial);
    let eye = if app_state.freecam.active {
        app_state.freecam.renderPosition(partial)
    } else {
        Vec3::new(
            player_eye.x,
            player_eye.y + game::Player::eye_height,
            player_eye.z,
        )
    };
    let hurt = app_state.player.hurtMatrix(partial);
    let warp = portal_warp(app_state, partial);
    let rotation = render::anaglyph::view(
        app_state.anaglyph_pass,
        if app_state.freecam.active {
            app_state.freecam.rotationMatrix(partial)
        } else if app_state.settings.view_bobbing {
            hurt.mul(app_state.player.bobMatrix(partial))
                .mul(warp)
                .mul(app_state.player.cameraRotation(&app_state.level.world_map))
        } else {
            hurt.mul(warp)
                .mul(app_state.player.cameraRotation(&app_state.level.world_map))
        },
    );

    let ticks: f64 = app_state.cloud_offset as f64;
    if let Some(shader) = app_state.shader.real() {
        let frame = render::Clouds {
            shader,
            textures: &app_state.textures,
            view_proj: proj.mul(rotation),
            eye,
            scroll: (ticks + partial as f64) * render::sky::CLOUD_SCROLL_PER_TICK,
            color: render::sky::cloud_color(angle as f32),
        };
        gl::with(|gl| {
            render::draw_clouds(
                gl,
                &frame,
                app_state.settings.fancy_graphics,
                app_state.anaglyph_pass,
            )
        });
    }
    Ok(())
}

fn portal_warp(app_state: &AppState, partial: f32) -> Mat4 {
    app_state
        .player
        .portalMatrix(partial, app_state.level.tick_count)
}

fn weathered_sky(
    app_state: &AppState,
    color: render::sky::Color,
    partial: f32,
) -> render::sky::Color {
    let flash = app_state.level.world_map.weather.flash as f32 - partial;
    render::sky::weathered_sky_color(
        color,
        app_state.level.world_map.weather.rain_strength(partial),
        app_state.level.world_map.weather.thunder_strength(partial),
        flash,
    )
}

fn draw_sky(
    app_state: &mut AppState,
    proj: Mat4,
    partial: f32,
    horizon: render::sky::Color,
) -> Result<()> {
    if !app_state.dimension.hasSky() {
        return Ok(());
    }

    let render_distance = app_state.settings.render_distance.backingInt();
    if !render::SkyRenderer::visibleAt(render_distance) {
        return Ok(());
    }

    let angle = app_state.level.world_map.celestialAngle(partial);
    let temperature: f32 = app_state.generator.temperatureAt(
        math_util::floor_double(app_state.player.base.position.x),
        math_util::floor_double(app_state.player.base.position.z),
    ) as f32;
    let hurt = app_state.player.hurtMatrix(partial);
    let warp = portal_warp(app_state, partial);
    let rotation = render::anaglyph::view(
        app_state.anaglyph_pass,
        if app_state.freecam.active {
            app_state.freecam.rotationMatrix(partial)
        } else if app_state.settings.view_bobbing {
            hurt.mul(app_state.player.bobMatrix(partial))
                .mul(warp)
                .mul(app_state.player.cameraRotation(&app_state.level.world_map))
        } else {
            hurt.mul(warp)
                .mul(app_state.player.cameraRotation(&app_state.level.world_map))
        },
    );

    let sky_color =
        weathered_sky(app_state, render::sky::sky_color(temperature, angle as f32), partial);
    if let Some(shader) = app_state.shader.real() {
        let frame = render::Frame {
            shader,
            textures: &app_state.textures,
            projection: proj,
            view_rotation: rotation,
            celestial_angle: angle as f32,
            sky_color,
            fog_color: horizon,
            far_plane_distance: render::sky::far_plane_distance(render_distance as u8),
            fog_density: camera_fog_density(app_state),
            pass: app_state.anaglyph_pass,
        };
        gl::with(|gl| app_state.sky.draw(gl, &frame));
    }
    Ok(())
}

fn draw_breaking_crack(app_state: &mut AppState, origin: Vec3) -> Result<()> {
    let digging = match app_state.digging {
        Some(digging) => digging,
        None => return Ok(()),
    };
    if digging.progress <= 0.0 {
        return Ok(());
    }

    let id = app_state.level.world_map.getBlock(digging.pos);
    if id == Block::AIR {
        return Ok(());
    }

    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);
    render::selection::append_crack(
        &mut mesh,
        &app_state.level.world_map,
        app_state.colorizer.clone(),
        id,
        app_state.level.world_map.getBlockMetadata(digging.pos),
        digging.pos,
        digging.progress,
    );

    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::DST_COLOR, gl::SRC_COLOR);
    gl::PolygonOffset(-3.0, -3.0);
    gl::Enable(gl::POLYGON_OFFSET_FILL);

    let mut gpu = render::GpuMesh::upload_gl(&mesh);
    gpu.draw_gl();
    gpu.deinit_gl();

    gl::Disable(gl::POLYGON_OFFSET_FILL);
    gl::PolygonOffset(0.0, 0.0);
    gl::Disable(gl::BLEND);
    Ok(())
}

fn draw_fish_lines(app_state: &mut AppState, origin: Vec3, partial: f32) -> Result<()> {
    if app_state.entities.hooks.is_empty() {
        return Ok(());
    }

    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);

    let player = &app_state.player;
    let angler: game::Angler = game::Angler {
        eye: player.renderEyePosition(partial),
        yaw: player.prev_yaw + (player.yaw - player.prev_yaw) * partial,
        pitch: player.prev_pitch + (player.pitch - player.prev_pitch) * partial,
        body_yaw: player.prev_render_yaw
            + (player.render_yaw - player.prev_render_yaw) * partial,
        swing: player.swingProgress(partial),
        third_person: app_state.third_person,
    };

    for hook in &app_state.entities.hooks {
        if hook.dead || hook.angler != player.base.id {
            continue;
        }
        render::entity_render::appendFishLine(&mut mesh, app_state.frame, hook, angler, partial)?;
    }
    if mesh.vertices.is_empty() {
        return Ok(());
    }

    gl::LineWidth(2.0);
    app_state.shader.setInt(render::Uniform::UTextured, 0);
    app_state.shader.setInt(render::Uniform::UAlphaTest, 0);

    let mut gpu = render::GpuMesh::upload_lines_gl(&mesh);
    gpu.draw_gl();
    gpu.deinit_gl();

    app_state.shader.setInt(render::Uniform::UAlphaTest, 1);
    app_state.shader.setInt(render::Uniform::UTextured, 1);
    gl::LineWidth(1.0);
    Ok(())
}

fn draw_selection_outline(app_state: &mut AppState, origin: Vec3) -> Result<()> {
    let hit = match picked_block(app_state) {
        Some(hit) => hit,
        None => return Ok(()),
    };

    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);
    let id = app_state.level.world_map.getBlock(hit.pos);
    render::selection::append_outline(
        &mut mesh,
        id,
        app_state.level.world_map.getBlockMetadata(hit.pos),
        hit.pos,
    );

    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    gl::DepthMask(gl::FALSE);
    gl::LineWidth(2.0);
    app_state.shader.setInt(render::Uniform::UTextured, 0);
    app_state.shader.setInt(render::Uniform::UAlphaTest, 0);

    let mut gpu = render::GpuMesh::upload_lines_gl(&mesh);
    gpu.draw_gl();
    gpu.deinit_gl();

    app_state.shader.setInt(render::Uniform::UAlphaTest, 1);
    app_state.shader.setInt(render::Uniform::UTextured, 1);
    gl::LineWidth(1.0);
    gl::DepthMask(gl::TRUE);
    gl::Disable(gl::BLEND);
    Ok(())
}

pub fn iterate(app_state: &mut AppState) -> Result<sdl3::AppResult> {
    app_state.frame.reset();
    let px = drawable_size(app_state);
    gl::Viewport(0, 0, px.w, px.h);
    let gui = gui_size(app_state);

    app_state.fps_capper.set_mode(match app_state
        .settings
        .framerate_limit
        .fpsCap(refresh_rate(app_state))
    {
        Some(cap) => sdl3::extras::Mode::Limited(cap),
        None => sdl3::extras::Mode::Unlimited,
    });
    let dt = app_state.fps_capper.delay();
    let _ = dt;

    if pad_frame(app_state)? == sdl3::AppResult::Success {
        return Ok(sdl3::AppResult::Success);
    }
    if TOUCH_UI {
        slot_press_frame(app_state)?;
    }

    app_state.frame_started_ns = sdl3::timer::get_nanoseconds_since_init();
    app_state.chunk_stream_deadline_ns = app_state
        .frame_started_ns
        .wrapping_add(chunk_stream_budget_ns);
    app_state.chunk_streamed_this_frame = false;

    if sdl3::timer::get_milliseconds_since_init() < app_state.mojang_until_ms {
        gl::with(|gl| render::screen::mojang::draw(gl, ui_context(app_state, gui)));
        sdl3::video::gl::swap_window(&mut app_state.window)?;
        return Ok(sdl3::AppResult::Run);
    }

    app_state.frames_this_second += 1;
    let now_ms = sdl3::timer::get_milliseconds_since_init();
    if now_ms.wrapping_sub(app_state.debug_latched_ms) >= 1000 {
        app_state.debug_fps = app_state.frames_this_second;
        app_state.debug_chunk_updates = app_state.chunk_updates_this_second;
        app_state.frames_this_second = 0;
        app_state.chunk_updates_this_second = 0;
        app_state.debug_latched_ms = now_ms;
    }

    let world_ticking = app_state.screen == Screen::playing && !app_state.paused;
    if world_ticking {
        app_state
            .timer
            .advance(sdl3::timer::get_nanoseconds_since_init());
    } else {
        app_state
            .timer
            .advance_holding_partial(sdl3::timer::get_nanoseconds_since_init());
    }

    let ticks_started_ns = sdl3::timer::get_nanoseconds_since_init();
    for _ in 0..app_state.timer.elapsed_ticks {
        sync_stats(app_state);
    }
    if world_ticking {
        for _ in 0..app_state.timer.elapsed_ticks {
            tick(app_state)?;
        }
    } else if app_state.screen == Screen::create_world {
        for _ in 0..app_state.timer.elapsed_ticks {
            app_state.create_state.tick();
        }
    } else if app_state.screen == Screen::multiplayer {
        for _ in 0..app_state.timer.elapsed_ticks {
            app_state.multiplayer_state.tick();
        }
    } else if app_state.screen == Screen::playing && app_state.paused {
        let elapsed = app_state.timer.elapsed_ticks.max(0) as u32;
        app_state.pause_ticks = app_state.pause_ticks.saturating_add(elapsed);
        if app_state.achievements_open {
            for _ in 0..app_state.timer.elapsed_ticks {
                app_state.achievements_view.tick();
            }
        }
        step_pause_save(app_state)?;
    }

    if !app_state.paused && app_state.timer.elapsed_ticks > 0 {
        let spins_freely =
            app_state.screen == Screen::playing && !app_state.dimension.hasSky();
        for _ in 0..app_state.timer.elapsed_ticks {
            let compass = compass_angle(app_state);
            let clock = clock_angle(app_state);
            app_state.texture_fx.tick(compass, clock, spins_freely);
        }
        app_state.texture_fx.upload_gl(
            app_state.textures.terrain,
            app_state.textures.items,
            app_state.settings.anaglyph,
        );
    }
    let tick_ns = sdl3::timer::get_nanoseconds_since_init().wrapping_sub(ticks_started_ns);

    if app_state.screen == Screen::loading {
        step_loading(app_state)?;
    }

    let horizon = horizon_color(app_state);
    gl::Enable(gl::DEPTH_TEST);
    gl::ClearColor(horizon[0], horizon[1], horizon[2], 1.0);

    if app_state.third_person
        && app_state
            .player
            .isInsideOpaqueBlock(&app_state.level.world_map)
    {
        app_state.third_person = false;
    }

    if app_state.settings.anaglyph && app_state.screen == Screen::playing {
        for eye in 0..2 {
            app_state.anaglyph_pass = Some(eye as u8);
            gl::with(|gl| render::anaglyph::begin_pass(gl, app_state.anaglyph_pass));
            gl::Clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
            render_world(app_state, horizon)?;
        }
        app_state.anaglyph_pass = None;
        gl::with(render::anaglyph::end_passes);
    } else {
        gl::with(|gl| render::anaglyph::begin_pass(gl, None));
        gl::Clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
        if app_state.screen == Screen::playing {
            render_world(app_state, horizon)?;
        }
    }

    let ui = ui_context(app_state, gui);
    let backdrop: render::screen::options::Backdrop = if app_state.options_parent
        == OptionsParent::pause
    {
        render::gui::Backdrop::Veil
    } else {
        render::gui::Backdrop::Dirt
    };

    if app_state.screen == Screen::playing {
        if camera_submerged(app_state) && !app_state.player.sleeping {
            let sample = app_state.player.base.lightSamplePosition();
            let brightness = world::light::brightnessAt(
                &app_state.level.world_map,
                BlockPos::new(sample[0], sample[1], sample[2]),
                0,
            );
            render::underwater::draw(
                app_state.frame,
                app_state.shader,
                app_state.textures.water,
                app_state.player.yaw,
                app_state.player.pitch,
                brightness,
            )?;
        }
        let blurred = match worn_block(&app_state.player) {
            Some(id) => id == Block::PUMPKIN,
            None => false,
        };
        if blurred && !app_state.third_person && !app_state.freecam.active {
            render::pumpkin_blur::draw(
                app_state.frame,
                app_state.shader,
                app_state.textures.pumpkin_blur,
            )?;
        }
        let in_portal = app_state
            .player
            .portalOverlay(app_state.timer.render_partial_ticks);
        if in_portal > 0.0 {
            render::portal_overlay::draw(
                app_state.frame,
                app_state.shader,
                app_state.textures.terrain,
                in_portal,
            )?;
        }
        if !app_state.hide_gui || !world_focused(app_state) {
            render::hud::draw(
                ui,
                &app_state.player.inventory,
                &app_state.player,
                camera_submerged(app_state),
                app_state.level.tick_count as i64,
            )?;
            if TOUCH_UI && world_focused(app_state) && !app_state.pad.active {
                if let Some(atlas) = app_state.touch_atlas {
                    let held = touch_held(app_state);
                    render::touch::draw(
                        ui,
                        render::touch::DrawOptions {
                            scheme: app_state.settings.touch_scheme,
                            buttons: app_state.settings.touch_buttons,
                            origin: app_state.touch_origin,
                            move_: app_state.touch_move,
                            held,
                        },
                        atlas,
                    )?;
                }
            }
            if app_state.show_debug {
                render::debug_overlay::draw(ui, debug_stats(app_state))?;
            }
            render::chat::draw(ui, &mut app_state.chat)?;
        }
    }

    if app_state.controls_open {
        render::screen::controls::draw(ui, &app_state.settings, backdrop, app_state.rebinding)?;
    } else if app_state.video_open {
        render::screen::video_settings::draw(ui, &app_state.settings, backdrop)?;
    } else if app_state.options_open {
        render::screen::options::draw(ui, &app_state.settings, backdrop)?;
    } else if app_state.stats_open {
        {
            let tab = app_state.stats_view.tab;
            let current = app_state.stats_view.scrollOf();
            let clamped = render::screen::stats::clampScroll(gui, &app_state.stats_view, current);
            app_state.stats_view.scroll.set(tab, clamped);
        }
        render::screen::stats::draw(ui, &app_state.stats_view, &app_state.stats)?;
    } else if app_state.achievements_open {
        app_state.achievements_view.drag(
            app_state.mouse_x,
            app_state.mouse_y,
            gui,
            app_state.achievements_grabbing,
        );
        let key = inventory_key_name(app_state);
        render::screen::achievements::draw(
            ui,
            &app_state.achievements_view,
            &app_state.stats,
            1.0,
            sdl3::timer::get_milliseconds_since_init() as f32,
            key,
        )?;
    } else if app_state.screen == Screen::title {
        render::screen::title::draw(
            ui,
            app_state.splash,
            sdl3::timer::get_milliseconds_since_init(),
            app_state.github_icon,
        )?;
    } else if app_state.screen == Screen::select_world {
        app_state.list_scroll = render::screen::select_world::clamp_scroll(
            gui,
            app_state.summaries.len(),
            app_state.list_scroll,
        );
        gl::with(|gl| {
            render::screen::select_world::draw(
                gl,
                ui,
                &app_state.summaries,
                app_state.selected_world,
                app_state.list_scroll,
            )
        });
    } else if app_state.screen == Screen::create_world {
        gl::with(|gl| {
            render::screen::create_world::draw(gl, ui, &app_state.create_state)
        });
    } else if app_state.screen == Screen::multiplayer {
        gl::with(|gl| {
            render::screen::multiplayer::draw(gl, ui, &app_state.multiplayer_state)
        });
    } else if app_state.screen == Screen::texture_packs {
        app_state.pack_scroll = render::screen::texture_packs::clampScroll(
            gui,
            app_state.packs.len(),
            app_state.pack_scroll,
        );
        let selected =
            render::texture_pack::index_of(&app_state.packs, app_state.settings.skin.text());
        render::screen::texture_packs::draw(
            ui,
            &app_state.packs,
            &app_state.pack_thumbnails,
            selected,
            app_state.pack_scroll,
        )?;
    } else if app_state.screen == Screen::confirm_delete {
        let name = match app_state.selected_world {
            Some(index) => String::from_utf8_lossy(&app_state.summaries[index].name).into_owned(),
            None => String::new(),
        };
        let line = format!("'{name}' will be lost forever! (A long time!)");
        gl::with(|gl| {
            render::screen::confirm::draw(
                gl,
                ui,
                b"Are you sure you want to delete this world?",
                line.as_bytes(),
                b"Delete",
            )
        });
    } else if app_state.screen == Screen::loading {
        let total = app_state.loading.total;
        let progress: i32 = if total == 0 {
            0
        } else {
            (app_state.loading.done * 100 / total) as i32
        };
        gl::with(|gl| {
            render::screen::loading::draw(
                gl,
                ui,
                app_state.loading.title.as_bytes(),
                b"Building terrain",
                Some(progress),
            )
        });
    } else if app_state.dead {
        gl::with(|gl| render::screen::death::draw(gl, ui));
    } else if app_state.paused {
        render::menu::draw(
            ui,
            app_state.pause_saving,
            app_state.pause_ticks,
            app_state.timer.render_partial_ticks,
        )?;
    } else if let Some(furnace) = opened_furnace(app_state) {
        render::screen::furnace::draw(
            ui,
            &app_state.player.inventory,
            &furnace,
            app_state.held_stack,
        )?;
    } else if let Some(open) = opened_chest(app_state) {
        render::screen::chest::draw(
            ui,
            &app_state.player.inventory,
            &open.upper,
            open.lower.as_ref(),
            app_state.held_stack,
        )?;
    } else if let Some(open) = opened_dispenser(app_state) {
        render::screen::dispenser::draw(
            ui,
            &app_state.player.inventory,
            &open,
            app_state.held_stack,
        )?;
    } else if let Some(cart) = opened_minecart(app_state) {
        render::screen::chest::drawCargo(
            ui,
            &app_state.player.inventory,
            &minecart_store(&cart),
            game::Minecart::inventory_name,
            app_state.held_stack,
        )?;
    } else if app_state.workbench_open {
        render::screen::crafting::draw(
            ui,
            &app_state.player.inventory,
            app_state.workbench_grid,
            app_state.held_stack,
        )?;
    } else if let Some(open) = app_state.sign_edit {
        let id = app_state.level.world_map.getBlock(open.pos);
        let meta = app_state.level.world_map.getBlockMetadata(open.pos);
        let state = app_state
            .level
            .world_map
            .signAt(open.pos)
            .cloned()
            .unwrap_or_default();
        let sign = rosebed_tiles::sign::Sign {
            lines: state.lines,
            lengths: state.lengths,
        };
        gl::with(|gl| render::screen::edit_sign::draw(gl, ui, open, id, meta, sign));
    } else if app_state.inventory_open {
        render::screen::inventory::draw(
            ui,
            render::mob_model::BIPED,
            &app_state.player.inventory,
            app_state.crafting_grid,
            app_state.held_stack,
        )?;
    }

    let now_ns = sdl3::timer::get_nanoseconds_since_init();
    if app_state.show_debug {
        app_state.debug_graph.record(now_ns, tick_ns);
        render::debug_graph::draw(
            app_state.frame,
            app_state.shader,
            &mut app_state.debug_graph,
            px.w as f32,
            px.h as f32,
        )?;
    } else {
        app_state.debug_graph.skip(now_ns);
    }

    render::achievement_toast::draw(
        ui_context(app_state, gui),
        app_state.achievement_toast,
        sdl3::timer::get_milliseconds_since_init() as f32,
        inventory_key_name(app_state),
    )?;

    if app_state.pad.active && app_state.screen != Screen::loading && !world_focused(app_state) {
        render::hud::drawCursor(ui_context(app_state, gui))?;
    }

    if app_state.screenshot_pending {
        app_state.screenshot_pending = false;
        take_screenshot(app_state, px.w, px.h);
    }

    sdl3::video::gl::swap_window(&mut app_state.window)?;

    Ok(sdl3::AppResult::Run)
}

fn type_text(app_state: &mut AppState, text: &[u8]) {
    if let Some(open) = app_state.sign_edit {
        if let Some(state) = edited_sign(app_state) {
            for &c in text {
                if !render::chat::is_allowed(c) {
                    continue;
                }
                state.append(open.line, c);
            }
        }
    } else if app_state.screen == Screen::create_world {
        app_state.create_state.type_text(text);
        update_create_folder(app_state);
    } else if app_state.screen == Screen::multiplayer {
        app_state.multiplayer_state.type_text(text);
    } else if app_state.chat.open {
        app_state.chat.typeText(text);
    }
}

fn typing_somewhere(app_state: &AppState) -> bool {
    app_state.sign_edit.is_some()
        || app_state.screen == Screen::create_world
        || app_state.screen == Screen::multiplayer
        || app_state.chat.open
}

fn paste_requested(key: &sdl3::events::Keyboard) -> bool {
    key.key == sdl3::keycode::Keycode::v
        && (key.keymod.left_control() || key.keymod.right_control())
}

fn paste_clipboard(app_state: &mut AppState) {
    let clipped = match sdl3::clipboard::get_text() {
        Ok(text) => text,
        Err(_) => return,
    };
    type_text(app_state, clipped.as_bytes());
}

fn bound_to(
    app_state: &AppState,
    binding: game::Binding,
    key: sdl3::keycode::Keycode,
) -> bool {
    app_state.settings.keys.get(binding) == key.to_sdl()
}

fn set_key_state(
    app_state: &mut AppState,
    key: sdl3::keycode::Keycode,
    down: bool,
) {
    if bound_to(app_state, game::Binding::forward, key) {
        app_state.keys.forward = down;
    }
    if bound_to(app_state, game::Binding::back, key) {
        app_state.keys.back = down;
    }
    if bound_to(app_state, game::Binding::left, key) {
        app_state.keys.left = down;
    }
    if bound_to(app_state, game::Binding::right, key) {
        app_state.keys.right = down;
    }
    if bound_to(app_state, game::Binding::jump, key) {
        app_state.keys.jump = down;
    }
    if bound_to(app_state, game::Binding::sneak, key) {
        app_state.keys.sneak = down;
    }
}

fn select_hotbar_from_key(app_state: &mut AppState, key: sdl3::keycode::Keycode) {
    let index: u8 = match key {
        sdl3::keycode::Keycode::num1 => 0,
        sdl3::keycode::Keycode::num2 => 1,
        sdl3::keycode::Keycode::num3 => 2,
        sdl3::keycode::Keycode::num4 => 3,
        sdl3::keycode::Keycode::num5 => 4,
        sdl3::keycode::Keycode::num6 => 5,
        sdl3::keycode::Keycode::num7 => 6,
        sdl3::keycode::Keycode::num8 => 7,
        sdl3::keycode::Keycode::num9 => 8,
        _ => return,
    };
    app_state.player.inventory.selectHotbar(index);
}

fn touch_slot(app_state: &mut AppState, id: u64) -> Option<&mut Touch> {
    for touch in &mut app_state.touches {
        if touch.role != TouchRole::none && touch.id == id {
            return Some(touch);
        }
    }
    None
}

fn apply_move(app_state: &mut AppState, move_: Option<[f32; 2]>) {
    app_state.touch_move = move_;
    let value = move_.unwrap_or([0.0, 0.0]);
    app_state.keys.forward = value[1] <= -render::touch::DEAD_ZONE;
    app_state.keys.back = value[1] >= render::touch::DEAD_ZONE;
    app_state.keys.left = value[0] <= -render::touch::DEAD_ZONE;
    app_state.keys.right = value[0] >= render::touch::DEAD_ZONE;
}

fn touch_move_at(
    app_state: &mut AppState,
    gx: f32,
    gy: f32,
    res: render::gui::Scaled,
) -> [f32; 2] {
    render::touch::move_at(
        gx,
        gy,
        render::touch::scheme(app_state.settings.touch_scheme),
        app_state.touch_origin,
        res,
    )
}

fn release_touches(app_state: &mut AppState) {
    app_state.touches = [Touch::default(); max_touches];
    app_state.touch_origin = None;
    apply_move(app_state, None);
    app_state.keys.jump = false;
    app_state.keys.sneak = false;
    app_state.mouse_left_down = false;
    app_state.missed_click_cooldown = 0;
}

fn touch_tap(app_state: &mut AppState) -> Result<()> {
    if app_state.freecam.active {
        return Ok(());
    }
    if picked_entity(app_state)?.is_some() {
        return click_left(app_state);
    }
    touch_interact(app_state)
}

fn touch_interact(app_state: &mut AppState) -> Result<()> {
    if app_state.freecam.active {
        return Ok(());
    }
    if use_block_or_place(app_state)? {
        swing_arm(app_state);
    } else if app_state.link.is_none() {
        game::interact::useHeldItem(interact_context(app_state))?;
    }
    Ok(())
}

fn touch_down(app_state: &mut AppState, finger: sdl3::events::TouchFinger) -> Result<()> {
    if !world_focused(app_state) {
        return Ok(());
    }
    let res = gui_size(app_state);
    let gx = finger.x * res.width;
    let gy = finger.y * res.height;

    if let Some(control) = render::touch::control_at(
        gx,
        gy,
        render::touch::scheme(app_state.settings.touch_scheme),
        render::touch::buttons(app_state.settings.touch_buttons),
        res,
    ) {
        match control {
            render::touch::Control::Move => {
                app_state.touch_origin = Some([gx, gy]);
                let move_ = touch_move_at(app_state, gx, gy, res);
                apply_move(app_state, Some(move_));
            }
            render::touch::Control::Jump => app_state.keys.jump = true,
            render::touch::Control::Sneak => app_state.keys.sneak = true,
            render::touch::Control::Attack => {
                app_state.mouse_left_down = true;
                app_state.last_held_swing_tick = app_state.level.tick_count;
                click_left(app_state)?;
            }
            render::touch::Control::Interact => touch_interact(app_state)?,
            render::touch::Control::Drop => drop_selected_item(app_state)?,
            render::touch::Control::Perspective => {
                app_state.third_person = !app_state.third_person
            }
            render::touch::Control::Debug => app_state.show_debug = !app_state.show_debug,
            render::touch::Control::Inventory => {
                release_touches(app_state);
                return toggle_inventory(app_state);
            }
            render::touch::Control::Menu => {
                release_touches(app_state);
                return toggle_pause(app_state);
            }
            render::touch::Control::Chat => {
                release_touches(app_state);
                return open_chat(app_state);
            }
        }
        let slot = match free_touch(app_state) {
            Some(slot) => slot,
            None => return Ok(()),
        };
        *slot = Touch {
            id: finger.finger_id as u64,
            role: if control == render::touch::Control::Move {
                TouchRole::r#move
            } else {
                TouchRole::button
            },
            control,
            ..Touch::default()
        };
        return Ok(());
    }

    if let Some(index) = render::hud::hotbarSlotAt(gx, gy, res) {
        app_state.player.inventory.selectHotbar(index);
        return Ok(());
    }

    let slot = match free_touch(app_state) {
        Some(slot) => slot,
        None => return Ok(()),
    };
    *slot = Touch {
        id: finger.finger_id as u64,
        role: TouchRole::world,
        still_since_ms: sdl3::timer::get_milliseconds_since_init(),
        ..Touch::default()
    };
    Ok(())
}

fn free_touch(app_state: &mut AppState) -> Option<&mut Touch> {
    for touch in &mut app_state.touches {
        if touch.role == TouchRole::none {
            return Some(touch);
        }
    }
    None
}

fn touch_motion(app_state: &mut AppState, finger: sdl3::events::TouchFinger) -> Result<()> {
    let res = gui_size(app_state);
    let role = match touch_slot(app_state, finger.finger_id as u64) {
        Some(slot) => slot.role,
        None => return Ok(()),
    };
    match role {
        TouchRole::r#move => {
            let move_ = touch_move_at(
                app_state,
                finger.x * res.width,
                finger.y * res.height,
                res,
            );
            apply_move(app_state, Some(move_));
        }
        TouchRole::world => {
            let px = drawable_size(app_state);
            let dx = finger.dx * px.w as f32;
            let dy = finger.dy * px.h as f32;
            if let Some(slot) = touch_slot(app_state, finger.finger_id as u64) {
                slot.travel += dx.abs() + dy.abs();
                if dx.abs() + dy.abs() > 0.0 {
                    slot.still_since_ms = sdl3::timer::get_milliseconds_since_init();
                }
            }
            if app_state.freecam.active {
                app_state.freecam.turn(
                    dx,
                    dy,
                    app_state.settings.sensitivity,
                    app_state.settings.invert_mouse,
                );
            } else {
                app_state.player.turn(
                    dx,
                    dy,
                    app_state.settings.sensitivity,
                    app_state.settings.invert_mouse,
                );
            }
        }
        TouchRole::button | TouchRole::none => {}
    }
    Ok(())
}

fn touch_up(app_state: &mut AppState, finger: sdl3::events::TouchFinger) -> Result<()> {
    let (role, control, tapped) = match touch_slot(app_state, finger.finger_id as u64) {
        Some(slot) => (
            slot.role,
            slot.control,
            slot.travel < touch_drag_slop && !slot.digging,
        ),
        None => return Ok(()),
    };
    if let Some(slot) = touch_slot(app_state, finger.finger_id as u64) {
        *slot = Touch::default();
    }

    match role {
        TouchRole::r#move => {
            app_state.touch_origin = None;
            apply_move(app_state, None);
        }
        TouchRole::button => match control {
            render::touch::Control::Jump => app_state.keys.jump = false,
            render::touch::Control::Sneak => app_state.keys.sneak = false,
            render::touch::Control::Attack => {
                app_state.mouse_left_down = touch_attacking(app_state);
                if !app_state.mouse_left_down {
                    app_state.missed_click_cooldown = 0;
                }
            }
            _ => {}
        },
        TouchRole::world => {
            app_state.mouse_left_down = touch_attacking(app_state);
            if !app_state.mouse_left_down {
                app_state.missed_click_cooldown = 0;
            }
            if tapped && world_focused(app_state) {
                touch_tap(app_state)?;
            }
        }
        TouchRole::none => {}
    }
    Ok(())
}

fn touch_held(app_state: &AppState) -> render::touch::Held {
    let mut held: render::touch::Held = render::touch::Held::EMPTY;
    for touch in &app_state.touches {
        if touch.role == TouchRole::button {
            held.insert(touch.control);
        }
        if touch.role == TouchRole::world && touch.digging {
            held.insert(render::touch::Control::Attack);
        }
    }
    held
}

fn touch_attacking(app_state: &AppState) -> bool {
    for touch in &app_state.touches {
        if touch.role == TouchRole::world && touch.digging {
            return true;
        }
        if touch.role == TouchRole::button && touch.control == render::touch::Control::Attack {
            return true;
        }
    }
    false
}

fn touch_tick(app_state: &mut AppState) -> Result<()> {
    if !world_focused(app_state) {
        return Ok(());
    }
    let now = sdl3::timer::get_milliseconds_since_init();
    for index in 0..app_state.touches.len() {
        let touch = app_state.touches[index];
        if touch.role != TouchRole::world || touch.digging {
            continue;
        }
        if touch.travel >= touch_drag_slop {
            continue;
        }
        if now.wrapping_sub(touch.still_since_ms) < touch_dig_delay_ms {
            continue;
        }
        app_state.touches[index].digging = true;
        app_state.mouse_left_down = true;
        app_state.last_held_swing_tick = app_state.level.tick_count;
        click_left(app_state)?;
    }
    Ok(())
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct PadMove {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
}

const max_pads: usize = 8;

struct Pad {
    opened: [Option<std::rc::Rc<sdl3::gamepad::Gamepad>>; max_pads],
    count: usize,
    device: Option<std::rc::Rc<sdl3::gamepad::Gamepad>>,
    active: bool,
    move_: PadMove,
    attacking: bool,
    using: bool,
    clicking: Option<sdl3::mouse::Button>,
    scroll: f32,
    last_frame_ns: u64,
}

impl Default for Pad {
    fn default() -> Pad {
        Pad {
            opened: std::array::from_fn(|_| None),
            count: 0,
            device: None,
            active: false,
            move_: PadMove::default(),
            attacking: false,
            using: false,
            clicking: None,
            scroll: 0.0,
            last_frame_ns: 0,
        }
    }
}

fn pad_axis(device: &sdl3::gamepad::Gamepad, axis: sdl3::gamepad::Axis) -> f32 {
    (device.axis(axis) as f32 / 32767.0).clamp(-1.0, 1.0)
}

fn pad_stick(value: f32) -> f32 {
    let magnitude = value.abs();
    if magnitude < pad_dead_zone {
        return 0.0;
    }
    let t = (magnitude - pad_dead_zone) / (1.0 - pad_dead_zone);
    (t * t).copysign(value)
}

fn set_pad_active(app_state: &mut AppState, active: bool) {
    if app_state.pad.active == active {
        return;
    }
    app_state.pad.active = active;
    if TOUCH_UI {
        return;
    }
    if active {
        let _ = sdl3::mouse::hide();
    } else {
        let _ = sdl3::mouse::show();
    }
}

fn is_active_pad(app_state: &AppState, id: sdl3::joystick::Id) -> bool {
    let device = match app_state.pad.device.clone() {
        Some(device) => device,
        None => return false,
    };
    device.joystick_id() == id
}

fn pad_index(app_state: &AppState, id: sdl3::joystick::Id) -> Option<usize> {
    for (index, device) in app_state.pad.opened[..app_state.pad.count].iter().enumerate() {
        let device = match device {
            Some(device) => device,
            None => continue,
        };
        if device.joystick_id() == id {
            return Some(index);
        }
    }
    None
}

fn pad_added(app_state: &mut AppState, id: sdl3::joystick::Id) {
    if pad_index(app_state, id).is_some() || app_state.pad.count == max_pads {
        return;
    }
    let device = match sdl3::gamepad::Gamepad::open(id) {
        Ok(device) => std::rc::Rc::new(device),
        Err(err) => {
            eprintln!("could not open the gamepad: {err:?}");
            return;
        }
    };
    app_state.pad.opened[app_state.pad.count] = Some(device.clone());
    app_state.pad.count += 1;
    if app_state.pad.device.is_none() {
        app_state.pad.device = Some(device);
    }
}

fn pad_removed(app_state: &mut AppState, id: sdl3::joystick::Id) -> Result<()> {
    let index = match pad_index(app_state, id) {
        Some(index) => index,
        None => return Ok(()),
    };
    if is_active_pad(app_state, id) {
        release_pad(app_state)?;
        app_state.pad.device = None;
        set_pad_active(app_state, false);
    }
    // Dropping the last handle closes the gamepad in the real SDL3 layer.
    app_state.pad.opened[index] = None;
    app_state.pad.count -= 1;
    app_state.pad.opened[index] = app_state.pad.opened[app_state.pad.count].take();
    if app_state.pad.device.is_none() && app_state.pad.count > 0 {
        app_state.pad.device = app_state.pad.opened[0].clone();
    }
    Ok(())
}

fn pad_select(app_state: &mut AppState, id: sdl3::joystick::Id) -> Result<bool> {
    if is_active_pad(app_state, id) {
        return Ok(true);
    }
    let index = match pad_index(app_state, id) {
        Some(index) => index,
        None => return Ok(false),
    };
    release_pad(app_state)?;
    app_state.pad.device = app_state.pad.opened[index].clone();
    Ok(true)
}

fn release_pad(app_state: &mut AppState) -> Result<()> {
    pad_move(app_state, 0.0, 0.0);
    app_state.keys.jump = false;
    app_state.keys.sneak = false;
    if app_state.pad.attacking {
        let _ = pad_click(app_state, sdl3::mouse::Button::Left, false)?;
    }
    if let Some(button) = app_state.pad.clicking {
        let _ = pad_click(app_state, button, false)?;
    }
    app_state.pad.attacking = false;
    app_state.pad.using = false;
    app_state.pad.clicking = None;
    Ok(())
}

fn pad_move(app_state: &mut AppState, x: f32, y: f32) {
    let next: PadMove = PadMove {
        forward: y < 0.0,
        back: y > 0.0,
        left: x < 0.0,
        right: x > 0.0,
    };
    let prev = app_state.pad.move_;
    if next.forward != prev.forward {
        app_state.keys.forward = next.forward;
    }
    if next.back != prev.back {
        app_state.keys.back = next.back;
    }
    if next.left != prev.left {
        app_state.keys.left = next.left;
    }
    if next.right != prev.right {
        app_state.keys.right = next.right;
    }
    app_state.pad.move_ = next;
}

fn bound_key(app_state: &AppState, binding: game::Binding) -> sdl3::keycode::Keycode {
    sdl3::keycode::Keycode::from_sdl(app_state.settings.keys.get(binding))
        .unwrap_or(sdl3::keycode::Keycode::unknown)
}

fn pad_key(app_state: &mut AppState, key: sdl3::keycode::Keycode) -> Result<sdl3::AppResult> {
    let mut press = sdl3::events::Keyboard::default_for(
        key,
        sdl3::timer::get_nanoseconds_since_init(),
    );
    let result = dispatch(app_state, sdl3::events::Event::KeyDown(press))?;
    press.down = false;
    let _ = dispatch(app_state, sdl3::events::Event::KeyUp(press))?;
    Ok(result)
}

fn pad_click(
    app_state: &mut AppState,
    button: sdl3::mouse::Button,
    down: bool,
) -> Result<sdl3::AppResult> {
    let click: sdl3::events::MouseButton = sdl3::events::MouseButton {
        common: sdl3::events::Common {
            timestamp: sdl3::timer::get_nanoseconds_since_init(),
        },
        id: None,
        button,
        down,
        clicks: 1,
        x: app_state.mouse_x,
        y: app_state.mouse_y,
    };
    dispatch(
        app_state,
        if down {
            sdl3::events::Event::MouseButtonDown(click)
        } else {
            sdl3::events::Event::MouseButtonUp(click)
        },
    )
}

fn pad_escape(app_state: &mut AppState) -> Result<sdl3::AppResult> {
    if app_state.rebinding.is_some() {
        app_state.rebinding = None;
        return Ok(sdl3::AppResult::Run);
    }
    pad_key(app_state, sdl3::keycode::Keycode::escape)
}

fn pad_button_down(
    app_state: &mut AppState,
    button: sdl3::gamepad::Button,
) -> Result<sdl3::AppResult> {
    use sdl3::gamepad::Button;
    if world_focused(app_state) {
        return match button {
            Button::South => {
                app_state.keys.jump = true;
                Ok(sdl3::AppResult::Run)
            }
            Button::East => {
                app_state.keys.sneak = true;
                Ok(sdl3::AppResult::Run)
            }
            Button::West => pad_key(app_state, bound_key(app_state, game::Binding::drop)),
            Button::North => pad_key(app_state, bound_key(app_state, game::Binding::inventory)),
            Button::DPadUp => pad_key(app_state, bound_key(app_state, game::Binding::chat)),
            Button::LeftShoulder | Button::DPadLeft => {
                app_state.player.inventory.cycleHotbar(1);
                Ok(sdl3::AppResult::Run)
            }
            Button::RightShoulder | Button::DPadRight => {
                app_state.player.inventory.cycleHotbar(-1);
                Ok(sdl3::AppResult::Run)
            }
            Button::Back => pad_key(app_state, sdl3::keycode::Keycode::func5),
            Button::Start => pad_key(app_state, sdl3::keycode::Keycode::escape),
            _ => Ok(sdl3::AppResult::Run),
        };
    }
    match button {
        Button::South | Button::West => {
            if app_state.pad.clicking.is_some() {
                return Ok(sdl3::AppResult::Run);
            }
            let mouse_button = if button == Button::South {
                sdl3::mouse::Button::Left
            } else {
                sdl3::mouse::Button::Right
            };
            app_state.pad.clicking = Some(mouse_button);
            pad_click(app_state, mouse_button, true)
        }
        Button::East | Button::Start => pad_escape(app_state),
        Button::North => pad_key(app_state, bound_key(app_state, game::Binding::inventory)),
        _ => Ok(sdl3::AppResult::Run),
    }
}

fn pad_button_up(
    app_state: &mut AppState,
    button: sdl3::gamepad::Button,
) -> Result<sdl3::AppResult> {
    use sdl3::gamepad::Button;
    match button {
        Button::South | Button::West => {
            if button == Button::South {
                app_state.keys.jump = false;
            }
            let mouse_button = if button == Button::South {
                sdl3::mouse::Button::Left
            } else {
                sdl3::mouse::Button::Right
            };
            if app_state.pad.clicking == Some(mouse_button) {
                app_state.pad.clicking = None;
                return pad_click(app_state, mouse_button, false);
            }
        }
        Button::East => app_state.keys.sneak = false,
        _ => {}
    }
    Ok(sdl3::AppResult::Run)
}

fn pad_trigger(
    app_state: &mut AppState,
    held: &mut bool,
    button: sdl3::mouse::Button,
    value: f32,
) -> Result<sdl3::AppResult> {
    if !*held && value >= pad_trigger_press && world_focused(app_state) {
        *held = true;
        set_pad_active(app_state, true);
        return pad_click(app_state, button, true);
    }
    if *held && value <= pad_trigger_release {
        *held = false;
        return pad_click(app_state, button, false);
    }
    Ok(sdl3::AppResult::Run)
}

fn pad_cursor(app_state: &mut AppState, dx: f32, dy: f32) -> Result<sdl3::AppResult> {
    let px = drawable_size(app_state);
    let x = (app_state.mouse_x + dx).clamp(0.0, (px.w - 1) as f32);
    let y = (app_state.mouse_y + dy).clamp(0.0, (px.h - 1) as f32);
    dispatch(
        app_state,
        sdl3::events::Event::MouseMotion(sdl3::events::MouseMotion {
            common: sdl3::events::Common {
                timestamp: sdl3::timer::get_nanoseconds_since_init(),
            },
            id: None,
            state: sdl3::mouse::ButtonState {
                left: app_state.pad.clicking == Some(sdl3::mouse::Button::Left),
                middle: false,
                right: app_state.pad.clicking == Some(sdl3::mouse::Button::Right),
                side1: false,
                side2: false,
            },
            x,
            y,
            x_rel: x - app_state.mouse_x,
            y_rel: y - app_state.mouse_y,
        }),
    )
}

fn pad_frame(app_state: &mut AppState) -> Result<sdl3::AppResult> {
    let now = sdl3::timer::get_nanoseconds_since_init();
    let seconds = ((now.wrapping_sub(app_state.pad.last_frame_ns) as f32) / 1_000_000_000.0)
        .min(0.1);
    app_state.pad.last_frame_ns = now;
    let device = match app_state.pad.device.clone() {
        Some(device) => device,
        None => return Ok(sdl3::AppResult::Run),
    };

    let lx = pad_stick(pad_axis(&device, sdl3::gamepad::Axis::LeftX));
    let ly = pad_stick(pad_axis(&device, sdl3::gamepad::Axis::LeftY));
    let rx = pad_stick(pad_axis(&device, sdl3::gamepad::Axis::RightX));
    let ry = pad_stick(pad_axis(&device, sdl3::gamepad::Axis::RightY));
    if lx != 0.0 || ly != 0.0 || rx != 0.0 || ry != 0.0 {
        set_pad_active(app_state, true);
    }

    let mut attacking = app_state.pad.attacking;
    let result = pad_trigger(
        app_state,
        &mut attacking,
        sdl3::mouse::Button::Left,
        pad_axis(&device, sdl3::gamepad::Axis::RightTrigger),
    )?;
    app_state.pad.attacking = attacking;
    if result == sdl3::AppResult::Success {
        return Ok(sdl3::AppResult::Success);
    }
    let mut using = app_state.pad.using;
    let result = pad_trigger(
        app_state,
        &mut using,
        sdl3::mouse::Button::Right,
        pad_axis(&device, sdl3::gamepad::Axis::LeftTrigger),
    )?;
    app_state.pad.using = using;
    if result == sdl3::AppResult::Success {
        return Ok(sdl3::AppResult::Success);
    }

    if world_focused(app_state) {
        pad_move(app_state, lx, ly);
        app_state.pad.scroll = 0.0;
        if rx == 0.0 && ry == 0.0 {
            return Ok(sdl3::AppResult::Run);
        }
        let dx = rx * pad_look_speed * seconds;
        let dy = ry * pad_look_speed * seconds;
        if app_state.freecam.active {
            app_state.freecam.turn(
                dx,
                dy,
                app_state.settings.sensitivity,
                app_state.settings.invert_mouse,
            );
        } else {
            app_state.player.turn(
                dx,
                dy,
                app_state.settings.sensitivity,
                app_state.settings.invert_mouse,
            );
        }
        return Ok(sdl3::AppResult::Run);
    }

    pad_move(app_state, 0.0, 0.0);
    if lx != 0.0 || ly != 0.0 {
        let speed = pad_cursor_speed * drawable_size(app_state).h as f32 * seconds;
        if pad_cursor(app_state, lx * speed, ly * speed)? == sdl3::AppResult::Success {
            return Ok(sdl3::AppResult::Success);
        }
    }
    if ry == 0.0 {
        app_state.pad.scroll = 0.0;
        return Ok(sdl3::AppResult::Run);
    }
    app_state.pad.scroll -= ry * pad_scroll_speed * seconds;
    let notches = app_state.pad.scroll.trunc();
    if notches == 0.0 {
        return Ok(sdl3::AppResult::Run);
    }
    app_state.pad.scroll -= notches;
    dispatch(
        app_state,
        sdl3::events::Event::MouseWheel(sdl3::events::MouseWheel {
            common: sdl3::events::Common { timestamp: now },
            id: None,
            scroll_x: 0.0,
            scroll_y: notches,
            direction: sdl3::events::MouseWheelDirection::Normal,
            x: app_state.mouse_x,
            y: app_state.mouse_y,
        }),
    )
}

fn back_as_escape(current: &mut sdl3::events::Event) {
    match current {
        sdl3::events::Event::KeyDown(k) | sdl3::events::Event::KeyUp(k) => {
            if k.key == sdl3::keycode::Keycode::ac_back {
                k.key = sdl3::keycode::Keycode::escape;
            }
        }
        _ => {}
    }
}

fn from_touch_mouse(curr_event: &sdl3::events::Event) -> bool {
    let id = match curr_event {
        sdl3::events::Event::MouseMotion(m) => m.id,
        sdl3::events::Event::MouseButtonDown(m) | sdl3::events::Event::MouseButtonUp(m) => m.id,
        _ => return false,
    };
    let id = match id {
        Some(id) => id,
        None => return false,
    };
    id.value() == sdl3::mouse::Id::TOUCH.value()
}

pub fn event(
    app_state: &mut AppState,
    curr_event: sdl3::events::Event,
) -> Result<sdl3::AppResult> {
    match curr_event {
        sdl3::events::Event::GamepadAdded(d) => pad_added(app_state, d.id),
        sdl3::events::Event::GamepadRemoved(d) => pad_removed(app_state, d.id)?,
        sdl3::events::Event::GamepadButtonDown(b) => {
            if pad_select(app_state, b.id)? {
                set_pad_active(app_state, true);
                return pad_button_down(app_state, b.button);
            }
        }
        sdl3::events::Event::GamepadButtonUp(b) => {
            if is_active_pad(app_state, b.id) {
                return pad_button_up(app_state, b.button);
            }
        }
        sdl3::events::Event::GamepadAxisMotion(a) => {
            if (a.value as f32 / 32767.0).abs() >= pad_dead_zone {
                let _ = pad_select(app_state, a.id)?;
            }
        }
        sdl3::events::Event::MouseMotion(m) => {
            if m.x_rel != 0.0 || m.y_rel != 0.0 {
                set_pad_active(app_state, false);
            }
        }
        sdl3::events::Event::FingerDown(_) => set_pad_active(app_state, false),
        _ => {}
    }
    if TOUCH_UI && world_focused(app_state) && from_touch_mouse(&curr_event) {
        return Ok(sdl3::AppResult::Run);
    }
    if TOUCH_UI && from_touch_mouse(&curr_event) {
        if let Some(result) = slot_press_event(app_state, curr_event.clone())? {
            return Ok(result);
        }
    }
    dispatch(app_state, curr_event)
}

fn slot_touch_active(app_state: &AppState) -> bool {
    container_open(app_state)
        && app_state.sign_edit.is_none()
        && !app_state.controls_open
        && !app_state.video_open
        && !app_state.options_open
        && !app_state.stats_open
        && !app_state.achievements_open
        && !app_state.paused
        && !app_state.dead
        && !app_state.chat.open
}

fn slot_press_event(
    app_state: &mut AppState,
    curr_event: sdl3::events::Event,
) -> Result<Option<sdl3::AppResult>> {
    match curr_event {
        sdl3::events::Event::MouseButtonDown(m) => {
            if m.button != sdl3::mouse::Button::Left || !slot_touch_active(app_state) {
                return Ok(None);
            }
            app_state.mouse_x = m.x;
            app_state.mouse_y = m.y;
            app_state.slot_paint = None;
            app_state.slot_press_since_ms = Some(sdl3::timer::get_milliseconds_since_init());
            Ok(Some(sdl3::AppResult::Run))
        }
        sdl3::events::Event::MouseButtonUp(m) => {
            if m.button != sdl3::mouse::Button::Left {
                return Ok(None);
            }
            app_state.slot_paint = None;
            if app_state.slot_press_since_ms.is_none() {
                return Ok(None);
            }
            app_state.slot_press_since_ms = None;
            if !slot_touch_active(app_state) {
                return Ok(None);
            }
            let mut press = m;
            press.down = true;
            let result =
                dispatch(app_state, sdl3::events::Event::MouseButtonDown(press))?;
            if result != sdl3::AppResult::Run {
                return Ok(Some(result));
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn slot_press_frame(app_state: &mut AppState) -> Result<()> {
    if !slot_touch_active(app_state) {
        app_state.slot_press_since_ms = None;
        app_state.slot_paint = None;
        return Ok(());
    }
    if app_state.slot_paint.is_some() {
        return slot_paint_frame(app_state);
    }

    let since = match app_state.slot_press_since_ms {
        Some(since) => since,
        None => return Ok(()),
    };
    if sdl3::timer::get_milliseconds_since_init().wrapping_sub(since) < touch_split_hold_ms {
        return Ok(());
    }
    app_state.slot_press_since_ms = None;

    if let Some(index) = slot_takes_one(app_state) {
        let mut painted: SlotPaint = SlotPaint::empty();
        painted.set(index);
        app_state.slot_paint = Some(painted);
    }
    open_container_click_at(app_state, game::Click::right)
}

fn slot_takes_one(app_state: &mut AppState) -> Option<usize> {
    let held = app_state.held_stack?;
    let aimed = aimed_open_slot(app_state);
    if aimed < 0 || aimed >= game::Window::max_slots as i16 {
        return None;
    }
    let index: usize = aimed as usize;
    let window = current_window(app_state);
    if index >= window.count {
        return None;
    }
    let kind = window.slots[index].kind;
    if kind == game::SlotKind::craft_result || kind == game::SlotKind::output {
        return None;
    }
    if let Some(existing) = window.stackAt(index) {
        if !existing.id.eql(held.id) || existing.meta != held.meta {
            return None;
        }
    }
    Some(index)
}

fn slot_paint_frame(app_state: &mut AppState) -> Result<()> {
    if app_state.slot_paint.is_none() {
        return Ok(());
    }
    if app_state.held_stack.is_none() {
        app_state.slot_paint = None;
        return Ok(());
    }
    let index = match slot_takes_one(app_state) {
        Some(index) => index,
        None => return Ok(()),
    };
    if app_state.slot_paint.map(|painted| painted.isSet(index)).unwrap_or(false) {
        return Ok(());
    }
    if let Some(painted) = &mut app_state.slot_paint {
        painted.set(index);
    }
    open_container_click_at(app_state, game::Click::right)
}

/// Temporary instrumentation: the first input events of a process, so a dead
/// touch path is visible in logcat.
fn log_input_event(event: &sdl3::events::Event) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static EVENTS: AtomicU32 = AtomicU32::new(0);
    if EVENTS.load(Ordering::Relaxed) >= 40 {
        return;
    }
    let line = match event {
        sdl3::events::Event::FingerDown(f) => {
            format!("input finger down {:.3},{:.3} id={}", f.x, f.y, f.finger_id)
        }
        sdl3::events::Event::FingerUp(f) => {
            format!("input finger up {:.3},{:.3} id={}", f.x, f.y, f.finger_id)
        }
        sdl3::events::Event::FingerMotion(f) => format!(
            "input finger motion {:.3},{:.3} d={:.3},{:.3} id={}",
            f.x, f.y, f.dx, f.dy, f.finger_id
        ),
        sdl3::events::Event::MouseButtonDown(m) => {
            format!("input mouse down {:?} at {:.1},{:.1}", m.button, m.x, m.y)
        }
        sdl3::events::Event::MouseButtonUp(m) => {
            format!("input mouse up {:?} at {:.1},{:.1}", m.button, m.x, m.y)
        }
        sdl3::events::Event::MouseMotion(m) => {
            format!("input mouse motion at {:.1},{:.1}", m.x, m.y)
        }
        _ => return,
    };
    EVENTS.fetch_add(1, Ordering::Relaxed);
    log_line(&format!("rosebed: {line}"));
}

fn dispatch(
    app_state: &mut AppState,
    curr_event: sdl3::events::Event,
) -> Result<sdl3::AppResult> {
    let mut current = curr_event;
    if TOUCH_UI {
        back_as_escape(&mut current);
    }
    log_input_event(&current);
    match current {
        sdl3::events::Event::Quit | sdl3::events::Event::Terminating => {
            return Ok(sdl3::AppResult::Success)
        }
        sdl3::events::Event::FingerDown(f) => {
            if TOUCH_UI {
                touch_down(app_state, f)?;
            }
        }
        sdl3::events::Event::FingerMotion(f) => {
            if TOUCH_UI {
                touch_motion(app_state, f)?;
            }
        }
        sdl3::events::Event::FingerUp(f) | sdl3::events::Event::FingerCanceled(f) => {
            if TOUCH_UI {
                touch_up(app_state, f)?;
            }
        }
        sdl3::events::Event::KeyDown(k) => {
            if !WASM && !ANDROID && !IOS && k.key == sdl3::keycode::Keycode::func11 && !k.repeat {
                app_state.settings.fullscreen = !app_state.settings.fullscreen;
                apply_fullscreen(app_state);
                save_options(app_state);
            } else if k.key == sdl3::keycode::Keycode::func2 && !k.repeat {
                app_state.screenshot_pending = true;
            } else if paste_requested(&k) && typing_somewhere(app_state) {
                paste_clipboard(app_state);
            } else if app_state.controls_open {
                if let Some(binding) = app_state.rebinding {
                    let key = k.key;
                    app_state.settings.keys.set(binding, key.to_sdl());
                    save_options(app_state);
                    app_state.rebinding = None;
                } else if k.key == sdl3::keycode::Keycode::escape {
                    app_state.controls_open = false;
                }
            } else if app_state.video_open {
                if k.key == sdl3::keycode::Keycode::escape {
                    app_state.video_open = false;
                }
            } else if app_state.options_open {
                if k.key == sdl3::keycode::Keycode::escape {
                    close_options(app_state)?;
                }
            } else if app_state.stats_open {
                if k.key == sdl3::keycode::Keycode::escape {
                    close_stats(app_state);
                    toggle_pause(app_state)?;
                }
            } else if app_state.achievements_open {
                if k.key == sdl3::keycode::Keycode::escape
                    || bound_to(app_state, game::Binding::inventory, k.key)
                {
                    close_achievements(app_state);
                    toggle_pause(app_state)?;
                }
            } else if app_state.screen == Screen::select_world {
                if k.key == sdl3::keycode::Keycode::escape {
                    app_state.screen = Screen::title;
                }
            } else if app_state.screen == Screen::create_world {
                if k.key == sdl3::keycode::Keycode::escape {
                    sdl3::keyboard::stop_text_input(&mut app_state.window)?;
                    open_select_world(app_state)?;
                } else if k.key == sdl3::keycode::Keycode::backspace {
                    app_state.create_state.backspace();
                    update_create_folder(app_state);
                } else if k.key == sdl3::keycode::Keycode::tab {
                    app_state.create_state.focus(
                        if app_state.create_state.name.focused {
                            render::screen::create_world::Hit::SeedField
                        } else {
                            render::screen::create_world::Hit::NameField
                        },
                    );
                } else if k.key == sdl3::keycode::Keycode::return_key
                    || k.key == sdl3::keycode::Keycode::kp_enter
                {
                    confirm_create_world(app_state)?;
                }
            } else if app_state.screen == Screen::multiplayer {
                if k.key == sdl3::keycode::Keycode::escape {
                    close_multiplayer(app_state)?;
                } else if k.key == sdl3::keycode::Keycode::backspace {
                    app_state.multiplayer_state.backspace();
                } else if k.key == sdl3::keycode::Keycode::return_key
                    || k.key == sdl3::keycode::Keycode::kp_enter
                {
                    connect_to_server(app_state)?;
                }
            } else if app_state.screen == Screen::texture_packs {
                if k.key == sdl3::keycode::Keycode::escape {
                    free_texture_packs(app_state);
                    app_state.screen = Screen::title;
                    update_mouse_mode(app_state)?;
                }
            } else if app_state.screen == Screen::confirm_delete {
                if k.key == sdl3::keycode::Keycode::escape {
                    app_state.screen = Screen::select_world;
                }
            } else if app_state.sign_edit.is_some() {
                if k.key == sdl3::keycode::Keycode::up {
                    if let Some(open) = &mut app_state.sign_edit {
                        open.previous_line();
                    }
                } else if k.key == sdl3::keycode::Keycode::down
                    || k.key == sdl3::keycode::Keycode::return_key
                    || k.key == sdl3::keycode::Keycode::kp_enter
                {
                    if let Some(open) = &mut app_state.sign_edit {
                        open.next_line();
                    }
                } else if k.key == sdl3::keycode::Keycode::backspace {
                    let line = app_state.sign_edit.map(|open| open.line).unwrap_or(0);
                    if let Some(state) = edited_sign(app_state) {
                        state.backspace(line);
                    }
                }
            } else if app_state.screen == Screen::playing {
                if app_state.dead {
                } else if app_state.chat.open {
                    if k.key == sdl3::keycode::Keycode::escape {
                        close_chat(app_state)?;
                    } else if k.key == sdl3::keycode::Keycode::return_key
                        || k.key == sdl3::keycode::Keycode::kp_enter
                    {
                        send_chat(app_state)?;
                    } else if k.key == sdl3::keycode::Keycode::backspace {
                        app_state.chat.backspace(k.keymod.left_control());
                    } else if k.key == sdl3::keycode::Keycode::up {
                        app_state.chat.setTextFromHistory(-1);
                    } else if k.key == sdl3::keycode::Keycode::down {
                        app_state.chat.setTextFromHistory(1);
                    }
                } else if k.key == sdl3::keycode::Keycode::escape {
                    if container_open(app_state) {
                        close_container(app_state)?;
                    } else {
                        toggle_pause(app_state)?;
                    }
                } else if k.key == sdl3::keycode::Keycode::func1 && !k.repeat {
                    app_state.hide_gui = !app_state.hide_gui;
                } else if k.key == sdl3::keycode::Keycode::func3 {
                    app_state.show_debug = !app_state.show_debug;
                } else if k.key == sdl3::keycode::Keycode::func5 && !k.repeat {
                    app_state.third_person = !app_state.third_person;
                } else if bound_to(app_state, game::Binding::inventory, k.key)
                    && !app_state.paused
                {
                    toggle_inventory(app_state)?;
                } else if bound_to(app_state, game::Binding::drop, k.key)
                    && world_focused(app_state)
                    && !k.repeat
                {
                    drop_selected_item(app_state)?;
                } else if bound_to(app_state, game::Binding::chat, k.key)
                    && world_focused(app_state)
                    && !k.repeat
                {
                    open_chat(app_state)?;
                } else {
                    set_key_state(app_state, k.key, true);
                    select_hotbar_from_key(app_state, k.key);
                }
            }
        }
        sdl3::events::Event::KeyUp(k) => set_key_state(app_state, k.key, false),
        sdl3::events::Event::MouseMotion(m) => {
            app_state.mouse_x = m.x;
            app_state.mouse_y = m.y;
            if app_state.dragging_scrollbar {
                drag_scrollbar(app_state, m.y_rel);
            } else if let Some(slider) = app_state.dragging_slider {
                let gui = gui_size(app_state);
                let value = render::screen::options::slider_value_at(slider, m.x, gui);
                set_slider(app_state, slider, value);
            } else if world_focused(app_state) {
                if app_state.freecam.active {
                    app_state.freecam.turn(
                        m.x_rel,
                        m.y_rel,
                        app_state.settings.sensitivity,
                        app_state.settings.invert_mouse,
                    );
                } else {
                    app_state.player.turn(
                        m.x_rel,
                        m.y_rel,
                        app_state.settings.sensitivity,
                        app_state.settings.invert_mouse,
                    );
                }
            }
        }
        sdl3::events::Event::MouseWheel(w) => {
            if world_focused(app_state) {
                app_state.player.inventory.cycleHotbar(
                    if w.scroll_y > 0.0 {
                        1
                    } else if w.scroll_y < 0.0 {
                        -1
                    } else {
                        0
                    },
                );
            } else if app_state.chat.open {
                app_state.chat.scrollBy(w.scroll_y as i32 * 3);
            } else if app_state.stats_open {
                let tab = app_state.stats_view.tab;
                let current = app_state.stats_view.scrollOf();
                let step = render::screen::stats::scrollStep(tab);
                let clamped = render::screen::stats::clampScroll(
                    gui_size(app_state),
                    &app_state.stats_view,
                    current - w.scroll_y * step,
                );
                app_state.stats_view.scroll.set(tab, clamped);
            } else if app_state.screen == Screen::select_world {
                let step = w.scroll_y * render::screen::select_world::ENTRY_HEIGHT;
                let gui = gui_size(app_state);
                app_state.list_scroll = render::screen::select_world::clamp_scroll(
                    gui,
                    app_state.summaries.len(),
                    app_state.list_scroll - step,
                );
            } else if app_state.screen == Screen::texture_packs {
                let step = w.scroll_y * render::screen::texture_packs::entry_height;
                let gui = gui_size(app_state);
                app_state.pack_scroll = render::screen::texture_packs::clampScroll(
                    gui,
                    app_state.packs.len(),
                    app_state.pack_scroll - step,
                );
            }
        }
        sdl3::events::Event::TextInput(t) => type_text(app_state, t.text.as_bytes()),
        sdl3::events::Event::MouseButtonDown(m) => match m.button {
            sdl3::mouse::Button::Left => {
                if app_state.controls_open {
                    controls_click(app_state);
                } else if app_state.video_open {
                    video_click(app_state)?;
                } else if app_state.options_open {
                    options_click(app_state)?;
                } else if app_state.stats_open {
                    stats_click(app_state)?;
                } else if app_state.achievements_open {
                    app_state.achievements_grabbing = true;
                    achievements_click(app_state)?;
                } else if app_state.screen == Screen::title {
                    let gui = gui_size(app_state);
                    let action = render::screen::title::actionAt(
                        app_state.mouse_x,
                        app_state.mouse_y,
                        gui,
                    );
                    log_line(&format!(
                        "rosebed: title click at {:.1},{:.1} -> {:?}",
                        app_state.mouse_x, app_state.mouse_y, action
                    ));
                    if let Some(action) = action {
                        click_sound(app_state);
                        match action {
                            render::screen::title::Action::singleplayer => {
                                open_select_world(app_state)?
                            }
                            render::screen::title::Action::multiplayer => {
                                open_multiplayer(app_state)?
                            }
                            render::screen::title::Action::texture_packs => {
                                open_texture_packs(app_state)?
                            }
                            render::screen::title::Action::options => {
                                open_options(app_state, OptionsParent::title)?
                            }
                            render::screen::title::Action::github => open_repository(),
                            render::screen::title::Action::quit => {
                                return Ok(sdl3::AppResult::Success)
                            }
                        }
                    }
                } else if app_state.screen == Screen::select_world {
                    select_world_click(app_state)?;
                } else if app_state.screen == Screen::create_world {
                    create_world_click(app_state)?;
                } else if app_state.screen == Screen::multiplayer {
                    multiplayer_click(app_state)?;
                } else if app_state.screen == Screen::texture_packs {
                    texture_packs_click(app_state)?;
                } else if app_state.screen == Screen::confirm_delete {
                    confirm_delete_click(app_state)?;
                } else if app_state.screen == Screen::loading {
                } else if app_state.dead {
                    death_screen_click(app_state)?;
                } else if app_state.paused {
                    pause_menu_click(app_state)?;
                } else if app_state.chat.open {
                } else if app_state.sign_edit.is_some() {
                    let gui = gui_size(app_state);
                    if let Some(hit) = render::screen::edit_sign::hit_at(
                        app_state.mouse_x,
                        app_state.mouse_y,
                        gui,
                    ) {
                        click_sound(app_state);
                        match hit {
                            render::screen::edit_sign::Hit::Done => close_sign_editor(app_state)?,
                        }
                    }
                } else if container_open(app_state) {
                    open_container_click_at(app_state, game::Click::left)?;
                } else {
                    app_state.mouse_left_down = true;
                    app_state.last_held_swing_tick = app_state.level.tick_count;
                    click_left(app_state)?;
                }
            }
            sdl3::mouse::Button::Right => {
                if app_state.controls_open
                    || app_state.video_open
                    || app_state.options_open
                    || app_state.stats_open
                    || app_state.screen == Screen::title
                    || app_state.paused
                    || app_state.dead
                    || app_state.chat.open
                {
                } else if container_open(app_state) {
                    open_container_click_at(app_state, game::Click::right)?;
                } else if !app_state.freecam.active {
                    if use_block_or_place(app_state)? {
                        swing_arm(app_state);
                    } else if app_state.link.is_none() {
                        game::interact::useHeldItem(interact_context(app_state))?;
                    }
                }
            }
            _ => {}
        },
        sdl3::events::Event::MouseButtonUp(m) => match m.button {
            sdl3::mouse::Button::Left => {
                app_state.mouse_left_down = false;
                app_state.missed_click_cooldown = 0;
                if app_state.dragging_slider.is_some() {
                    save_options(app_state);
                }
                app_state.dragging_slider = None;
                app_state.dragging_scrollbar = false;
                app_state.stats_view.pressed = None;
                app_state.achievements_grabbing = false;
            }
            _ => {}
        },
        _ => {}
    }
    Ok(sdl3::AppResult::Run)
}

pub fn quit(app_state: Option<&mut AppState>, _result: sdl3::AppResult) {
    if let Some(state) = app_state {
        let _ = game::stats_file::save(
            state.gpa,
            state.io,
            state.base_dir,
            game::stats_file::default_username,
            &state.stats,
        );
        state.stats_view.deinit(state.gpa);
        state.stats.deinit(state.gpa);
        if state.save_handle.is_some() {
            let _ = save_world(state);
        }
        persist();
        if let Some(handle) = state.save_handle.as_mut() {
            handle.close();
        }
        free_texture_packs(state);
        state.packs_dir.close(state.io);
        state.base_dir.close(state.io);
        state.chunks.deinit_gl(state.gpa);
        state.level.deinit();
        if let Some(sound) = &mut state.sound {
            sound.deinit(state.gpa);
        }
        for device in &state.pad.opened[..state.pad.count] {
            let _ = device;
        }
        std::mem::replace(&mut state.sky, render::empty_sky_renderer()).deinit_gl();
        let _ = std::mem::replace(&mut state.colorizer, render::UNTINTED).deinit();
        state.shader.deinit();
        state.textures.deinit_gl();
        if let Some(icon) = state.github_icon {
            icon.deinit_gl();
        }
        if let Some(atlas) = state.touch_atlas {
            atlas.deinit_gl();
        }
        state.font.deinit_gl();
    }
    sdl3::init::quit(init_flags);
    sdl3::init::shutdown();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_buttons_hit_their_actions() {
        use render::screen::title::{actionAt, Action};

        let res = render::gui::scaled_resolution(854.0, 480.0, 1.0);
        assert_eq!(1.0, res.factor);

        // The menu column is centred and starts a quarter of the way down,
        // exactly like `rosebed_screens_misc::title`.
        let cx = (res.width / 2.0).floor();
        let top = (res.height / 4.0).floor() + 48.0;
        let at = |x: f32, y: f32| actionAt(x * res.factor, y * res.factor, res);

        assert_eq!(Some(Action::singleplayer), at(cx, top + 10.0));
        assert_eq!(Some(Action::multiplayer), at(cx, top + 34.0));
        assert_eq!(Some(Action::texture_packs), at(cx, top + 58.0));
        // Options and Quit share the bottom row, side by side.
        assert_eq!(Some(Action::options), at(cx - 51.0, top + 94.0));
        assert_eq!(Some(Action::quit), at(cx + 51.0, top + 94.0));
        assert_eq!(None, at(cx, top + 200.0));
        assert_eq!(None, at(cx - 300.0, top + 10.0));
    }

    #[test]
    fn title_actions_agree_with_the_ported_screen() {
        use render::screen::title::Action;
        use rosebed_screens_misc::title::Action as PortedAction;

        let pairs = [
            (PortedAction::Singleplayer, Action::singleplayer),
            (PortedAction::Multiplayer, Action::multiplayer),
            (PortedAction::TexturePacks, Action::texture_packs),
            (PortedAction::Options, Action::options),
            (PortedAction::Quit, Action::quit),
            (PortedAction::Github, Action::github),
        ];
        for (ported, app) in pairs {
            assert_eq!(app, Action::from(ported));
        }
    }

    #[test]
    fn texture_pack_hits_agree_with_the_ported_screen() {
        use render::screen::texture_packs::Hit;
        use rosebed_screens_misc::texture_packs::Hit as Ported;

        assert!(matches!(Hit::from(Ported::Entry(3)), Hit::entry(3)));
        assert!(matches!(Hit::from(Ported::OpenFolder), Hit::open_folder));
        assert!(matches!(Hit::from(Ported::Done), Hit::done));

        assert_eq!(
            render::screen::texture_packs::entry_height,
            rosebed_screens_misc::texture_packs::ENTRY_HEIGHT
        );
        let res = render::gui::scaled_resolution(854.0, 480.0, 1.0);
        for count in [0usize, 3, 40] {
            assert_eq!(
                rosebed_screens_misc::texture_packs::clamp_scroll(res, count, 25.0),
                render::screen::texture_packs::clampScroll(res, count, 25.0)
            );
        }
    }

    #[test]
    fn a_sound_outside_the_fade_distance_never_reaches_the_sound_system() {
        let listener = Vec3::new(0.0, 0.0, 0.0);

        assert!(within_earshot(Vec3::new(15.9, 0.0, 0.0), listener, 1.0));
        assert!(!within_earshot(Vec3::new(16.0, 0.0, 0.0), listener, 1.0));
        assert!(!within_earshot(Vec3::new(0.0, 0.0, 72.5), listener, 1.0));

        assert!(within_earshot(Vec3::new(31.9, 0.0, 0.0), listener, 2.0));
        assert!(!within_earshot(Vec3::new(32.0, 0.0, 0.0), listener, 2.0));

        assert!(within_earshot(Vec3::new(15.9, 0.0, 0.0), listener, 0.15));
    }

    #[test]
    fn embedded_images_come_from_the_generated_registry() {
        assert_eq!(
            assets::font::default_png::bytes,
            rosebed_assets::font::default_png.bytes
        );
        assert_eq!(
            assets::title::splashes_txt::bytes,
            rosebed_assets::title::splashes_txt.bytes
        );
        assert_eq!(
            assets::gui::items_png::bytes,
            rosebed_assets::gui::items_png.bytes
        );
        assert_eq!(
            assets::gui::unknown_pack_png::bytes,
            rosebed_assets::gui::unknown_pack_png.bytes
        );
        assert_eq!(
            assets::misc::dial_png::bytes,
            rosebed_assets::misc::dial_png.bytes
        );
        assert_eq!(assets::pack_png::bytes, rosebed_assets::pack_png.bytes);
    }

    #[test]
    fn sound_keys_come_from_the_generated_registry() {
        assert_eq!(
            assets::sounds::random::click.0,
            rosebed_assets::sounds::random::click.key
        );
        assert_eq!(
            assets::sounds::random::bow.0,
            rosebed_assets::sounds::random::bow.key
        );
        assert_eq!(
            assets::sounds::random::door_open.0,
            rosebed_assets::sounds::random::door_open.key
        );
        assert_eq!(
            assets::sounds::random::door_close.0,
            rosebed_assets::sounds::random::door_close.key
        );
        assert_eq!(
            assets::sounds::portal::trigger.0,
            rosebed_assets::sounds::portal::trigger.key
        );
        assert_eq!(
            assets::sounds::portal::travel.0,
            rosebed_assets::sounds::portal::travel.key
        );
        assert_eq!(
            assets::sounds::portal::portal.0,
            rosebed_assets::sounds::portal::portal.key
        );
        assert_eq!(
            assets::sounds::ambient::weather::rain.0,
            rosebed_assets::sounds::ambient::weather::rain.key
        );
        assert_eq!(
            assets::sounds::liquid::water.0,
            rosebed_assets::sounds::liquid::water.key
        );
        assert_eq!(
            assets::sounds::fire::fire.0,
            rosebed_assets::sounds::fire::fire.key
        );
    }

    #[test]
    fn sounds_adapt_from_the_generated_type() {
        let generated = rosebed_assets::sounds::random::click;
        assert_eq!(generated.key, assets::Sound::from(generated).0);
    }

    /// Records the texture binds and draws of a screen so the title's draw
    /// order can be checked without a GL context.
    #[derive(Default)]
    struct RecordingGl {
        null: rosebed_gl::NullGl,
        binds: Vec<u32>,
        draws: Vec<i32>,
    }

    impl rosebed_gl::Gl for RecordingGl {
        fn active_texture(&mut self, _texture: rosebed_gl::GLenum) {}

        fn bind_texture(&mut self, _target: rosebed_gl::GLenum, texture: rosebed_gl::GLuint) {
            self.binds.push(texture);
        }

        fn draw_elements(
            &mut self,
            _mode: rosebed_gl::GLenum,
            count: rosebed_gl::GLsizei,
            _ty: rosebed_gl::GLenum,
            _offset: usize,
        ) {
            self.draws.push(count);
        }

        // The shader is built against this context, so compile and link
        // report success.
        fn get_shader_iv(
            &mut self,
            _shader: rosebed_gl::GLuint,
            _pname: rosebed_gl::GLenum,
            params: &mut rosebed_gl::GLint,
        ) {
            *params = 1;
        }

        fn get_program_iv(
            &mut self,
            _program: rosebed_gl::GLuint,
            _pname: rosebed_gl::GLenum,
            params: &mut rosebed_gl::GLint,
        ) {
            *params = 1;
        }

        // --- the rest of the trait: no-ops the title never reaches ---------

        fn enable(&mut self, cap: rosebed_gl::GLenum) {
            self.null.enable(cap)
        }
        fn disable(&mut self, cap: rosebed_gl::GLenum) {
            self.null.disable(cap)
        }
        fn blend_func(&mut self, sfactor: rosebed_gl::GLenum, dfactor: rosebed_gl::GLenum) {
            self.null.blend_func(sfactor, dfactor)
        }
        fn depth_func(&mut self, func: rosebed_gl::GLenum) {
            self.null.depth_func(func)
        }
        fn depth_mask(&mut self, flag: rosebed_gl::GLboolean) {
            self.null.depth_mask(flag)
        }
        fn color_mask(
            &mut self,
            red: rosebed_gl::GLboolean,
            green: rosebed_gl::GLboolean,
            blue: rosebed_gl::GLboolean,
            alpha: rosebed_gl::GLboolean,
        ) {
            self.null.color_mask(red, green, blue, alpha)
        }
        fn line_width(&mut self, width: rosebed_gl::GLfloat) {
            self.null.line_width(width)
        }
        fn polygon_offset(&mut self, factor: rosebed_gl::GLfloat, units: rosebed_gl::GLfloat) {
            self.null.polygon_offset(factor, units)
        }
        fn scissor(
            &mut self,
            x: rosebed_gl::GLint,
            y: rosebed_gl::GLint,
            width: rosebed_gl::GLsizei,
            height: rosebed_gl::GLsizei,
        ) {
            self.null.scissor(x, y, width, height)
        }
        fn viewport(
            &mut self,
            x: rosebed_gl::GLint,
            y: rosebed_gl::GLint,
            width: rosebed_gl::GLsizei,
            height: rosebed_gl::GLsizei,
        ) {
            self.null.viewport(x, y, width, height)
        }
        fn clear_color(
            &mut self,
            red: rosebed_gl::GLfloat,
            green: rosebed_gl::GLfloat,
            blue: rosebed_gl::GLfloat,
            alpha: rosebed_gl::GLfloat,
        ) {
            self.null.clear_color(red, green, blue, alpha)
        }
        fn clear(&mut self, mask: rosebed_gl::GLbitfield) {
            self.null.clear(mask)
        }
        fn pixel_store_i(&mut self, pname: rosebed_gl::GLenum, param: rosebed_gl::GLint) {
            self.null.pixel_store_i(pname, param)
        }
        fn gen_textures(&mut self, textures: &mut [rosebed_gl::GLuint]) {
            self.null.gen_textures(textures)
        }
        fn delete_textures(&mut self, textures: &[rosebed_gl::GLuint]) {
            self.null.delete_textures(textures)
        }
        fn tex_parameter_i(
            &mut self,
            target: rosebed_gl::GLenum,
            pname: rosebed_gl::GLenum,
            param: rosebed_gl::GLint,
        ) {
            self.null.tex_parameter_i(target, pname, param)
        }
        fn tex_parameter_f(
            &mut self,
            target: rosebed_gl::GLenum,
            pname: rosebed_gl::GLenum,
            param: rosebed_gl::GLfloat,
        ) {
            self.null.tex_parameter_f(target, pname, param)
        }
        fn tex_image_2d(
            &mut self,
            target: rosebed_gl::GLenum,
            level: rosebed_gl::GLint,
            internal_format: rosebed_gl::GLint,
            width: rosebed_gl::GLsizei,
            height: rosebed_gl::GLsizei,
            border: rosebed_gl::GLint,
            format: rosebed_gl::GLenum,
            ty: rosebed_gl::GLenum,
            pixels: Option<&[u8]>,
        ) {
            self.null
                .tex_image_2d(target, level, internal_format, width, height, border, format, ty, pixels)
        }
        fn tex_sub_image_2d(
            &mut self,
            target: rosebed_gl::GLenum,
            level: rosebed_gl::GLint,
            x_offset: rosebed_gl::GLint,
            y_offset: rosebed_gl::GLint,
            width: rosebed_gl::GLsizei,
            height: rosebed_gl::GLsizei,
            format: rosebed_gl::GLenum,
            ty: rosebed_gl::GLenum,
            pixels: &[u8],
        ) {
            self.null
                .tex_sub_image_2d(target, level, x_offset, y_offset, width, height, format, ty, pixels)
        }
        fn read_pixels(
            &mut self,
            x: rosebed_gl::GLint,
            y: rosebed_gl::GLint,
            width: rosebed_gl::GLsizei,
            height: rosebed_gl::GLsizei,
            format: rosebed_gl::GLenum,
            ty: rosebed_gl::GLenum,
            pixels: &mut [u8],
        ) {
            self.null.read_pixels(x, y, width, height, format, ty, pixels)
        }
        fn gen_buffers(&mut self, buffers: &mut [rosebed_gl::GLuint]) {
            self.null.gen_buffers(buffers)
        }
        fn delete_buffers(&mut self, buffers: &[rosebed_gl::GLuint]) {
            self.null.delete_buffers(buffers)
        }
        fn bind_buffer(&mut self, target: rosebed_gl::GLenum, buffer: rosebed_gl::GLuint) {
            self.null.bind_buffer(target, buffer)
        }
        fn buffer_data(&mut self, target: rosebed_gl::GLenum, data: &[u8], usage: rosebed_gl::GLenum) {
            self.null.buffer_data(target, data, usage)
        }
        fn gen_vertex_arrays(&mut self, arrays: &mut [rosebed_gl::GLuint]) {
            self.null.gen_vertex_arrays(arrays)
        }
        fn delete_vertex_arrays(&mut self, arrays: &[rosebed_gl::GLuint]) {
            self.null.delete_vertex_arrays(arrays)
        }
        fn bind_vertex_array(&mut self, array: rosebed_gl::GLuint) {
            self.null.bind_vertex_array(array)
        }
        fn enable_vertex_attrib_array(&mut self, index: rosebed_gl::GLuint) {
            self.null.enable_vertex_attrib_array(index)
        }
        fn vertex_attrib_pointer(
            &mut self,
            index: rosebed_gl::GLuint,
            size: rosebed_gl::GLint,
            ty: rosebed_gl::GLenum,
            normalized: rosebed_gl::GLboolean,
            stride: rosebed_gl::GLsizei,
            offset: usize,
        ) {
            self.null
                .vertex_attrib_pointer(index, size, ty, normalized, stride, offset)
        }
        fn gen_queries(&mut self, ids: &mut [rosebed_gl::GLuint]) {
            self.null.gen_queries(ids)
        }
        fn delete_queries(&mut self, ids: &[rosebed_gl::GLuint]) {
            self.null.delete_queries(ids)
        }
        fn begin_query(&mut self, target: rosebed_gl::GLenum, id: rosebed_gl::GLuint) {
            self.null.begin_query(target, id)
        }
        fn end_query(&mut self, target: rosebed_gl::GLenum) {
            self.null.end_query(target)
        }
        fn get_query_object_uiv(
            &mut self,
            id: rosebed_gl::GLuint,
            pname: rosebed_gl::GLenum,
            params: &mut rosebed_gl::GLuint,
        ) {
            self.null.get_query_object_uiv(id, pname, params)
        }
        fn create_shader(&mut self, kind: rosebed_gl::GLenum) -> rosebed_gl::GLuint {
            self.null.create_shader(kind)
        }
        fn shader_source(&mut self, shader: rosebed_gl::GLuint, source: &str) {
            self.null.shader_source(shader, source)
        }
        fn compile_shader(&mut self, shader: rosebed_gl::GLuint) {
            self.null.compile_shader(shader)
        }
        fn get_shader_info_log(
            &mut self,
            shader: rosebed_gl::GLuint,
            log: &mut [u8],
        ) -> rosebed_gl::GLsizei {
            self.null.get_shader_info_log(shader, log)
        }
        fn delete_shader(&mut self, shader: rosebed_gl::GLuint) {
            self.null.delete_shader(shader)
        }
        fn create_program(&mut self) -> rosebed_gl::GLuint {
            self.null.create_program()
        }
        fn attach_shader(&mut self, program: rosebed_gl::GLuint, shader: rosebed_gl::GLuint) {
            self.null.attach_shader(program, shader)
        }
        fn link_program(&mut self, program: rosebed_gl::GLuint) {
            self.null.link_program(program)
        }
        fn get_program_info_log(
            &mut self,
            program: rosebed_gl::GLuint,
            log: &mut [u8],
        ) -> rosebed_gl::GLsizei {
            self.null.get_program_info_log(program, log)
        }
        fn get_uniform_location(
            &mut self,
            program: rosebed_gl::GLuint,
            name: &str,
        ) -> rosebed_gl::GLint {
            self.null.get_uniform_location(program, name)
        }
        fn use_program(&mut self, program: rosebed_gl::GLuint) {
            self.null.use_program(program)
        }
        fn delete_program(&mut self, program: rosebed_gl::GLuint) {
            self.null.delete_program(program)
        }
        fn uniform_1f(&mut self, location: rosebed_gl::GLint, v0: rosebed_gl::GLfloat) {
            self.null.uniform_1f(location, v0)
        }
        fn uniform_1i(&mut self, location: rosebed_gl::GLint, v0: rosebed_gl::GLint) {
            self.null.uniform_1i(location, v0)
        }
        fn uniform_3f(
            &mut self,
            location: rosebed_gl::GLint,
            v0: rosebed_gl::GLfloat,
            v1: rosebed_gl::GLfloat,
            v2: rosebed_gl::GLfloat,
        ) {
            self.null.uniform_3f(location, v0, v1, v2)
        }
        fn uniform_4f(
            &mut self,
            location: rosebed_gl::GLint,
            v0: rosebed_gl::GLfloat,
            v1: rosebed_gl::GLfloat,
            v2: rosebed_gl::GLfloat,
            v3: rosebed_gl::GLfloat,
        ) {
            self.null.uniform_4f(location, v0, v1, v2, v3)
        }
        fn uniform_matrix_4fv(
            &mut self,
            location: rosebed_gl::GLint,
            count: rosebed_gl::GLsizei,
            transpose: rosebed_gl::GLboolean,
            value: &[rosebed_gl::GLfloat],
        ) {
            self.null.uniform_matrix_4fv(location, count, transpose, value)
        }
        fn get_integerv(&mut self, pname: rosebed_gl::GLenum, data: &mut [rosebed_gl::GLint]) {
            self.null.get_integerv(pname, data)
        }
        fn get_floatv(&mut self, pname: rosebed_gl::GLenum, data: &mut [rosebed_gl::GLfloat]) {
            self.null.get_floatv(pname, data)
        }
        fn get_string_i(
            &mut self,
            name: rosebed_gl::GLenum,
            index: rosebed_gl::GLuint,
        ) -> Option<String> {
            self.null.get_string_i(name, index)
        }
    }

    #[test]
    fn the_title_draws_dirt_then_logo_then_buttons_then_text() {
        use rosebed_atlas::atlas::{Atlas, TileSet};
        use rosebed_font::font::Font;

        let mut gl = RecordingGl::default();
        let shader = rosebed_render_gl::shader::Shader::init(&mut gl, "vertex", "fragment")
            .expect("the recording context reports a linked program");

        let atlas = |texture| Atlas {
            texture,
            free_tiles: TileSet::EMPTY,
            mip_levels: 0,
        };
        let mut textures = render::empty_textures();
        textures.dirt = atlas(11);
        textures.logo = atlas(12);
        textures.gui = atlas(13);
        let font = Font {
            texture: 14,
            char_width: [6; 256],
        };
        let res = render::gui::scaled_resolution(2400.0, 1080.0, 2.0);
        let ui = render::Ui {
            shader,
            textures,
            font,
            mouse_x: 0.0,
            mouse_y: 0.0,
            res,
        };

        rosebed_screens_misc::title::draw(&mut gl, &ui, b"hello", 0, None);

        // One textured draw per mesh, in the title's order: the dirt
        // background, the logo, the button backgrounds and the text.
        assert_eq!(vec![11, 12, 13, 14], gl.binds);
        assert_eq!(4, gl.draws.len());
        for count in &gl.draws {
            assert!(*count > 0);
        }
        // res is 1200x540 at factor 2: five buttons, each two quads.
        assert!(gl.draws[2] >= 5 * 2 * 6);
    }

    #[test]
    fn the_settings_model_bridges_every_field_to_the_ported_one() {
        use rosebed_settings::settings as real;

        let mut local = game::Settings::default();
        local.music_volume = 0.25;
        local.sound_volume = 0.5;
        local.sensitivity = 0.75;
        local.invert_mouse = true;
        local.difficulty = game::Difficulty::Hard;
        local.fancy_graphics = false;
        local.render_distance = game::RenderDistance::tiny;
        local.ambient_occlusion = false;
        local.framerate_limit = game::FramerateLimit::power_saver;
        local.anaglyph = true;
        local.view_bobbing = false;
        local.gui_scale = game::GuiScale::large;
        local.advanced_opengl = true;
        local.texture_filtering = game::TextureFiltering::anisotropic_16x;
        local.fullscreen = true;
        local.auto_jump = false;
        local.touch_scheme = game::TouchScheme::dpad;
        local.touch_buttons = game::TouchButtons::minimal;
        local.skin = game::Name::init(b"Pack");
        local.last_server = game::Name::init(b"example.net");
        local.keys.set(game::Binding::fog, 123);

        let ported: real::Settings = local.ported();

        assert_eq!(0.25, ported.music_volume);
        assert_eq!(0.5, ported.sound_volume);
        assert_eq!(0.75, ported.sensitivity);
        assert!(ported.invert_mouse);
        assert_eq!(game::Difficulty::Hard, ported.difficulty);
        assert!(!ported.fancy_graphics);
        assert_eq!(real::RenderDistance::Tiny, ported.render_distance);
        assert!(!ported.ambient_occlusion);
        assert_eq!(real::FramerateLimit::PowerSaver, ported.framerate_limit);
        assert!(ported.anaglyph);
        assert!(!ported.view_bobbing);
        assert_eq!(real::GuiScale::Large, ported.gui_scale);
        assert!(ported.advanced_opengl);
        assert_eq!(real::TextureFiltering::Anisotropic16x, ported.texture_filtering);
        assert!(ported.fullscreen);
        assert!(!ported.auto_jump);
        assert_eq!(real::TouchScheme::Dpad, ported.touch_scheme);
        assert_eq!(real::TouchButtons::Minimal, ported.touch_buttons);
        assert_eq!(b"Pack", ported.skin.text());
        assert_eq!(b"example.net", ported.last_server.text());
        assert_eq!(123, ported.keys.get(real::Binding::Fog));

        // Every app binding maps to a distinct ported binding.
        for binding in [
            game::Binding::forward,
            game::Binding::left,
            game::Binding::back,
            game::Binding::right,
            game::Binding::jump,
            game::Binding::sneak,
            game::Binding::drop,
            game::Binding::inventory,
            game::Binding::chat,
            game::Binding::fog,
        ] {
            assert_eq!(
                binding,
                game::Binding::from_ported(binding.ported()),
                "binding round-trips through the ported enum"
            );
        }
    }

    #[test]
    fn the_options_screen_draws_a_backdrop_buttons_and_text() {
        use rosebed_atlas::atlas::{Atlas, TileSet};
        use rosebed_font::font::Font;

        let mut gl = RecordingGl::default();
        let shader = rosebed_render_gl::shader::Shader::init(&mut gl, "vertex", "fragment")
            .expect("the recording context reports a linked program");
        let atlas = |texture| Atlas {
            texture,
            free_tiles: TileSet::EMPTY,
            mip_levels: 0,
        };
        let mut textures = render::empty_textures();
        textures.dirt = atlas(11);
        textures.gui = atlas(13);
        let font = Font {
            texture: 14,
            char_width: [6; 256],
        };
        let res = render::gui::scaled_resolution(2400.0, 1080.0, 2.0);
        let ui = render::Ui {
            shader,
            textures,
            font,
            mouse_x: 0.0,
            mouse_y: 0.0,
            res,
        };

        rosebed_screens_menu::options::draw(
            &mut gl,
            ui,
            game::Settings::default().ported(),
            render::gui::Backdrop::Dirt,
        );

        // The dirt backdrop, then the button backgrounds (gui) and labels
        // (font) in one mesh each.
        assert_eq!(vec![11, 13, 14], gl.binds);
        assert_eq!(3, gl.draws.len());
        for count in &gl.draws {
            assert!(*count > 0);
        }
    }
}
