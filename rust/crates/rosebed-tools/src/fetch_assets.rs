//! Port of `tools/fetch_assets.zig`: fetch the b1.7.3 client jar and asset
//! index from Mojang, extract the jar into `src/assets`, download every sound
//! resource into its embedded/streamed pool and generate `src/assets/root.zig`.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::shim::delete_tree;
use crate::shim::hash::sha1_hex;
use crate::shim::http::{self, Client};
use crate::shim::json;
use crate::shim::zip::{self, ExtractOptions, MAX_PATH_BYTES};

const VERSION_ID: &str = "b1.7.3";
const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const RESOURCE_URL: &str = "https://resources.download.minecraft.net/";
const DEST_DIR: &str = "src/assets";

#[derive(Debug)]
pub enum Error {
    HttpRequestFailed,
    VersionNotFound,
    ChecksumMismatch,
    MissingResourceDir,
    Json(json::Error),
    Io(std::io::Error),
    Zip(zip::Error),
}

impl From<json::Error> for Error {
    fn from(error: json::Error) -> Error {
        Error::Json(error)
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Error {
        Error::Io(error)
    }
}

impl From<zip::Error> for Error {
    fn from(error: zip::Error) -> Error {
        Error::Zip(error)
    }
}

impl From<http::Error> for Error {
    fn from(_: http::Error) -> Error {
        Error::HttpRequestFailed
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::HttpRequestFailed => write!(f, "HTTP request failed"),
            Error::VersionNotFound => write!(f, "version not found in manifest"),
            Error::ChecksumMismatch => write!(f, "checksum mismatch"),
            Error::MissingResourceDir => write!(f, "missing resource directory argument"),
            Error::Json(error) => write!(f, "{error}"),
            Error::Io(error) => write!(f, "{error}"),
            Error::Zip(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for Error {}

fn find_version_url(manifest_json: &[u8]) -> Result<String, Error> {
    let parsed = json::parse(manifest_json)?;

    let versions = parsed.get("versions").unwrap().array().unwrap();
    for v in versions {
        let id = v.get("id").unwrap().string().unwrap();
        if id == VERSION_ID {
            return Ok(v.get("url").unwrap().string().unwrap().to_string());
        }
    }
    Err(Error::VersionNotFound)
}

struct ClientDownload {
    url: String,
    sha1: String,
}

fn find_client_download(version_json: &[u8]) -> Result<ClientDownload, Error> {
    let parsed = json::parse(version_json)?;

    let client_obj = parsed
        .get("downloads")
        .unwrap()
        .get("client")
        .unwrap();
    Ok(ClientDownload {
        url: client_obj.get("url").unwrap().string().unwrap().to_string(),
        sha1: client_obj.get("sha1").unwrap().string().unwrap().to_string(),
    })
}

fn find_asset_index_url(version_json: &[u8]) -> Result<String, Error> {
    let parsed = json::parse(version_json)?;

    let index_obj = parsed.get("assetIndex").unwrap();
    Ok(index_obj.get("url").unwrap().string().unwrap().to_string())
}

#[derive(Clone, Debug)]
struct Resource {
    path: String,
    hash: String,
    size: u64,
    pool: Pool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pool {
    Embedded,
    Streamed,
}

fn pool_for(path: &str) -> Option<Pool> {
    let slash = path.find('/')?;
    let prefix = &path[..slash];
    if prefix == "newsound" {
        return Some(Pool::Embedded);
    }
    if prefix == "music" || prefix == "newmusic" {
        return Some(Pool::Streamed);
    }
    if prefix == "streaming" {
        return Some(Pool::Streamed);
    }
    None
}

fn find_resources(index_json: &[u8]) -> Result<Vec<Resource>, Error> {
    let parsed = json::parse(index_json)?;

    let mut list: Vec<Resource> = Vec::new();

    let objects = parsed.get("objects").unwrap().object().unwrap();
    for (path, value) in objects {
        if !path.ends_with(".ogg") {
            continue;
        }
        let Some(pool) = pool_for(path) else {
            continue;
        };
        if pool == Pool::Embedded && is_unported_sound(path) {
            continue;
        }
        list.push(Resource {
            path: path.clone(),
            hash: value.get("hash").unwrap().string().unwrap().to_string(),
            size: value.get("size").unwrap().integer().unwrap() as u64,
            pool,
        });
    }

    // `std.mem.sort(Resource, list.items, {}, Resource.lessThan)`.
    list.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(list)
}

fn up_to_date(dir: &Path, resource: &Resource) -> bool {
    match fs::metadata(dir.join(&resource.path)) {
        Ok(stat) => stat.len() == resource.size,
        Err(_) => false,
    }
}

fn fetch_resource(client: &mut Client, dir: &Path, resource: &Resource) -> Result<(), Error> {
    if up_to_date(dir, resource) {
        return Ok(());
    }

    let url = format!(
        "{RESOURCE_URL}{}/{}",
        &resource.hash[..2],
        resource.hash
    );

    let bytes = http::fetch_alloc(client, &url)?;

    let mut actual_hex = [0u8; 40];
    sha1_hex(&bytes, &mut actual_hex);
    if actual_hex.as_slice() != resource.hash.as_bytes() {
        return Err(Error::ChecksumMismatch);
    }

    let target = dir.join(&resource.path);
    if let Some(parent) = target.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(&target, &bytes)?;
    Ok(())
}

const SOUND_NAMESPACE: &str = "sounds";

const UNPORTED_SOUND_DIRS: [&str; 7] = [
    "newsound/mob/blaze/",
    "newsound/mob/cat/",
    "newsound/mob/endermen/",
    "newsound/mob/irongolem/",
    "newsound/mob/magmacube/",
    "newsound/mob/silverfish/",
    "newsound/mob/zombie/",
];

fn is_unported_sound(path: &str) -> bool {
    UNPORTED_SOUND_DIRS
        .iter()
        .any(|prefix| path.starts_with(prefix))
}

fn sound_key(name: &str) -> String {
    let mut end = name.find('.').unwrap_or(name.len());
    while end > 0 && name.as_bytes()[end - 1].is_ascii_digit() {
        end -= 1;
    }
    name[..end].replace('/', ".")
}

#[derive(Default)]
struct Node {
    children: HashMap<String, Box<Node>>,
    embed_path: Option<String>,
    decl_path: Option<String>,
    sound_key: Option<String>,
    variants: Vec<Variant>,
}

struct Variant {
    decl_path: String,
    embed_path: String,
}

impl Node {
    fn new() -> Node {
        Node::default()
    }
}

fn reach<'a>(node: &'a mut Node, tree_path: &str) -> &'a mut Node {
    let (name, rest) = match tree_path.find('/') {
        Some(at) => (&tree_path[..at], Some(&tree_path[at + 1..])),
        None => (tree_path, None),
    };
    let child = node
        .children
        .entry(name.to_string())
        .or_insert_with(|| Box::new(Node::new()));
    match rest {
        Some(rest) => reach(child, rest),
        None => child,
    }
}

fn insert(root: &mut Node, tree_path: &str, decl_path: &str, embed_path: &str) {
    let leaf = reach(root, tree_path);
    leaf.embed_path = Some(embed_path.to_string());
    leaf.decl_path = Some(decl_path.to_string());
}

fn insert_sound(root: &mut Node, key: &str, decl_path: &str, embed_path: &str) {
    let tree_path = format!("{SOUND_NAMESPACE}/{key}").replace('.', "/");
    let leaf = reach(root, &tree_path);
    leaf.sound_key = Some(key.to_string());
    leaf.variants.push(Variant {
        decl_path: decl_path.to_string(),
        embed_path: embed_path.to_string(),
    });
}

fn ident_for(name: &str) -> String {
    let buf: String = name
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || byte == b'_' {
                byte as char
            } else {
                '_'
            }
        })
        .collect();
    if is_valid_id(&buf) && !is_primitive(&buf) {
        return buf;
    }
    format!("@\"{buf}\"")
}

/// Mirrors `std.zig.isValidId`: a plain identifier that is not a keyword.
fn is_valid_id(name: &str) -> bool {
    if name.is_empty() || name == "_" {
        return false;
    }
    let mut bytes = name.bytes();
    let first = bytes.next().unwrap();
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    if !bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_') {
        return false;
    }
    !ZIG_KEYWORDS.contains(&name)
}

