// PORT-STUB: minimal `world` shim, extracted from `src/world/block.zig`.
// The screens traffic in `world.Id` values - comparing, hashing, sorting and
// naming them - so only the id wrappers are modelled here. The full block and
// item tables (metadata, shapes, textures) live in the unported modules.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Block {
    Air,
    Stone,
}

impl Block {
    pub fn display_name(self, _meta: u8) -> &'static str {
        match self {
            Block::Air => "",
            Block::Stone => "Stone",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Item {
    Stick,
}

impl Item {
    pub fn display_name(self, _meta: u16) -> &'static str {
        match self {
            Item::Stick => "Stick",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Block(Block),
    Item(Item),
}

impl Id {
    /// `Id.numeric`'s unsigned number: blocks keep their small ids, items
    /// start after the block range.
    pub fn id_number(self) -> u16 {
        match self {
            Id::Block(block) => block as u16,
            Id::Item(item) => 256 + item as u16,
        }
    }
}
