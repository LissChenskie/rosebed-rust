// PORT-STUB: minimal `texture_pack` shim, extracted from
// `src/render/texture_pack.zig`. The screen only reads a pack's name, its two
// description lines and whether it has a thumbnail; archive loading,
// directory scanning and deallocation stay in the unported module.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pack {
    pub name: Vec<u8>,
    pub lines: [Vec<u8>; 2],
    pub thumbnail: Option<Vec<u8>>,
}