const ZIG_KEYWORDS: &[&str] = &[
    "addrspace",
    "align",
    "allowzero",
    "and",
    "anyframe",
    "anytype",
    "asm",
    "async",
    "await",
    "break",
    "callconv",
    "catch",
    "comptime",
    "const",
    "continue",
    "defer",
    "else",
    "enum",
    "errdefer",
    "error",
    "export",
    "extern",
    "fn",
    "for",
    "if",
    "inline",
    "linksection",
    "noalias",
    "noinline",
    "nosuspend",
    "opaque",
    "or",
    "orelse",
    "packed",
    "pub",
    "resume",
    "return",
    "struct",
    "suspend",
    "switch",
    "test",
    "threadlocal",
    "try",
    "union",
    "unreachable",
    "usingnamespace",
    "var",
    "volatile",
    "while",
];

/// Mirrors `std.zig.primitives.isPrimitive`: builtin type names.
fn is_primitive(name: &str) -> bool {
    const FIXED: &[&str] = &[
        "anyerror",
        "anyframe",
        "anyopaque",
        "bool",
        "c_char",
        "c_int",
        "c_long",
        "c_longdouble",
        "c_longlong",
        "c_short",
        "c_uint",
        "c_ulong",
        "c_ulonglong",
        "c_ushort",
        "comptime_float",
        "comptime_int",
        "f128",
        "f16",
        "f32",
        "f64",
        "f80",
        "isize",
        "noreturn",
        "type",
        "usize",
        "void",
    ];
    if FIXED.contains(&name) {
        return true;
    }
    // Arbitrary-width integer types: i<N> / u<N>.
    let rest = match name.as_bytes().first() {
        Some(b'i' | b'u') => &name[1..],
        _ => return false,
    };
    !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit())
}

