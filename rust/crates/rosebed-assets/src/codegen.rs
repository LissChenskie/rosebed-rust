//! Pure helpers for the asset manifest: build the nested asset tree from a
//! list of files, render it as Rust, and render the JSON manifest.
//!
//! This file is compiled more than once: as part of the `rosebed-assets`
//! library and, through `#[path]`, into `build.rs` (which generates the
//! embedded module). It deliberately uses only `std` so the build script can
//! share it.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

/// One generated `Asset` declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetDecl {
    /// Logical path recorded in the generated `Asset::path`.
    pub path: String,
    /// Path handed to `include_bytes!` (absolute when generated from disk).
    pub embed_path: String,
}

/// One generated `Sound` declaration with its variant assets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundDecl {
    /// Sound key, e.g. `random.click`.
    pub key: String,
    pub variants: Vec<AssetDecl>,
}

#[derive(Default)]
struct Node {
    children: BTreeMap<String, Node>,
    asset: Option<AssetDecl>,
    sound: Option<SoundDecl>,
}

/// The nested manifest tree: one node per path component.
#[derive(Default)]
pub struct AssetTree {
    root: Node,
}

impl AssetTree {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.root.children.is_empty()
    }

    /// Insert a plain asset at `tree_path` (usually the asset path itself).
    pub fn insert_asset(&mut self, tree_path: &str, path: &str, embed_path: &str) {
        let leaf = reach(&mut self.root, tree_path);
        leaf.asset = Some(AssetDecl {
            path: path.to_string(),
            embed_path: embed_path.to_string(),
        });
    }

    /// Insert a sound variant. `key` uses dots (`random.click`) so the tree
    /// path is `sounds/random/click`, mirroring the Zig manifest.
    pub fn insert_sound(&mut self, key: &str, path: &str, embed_path: &str) {
        let tree_path = format!("sounds/{key}").replace('.', "/");
        let leaf = reach(&mut self.root, &tree_path);
        let sound = leaf.sound.get_or_insert_with(|| SoundDecl {
            key: key.to_string(),
            variants: Vec::new(),
        });
        sound.variants.push(AssetDecl {
            path: path.to_string(),
            embed_path: embed_path.to_string(),
        });
    }
}

fn reach<'a>(node: &'a mut Node, tree_path: &str) -> &'a mut Node {
    let mut node = node;
    for name in tree_path.split('/').filter(|name| !name.is_empty()) {
        node = node.children.entry(name.to_string()).or_default();
    }
    node
}

/// Build the manifest tree for `files` (relative, `/`-separated, sorted) found
/// under `assets_dir`.
///
/// Mirrors `writeManifest` in `tools/fetch_assets.zig`: every file becomes an
/// `Asset`, and `newsound/**/*.ogg` files are also grouped into
/// `sounds.<key>` with one variant per file.
pub fn tree_from_files(assets_dir: &Path, files: &[String]) -> AssetTree {
    let mut tree = AssetTree::new();
    for file in files {
        let embed = assets_dir.join(file.replace('/', std::path::MAIN_SEPARATOR_STR));
        let embed = embed.to_string_lossy().into_owned();
        tree.insert_asset(file, file, &embed);
        if let Some(name) = file.strip_prefix("newsound/")
            && name.ends_with(".ogg")
        {
            tree.insert_sound(&sound_key(name), name, &embed);
        }
    }
    tree
}

/// Mirrors `soundKey` in `tools/fetch_assets.zig`: drop the extension and the
/// trailing variant number, then turn `/` into `.`.
pub fn sound_key(name: &str) -> String {
    let mut end = name.find('.').unwrap_or(name.len());
    while end > 0 && name.as_bytes()[end - 1].is_ascii_digit() {
        end -= 1;
    }
    name[..end].replace('/', ".")
}

/// Turn a file or directory name into a Rust identifier.
///
/// Mirrors `identFor` in the Zig tool: non-alphanumerics become `_`, leading
/// digits are prefixed, and keywords are escaped (raw identifiers where Rust
/// allows them).
pub fn ident_for(name: &str) -> String {
    let mut ident: String = name
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || byte == b'_' {
                byte as char
            } else {
                '_'
            }
        })
        .collect();
    if ident.is_empty() {
        return "_".to_string();
    }
    if ident == "_" {
        ident.push('_');
    }
    if ident.as_bytes()[0].is_ascii_digit() {
        ident.insert(0, '_');
    }
    if is_keyword(&ident) {
        if can_be_raw(&ident) {
            return format!("r#{ident}");
        }
        ident.push('_');
    }
    ident
}