fn emit(out: &mut String, node: &Node, depth: usize) {
    let mut names: Vec<&str> = node.children.keys().map(String::as_str).collect();
    // `std.mem.sort([]const u8, names, {}, lessThanName)`.
    names.sort();

    for name in names {
        let child = &node.children[name];
        out.push_str(&" ".repeat(depth * 4));
        let ident = ident_for(name);
        if let Some(key) = &child.sound_key {
            let _ = write!(
                out,
                "pub const {ident}: Sound = .{{ .key = \"{key}\", .variants = &.{{\n"
            );
            for variant in &child.variants {
                out.push_str(&" ".repeat((depth + 1) * 4));
                let _ = writeln!(
                    out,
                    ".{{ .path = \"{}\", .bytes = @embedFile(\"{}\") }},",
                    variant.decl_path, variant.embed_path
                );
            }
            out.push_str(&" ".repeat(depth * 4));
            out.push_str("} };\n");
        } else if let Some(embed_path) = &child.embed_path {
            let _ = writeln!(
                out,
                "pub const {ident}: Asset = .{{ .path = \"{}\", .bytes = @embedFile(\"{}\") }};",
                child.decl_path.as_ref().unwrap(),
                embed_path
            );
        } else {
            let _ = writeln!(out, "pub const {ident} = struct {{");
            emit(out, child, depth + 1);
            out.push_str(&" ".repeat(depth * 4));
            out.push_str("};\n");
        }
    }
}

fn write_manifest(
    assets_dir: &Path,
    names: &[String],
    sounds: &[Resource],
) -> Result<(), Error> {
    let mut root = Node::new();
    for path in names {
        insert(&mut root, path, path, path);
    }
    for sound in sounds {
        let slash = sound.path.find('/').unwrap();
        let name = &sound.path[slash + 1..];
        insert_sound(&mut root, &sound_key(name), name, &sound.path);
    }

    let mut out = String::new();

    out.push_str(
        "pub const Asset = struct { path: []const u8, bytes: []const u8 };\n\
         pub const Sound = struct { key: []const u8, variants: []const Asset };\n\n",
    );

    emit(&mut out, &root, 0);

    fs::write(assets_dir.join("root.zig"), out.as_bytes())?;
    Ok(())
}

pub fn main(args: &[String]) -> Result<(), Error> {
    let mut client = Client::init();

    let manifest_body = http::fetch_alloc(&mut client, MANIFEST_URL)?;

    let version_url = find_version_url(&manifest_body)?;

    let version_body = http::fetch_alloc(&mut client, &version_url)?;

    let download = find_client_download(&version_body)?;

    let jar_bytes = http::fetch_alloc(&mut client, &download.url)?;

    let mut actual_hex = [0u8; 40];
    sha1_hex(&jar_bytes, &mut actual_hex);
    if actual_hex.as_slice() != download.sha1.as_bytes() {
        return Err(Error::ChecksumMismatch);
    }

    let tmp_dir = Path::new(".zig-cache/tmp");
    fs::create_dir_all(tmp_dir)?;

    let jar_name = "fetched-client.jar";
    fs::write(tmp_dir.join(jar_name), &jar_bytes)?;

    delete_tree(Path::new(DEST_DIR))?;
    fs::create_dir_all(DEST_DIR)?;

    let jar_path = tmp_dir.join(jar_name);
    let mut jar_file = File::open(&jar_path)?;

    let mut names: Vec<String> = Vec::new();
    let mut iter = zip::Iterator::init(&mut jar_file)?;
    let mut filename_buf = [0u8; MAX_PATH_BYTES];
    while let Some(entry) = iter.next() {
        let filename_len = entry.filename_len;
        jar_file.seek(SeekFrom::Start(
            entry.header_zip_offset + zip::CENTRAL_DIRECTORY_FILE_HEADER_SIZE,
        ))?;
        jar_file.read_exact(&mut filename_buf[..filename_len])?;
        let name = String::from_utf8_lossy(&filename_buf[..filename_len]).into_owned();
        if name.ends_with(".class") {
            continue;
        }

        names.push(name);
        entry.extract(
            &mut jar_file,
            ExtractOptions {},
            &mut filename_buf,
            Path::new(DEST_DIR),
        )?;
    }
    fs::remove_file(&jar_path)?;

    let index_url = find_asset_index_url(&version_body)?;

    let index_body = http::fetch_alloc(&mut client, &index_url)?;

    let resources = find_resources(&index_body)?;

    let resource_root = args.get(1).ok_or(Error::MissingResourceDir)?;

    fs::create_dir_all(resource_root)?;

    let mut embedded: Vec<Resource> = Vec::new();

    for (done, resource) in resources.iter().enumerate() {
        let dir = match resource.pool {
            Pool::Embedded => Path::new(DEST_DIR),
            Pool::Streamed => Path::new(resource_root),
        };
        fetch_resource(&mut client, dir, resource)?;
        if resource.pool == Pool::Embedded {
            embedded.push(resource.clone());
        }
        eprintln!(
            "info: resource {}/{} {}",
            done + 1,
            resources.len(),
            resource.path
        );
    }

    write_manifest(Path::new(DEST_DIR), &names, &embedded)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_beta_version_url() {
        let manifest = br#"{"versions": [
            {"id": "1.21", "url": "https://example/1.21.json"},
            {"id": "b1.7.3", "url": "https://example/b1.7.3.json"}
        ]}"#;
        assert_eq!(find_version_url(manifest).unwrap(), "https://example/b1.7.3.json");
    }

    #[test]
    fn missing_version_is_an_error() {
        let manifest = br#"{"versions": [{"id": "1.21", "url": "https://example/1.21.json"}]}"#;
        assert!(matches!(find_version_url(manifest), Err(Error::VersionNotFound)));
    }

    #[test]
    fn reads_client_download_and_asset_index() {
        let version = br#"{
            "downloads": { "client": { "url": "https://example/client.jar", "sha1": "abcd" } },
            "assetIndex": { "url": "https://example/index.json" }
        }"#;
        let download = find_client_download(version).unwrap();
        assert_eq!(download.url, "https://example/client.jar");
        assert_eq!(download.sha1, "abcd");
        assert_eq!(find_asset_index_url(version).unwrap(), "https://example/index.json");
    }

    #[test]
    fn pool_for_matches_the_asset_prefixes() {
        assert_eq!(pool_for("newsound/random/click.ogg"), Some(Pool::Embedded));
        assert_eq!(pool_for("music/calm1.ogg"), Some(Pool::Streamed));
        assert_eq!(pool_for("newmusic/calm1.ogg"), Some(Pool::Streamed));
        assert_eq!(pool_for("streaming/song.ogg"), Some(Pool::Streamed));
        assert_eq!(pool_for("sound/random/click.ogg"), None);
        assert_eq!(pool_for("newsound"), None);
    }

    #[test]
    fn find_resources_keeps_only_pooled_ogg_files_sorted() {
        let index = br#"{"objects": {
            "newsound/random/click.ogg": {"hash": "aa", "size": 1},
            "newsound/mob/zombie/say1.ogg": {"hash": "bb", "size": 2},
            "music/calm1.ogg": {"hash": "cc", "size": 3},
            "sound/random/click.ogg": {"hash": "dd", "size": 4},
            "newsound/random/click.txt": {"hash": "ee", "size": 5}
        }}"#;
        let resources = find_resources(index).unwrap();
        let paths: Vec<&str> = resources.iter().map(|r| r.path.as_str()).collect();
        assert_eq!(paths, ["music/calm1.ogg", "newsound/random/click.ogg"]);
        assert_eq!(resources[1].size, 1);
        assert_eq!(resources[1].pool, Pool::Embedded);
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
    fn identifiers_are_escaped_like_zig() {
        assert_eq!(ident_for("random"), "random");
        assert_eq!(ident_for("click2"), "click2");
        assert_eq!(ident_for("break"), "@\"break\"");
        assert_eq!(ident_for("u8"), "@\"u8\"");
        assert_eq!(ident_for("1foo"), "@\"1foo\"");
        assert_eq!(ident_for("a-b"), "a_b");
        assert_eq!(ident_for(""), "@\"\"");
    }

    #[test]
    fn manifest_emits_nested_assets_and_grouped_sound_variants() {
        let temp = std::env::temp_dir().join(format!(
            "rosebed-tools-manifest-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&temp);
        fs::create_dir_all(&temp).unwrap();

        let names = vec![
            "newsound/random/click.ogg".to_string(),
            "pack.mcmeta".to_string(),
        ];
        let sounds = vec![
            Resource {
                path: "newsound/random/click.ogg".to_string(),
                hash: "aa".to_string(),
                size: 1,
                pool: Pool::Embedded,
            },
            Resource {
                path: "newsound/random/click2.ogg".to_string(),
                hash: "bb".to_string(),
                size: 2,
                pool: Pool::Embedded,
            },
        ];
        write_manifest(&temp, &names, &sounds).unwrap();
        let generated = fs::read_to_string(temp.join("root.zig")).unwrap();
        fs::remove_dir_all(&temp).unwrap();

        assert!(generated.starts_with(
            "pub const Asset = struct { path: []const u8, bytes: []const u8 };\npub const Sound = struct { key: []const u8, variants: []const Asset };\n\n"
        ));
        assert!(generated.contains("pub const newsound = struct {\n"));
        assert!(generated.contains("pub const random = struct {\n"));
        assert!(generated.contains(
            "pub const click: Sound = .{ .key = \"random.click\", .variants = &.{\n"
        ));
        assert!(generated.contains(
            "    .{ .path = \"random/click.ogg\", .bytes = @embedFile(\"newsound/random/click.ogg\") },"
        ));
        assert!(generated.contains(
            "    .{ .path = \"random/click2.ogg\", .bytes = @embedFile(\"newsound/random/click2.ogg\") },"
        ));
        assert!(generated.contains(
            "pub const pack_mcmeta: Asset = .{ .path = \"pack.mcmeta\", .bytes = @embedFile(\"pack.mcmeta\") };"
        ));
    }
}