/// Rust keywords: strict, reserved and the weak ones worth escaping.
const KEYWORDS: &[&str] = &[
    // Strict.
    "as",
    "break",
    "const",
    "continue",
    "crate",
    "else",
    "enum",
    "extern",
    "false",
    "fn",
    "for",
    "if",
    "impl",
    "in",
    "let",
    "loop",
    "match",
    "mod",
    "move",
    "mut",
    "pub",
    "ref",
    "return",
    "self",
    "Self",
    "static",
    "struct",
    "super",
    "trait",
    "true",
    "type",
    "unsafe",
    "use",
    "where",
    "while",
    // 2018+.
    "async",
    "await",
    "dyn",
    // Reserved.
    "abstract",
    "become",
    "box",
    "do",
    "final",
    "gen",
    "macro",
    "override",
    "priv",
    "try",
    "typeof",
    "unsized",
    "virtual",
    "yield",
    // Weak keywords (escaped anyway).
    "macro_rules",
    "raw",
    "safe",
    "union",
];

fn is_keyword(name: &str) -> bool {
    KEYWORDS.contains(&name)
}

/// Raw identifiers cannot spell these.
fn can_be_raw(name: &str) -> bool {
    !matches!(name, "crate" | "self" | "Self" | "super" | "extern")
}

/// Render the tree as Rust declarations.
pub fn emit(tree: &AssetTree) -> String {
    let mut out = String::new();
    emit_node(&mut out, &tree.root, 0);
    out
}

fn emit_node(out: &mut String, node: &Node, depth: usize) {
    let indent = "    ".repeat(depth);
    for (name, child) in &node.children {
        let ident = ident_for(name);
        if let Some(sound) = &child.sound {
            let _ = writeln!(
                out,
                "{indent}pub const {ident}: crate::Sound = crate::Sound {{"
            );
            let _ = writeln!(out, "{indent}    key: {:?},", sound.key);
            let _ = writeln!(out, "{indent}    variants: &[");
            for variant in &sound.variants {
                let _ = writeln!(
                    out,
                    "{indent}        crate::Asset {{ path: {:?}, bytes: include_bytes!({:?}) }},",
                    variant.path, variant.embed_path
                );
            }
            let _ = writeln!(out, "{indent}    ],");
            let _ = writeln!(out, "{indent}}};");
        } else if let Some(asset) = &child.asset {
            let _ = writeln!(
                out,
                "{indent}pub const {ident}: crate::Asset = crate::Asset {{ path: {:?}, bytes: include_bytes!({:?}) }};",
                asset.path, asset.embed_path
            );
        } else {
            let _ = writeln!(out, "{indent}pub mod {ident} {{");
            emit_node(out, child, depth + 1);
            let _ = writeln!(out, "{indent}}}");
        }
    }
}

/// Render the embedded module for a non-empty assets directory.
pub fn generate_embedded(assets_dir: &Path, files: &[String]) -> String {
    let tree = tree_from_files(assets_dir, files);
    let mut out = String::new();
    out.push_str(
        "// @generated by rosebed-assets/build.rs from the assets directory.\n\
         // Do not edit; run the rosebed-fetch-assets binary to refresh the assets.\n\n\
         pub const IS_STUB: bool = false;\n\n",
    );
    out.push_str(&emit(&tree));
    out
}

/// Render the fallback module used when the assets directory does not exist:
/// it declares no assets, so every embedded byte is empty and the crate still
/// compiles.
pub fn generate_stub() -> String {
    "// @generated by rosebed-assets/build.rs: no assets directory was found.\n\
     // Run the rosebed-fetch-assets binary (or point ROSEBED_ASSETS_DIR at one)\n\
     // to generate the real module.\n\
     pub const IS_STUB: bool = true;\n"
        .to_string()
}

/// Recursively collect the files under `dir` as sorted `/`-separated relative
/// paths. A missing directory yields an empty list; directory symlinks are not
/// followed.
pub fn collect_files(dir: &Path) -> Vec<String> {
    let mut files = Vec::new();
    collect_into(dir, "", &mut files);
    files.sort();
    files
}

fn collect_into(dir: &Path, prefix: &str, files: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            collect_into(&entry.path(), &path, files);
        } else if file_type.is_file() {
            files.push(path);
        }
    }
}

/// One line of the JSON manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestEntry {
    pub path: String,
    pub bytes: u64,
}

/// Render the JSON manifest written by `rosebed-fetch-assets --manifest`.
pub fn manifest_json(entries: &[ManifestEntry]) -> String {
    let mut out = String::from("{\n  \"assets\": [\n");
    for (index, entry) in entries.iter().enumerate() {
        let comma = if index + 1 == entries.len() { "" } else { "," };
        let _ = writeln!(
            out,
            "    {{ \"path\": {}, \"bytes\": {} }}{comma}",
            json_string(&entry.path),
            entry.bytes
        );
    }
    out.push_str("  ]\n}\n");
    out
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> TempDir {
            let path = std::env::temp_dir().join(format!(
                "rosebed-assets-test-{}-{}",
                std::process::id(),
                NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            TempDir(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn files(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| path.to_string()).collect()
    }

    #[test]
    fn identifiers_are_escaped_like_rust() {
        assert_eq!(ident_for("random"), "random");
        assert_eq!(ident_for("click2"), "click2");
        assert_eq!(ident_for("pack.mcmeta"), "pack_mcmeta");
        assert_eq!(ident_for("a-b"), "a_b");
        assert_eq!(ident_for("1foo"), "_1foo");
        assert_eq!(ident_for("type"), "r#type");
        assert_eq!(ident_for("try"), "r#try");
        assert_eq!(ident_for("self"), "self_");
        assert_eq!(ident_for("crate"), "crate_");
        assert_eq!(ident_for(""), "_");
        assert_eq!(ident_for("_"), "__");
    }

    #[test]
    fn sound_keys_strip_the_variant_number_and_extension() {
        assert_eq!(sound_key("random/click.ogg"), "random.click");
        assert_eq!(sound_key("mob/pig/say1.ogg"), "mob.pig.say");
        assert_eq!(sound_key("mob/pig/say12.ogg"), "mob.pig.say");
        assert_eq!(sound_key("step/grass1.ogg"), "step.grass");
        assert_eq!(sound_key("no_extension"), "no_extension");
    }

    #[test]
    fn manifest_tree_nests_assets_and_groups_sound_variants() {
        let paths = files(&[
            "newsound/random/click.ogg",
            "newsound/random/click2.ogg",
            "pack.mcmeta",
        ]);
        let tree = tree_from_files(Path::new("assets"), &paths);
        let generated = emit(&tree);

        assert!(generated.contains("pub mod newsound {"));
        assert!(generated.contains("pub mod random {"));
        assert!(generated.contains("pub const click_ogg: crate::Asset = crate::Asset {"));
        assert!(generated.contains("path: \"newsound/random/click.ogg\""));
        assert!(generated.contains("pub const pack_mcmeta: crate::Asset = crate::Asset {"));
        assert!(generated.contains("path: \"pack.mcmeta\""));

        assert!(generated.contains("pub mod sounds {"));
        assert!(generated.contains("pub const click: crate::Sound = crate::Sound {"));
        assert!(generated.contains("key: \"random.click\""));
        assert!(generated.contains("path: \"random/click.ogg\""));
        assert!(generated.contains("path: \"random/click2.ogg\""));
        // The variants are grouped under one Sound, in sorted file order.
        let sound_at = generated.find("pub const click: crate::Sound").unwrap();
        let first = generated[sound_at..].find("random/click.ogg").unwrap();
        let second = generated[sound_at..].find("random/click2.ogg").unwrap();
        assert!(first < second);
    }

    #[test]
    fn declarations_are_sorted_and_include_the_real_paths() {
        let temp = TempDir::new();
        fs::create_dir_all(temp.path().join("gui")).unwrap();
        fs::write(temp.path().join("gui").join("gui.png"), b"png").unwrap();
        fs::write(temp.path().join("terrain.png"), b"terrain").unwrap();

        let collected = collect_files(temp.path());
        assert_eq!(collected, files(&["gui/gui.png", "terrain.png"]));

        let generated = generate_embedded(temp.path(), &collected);
        assert!(generated.contains("pub const IS_STUB: bool = false;"));
        assert!(generated.contains("pub const terrain_png: crate::Asset = crate::Asset {"));
        assert!(generated.contains("pub mod gui {"));
        assert!(generated.contains("pub const gui_png: crate::Asset = crate::Asset {"));
        let embed = temp.path().join("terrain.png");
        assert!(generated.contains(&format!(
            "include_bytes!({:?})",
            embed.to_string_lossy().into_owned()
        )));
        // Sorted: gui/... comes before terrain.png.
        assert!(generated.find("pub mod gui").unwrap() < generated.find("terrain_png").unwrap());
    }

    #[test]
    fn collect_files_ignores_missing_directories() {
        assert!(collect_files(Path::new("definitely-not-a-real-dir")).is_empty());
    }

    #[test]
    fn stub_fallback_has_no_embedded_bytes() {
        let stub = generate_stub();
        assert!(stub.contains("pub const IS_STUB: bool = true;"));
        assert!(!stub.contains("include_bytes!"));
        assert!(!stub.contains("pub mod"));
    }

    #[test]
    fn empty_asset_tree_renders_nothing() {
        let tree = tree_from_files(Path::new("assets"), &[]);
        assert!(tree.is_empty());
        assert_eq!(emit(&tree), "");
    }

    #[test]
    fn manifest_json_escapes_and_keeps_order() {
        let entries = [
            ManifestEntry {
                path: "gui/gui.png".to_string(),
                bytes: 10,
            },
            ManifestEntry {
                path: "weird \"name\"\\x.png".to_string(),
                bytes: 20,
            },
        ];
        let json = manifest_json(&entries);
        let expected = "{\n  \"assets\": [\n    { \"path\": \"gui/gui.png\", \"bytes\": 10 },\n    { \"path\": \"weird \\\"name\\\"\\\\x.png\", \"bytes\": 20 }\n  ]\n}\n";
        assert_eq!(json, expected);
    }
}
