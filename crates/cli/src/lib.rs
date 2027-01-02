//! The `adv` command line tool as a library: the binary prints to the real terminal, the
//! console of the Tools tab calls [`run_args`] with captured buffers.
//! `adv` command line tool of Allods Data Viewer.
macro_rules! say {
    ($w:expr, $($a:tt)*) => {{
        let _ = writeln!($w, $($a)*);
    }};
}

use adv_core::db::{Database, inflate_db, parse_db};
use adv_core::extract::{ExtractOptions, Outcome, extract_entry};
use adv_core::fsb::{parse_bank, unwrap_bank};
use adv_core::loc::{LocFile, LocItem, read_loc};
use adv_core::texture::{Dxt, Level, decode_dxt, level_dims, read_levels, write_dds, write_png};
use adv_core::xdb::TextureDesc;
use adv_core::{Entry, Layer, Limits, PakArchive};
use clap::{Parser, Subcommand};

mod batch;
mod fs;
mod hex;
mod hex_carve;
mod manifest;
mod proc;
mod watch;
mod work;
pub use fs::FsCommand;
pub use hex::HexCommand;
pub use manifest::ManifestCommand;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
pub use work::{WorkCommand, set_saved_work_dir, work_dir};

/// Inspect and extract resources from game archives.
#[derive(Parser)]
#[command(name = "adv", version, about)]
#[allow(missing_docs)]
pub struct Cli {
    /// The subcommand to run; `None` prints the banner.
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
/// The top-level commands of the `adv` tool.
#[allow(missing_docs)]
pub enum Command {
    /// Show summary information about a `.pak` archive.
    Info {
        /// Archive to inspect.
        pak: PathBuf,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// Show the directory tree of a `.pak` archive with file counts and guessed file kinds.
    Tree {
        /// Archive to show.
        pak: PathBuf,
        /// Start at this directory (use `/` between names).
        #[arg(long, default_value = "")]
        dir: String,
        /// How many directory levels to print.
        #[arg(long, default_value_t = 2)]
        depth: usize,
    },
    /// List the entries of a `.pak` archive.
    List {
        /// Archive to list.
        pak: PathBuf,
        /// Only entries matching this pattern (`*` matches any characters).
        #[arg(long)]
        filter: Option<String>,
        /// Show size, packed size, CRC32 and method.
        #[arg(long)]
        long: bool,
        /// Sort by `name` or `size`.
        #[arg(long, default_value = "name")]
        sort: String,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// Check the CRC32 of every entry in a `.pak` or in all `.pak` files of a folder.
    Verify {
        /// Archive or folder.
        path: PathBuf,
    },
    /// List the blobs (id, offset, size) of a geometry, animation or map chunk file.
    Blobs {
        /// File (zlib compressed or already inflated).
        file: PathBuf,
    },
    /// Survey a client folder: files by kind and type (also inside archives), `game.version`,
    /// `client.version` and `Version.pak`. `Mods`, `Cache` and `Logs` are left out.
    Census {
        /// Client folder.
        folder: PathBuf,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// Compare the file lists of two `game.version` files (two client versions): files added,
    /// removed and changed.
    VersionDiff {
        /// The older `game.version`.
        a: PathBuf,
        /// The newer `game.version`.
        b: PathBuf,
    },
    /// Compare two client folders (or two `.pak` files) by the catalogues of their archives:
    /// archives added, removed and changed, and with `--paths` the files inside.
    Diff {
        /// The older client folder or `.pak`.
        a: PathBuf,
        /// The newer client folder or `.pak`.
        b: PathBuf,
        /// List the added, removed and changed files of every changed archive.
        #[arg(long)]
        paths: bool,
        /// With `--paths`: at most this many files per archive (0 means all).
        #[arg(long, default_value_t = 50)]
        limit: usize,
        /// Compare every `.pak` on its own. By default `Name.pak` and its parts `Name_1.pak`,
        /// `Name_2.pak` ... count as one archive, because a client update moves files into parts.
        #[arg(long)]
        per_archive: bool,
        /// Compare the files themselves by SHA-256 instead of the catalogues of the archives: a
        /// different size is a difference at once, files of the same size are hashed. Only `.pak`
        /// files unless `--all-files`; the hashed files are read completely.
        #[arg(long, conflicts_with_all = ["paths", "per_archive"])]
        sums: bool,
        /// With `--sums`: every file below the folders, not only the `.pak` archives.
        #[arg(long, requires = "sums")]
        all_files: bool,
    },
    /// Check a game folder (or a `.pak`): does it open, are the archives readable, is the game
    /// version known, is the external audio decoder available. Every problem names its fix.
    Doctor {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long)]
        json: bool,
        /// Also compare the folder with a checksum manifest (`adv manifest create`); reads every file.
        #[arg(long)]
        manifest: Option<PathBuf>,
    },
    /// Run many commands from one plan file (JSON), one after another.
    Batch {
        /// The plan: a list of steps, or `{"vars": {...}, "steps": [...]}`.
        plan: PathBuf,
        /// Go on after a step that fails (default: stop there).
        #[arg(long)]
        keep_going: bool,
        /// Only list the steps with their variables replaced.
        #[arg(long)]
        dry_run: bool,
    },
    /// Show or set the work folder: where results go when no `-o` is given.
    Work {
        #[command(subcommand)]
        command: Option<WorkCommand>,
    },
    /// Look at the memory of a running process, read-only: modules, regions, strings, stack,
    /// dumps and minidumps for other analysers (Windows; Linux through /proc).
    Proc {
        #[command(subcommand)]
        command: proc::ProcCommand,
    },
    /// Watch a folder and report what is added, changed or removed (and check changed `.pak`
    /// files); stops after `--count` reports or `--timeout` seconds.
    Watch {
        /// The folder to watch (everything below it).
        folder: PathBuf,
        /// Seconds between looks (default 2).
        #[arg(long, default_value_t = 2.0)]
        interval: f64,
        /// Stop after this many reports (default: no limit, the timeout ends it).
        #[arg(long)]
        count: Option<u32>,
        /// Stop after this many seconds (default 600).
        #[arg(long, default_value_t = 600)]
        timeout: u64,
        /// Read every entry of an added or changed `.pak` and report problems.
        #[arg(long)]
        verify: bool,
    },
    /// Write everything of one kind below a folder (also inside `.pak` archives) into a new
    /// folder with the sub-folders repeated; nothing is replaced, game files are only read.
    ExportAll {
        /// The client folder (or any folder with data).
        folder: PathBuf,
        /// The virtual folder inside it ("" for the whole client).
        path: String,
        /// What to write: `raw`, `png`, `dds` (textures), `glb`, `obj` (models), `video` or `avi`.
        #[arg(long, default_value = "raw")]
        mode: String,
        /// The folder the new folder is made in.
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Folder commands of a shell (list, mkdir, move/rename, copy); never deletes.
    Fs {
        #[command(subcommand)]
        command: FsCommand,
    },
    /// Checksum manifests: list a folder with SHA-256 and check it later against that list.
    Manifest {
        #[command(subcommand)]
        command: ManifestCommand,
    },
    /// Read a `.bev` FMOD event project: project name, wave banks, categories and the names found
    /// in it. `--unpack` writes the inflated file; `--json` prints a document.
    Bev {
        /// The `.bev` file (zlib compressed or already inflated).
        file: PathBuf,
        /// Print a JSON document instead of text.
        #[arg(long)]
        json: bool,
        /// Write the unpacked file to this path (an existing file is refused without `--overwrite`).
        #[arg(long, value_name = "PATH")]
        unpack: Option<PathBuf>,
        /// Replace files that already exist.
        #[arg(long)]
        overwrite: bool,
        /// Name the sound definitions this FMOD event plays (`Group/Event`), closest first.
        #[arg(long, value_name = "EVENT")]
        event: Option<String>,
    },
    /// Read an animation clip (`X.(SkeletalAnimation).bin`): frame rate, frames, bone names and
    /// the material tracks (texture scrolling, transparency). `--json` for a document.
    Anim {
        /// Clip `.bin` file (zlib compressed or already inflated).
        file: PathBuf,
        /// Print a JSON document instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Read a particle effect (`X.(ParticleAnimation).bin`): sprites, emitters, their particles
    /// and the frames they live at. `--json` for a document with the particles alive per frame.
    Fx {
        #[command(subcommand)]
        command: FxCommand,
    },
    /// Read model geometry (`X.(Geometry).bin`): info and OBJ export.
    Geom {
        #[command(subcommand)]
        command: GeomCommand,
    },
    /// Inspect resource databases (`pack.bin` and similar, 64-bit V2 layout).
    /// Research: dump a database record by name substring — record head bytes and every
    /// pointer fix that lands inside, with the resource names the values resolve to
    DumpRecord {
        /// `pack.bin`, packed or inflated
        file: PathBuf,
        /// Case-insensitive substring of the resource name
        name: String,
        /// How many bytes of the record head to dump
        #[arg(long, default_value_t = 256)]
        bytes: usize,
    },
    /// Find files by kind, name, size and (textures) width and height, also inside archives.
    Query {
        /// Client folder or data folder.
        folder: PathBuf,
        /// Where to start inside it (a folder or an archive); default: everything.
        #[arg(long, default_value = "")]
        under: String,
        /// `model`, `texture`, `animation`, `audio`, `video`, `text`, `database` or `other`.
        #[arg(long)]
        kind: Option<String>,
        /// Name pattern, `*` is any run of characters.
        #[arg(long)]
        name: Option<String>,
        /// Smallest and largest file size in bytes.
        #[arg(long)]
        min_size: Option<u64>,
        #[arg(long)]
        max_size: Option<u64>,
        /// Texture size limits in pixels (they select textures only).
        #[arg(long)]
        min_width: Option<u32>,
        #[arg(long)]
        max_width: Option<u32>,
        #[arg(long)]
        min_height: Option<u32>,
        #[arg(long)]
        max_height: Option<u32>,
        /// Model limits: vertices and triangles (they select models only).
        #[arg(long)]
        min_vertices: Option<u32>,
        #[arg(long)]
        max_vertices: Option<u32>,
        #[arg(long)]
        min_triangles: Option<u32>,
        #[arg(long)]
        max_triangles: Option<u32>,
        /// Stop after this many files.
        #[arg(long, default_value_t = 100)]
        limit: usize,
        /// `text` or `json`.
        #[arg(long, default_value = "text")]
        format: String,
    },
    /// What a model refers to: its parts and the texture files each one uses (text, JSON or DOT).
    Deps {
        /// Client folder (the one holding `data/Packs` or `Packs`, or a folder of unpacked data).
        folder: PathBuf,
        /// The model inside it, for example `Data.pak/Models/x.(Geometry).bin`; with
        /// `--reverse` a texture file instead.
        model: String,
        /// `text`, `json` or `dot` (Graphviz; not with `--reverse`).
        #[arg(long, default_value = "text")]
        format: String,
        /// The other way round: the models and parts that use this texture.
        #[arg(long)]
        reverse: bool,
        /// With `--reverse`: where to look for models (default: everything).
        #[arg(long, default_value = "")]
        under: String,
        /// With `--reverse`: stop after this many uses.
        #[arg(long, default_value_t = 200)]
        limit: usize,
    },
    /// Texture-binding coverage of a client folder: model elements of the database vs the
    /// diffuse texture files that actually exist in its archives
    BindCoverage {
        /// Client folder (the one holding `data/Packs` or `Packs`)
        folder: PathBuf,
        /// Print up to this many missing texture names
        #[arg(long, default_value_t = 20)]
        samples: usize,
    },
    /// A ship of Cloud Pirates as the database assembles it: parts and the slots they attach
    /// to, clips, paint jobs, effects and sounds (text or JSON); without a name lists the ships
    Vessel {
        /// Client folder (the one holding `data/Packs` or `Packs`)
        folder: PathBuf,
        /// The `VesselResource` to show (resource name or a part of it), for example `Ship1`
        name: Option<String>,
        /// Print a JSON document instead of the listing
        #[arg(long)]
        json: bool,
        /// Export the ship into DIR: `<name>.glb`, `manifest.json`, `import_ship.py` (Blender),
        /// `sounds/` (WAV) and `fx/` (JSON)
        #[arg(long, value_name = "DIR")]
        export: Option<PathBuf>,
        /// A visual state whose textures the parts use (for example `Color_02`)
        #[arg(long, value_name = "STATE")]
        paint: Option<String>,
        /// Replace the files of an earlier export
        #[arg(long)]
        overwrite: bool,
        /// Assemble only this equipment item (repeat the option; default: all items); with
        /// `--glb` or `--export`
        #[arg(long = "item", value_name = "ITEM")]
        items: Vec<String>,
        /// Write only the assembled model as a binary glTF file (no manifest, sounds or effects)
        #[arg(long, value_name = "FILE")]
        glb: Option<PathBuf>,
    },
    Db {
        #[command(subcommand)]
        command: DbCommand,
    },
    /// Inspect and export sound banks (`.fsb`, `.bsb`).
    Audio {
        #[command(subcommand)]
        command: AudioCommand,
    },
    /// Inspect and convert texture `.bin` files.
    Tex {
        #[command(subcommand)]
        command: TexCommand,
    },
    /// Byte-level tools for any file or archive entry: dump, find, strings, entropy, signatures,
    /// the data inspector, checksums, cut a range out and compare two inputs.
    Hex {
        #[command(subcommand)]
        command: HexCommand,
    },
    /// Work with `.loc` localization files.
    Loc {
        #[command(subcommand)]
        command: LocCommand,
    },
    /// Search texts and keys in `.loc` files (a file, or a folder with `.loc` and `.pak` files).
    Search {
        /// File or folder to search.
        path: PathBuf,
        /// Text to look for (case-insensitive).
        query: String,
        /// Search keys instead of texts.
        #[arg(long)]
        keys: bool,
        /// Stop after this many matches.
        #[arg(long, default_value_t = 100)]
        limit: usize,
    },
    /// Write a new `.pak` from an `extract-all` folder and the original archive.
    Pack {
        /// Folder made by `extract-all`.
        folder: PathBuf,
        /// The original archive; unchanged entries are copied from it.
        #[arg(long)]
        source: PathBuf,
        /// New archive; never overwritten.
        #[arg(short, long)]
        output: PathBuf,
        /// Allow writing inside a client `data/Packs` folder.
        #[arg(long)]
        i_know: bool,
    },
    /// Unpack a whole `.pak` with a manifest of its directory, for later packing.
    ExtractAll {
        /// Archive to read.
        pak: PathBuf,
        /// New folder for `files/` and `manifest.json`; must not exist.
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Run `extract-all` and `pack` on a copy and compare the result with the original.
    VerifyRoundtrip {
        /// Archive to check; it is never modified.
        pak: PathBuf,
        /// Folder for the work files; it is created here and removed at the end.
        #[arg(long)]
        keep: Option<PathBuf>,
    },
    /// Extract entries from a `.pak` archive into a folder.
    Extract {
        /// Archive to read.
        pak: PathBuf,
        /// Folder to write into.
        #[arg(short, long)]
        output: PathBuf,
        /// Only entries matching this pattern (`*` matches any characters).
        #[arg(long)]
        filter: Option<String>,
        /// Keep the extra zlib layer instead of removing it.
        #[arg(long)]
        raw: bool,
        /// Replace files that already exist.
        #[arg(long)]
        overwrite: bool,
        /// Write all files into one folder, ignoring paths.
        #[arg(long)]
        flat: bool,
    },
}

#[derive(Subcommand)]
#[allow(missing_docs)]
pub enum FxCommand {
    /// Read a particle effect: sprites, emitters, their particles and the frames they live at.
    Info {
        /// Effect `.bin` file (zlib compressed or already inflated).
        file: PathBuf,
        /// Print a JSON document instead of text.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
#[allow(missing_docs)]
pub enum GeomCommand {
    /// Show vertex and triangle counts and the guessed vertex size.
    Info {
        /// Geometry `.bin` file (zlib compressed or already inflated).
        file: PathBuf,
        /// Vertex size in bytes instead of the guess (24, 28, 32 or 36).
        #[arg(long)]
        stride: Option<usize>,
    },
    /// Write the mesh as a binary glTF 2.0 file (`.glb`): positions, UVs, triangles.
    Glb {
        /// Geometry `.bin` file (zlib compressed or already inflated).
        file: PathBuf,
        /// Output `.glb` file (an existing file is refused without `--overwrite`).
        #[arg(short, long)]
        output: PathBuf,
        /// Replace files that already exist.
        #[arg(long)]
        overwrite: bool,
        /// Vertex size in bytes instead of the guess (24, 28, 32 or 36).
        #[arg(long)]
        stride: Option<usize>,
        /// A `.(SkeletalAnimation).bin` clip of the same model to add as a glTF animation.
        #[arg(long)]
        anim: Option<PathBuf>,
    },
    /// Write the mesh as Wavefront OBJ (positions, UVs, triangles).
    /// Draw the UV unwrap (every triangle in the unit square) as a PNG: how the texture lies
    /// on the model.
    Uv {
        /// Geometry `.bin` file (zlib compressed or already inflated).
        file: PathBuf,
        /// Output `.png` file (an existing file is refused without `--overwrite`).
        #[arg(short, long)]
        output: PathBuf,
        /// Side of the square picture in pixels (1 to 8192).
        #[arg(long, default_value_t = 1024)]
        size: u32,
        /// Replace files that already exist.
        #[arg(long)]
        overwrite: bool,
        /// Vertex size in bytes instead of the guess (24, 28, 32 or 36).
        #[arg(long)]
        stride: Option<usize>,
    },
    Obj {
        /// Geometry `.bin` file (zlib compressed or already inflated).
        file: PathBuf,
        /// Output `.obj` file (an existing file is refused without `--overwrite`).
        #[arg(short, long)]
        output: PathBuf,
        /// Replace files that already exist.
        #[arg(long)]
        overwrite: bool,
        /// Vertex size in bytes instead of the guess (24, 28, 32 or 36).
        #[arg(long)]
        stride: Option<usize>,
    },
}

#[derive(Subcommand)]
#[allow(missing_docs)]
pub enum DbCommand {
    /// Print the `VisualItem` records of a 7.0 database as JSON.
    VisualItem {
        /// `pack.bin`, packed or inflated.
        file: PathBuf,
        /// Wildcard on the resource name.
        #[arg(long)]
        filter: Option<String>,
    },
    /// Print the `Geometry` records of a 7.0 database as JSON.
    Geometry {
        /// `pack.bin`, packed or inflated.
        file: PathBuf,
        /// Wildcard on the resource name.
        #[arg(long)]
        filter: Option<String>,
    },
    /// Print the `Texture` records of a 7.0 database as JSON.
    Texture {
        /// `pack.bin`, packed or inflated.
        file: PathBuf,
        /// Wildcard on the resource name.
        #[arg(long)]
        filter: Option<String>,
    },
    /// Show version, struct types and sizes of a database.
    Info {
        /// Database file (zlib compressed `.bin`).
        file: PathBuf,
    },
    /// List the `.pak` files the database refers to.
    Packs {
        /// Database file (zlib compressed `.bin`).
        file: PathBuf,
    },
    /// Find resource databases inside `.pak` files by their signature. Prints pak, entry, size,
    /// signature (hex) and the client the signature belongs to (`unknown` when it is not known).
    Find {
        /// Folder with `.pak` files (not recursive) or single `.pak` files.
        paths: Vec<PathBuf>,
        /// Copy the databases found to this folder, one subfolder per pak.
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// List the `Texture` objects (type, size, mips); `--json` for a document.
    Textures {
        /// Database file (zlib compressed `.bin`).
        file: PathBuf,
        /// Only named textures matching this pattern (`*` matches any characters).
        #[arg(long)]
        filter: Option<String>,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// Show the sounds of characters (`CharacterSoundVariation`) and the sound projects (32-bit layout).
    Sound {
        /// Database file (zlib compressed or already inflated `.bin`, 32-bit layout).
        file: PathBuf,
        /// Only records whose name matches this pattern (`*` matches any characters).
        #[arg(long)]
        filter: Option<String>,
    },
    /// Find text in the data of a database (names, paths, identifiers) and say which record
    /// each hit lies in. The record layouts are not decoded, so this finds text, not numbers.
    Grep {
        /// Database file (zlib compressed or already inflated `.bin`).
        file: PathBuf,
        /// Text to look for (any case).
        text: String,
        /// Shortest text taken into account, in characters.
        #[arg(long, default_value_t = 4)]
        min_len: usize,
        /// Stop after this many hits.
        #[arg(long, default_value_t = 200)]
        limit: usize,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// How many resources each struct type has in a database (a table of the database).
    Summary {
        /// Database file (zlib compressed or already inflated `.bin`).
        file: PathBuf,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// List the named resources of a database with their database ids.
    List {
        /// Database file (zlib compressed `.bin`).
        file: PathBuf,
        /// Only names matching this pattern (`*` matches any characters).
        #[arg(long)]
        filter: Option<String>,
        /// Only resources of this struct type (see `adv db summary`).
        #[arg(long = "struct")]
        struct_name: Option<String>,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
}

/// Output format of `adv audio export`.
#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
#[allow(missing_docs)]
pub enum AudioFormat {
    Wav,
    Mp3,
    Ogg,
}

#[derive(Subcommand)]
#[allow(missing_docs)]
pub enum AudioCommand {
    /// List the streams of a bank: name, rate, channels, duration.
    List {
        /// A `.fsb` or `.bsb` file.
        file: PathBuf,
    },
    /// Draw the shape of one stream as text (or JSON peaks): length, peak level and clipped
    /// samples, to see silence, clipping and loops at a glance.
    Wave {
        /// A `.fsb` or `.bsb` file.
        file: PathBuf,
        /// Stream number as `adv audio list` shows it (from 1).
        #[arg(long, default_value_t = 1)]
        index: usize,
        /// Columns of the picture (1 to 4096).
        #[arg(long, default_value_t = 72)]
        width: usize,
        /// Rows of the picture.
        #[arg(long, default_value_t = 9)]
        rows: usize,
        /// Print one JSON document with the peaks of every column.
        #[arg(long)]
        json: bool,
    },
    /// Count the FSB codec modes over every sound bank in a folder, including banks
    /// inside `.pak` archives. Banks that fail to parse are counted as errors.
    Scan {
        /// A client folder (or any folder) to walk.
        folder: PathBuf,
        /// Print one JSON document.
        #[arg(long)]
        json: bool,
    },
    /// Decode all streams to WAV (built-in decoders: Vorbis, CELT, IMA ADPCM, PCM; `--vgmstream` uses an external tool).
    Export {
        /// A `.fsb` or `.bsb` file.
        file: PathBuf,
        /// Output folder. Without it the folder `<bank>_wav` / `_mp3` / `_ogg` is made inside the work folder (see `adv work`).
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Replace files that already exist.
        #[arg(long)]
        overwrite: bool,
        /// Use this `vgmstream-cli` instead of the built-in decoder (also `ADV_VGMSTREAM`).
        #[arg(long)]
        vgmstream: Option<PathBuf>,
        /// Output format: `wav` (lossless, default) or `mp3` (320 kbps, or 160 kbps for rates up to 24 kHz).
        #[arg(long, value_enum, default_value_t = AudioFormat::Wav)]
        format: AudioFormat,
    },
}

#[derive(Subcommand)]
#[allow(missing_docs)]
pub enum TexCommand {
    /// Make a texture `.bin` (and `.hi.bin`) from a `.png` or `.dds`, with the mip levels of an
    /// original texture. The picture must have the original's size.
    Import {
        /// New picture, `.png` or `.dds` (DXT1, DXT3 or DXT5).
        image: PathBuf,
        /// The original `Name.(Texture).bin`; its `.hi.bin` and `.xdb` are read when present.
        #[arg(long)]
        like: PathBuf,
        /// Block format 1, 3 or 5. Default: from the `.xdb` of the original, or of the `.dds`.
        #[arg(long)]
        dxt: Option<u8>,
        /// New `.bin`; the `.hi.bin` is written next to it.
        #[arg(short, long)]
        output: PathBuf,
        /// Replace files that already exist.
        #[arg(long)]
        overwrite: bool,
    },
    /// Show the mip levels stored in a texture `.bin` (and its `.hi.bin`, if present).
    Info {
        /// Texture file, usually `Name.(Texture).bin`.
        file: PathBuf,
    },
    /// Convert every `*(Texture).bin` of a folder (and below) to PNG or DDS. Size and format come
    /// from the `.xdb` next to each file; a texture that cannot be read is reported and skipped.
    ConvertAll {
        /// Folder to walk (for example an `extract-all` folder).
        folder: PathBuf,
        /// Output folder; the sub-folders of `folder` are repeated inside it. Default: `<folder name>_<format>` in the work folder.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// `png` (largest level) or `dds` (all levels).
        #[arg(long, default_value = "png")]
        format: String,
        /// Cut PNG files to the used picture.
        #[arg(long)]
        crop: bool,
        /// Replace files that already exist.
        #[arg(long)]
        overwrite: bool,
    },
    /// Convert a texture to PNG or DDS. Width, height and format are not stored in the
    /// file, so they must be given.
    Convert {
        /// Texture file, usually `Name.(Texture).bin`.
        file: PathBuf,
        /// Size of mip level 0, for example `512x512`. Default: read from the `.xdb` next to the file.
        #[arg(long)]
        size: Option<String>,
        /// Block format: 1, 3 or 5 (DXT1, DXT3, DXT5). Default: read from the `.xdb`.
        #[arg(long)]
        dxt: Option<u8>,
        /// Read size and format from this resource database (`pack.bin`) instead of an `.xdb`;
        /// the texture is found by file name, or by `--db-id`.
        #[arg(long)]
        db: Option<PathBuf>,
        /// Database id of the texture inside `--db` (see `adv db textures`).
        #[arg(long, requires = "db")]
        db_id: Option<u64>,
        /// Community size list (`textures_database.bin`) used when the size has to be guessed.
        #[arg(long)]
        tdb: Option<PathBuf>,
        /// Pick another candidate size from the guess (see `adv tex info`), counting from 0.
        #[arg(long)]
        index: Option<usize>,
        /// Cut a PNG to the used picture (`realWidth` x `realHeight` from the `.xdb`).
        #[arg(long)]
        crop: bool,
        /// `png` (one level) or `dds` (all levels).
        #[arg(long, default_value = "png")]
        format: String,
        /// Mip level for PNG; default is the largest level available.
        #[arg(long)]
        mip: Option<i32>,
        /// PNG only: `rgb` (opaque), or one channel as grey: `r`, `g`, `b` or `a`.
        #[arg(long)]
        channel: Option<String>,
        /// Output file (an existing file is refused without `--overwrite`).
        #[arg(short, long)]
        output: PathBuf,
        /// Replace files that already exist.
        #[arg(long)]
        overwrite: bool,
    },
}

#[derive(Subcommand)]
#[allow(missing_docs)]
pub enum LocCommand {
    /// Print all items of a `.loc` file (plain or inside a `.pak` via `--entry`).
    Dump {
        /// A `.loc` file, or a `.pak` when `--entry` is given.
        file: PathBuf,
        /// Entry inside the `.pak`.
        #[arg(long)]
        entry: Option<String>,
        /// Output format: `csv`, `tsv` or `json`.
        #[arg(long, default_value = "csv")]
        format: String,
        /// Write to this file instead of stdout (an existing file is refused without `--overwrite`).
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Replace files that already exist.
        #[arg(long)]
        overwrite: bool,
        /// Start a CSV/TSV file with a UTF-8 byte order mark (for Excel).
        #[arg(long)]
        bom: bool,
    },
}

/// Quotes a field for CSV (RFC 4180) or TSV (tabs and line breaks escaped).
fn field(value: &str, tsv: bool) -> String {
    if tsv {
        value
            .replace('\\', "\\\\")
            .replace('\t', "\\t")
            .replace('\r', "\\r")
            .replace('\n', "\\n")
    } else if value.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

fn render(file: &LocFile, format: &str, bom: bool) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    match format {
        "csv" | "tsv" => {
            let tsv = format == "tsv";
            let sep = if tsv { "\t" } else { "," };
            let eol = if tsv { "\n" } else { "\r\n" };
            if bom {
                out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            }
            out.extend_from_slice(format!("id{sep}key{sep}text{eol}").as_bytes());
            for i in &file.items {
                let key = i.key.as_deref().unwrap_or("");
                let line = format!(
                    "{}{sep}{}{sep}{}{eol}",
                    i.id,
                    field(key, tsv),
                    field(&i.text, tsv)
                );
                out.extend_from_slice(line.as_bytes());
            }
        }
        "json" => {
            let items: Vec<_> = file
                .items
                .iter()
                .map(|i| serde_json::json!({"id": i.id, "key": i.key, "text": i.text}))
                .collect();
            let doc = serde_json::json!({
                "schema": 1,
                "layout": format!("{:?}", file.layout),
                "items": items,
            });
            out = serde_json::to_vec_pretty(&doc).map_err(|e| e.to_string())?;
            out.push(b'\n');
        }
        other => return Err(format!("unknown format {other:?}, use csv, tsv or json")),
    }
    Ok(out)
}

/// Reads a texture and its sibling `.hi.bin` and returns levels sorted largest first.
fn load_texture(path: &Path) -> Result<Vec<Level>, String> {
    let limits = Limits::default();
    let read = |p: &Path| -> Result<Vec<Level>, String> {
        let f = File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
        read_levels(BufReader::new(f), &limits).map_err(|e| format!("{}: {e}", p.display()))
    };
    let mut levels = read(path)?;
    let name = path.to_string_lossy();
    if let Some(stem) = name.strip_suffix(".bin").filter(|s| !s.ends_with(".hi")) {
        let hi = PathBuf::from(format!("{stem}.hi.bin"));
        if hi.is_file() {
            levels.extend(read(&hi)?);
        }
    }
    levels.sort_by_key(|l| l.id);
    levels.dedup_by_key(|l| l.id);
    Ok(levels)
}

/// `adv tex import`: the levels of the original, filled from a new picture.
fn tex_import(
    image: &Path,
    like: &Path,
    dxt: Option<u8>,
    output: &Path,
    overwrite: bool,
    out: &mut dyn std::io::Write,
) -> Result<u8, String> {
    use adv_core::texencode;
    let limits = Limits::default();
    let stem = |p: &Path| -> Result<String, String> {
        let name = p.to_string_lossy().into_owned();
        match name.strip_suffix(".bin") {
            Some(s) if !s.ends_with(".hi") => Ok(s.to_owned()),
            _ => Err(format!("{name}: give the main .bin file (not the .hi.bin)")),
        }
    };
    let like_hi = PathBuf::from(format!("{}.hi.bin", stem(like)?));
    let out_hi = PathBuf::from(format!("{}.hi.bin", stem(output)?));
    let read = |p: &Path| -> Result<Vec<Level>, String> {
        let f = File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
        read_levels(BufReader::new(f), &limits).map_err(|e| format!("{}: {e}", p.display()))
    };
    let mut files = vec![(output.to_owned(), read(like)?)];
    if like_hi.is_file() {
        files.push((out_hi, read(&like_hi)?));
    }
    for (path, _) in &files {
        refuse_existing(path, overwrite)?;
    }

    let size = std::fs::metadata(image)
        .map_err(|e| format!("{}: {e}", image.display()))?
        .len();
    if size > limits.max_inflated_size {
        return Err(format!("{}: the picture is too large", image.display()));
    }
    let bytes = std::fs::read(image).map_err(|e| format!("{}: {e}", image.display()))?;
    let is_dds = bytes.starts_with(b"DDS ");
    let dds = if is_dds {
        Some(texencode::read_dds(&bytes).map_err(|e| e.to_string())?)
    } else {
        None
    };
    let desc = load_desc(like).ok();
    let format = match (dxt, &desc, &dds) {
        (Some(1), _, _) => Dxt::Dxt1,
        (Some(3), _, _) => Dxt::Dxt3,
        (Some(5), _, _) => Dxt::Dxt5,
        (Some(_), _, _) => return Err("--dxt must be 1, 3 or 5".into()),
        (None, Some(d), _) => d.format,
        (None, None, Some(d)) => d.format,
        (None, None, None) => {
            return Err("there is no .xdb next to the original: give --dxt 1, 3 or 5".into());
        }
    };
    let mut picture = match &dds {
        Some(_) => None,
        None => Some(texencode::read_png(&bytes).map_err(|e| e.to_string())?),
    };
    let (w, h) = match (&dds, &picture) {
        (Some(d), _) => (d.width, d.height),
        (None, Some(p)) => (p.width, p.height),
        (None, None) => return Err("no picture".into()),
    };
    if let Some(d) = &desc
        && (d.width, d.height) != (w, h)
    {
        return Err(format!(
            "the original is {}x{}, the new picture is {w}x{h}",
            d.width, d.height
        ));
    }
    if let Some(d) = &dds
        && d.format != format
    {
        return Err(format!(
            "the .dds is {:?} but the texture is {format:?}",
            d.format
        ));
    }
    // Every level of the original must have the size this format and picture give, so a wrong
    // size or format is refused before anything is written.
    for level in files.iter().flat_map(|(_, l)| l) {
        let (lw, lh) = level_dims(w, h, level.id);
        if level.data.len() as u64 != format.level_size(lw, lh) {
            return Err(format!(
                "level {} of the original has {} bytes, {format:?} at {lw}x{lh} needs {}: \
                 wrong picture size or format",
                level.id,
                level.data.len(),
                format.level_size(lw, lh)
            ));
        }
    }

    let last = files
        .iter()
        .flat_map(|(_, l)| l)
        .map(|l| l.id)
        .max()
        .ok_or("the original has no levels")?;
    let mut made = Vec::new();
    for id in 0..=last.clamp(0, 31) {
        let data = match (&dds, &mut picture) {
            (Some(d), _) => d.levels.get(id as usize).cloned(),
            (None, Some(p)) => {
                if id > 0 {
                    *p = texencode::half(p);
                }
                Some(texencode::encode_dxt(p, format).map_err(|e| e.to_string())?)
            }
            (None, None) => None,
        };
        made.push(data);
    }
    let mut written = Vec::new();
    for (path, original) in &files {
        let levels = original
            .iter()
            .map(|l| {
                let data = made.get(l.id as usize).cloned().flatten().ok_or_else(|| {
                    format!("the .dds has no mip level {}: save it with mip maps", l.id)
                })?;
                Ok(Level { id: l.id, data })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let bytes = texencode::write_levels(&levels).map_err(|e| e.to_string())?;
        written.push((path, bytes, levels.len()));
    }
    for (path, bytes, levels) in written {
        std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        say!(
            out,
            "{}: {w}x{h} {format:?}, {levels} level(s)",
            path.display()
        );
    }
    Ok(0)
}

/// Reads the `.xdb` that belongs to a texture `.bin` (same name, `.hi` removed).
fn load_desc(bin: &Path) -> Result<TextureDesc, String> {
    let name = bin.to_string_lossy();
    let stem = name
        .strip_suffix(".bin")
        .ok_or("the texture file must end with .bin to find its .xdb; give --size and --dxt")?;
    let stem = stem.strip_suffix(".hi").unwrap_or(stem);
    let xdb = PathBuf::from(format!("{stem}.xdb"));
    let text = std::fs::read_to_string(&xdb)
        .map_err(|e| format!("{}: {e}. Give --size and --dxt instead", xdb.display()))?;
    TextureDesc::parse(&text).map_err(|e| format!("{}: {e}", xdb.display()))
}

/// Guesses a description from the data alone (and the optional community list).
fn guess_desc(
    file: &Path,
    levels: &[Level],
    tdb: Option<&Path>,
    index: Option<usize>,
    dxt: Option<u8>,
    err: &mut dyn std::io::Write,
) -> Option<TextureDesc> {
    let forced = match dxt {
        Some(1) => Some(Dxt::Dxt1),
        Some(3) => Some(Dxt::Dxt3),
        Some(5) => Some(Dxt::Dxt5),
        _ => None,
    };
    let entry = tdb.and_then(|p| {
        let f = File::open(p).ok()?;
        let raw = inflate_db(BufReader::new(f), &Limits::default()).ok()?;
        adv_core::tdb::Tdb::parse(&raw)
            .ok()?
            .find(&file.to_string_lossy())
    });
    let mut g = adv_core::texheur::guess(levels, forced.or(entry.and_then(|e| e.format)))?;
    if let Some(i) = index.or(entry.map(|e| usize::from(e.index))) {
        g.index = i.min(g.candidates.len() - 1);
    }
    let (w, h) = g.size();
    let (pw, ph) = entry.map_or((0, 0), |e| (u32::from(e.pad_w), u32::from(e.pad_h)));
    say!(
        err,
        "note: no .xdb or database: size {w}x{h} {:?} is a guess{} (other candidates: {})",
        g.format,
        if entry.is_some() {
            " from the community list"
        } else {
            ""
        },
        g.candidates
            .iter()
            .map(|(a, b)| format!("{a}x{b}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    Some(TextureDesc {
        width: w,
        height: h,
        real_width: w.saturating_sub(pw).max(1),
        real_height: h.saturating_sub(ph).max(1),
        format: g.format,
        mips: levels.len() as u32,
    })
}

/// Builds a texture description from a resource database: by id, or by the file name.
fn desc_from_db(db_path: &Path, bin: &Path, id: Option<u64>) -> Result<TextureDesc, String> {
    let (payload, db) = load_db(db_path)?;
    let types = db.type_tags(&payload);
    let id = match id {
        Some(id) => id,
        None => {
            let base = bin
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let base = base.strip_suffix(".bin").unwrap_or(&base);
            let base = base.strip_suffix(".hi").unwrap_or(base);
            let base = base.strip_suffix(".(Texture)").unwrap_or(base);
            let hits: Vec<u64> = db
                .files
                .iter()
                .filter(|f| types.get(&f.db_id) == Some(&"Texture"))
                .filter(|f| {
                    let n = f.name.rsplit('/').next().unwrap_or(&f.name);
                    n.strip_suffix(".(Texture).xdb") == Some(base)
                })
                .map(|f| f.db_id)
                .collect();
            match hits.as_slice() {
                [one] => *one,
                [] => {
                    return Err(format!(
                        "no texture named {base:?} in {}",
                        db_path.display()
                    ));
                }
                _ => return Err(format!("several textures named {base:?}; give --db-id")),
            }
        }
    };
    if types.get(&id) != Some(&"Texture") {
        return Err(format!("object {id} is not a Texture"));
    }
    let r = db
        .texture_record(&payload, id)
        .ok_or("texture object is outside the data image")?;
    let format = match r.kind {
        0 => Dxt::Dxt1,
        1 => Dxt::Dxt3,
        2 => Dxt::Dxt5,
        k => return Err(format!("texture type {k} is not a DXT format")),
    };
    Ok(TextureDesc {
        width: r.width,
        height: r.height,
        real_width: r.width,
        real_height: r.height,
        format,
        mips: r.mips,
    })
}

fn parse_size(s: &str) -> Result<(u32, u32), String> {
    let (w, h) = s
        .to_ascii_lowercase()
        .split_once('x')
        .map(|(a, b)| (a.to_owned(), b.to_owned()))
        .ok_or("size must look like 512x512")?;
    let w: u32 = w.parse().map_err(|_| "bad width")?;
    let h: u32 = h.parse().map_err(|_| "bad height")?;
    Ok((w, h))
}

fn load_db(path: &Path) -> Result<(Vec<u8>, Database), String> {
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let limits = Limits::default();
    let mut raw = Vec::new();
    file.take(limits.max_entry_size + 1)
        .read_to_end(&mut raw)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if raw.len() as u64 > limits.max_entry_size {
        return Err(format!("{}: database file too large", path.display()));
    }
    // Some clients (1.0.04.22) store `pack.bin` already inflated; fall back to the raw
    // bytes when the file is not a zlib stream.
    let payload = inflate_db(raw.as_slice(), &limits).unwrap_or(raw);
    let db = parse_db(&payload, &limits).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((payload, db))
}

fn unwrap_bank_file(path: &Path) -> Result<Vec<u8>, String> {
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    unwrap_bank(BufReader::new(file), &Limits::default())
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn load_bank(path: &Path) -> Result<adv_core::fsb::Bank, String> {
    let bytes = unwrap_bank_file(path)?;
    parse_bank(&bytes, &Limits::default()).map_err(|e| format!("{}: {e}", path.display()))
}

/// Banks and streams seen for one codec mode.
#[derive(Default)]
struct ScanRow {
    banks: u64,
    streams: u64,
}

/// Parses one bank from its bytes and adds it to the table. An FSB5 bank gives one row (its
/// codec is in the bank header); an FSB4 bank gives one row per sample mode its streams use,
/// and its bank flags go to `bank_flags` (their meaning is not established, so they are counted
/// but not named).
fn scan_bank_bytes(
    bytes: &[u8],
    where_: &str,
    limits: &Limits,
    rows: &mut std::collections::BTreeMap<String, ScanRow>,
    bank_flags: &mut std::collections::BTreeMap<u32, u64>,
    banks_total: &mut u64,
    errors: &mut Vec<String>,
) {
    let parsed = unwrap_bank(bytes, limits).and_then(|raw| Ok((parse_bank(&raw, limits)?, raw)));
    match parsed {
        Ok((bank, raw)) => {
            *banks_total += 1;
            if bank.fsb4 {
                *bank_flags.entry(bank.mode).or_default() += 1;
                let mut seen: Vec<String> = Vec::new();
                for st in &bank.streams {
                    let key = format!(
                        "FSB4 sample {}",
                        adv_core::fsb4::mode_name(st.mode, adv_core::fsb4::is_mpeg(&raw, st))
                    );
                    let row = rows.entry(key.clone()).or_default();
                    row.streams += 1;
                    if !seen.contains(&key) {
                        seen.push(key);
                        row.banks += 1;
                    }
                }
            } else {
                let row = rows
                    .entry(format!(
                        "FSB5 mode {} ({})",
                        bank.mode,
                        adv_core::fsb::codec_name(bank.mode)
                    ))
                    .or_default();
                row.banks += 1;
                row.streams += bank.streams.len() as u64;
            }
        }
        Err(e) => errors.push(format!("{where_}: {e}")),
    }
}

/// The first file `Profiles/<name>` (names matched ignoring case) in `folder` or up to two
/// folders below it.
fn profile_file(folder: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    let named = |p: &Path, n: &str| {
        p.file_name()
            .is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(n))
    };
    let here = dirs.iter().find(|p| named(p, "Profiles")).and_then(|p| {
        std::fs::read_dir(p)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .find(|f| f.is_file() && named(f, name))
    });
    if here.is_some() || depth >= 2 {
        return here;
    }
    dirs.iter().find_map(|d| profile_file(d, name, depth + 1))
}

/// `game.version` or `client.version` of the folder, read (up to 64 MiB) and summed up; `null`
/// when there is no such file, `{"file", "error"}` when it cannot be read.
fn profile_json(folder: &Path, name: &str) -> serde_json::Value {
    let Some(path) = profile_file(folder, name, 0) else {
        return serde_json::Value::Null;
    };
    let limits = Limits::default();
    let read = || -> Result<serde_json::Value, String> {
        let len = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
        if len > 64 * 1024 * 1024 {
            return Err("the file is too large".to_owned());
        }
        let raw = std::fs::read(&path).map_err(|e| e.to_string())?;
        if name == "client.version" {
            let v = adv_core::gamever::parse_client_version(&raw, &limits)
                .map_err(|e| e.to_string())?;
            let paks = v
                .files
                .iter()
                .filter(|f| f.path.to_ascii_lowercase().ends_with(".pak"))
                .count();
            let packed: u64 = v.files.iter().map(|f| f.packed_size).sum();
            return Ok(serde_json::json!({
                "files": v.files.len(), "paks": paks, "packed_bytes": packed,
            }));
        }
        let (tag, version) =
            adv_core::gamever::read_version_text(&raw).map_err(|e| e.to_string())?;
        let mut doc = serde_json::json!({ "tag": tag, "version": version });
        match adv_core::gamever::parse(&raw, &limits) {
            Ok(v) => {
                let files = v.dirs.iter().flat_map(|d| &d.files);
                doc["dirs"] = v.dirs.len().into();
                doc["files"] = files.clone().count().into();
                doc["bytes"] = files.map(|f| u64::from(f.size)).sum::<u64>().into();
            }
            Err(e) => doc["manifest_error"] = e.to_string().into(),
        }
        Ok(doc)
    };
    let mut doc = read().unwrap_or_else(|e| serde_json::json!({ "error": e }));
    doc["file"] = path.display().to_string().into();
    doc
}

/// `adv census`: what a client folder holds. The folder is only read.
fn census(folder: &Path, json: bool, out: &mut dyn std::io::Write) -> Result<u8, String> {
    if !folder.is_dir() {
        return Err(format!("{} is not a folder", folder.display()));
    }
    let at = |e: adv_session::SessionError| format!("{}: {e}", folder.display());
    let session = adv_session::Session::open(folder).map_err(at)?;
    let c = session
        .census_skipping(&["Mods", "Cache", "Logs"])
        .map_err(at)?;
    let version_pak = session.version_pak_info().map(|i| {
        serde_json::json!({
            "game_center": i.game_center, "paks": i.packs, "files": i.files,
            "cork_stub": i.cork_stub, "recognised": adv_core::clientid::identify(i),
        })
    });
    let doc = serde_json::json!({
        "schema": 1,
        "folder": folder.display().to_string(),
        "files": c.files,
        "paks": c.paks,
        "bytes": c.bytes,
        "kinds": c.kinds.iter().map(|(k, n, b)| serde_json::json!({
            "kind": adv_session::query::kind_name(*k), "files": n, "bytes": b,
        })).collect::<Vec<_>>(),
        "types": c.types.iter().map(|(t, n, b)| serde_json::json!({
            "type": t, "files": n, "bytes": b,
        })).collect::<Vec<_>>(),
        "game_version": profile_json(folder, "game.version"),
        "client_version": profile_json(folder, "client.version"),
        "version_pak": version_pak,
    });
    if json {
        say!(
            out,
            "{}",
            serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?
        );
        return Ok(0);
    }
    say!(
        out,
        "Files: {} in {} paks and folders, {} bytes",
        c.files,
        c.paks,
        c.bytes
    );
    for key in ["game_version", "client_version", "version_pak"] {
        say!(out, "{key}: {}", doc[key]);
    }
    for (t, n, b) in &c.types {
        say!(out, "{n:>9} {b:>14}  {t}");
    }
    Ok(0)
}

/// `adv audio scan`: counts FSB codec modes over every sound bank of a folder, reading
/// `.fsb`/`.bsb` files directly and the bank entries inside every archive. The folder
/// is only read; nothing is written.
fn audio_scan(
    folder: &Path,
    json: bool,
    out: &mut dyn std::io::Write,
    _err: &mut dyn std::io::Write,
) -> Result<u8, String> {
    if !folder.is_dir() {
        return Err(format!("{} is not a folder", folder.display()));
    }
    let limits = Limits::default();
    let mut rows: std::collections::BTreeMap<String, ScanRow> = std::collections::BTreeMap::new();
    let mut bank_flags: std::collections::BTreeMap<u32, u64> = std::collections::BTreeMap::new();
    let mut banks_total = 0u64;
    let mut archives = 0u64;
    let mut errors: Vec<String> = Vec::new();
    let mut stack = vec![folder.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) => {
                errors.push(format!("{}: {e}", dir.display()));
                continue;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    errors.push(format!("{}: {e}", dir.display()));
                    continue;
                }
            };
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let name = path.to_string_lossy().to_lowercase();
            if name.ends_with(".fsb") || name.ends_with(".bsb") {
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        scan_bank_bytes(
                            &bytes,
                            &path.display().to_string(),
                            &limits,
                            &mut rows,
                            &mut bank_flags,
                            &mut banks_total,
                            &mut errors,
                        );
                    }
                    Err(e) => errors.push(format!("{}: {e}", path.display())),
                }
            } else if name.ends_with(".pak") || name.ends_with(".zip") {
                let mut arc = match open(&path) {
                    Ok(a) => a,
                    Err(e) => {
                        errors.push(format!("{}: {e}", path.display()));
                        continue;
                    }
                };
                archives += 1;
                let bank_entries: Vec<Entry> = arc
                    .entries()
                    .iter()
                    .filter(|e| {
                        let ename = e.path.as_str().to_lowercase();
                        ename.ends_with(".fsb") || ename.ends_with(".bsb")
                    })
                    .cloned()
                    .collect();
                for e in bank_entries {
                    let where_ = format!("{}#{}", path.display(), e.path.as_str());
                    match arc.read(&e, Layer::Decoded) {
                        Ok((bytes, _)) => {
                            scan_bank_bytes(
                                &bytes,
                                &where_,
                                &limits,
                                &mut rows,
                                &mut bank_flags,
                                &mut banks_total,
                                &mut errors,
                            );
                        }
                        Err(err) => errors.push(format!("{where_}: {err}")),
                    }
                }
            }
        }
    }
    let streams_total: u64 = rows.values().map(|r| r.streams).sum();
    let flags: Vec<_> = bank_flags
        .iter()
        .map(|(f, n)| serde_json::json!({ "flags": f, "hex": format!("{f:#010x}"), "banks": n }))
        .collect();
    let mut modes: Vec<_> = rows.iter().collect();
    modes.sort_by(|a, b| a.0.cmp(b.0));
    if json {
        let doc = serde_json::json!({
            "schema": 1,
            "folder": folder.display().to_string(),
            "archives": archives,
            "banks": banks_total,
            "streams": streams_total,
            "modes": modes.iter().map(|(k, r)| serde_json::json!({
                "mode": k, "banks": r.banks, "streams": r.streams,
            })).collect::<Vec<_>>(),
            "fsb4_bank_flags": flags,
            "error_count": errors.len(),
            "errors": errors,
        });
        say!(
            out,
            "{}",
            serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?
        );
    } else {
        say!(out, "Folder: {}", folder.display());
        say!(
            out,
            "Archives scanned: {archives}; banks: {banks_total}; streams: {streams_total}"
        );
        say!(out,);
        say!(out, "{:<48} {:>8} {:>9}", "codec mode", "banks", "streams");
        for (k, r) in &modes {
            say!(out, "{k:<48} {:>8} {:>9}", r.banks, r.streams);
        }
        if !bank_flags.is_empty() {
            say!(out,);
            say!(out, "FSB4 bank flags (counted, meaning not established):");
            for (f, n) in &bank_flags {
                say!(out, "  {f:#010x}  {n:>8} banks");
            }
        }
        if !errors.is_empty() {
            say!(out,);
            say!(
                out,
                "Errors: {} (first {} shown)",
                errors.len(),
                errors.len().min(20)
            );
            for e in errors.iter().take(20) {
                say!(out, "  {e}");
            }
        }
    }
    Ok(0)
}

fn load_loc(path: &Path, entry: Option<&str>) -> Result<LocFile, String> {
    let limits = Limits::default();
    let err = |e: adv_core::Error| format!("{}: {e}", path.display());
    if let Some(name) = entry {
        let mut pak = open(path)?;
        let e = pak
            .entries()
            .iter()
            .find(|e| e.path.as_str() == name)
            .cloned()
            .ok_or_else(|| format!("no entry {name:?} in {}", path.display()))?;
        let (data, _) = pak.read(&e, Layer::Decoded).map_err(err)?;
        return adv_core::loc::parse_loc(&data, &limits).map_err(err);
    }
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    match read_loc(BufReader::new(file), &limits) {
        Ok(loc) => Ok(loc),
        Err(e) => {
            // The reader sees the archive header as an absurd item count; name the real fix.
            if open(path).is_ok() {
                Err(format!(
                    "{}: this is a .pak archive; pass --entry <name> (see `adv list {})`",
                    path.display(),
                    path.display()
                ))
            } else {
                Err(err(e))
            }
        }
    }
}

/// Single-output writers refuse to replace an existing file unless `--overwrite` is given.
fn refuse_existing(path: &Path, overwrite: bool) -> Result<(), String> {
    if !overwrite && path.symlink_metadata().is_ok() {
        return Err(format!(
            "{} already exists; pass --overwrite to replace it",
            path.display()
        ));
    }
    Ok(())
}

fn search_items(
    label: &str,
    items: &[LocItem],
    q: &str,
    keys: bool,
    left: &mut usize,
    w: &mut dyn std::io::Write,
) {
    for i in items {
        if *left == 0 {
            return;
        }
        let hay = if keys {
            i.key.as_deref().unwrap_or("")
        } else {
            i.text.as_str()
        };
        if hay.to_lowercase().contains(q) {
            let snippet: String = i
                .text
                .chars()
                .take(120)
                .collect::<String>()
                .replace(['\r', '\n'], " ");
            say!(
                w,
                "{label}\t{}\t{}\t{snippet}",
                i.id,
                i.key.as_deref().unwrap_or("-")
            );
            *left -= 1;
        }
    }
}

fn collect_files(path: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    if path.is_dir() {
        let mut names: Vec<_> = std::fs::read_dir(path)?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .collect();
        names.sort();
        for p in names {
            if !p.is_symlink() {
                collect_files(&p, out)?;
            }
        }
    } else {
        out.push(path.to_path_buf());
    }
    Ok(())
}

/// Matches `text` against `pattern`, where `*` stands for any run of characters.
/// Comparison ignores ASCII case.
fn wildcard(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_ascii_lowercase().chars().collect();
    let t: Vec<char> = text.to_ascii_lowercase().chars().collect();
    let (mut pi, mut ti) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while ti < t.len() {
        if pi < p.len() && p[pi] == '*' {
            star = Some((pi, ti));
            pi += 1;
        } else if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if let Some((sp, st)) = star {
            pi = sp + 1;
            ti = st + 1;
            star = Some((sp, st + 1));
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn visual_items(
    file: &Path,
    filter: Option<&str>,
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> Result<u8, String> {
    let limits = Limits::default();
    let raw = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let payload = inflate_db(raw.as_slice(), &limits).unwrap_or(raw);
    let at = |e: adv_core::Error| format!("{}: {e}", file.display());
    let db = adv_core::db32::parse(&payload, &limits).map_err(at)?;
    if !db.is_7_0 {
        return Err(format!(
            "{}: only the 7.0 database is supported",
            file.display()
        ));
    }
    let fixes = adv_core::fixes::parse_fixes(&payload, db.data.end, &limits).map_err(at)?;
    let fixes = adv_core::material::FixIndex::new(&fixes);
    let names: std::collections::HashMap<u64, &str> = db
        .files
        .iter()
        .map(|f| (f.db_id, f.name.as_str()))
        .collect();
    let name = |id: Option<u64>| id.and_then(|id| names.get(&id));
    let mut items = Vec::new();
    let mut failed = 0usize;
    for f in db
        .files
        .iter()
        .filter(|f| f.name.ends_with("(VisualItem).xdb"))
        .filter(|f| filter.is_none_or(|p| wildcard(p, &f.name)))
    {
        let Some(item) = adv_core::dress70::visual_item(&db, &payload, &fixes, f.db_id) else {
            failed += 1;
            continue;
        };
        let patches = item.texture_patches.and_then(|id| {
            let lists = adv_core::dress70::texture_patch(&db, &payload, &fixes, id)?;
            let [female, male, unisex] = lists.map(|list| {
                list.iter()
                    .map(|p| serde_json::json!({"rectangle": p.rectangle, "texture": name(p.texture)}))
                    .collect::<Vec<_>>()
            });
            Some(serde_json::json!({"female": female, "male": male, "unisex": unisex}))
        });
        let [female, male, unisex] = item.hidden_geosets;
        items.push(serde_json::json!({
            "name": f.name,
            "dressSlot": item.dress_slot,
            "dressSlotName": adv_core::dress70::slot_name(item.dress_slot),
            "hiddenGeosets": {"female": female, "male": male, "unisex": unisex},
            "texturePatchResource": name(item.texture_patches),
            "texturePatches": patches,
        }));
    }
    if failed > 0 {
        say!(
            err,
            "warning: {failed} VisualItem records could not be read"
        );
    }
    say!(out, "{}", serde_json::Value::Array(items));
    Ok(0)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn pack_folder(
    folder: &Path,
    source: &Path,
    output: &Path,
    i_know: bool,
    out: &mut dyn std::io::Write,
    _err: &mut dyn std::io::Write,
) -> Result<u8, String> {
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{}: {e}", p.display());
    let full = std::path::absolute(output).map_err(|e| at(output, &e))?;
    let lower = full
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    if lower.contains("/data/packs/") && !i_know {
        return Err(at(
            output,
            &"inside a client folder; add --i-know to allow it",
        ));
    }
    let manifest_path = folder.join("manifest.json");
    let text = std::fs::read_to_string(&manifest_path).map_err(|e| at(&manifest_path, &e))?;
    let manifest: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| at(&manifest_path, &e))?;
    let entries = manifest["entries"]
        .as_array()
        .ok_or_else(|| at(&manifest_path, &"no entries"))?;
    let mut original = File::open(source).map_err(|e| at(source, &e))?;
    let directory =
        adv_core::zipdir::read(&mut original, &Limits::default()).map_err(|e| at(source, &e))?;
    if directory.records.len() != entries.len() {
        return Err(at(source, &"not the archive of this manifest"));
    }
    let mut replaced = std::collections::HashMap::new();
    for (i, (record, entry)) in directory.records.iter().zip(entries).enumerate() {
        if entry["nameHex"].as_str() != Some(hex(&record.name).as_str())
            || entry["crc32"].as_u64() != Some(u64::from(record.crc32))
        {
            return Err(at(source, &"not the archive of this manifest"));
        }
        let Some(name) = entry["file"].as_str() else {
            continue;
        };
        let checked = adv_core::vpath::VPath::parse(name, Limits::default().max_path_len)
            .map_err(|e| at(&manifest_path, &e))?;
        let path = folder.join("files").join(checked.as_str());
        let data = std::fs::read(&path).map_err(|e| at(&path, &e))?;
        if !adv_core::pack::unchanged(record, &data) {
            replaced.insert(i, data);
        }
    }
    let target = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .map_err(|e| at(output, &e))?;
    let mut writer = std::io::BufWriter::new(target);
    let result = adv_core::pack::pack(&mut original, &replaced, &mut writer)
        .and_then(|()| Ok(std::io::Write::flush(&mut writer)?));
    if let Err(e) = result {
        drop(writer);
        let _ = std::fs::remove_file(output);
        return Err(at(output, &e));
    }
    say!(
        out,
        "Entries: {}, changed: {}",
        entries.len(),
        replaced.len()
    );
    Ok(0)
}

/// Entries are written with the ZIP layer removed and the inner zlib layer kept.
fn extract_all(
    path: &Path,
    output: &Path,
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> Result<u8, String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let mut file = File::open(path).map_err(|e| fail(&e))?;
    let directory = adv_core::zipdir::read(&mut file, &Limits::default()).map_err(|e| fail(&e))?;
    let mut pak = open(path)?;
    std::fs::create_dir(output).map_err(|e| format!("{}: {e}", output.display()))?;
    let files = output.join("files");
    std::fs::create_dir(&files).map_err(|e| format!("{}: {e}", files.display()))?;
    let options = ExtractOptions {
        layer: Layer::Raw,
        overwrite: false,
        flat: false,
    };
    let list: Vec<Entry> = pak.entries().to_vec();
    let mut written = std::collections::HashMap::new();
    for e in &list {
        match extract_entry(&mut pak, e, &files, options) {
            Ok(Outcome::Written { path: target, .. }) => {
                let relative = target.strip_prefix(&files).unwrap_or(&target);
                let relative = relative.to_string_lossy().replace('\\', "/");
                written.insert(e.path.as_str().to_owned(), relative);
            }
            Ok(Outcome::Exists(p)) => say!(err, "name collision, not written: {}", p.display()),
            Err(bind) => say!(err, "failed {}: {bind}", e.path),
        }
    }
    warn_skipped(&pak, err);
    let mut missing = 0usize;
    let entries: Vec<_> = directory
        .records
        .iter()
        .map(|r| {
            let name = String::from_utf8_lossy(&r.name);
            let target = written.get(name.as_ref());
            if target.is_none() && !name.ends_with('/') {
                missing += 1;
            }
            serde_json::json!({
                "name": name, "nameHex": hex(&r.name), "file": target,
                "versionMadeBy": r.version_made_by, "versionNeeded": r.version_needed,
                "flags": r.flags, "method": r.method, "time": r.time, "date": r.date,
                "crc32": r.crc32, "compressedSize": r.compressed_size, "size": r.size,
                "internalAttributes": r.internal_attributes,
                "externalAttributes": r.external_attributes,
                "localOffset": r.local_offset, "extraHex": hex(&r.extra),
                "commentHex": hex(&r.comment), "localExtraHex": hex(&r.local_extra),
            })
        })
        .collect();
    let manifest = serde_json::json!({
        "format": 1, "commentHex": hex(&directory.comment), "entries": entries,
    });
    let target = output.join("manifest.json");
    std::fs::write(&target, manifest.to_string())
        .map_err(|e| format!("{}: {e}", target.display()))?;
    say!(
        out,
        "Entries: {}, not written: {missing}",
        directory.records.len()
    );
    Ok(if missing > 0 { 2 } else { 0 })
}

/// Byte-for-byte comparison that reports the first differing offset, or `None` when the
/// files are equal. Files of different length are compared over the common prefix first,
/// so a real difference is never hidden behind the length difference.
fn compare_files(a: &Path, b: &Path) -> Result<Option<u64>, String> {
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{}: {e}", p.display());
    let mut fa = File::open(a).map_err(|e| at(a, &e))?;
    let mut fb = File::open(b).map_err(|e| at(b, &e))?;
    let mut ba = [0u8; 64 * 1024];
    let mut bb = [0u8; 64 * 1024];
    let mut offset = 0u64;
    loop {
        let na = read_fill(&mut fa, &mut ba).map_err(|e| at(a, &e))?;
        let nb = read_fill(&mut fb, &mut bb).map_err(|e| at(b, &e))?;
        let common = na.min(nb);
        if let Some(d) = ba[..common]
            .iter()
            .zip(&bb[..common])
            .position(|(x, y)| x != y)
        {
            return Ok(Some(offset + d as u64));
        }
        if na != nb {
            return Ok(Some(offset + common as u64));
        }
        if na == 0 {
            return Ok(None);
        }
        offset += na as u64;
    }
}

fn read_fill<R: Read>(r: &mut R, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match r.read(&mut buf[filled..])? {
            0 => break,
            n => filled += n,
        }
    }
    Ok(filled)
}

/// Runs `extract-all` and `pack` on a copy of `path` and compares the result byte for byte.
/// The original is never modified: everything happens under a temporary folder (or `keep`).
fn verify_roundtrip(
    path: &Path,
    keep: Option<&Path>,
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> Result<u8, String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive.pak")
        .to_owned();
    let stamp = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    };
    let work = match keep {
        Some(dir) => {
            let dir = dir.join(format!("{name}.rt-{}-{}", std::process::id(), stamp()));
            std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            dir
        }
        // the same stamping as --keep: a crashed run must not block the next one
        None => std::env::temp_dir().join(format!(
            "adv-roundtrip-{name}-{}-{}",
            std::process::id(),
            stamp()
        )),
    };
    let copy = work.join(&name);
    let folder = work.join("out");
    let packed = work.join("repacked.pak");
    let cleanup = |work: &Path, keep: Option<&Path>| {
        if keep.is_none() {
            let _ = std::fs::remove_dir_all(work);
        }
    };
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    std::fs::copy(path, &copy).map_err(|e| format!("{}: {e}", copy.display()))?;
    // a hard error also keeps the work files; the report below says where they are
    let outcome = (|| -> Result<u8, String> {
        let extracted = extract_all(&copy, &folder, out, err)?;
        let packed_code = pack_folder(&folder, &copy, &packed, true, out, err)?;
        match (extracted, packed_code) {
            (0, 0) => match compare_files(&copy, &packed) {
                Ok(None) => {
                    let entries = File::open(&copy)
                        .ok()
                        .and_then(|mut f| adv_core::zipdir::read(&mut f, &Limits::default()).ok())
                        .map_or(0, |d| d.records.len());
                    say!(out, "Round trip OK: {entries} entries, output identical");
                    Ok(0u8)
                }
                Ok(Some(offset)) => {
                    say!(out, "Round trip DIFFERS: first difference at byte {offset}");
                    for line in difference_report(&folder.join("manifest.json"), &copy, offset) {
                        say!(out, "  {line}");
                    }
                    Ok(2u8)
                }
                Err(e) => Err(e),
            },
            // extract-all or pack already reported what went wrong; do not hide it behind "identical"
            (a, b) => {
                say!(
                    out,
                    "Round trip INCOMPLETE: extract-all exit {a}, pack exit {b}; \
                     the byte comparison was skipped"
                );
                Ok(2u8)
            }
        }
    })();
    match &outcome {
        Ok(0) if keep.is_none() => cleanup(&work, keep),
        _ => say!(out, "Work files kept: {}", work.display()),
    }
    outcome
}

/// Where a byte offset sits in an archive: inside one entry span (with the entry name), or
/// in the central directory or end record that `pack` writes anew.
fn locate_difference(source: &Path, offset: u64) -> (&'static str, Option<String>) {
    let unavailable = "archive; details unavailable";
    let Ok(mut file) = File::open(source) else {
        return (unavailable, None);
    };
    let Ok(directory) = adv_core::zipdir::read(&mut file, &Limits::default()) else {
        return (unavailable, None);
    };
    let len = std::fs::metadata(source).map_or(0, |m| m.len());
    let end_len = 22 + directory.comment.len() as u64;
    let end_at = len.saturating_sub(end_len);
    if file.seek(SeekFrom::Start(end_at + 16)).is_ok() {
        let mut word = [0u8; 4];
        if file.read_exact(&mut word).is_ok() {
            let directory_at = u64::from(u32::from_le_bytes(word));
            if offset >= directory_at {
                return ("central directory or end record, not in any entry", None);
            }
            let mut order: Vec<usize> = (0..directory.records.len()).collect();
            order.sort_by_key(|&i| directory.records[i].local_offset);
            for (n, &i) in order.iter().enumerate() {
                let start = u64::from(directory.records[i].local_offset);
                let next = order.get(n + 1).map_or(directory_at, |&j| {
                    u64::from(directory.records[j].local_offset)
                });
                if offset >= start && offset < next {
                    let name = String::from_utf8_lossy(&directory.records[i].name);
                    return ("entry span", Some(name.into_owned()));
                }
            }
        }
    }
    ("entry data area", None)
}

/// Explanation lines for a byte difference found by `verify-roundtrip`: which area holds the
/// first differing byte, and whether `pack` had to rewrite any entry. When no entry differs,
/// the difference is structural: a field that `pack` rebuilds, not entry content.
fn difference_report(manifest: &Path, source: &Path, offset: u64) -> Vec<String> {
    let (region, entry) = locate_difference(source, offset);
    let mut lines = vec![match entry {
        Some(name) => format!("first difference is inside entry: {name} ({region})"),
        None => format!("first difference is in the {region}"),
    }];
    let unavailable = |lines: &mut Vec<String>| {
        lines.push(
            "manifest.json is unreadable; whether pack rewrote an entry cannot be listed"
                .to_owned(),
        );
    };
    let Ok(text) = std::fs::read_to_string(manifest) else {
        unavailable(&mut lines);
        return lines;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        unavailable(&mut lines);
        return lines;
    };
    let Some(entries) = value["entries"].as_array() else {
        unavailable(&mut lines);
        return lines;
    };
    let Ok(mut original) = File::open(source) else {
        return lines;
    };
    let Ok(directory) = adv_core::zipdir::read(&mut original, &Limits::default()) else {
        return lines;
    };
    let mut rewritten = 0usize;
    for (i, entry) in entries.iter().enumerate() {
        let Some(record) = directory.records.get(i) else {
            continue;
        };
        let Some(name) = entry["file"].as_str() else {
            continue;
        };
        let data = std::fs::read(
            manifest
                .parent()
                .unwrap_or(Path::new("."))
                .join("files")
                .join(name),
        );
        if let Ok(d) = data
            && !adv_core::pack::unchanged(record, &d)
        {
            lines.push(format!("rewritten entry: {name}"));
            rewritten += 1;
        }
    }
    if rewritten == 0 {
        lines.push(
            "no entry content differs; the difference is in fields pack writes anew".to_owned(),
        );
    }
    lines
}

/// The `.pak` files under `root` as (path relative to `root` with `/`, full path), sorted. A single
/// file gives one row. Links are not followed; at most 100 000 archives and 16 levels are read.
fn list_paks(root: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    const MAX_PAKS: usize = 100_000;
    const MAX_DEPTH: usize = 16;
    let meta = std::fs::symlink_metadata(root).map_err(|e| format!("{}: {e}", root.display()))?;
    if meta.is_file() {
        let name = root
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        return Ok(vec![(name, root.to_path_buf())]);
    }
    let mut found = Vec::new();
    let mut stack = vec![(root.to_path_buf(), String::new(), 0usize)];
    while let Some((dir, rel, depth)) = stack.pop() {
        let rd = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in rd {
            let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let sub = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && depth < MAX_DEPTH {
                stack.push((entry.path(), sub, depth + 1));
            } else if kind.is_file() && name.to_ascii_lowercase().ends_with(".pak") {
                if found.len() >= MAX_PAKS {
                    return Err(format!("{}: more than {MAX_PAKS} archives", root.display()));
                }
                found.push((sub, entry.path()));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// One archive of a client: `Name.pak` with its parts `Name_1.pak`, `Name_2.pak` ... in order.
struct PakGroup {
    key: String,
    parts: Vec<PathBuf>,
}

/// `Name_3.pak` is part 3 of `Name.pak`; any other name is part 0 of itself. Only a short run of
/// digits after the last `_` counts, so names such as `Kania_AL1.Client.pak` stay themselves.
fn part_of(rel: &str) -> (String, u32) {
    let cut = rel.len().saturating_sub(4);
    let (name, ext) = match (rel.get(..cut), rel.get(cut..)) {
        (Some(n), Some(e)) if e.eq_ignore_ascii_case(".pak") => (n, e),
        _ => return (rel.to_owned(), 0),
    };
    if let Some((base, tail)) = name.rsplit_once('_')
        && (1..=3).contains(&tail.len())
        && tail.bytes().all(|b| b.is_ascii_digit())
        && let Ok(n) = tail.parse::<u32>()
    {
        return (format!("{base}{ext}"), n);
    }
    (rel.to_owned(), 0)
}

fn group_paks(list: &[(String, PathBuf)], per_archive: bool) -> Vec<PakGroup> {
    if per_archive {
        return list
            .iter()
            .map(|(k, p)| PakGroup {
                key: k.clone(),
                parts: vec![p.clone()],
            })
            .collect();
    }
    let mut map: std::collections::BTreeMap<String, Vec<(u32, PathBuf)>> =
        std::collections::BTreeMap::new();
    for (rel, path) in list {
        let (key, n) = part_of(rel);
        map.entry(key).or_default().push((n, path.clone()));
    }
    map.into_iter()
        .map(|(key, mut parts)| {
            parts.sort();
            PakGroup {
                key,
                parts: parts.into_iter().map(|(_, p)| p).collect(),
            }
        })
        .collect()
}

/// The entries of all parts of an archive; a later part replaces an earlier entry of the same path
/// (assumed to be how a patch part works; not verified against the game).
fn merged_entries(parts: &[PathBuf]) -> Result<Vec<adv_core::pak::Entry>, String> {
    let mut map = std::collections::BTreeMap::new();
    for p in parts {
        for e in open(p)?.entries() {
            map.insert(e.path.as_str().to_owned(), e.clone());
        }
    }
    Ok(map.into_values().collect())
}

/// Archives of two clients matched by their key.
struct PakPairs {
    both: Vec<(String, Vec<PathBuf>, Vec<PathBuf>)>,
    only_a: Vec<String>,
    only_b: Vec<String>,
}

fn pair_paks(a: &[PakGroup], b: &[PakGroup], direct: bool) -> PakPairs {
    if direct && let (Some(x), Some(y)) = (a.first(), b.first()) {
        return PakPairs {
            both: vec![(
                format!("{} / {}", x.key, y.key),
                x.parts.clone(),
                y.parts.clone(),
            )],
            only_a: Vec::new(),
            only_b: Vec::new(),
        };
    }
    let mut out = PakPairs {
        both: Vec::new(),
        only_a: Vec::new(),
        only_b: Vec::new(),
    };
    for g in a {
        match b.iter().find(|h| h.key == g.key) {
            Some(h) => out
                .both
                .push((g.key.clone(), g.parts.clone(), h.parts.clone())),
            None => out.only_a.push(g.key.clone()),
        }
    }
    for g in b {
        if !a.iter().any(|h| h.key == g.key) {
            out.only_b.push(g.key.clone());
        }
    }
    out
}

fn open(path: &Path) -> Result<PakArchive<BufReader<File>>, String> {
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    PakArchive::open(BufReader::new(file), Limits::default())
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn selected<'a>(pak: &'a PakArchive<BufReader<File>>, filter: Option<&str>) -> Vec<&'a Entry> {
    pak.entries()
        .iter()
        .filter(|e| filter.is_none_or(|f| wildcard(f, e.path.as_str())))
        .collect()
}

fn print_tree(
    node: &adv_core::browse::Node,
    depth: usize,
    indent: usize,
    out: &mut dyn std::io::Write,
) {
    let pad = "  ".repeat(indent);
    for (name, child) in &node.dirs {
        say!(out, "{pad}{name}/  ({} files)", child.total_files());
        if depth > 1 {
            print_tree(child, depth - 1, indent + 1, out);
        }
    }
    for name in node.files.keys() {
        say!(
            out,
            "{pad}{name}  [{}]",
            adv_core::browse::classify(name, &[]).name()
        );
    }
}

fn warn_skipped(pak: &PakArchive<BufReader<File>>, err: &mut dyn std::io::Write) {
    for s in pak.skipped() {
        say!(err, "skipped {:?}: {}", s.name, s.reason);
    }
}

/// What `tex convert` needs for one texture (also used by `tex convert-all`).
struct ConvertJob {
    file: PathBuf,
    size: Option<String>,
    dxt: Option<u8>,
    db: Option<PathBuf>,
    db_id: Option<u64>,
    tdb: Option<PathBuf>,
    index: Option<usize>,
    crop: bool,
    format: String,
    mip: Option<i32>,
    channel: Option<String>,
    output: PathBuf,
    overwrite: bool,
}

/// Keeps one channel of RGBA pixels as grey (`r`, `g`, `b`, `a`) or drops the alpha (`rgb`).
fn apply_channel(px: &mut [u8], channel: &str) -> Result<(), String> {
    let pick = match channel.to_ascii_lowercase().as_str() {
        "rgb" => None,
        "r" => Some(0),
        "g" => Some(1),
        "b" => Some(2),
        "a" => Some(3),
        other => return Err(format!("unknown channel {other:?}, use rgb, r, g, b or a")),
    };
    for p in px.as_chunks_mut::<4>().0 {
        match pick {
            None => p[3] = 255,
            Some(i) => {
                let v = p[i];
                p.copy_from_slice(&[v, v, v, 255]);
            }
        }
    }
    Ok(())
}

/// Converts one texture to PNG or DDS. A function of its own, not a call of [`run`]: the
/// dispatcher has a very large stack frame and must not be entered twice.
fn tex_convert(job: &ConvertJob, err: &mut dyn std::io::Write) -> Result<u8, String> {
    let ConvertJob {
        file,
        size,
        dxt,
        db,
        db_id,
        tdb,
        index,
        crop,
        format,
        mip,
        channel,
        output,
        overwrite,
    } = job;
    let (dxt, index, crop, mip, overwrite) = (*dxt, *index, *crop, *mip, *overwrite);
    refuse_existing(output, overwrite)?;
    let desc = if size.is_none() || dxt.is_none() || crop {
        Some(match &db {
            Some(d) => desc_from_db(d, file, *db_id)?,
            None => match load_desc(file) {
                Ok(d) => d,
                Err(e) => {
                    let lv = load_texture(file)?;
                    guess_desc(file, &lv, tdb.as_deref(), index, dxt, err).ok_or(e)?
                }
            },
        })
    } else {
        None
    };
    let (w, h) = match (&size, &desc) {
        (Some(s), _) => parse_size(s)?,
        (None, Some(d)) => (d.width, d.height),
        (None, None) => unreachable!("description is loaded when size is missing"),
    };
    let fmt = match (dxt, &desc) {
        (Some(1), _) => Dxt::Dxt1,
        (Some(3), _) => Dxt::Dxt3,
        (Some(5), _) => Dxt::Dxt5,
        (Some(_), _) => return Err("--dxt must be 1, 3 or 5".into()),
        (None, Some(d)) => d.format,
        (None, None) => unreachable!("description is loaded when dxt is missing"),
    };
    let levels = load_texture(file)?;
    let bytes = match format.as_str() {
        "png" => {
            let l = match mip {
                Some(k) => levels.iter().find(|l| l.id == k),
                None => levels.first(),
            }
            .ok_or("requested mip level is not in the file")?;
            let (lw, lh) = level_dims(w, h, l.id);
            let mut rgba = decode_dxt(&l.data, lw, lh, fmt).map_err(|e| e.to_string())?;
            let (mut ow, mut oh) = (lw, lh);
            if let (true, Some(d)) = (crop, &desc) {
                let s = l.id.clamp(0, 31) as u32;
                ow = (d.real_width >> s).clamp(1, lw);
                oh = (d.real_height >> s).clamp(1, lh);
                let mut cut = Vec::with_capacity(ow as usize * oh as usize * 4);
                for y in 0..oh as usize {
                    let a = y * lw as usize * 4;
                    cut.extend_from_slice(&rgba[a..a + ow as usize * 4]);
                }
                rgba = cut;
            }
            if let Some(c) = channel {
                apply_channel(&mut rgba, c)?;
            }
            write_png(ow, oh, &rgba).map_err(|e| e.to_string())?
        }
        "dds" => {
            let top = levels.first().ok_or("no levels")?.id;
            let chain: Vec<&[u8]> = levels
                .iter()
                .enumerate()
                .take_while(|(i, l)| l.id == top + *i as i32)
                .map(|(_, l)| l.data.as_slice())
                .collect();
            let (lw, lh) = level_dims(w, h, top);
            write_dds(lw, lh, fmt, &chain).map_err(|e| e.to_string())?
        }
        other => return Err(format!("unknown format {other:?}, use png or dds")),
    };
    std::fs::write(output, bytes).map_err(|e| format!("{}: {e}", output.display()))?;
    Ok(0)
}

/// The words of `adv query` (a function of its own keeps the frame of [`run`] small).
struct QueryArgs {
    folder: PathBuf,
    under: String,
    kind: Option<String>,
    name: Option<String>,
    min_size: Option<u64>,
    max_size: Option<u64>,
    min_width: Option<u32>,
    max_width: Option<u32>,
    min_height: Option<u32>,
    max_height: Option<u32>,
    mesh: [Option<u32>; 4],
    limit: usize,
    format: String,
}

#[inline(never)]
fn cmd_query(a: QueryArgs, out: &mut dyn std::io::Write) -> Result<u8, String> {
    let QueryArgs {
        folder,
        under,
        kind,
        name,
        min_size,
        max_size,
        min_width,
        max_width,
        min_height,
        max_height,
        mesh,
        limit,
        format,
    } = a;
    use adv_session::query::{Query, kind_name, parse_kind};
    let kind = match kind {
        Some(k) => Some(parse_kind(&k).ok_or_else(|| {
            format!("unknown kind {k:?}, use model, texture, animation, audio, video, text, database or other")
        })?),
        None => None,
    };
    if format != "text" && format != "json" {
        return Err(format!("unknown format {format:?}, use text or json"));
    }
    let session =
        adv_session::Session::open(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let q = Query {
        kind,
        name,
        min_size,
        max_size,
        min_width,
        max_width,
        min_height,
        max_height,
        min_vertices: mesh[0],
        max_vertices: mesh[1],
        min_triangles: mesh[2],
        max_triangles: mesh[3],
    };
    let hits = session
        .query(&under, &q, limit)
        .map_err(|e| e.to_string())?;
    if format == "json" {
        let items: Vec<serde_json::Value> = hits
            .iter()
            .map(|h| {
                serde_json::json!({
                    "path": h.path, "kind": kind_name(h.kind), "size": h.size,
                    "width": h.pixels.map(|p| p.0), "height": h.pixels.map(|p| p.1),
                    "vertices": h.mesh.map(|m| m.0), "triangles": h.mesh.map(|m| m.1)
                })
            })
            .collect();
        say!(
            out,
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({ "schema": 1, "files": items }))
                .unwrap_or_default()
        );
    } else {
        for h in &hits {
            let px = h
                .pixels
                .map_or_else(String::new, |(w, h)| format!("\t{w}x{h}"));
            let mesh = h.mesh.map_or_else(String::new, |(v, t)| {
                format!("\t{v} vertices, {t} triangles")
            });
            say!(
                out,
                "{}\t{}\t{}{px}{mesh}",
                h.path,
                kind_name(h.kind),
                h.size
            );
        }
    }
    Ok(0)
}

#[inline(never)]
fn geom_uv(
    g: &adv_core::geometry::Geometry,
    size: u32,
    output: &Path,
    overwrite: bool,
    out: &mut dyn std::io::Write,
) -> Result<(), String> {
    refuse_existing(output, overwrite)?;
    let png = adv_core::uvmap::uv_png(g, size).map_err(|e| e.to_string())?;
    std::fs::write(output, png).map_err(|e| format!("{}: {e}", output.display()))?;
    say!(out, "Wrote {}", output.display());
    Ok(())
}

/// What `adv audio wave` shows.
struct WaveJob {
    file: PathBuf,
    index: usize,
    width: usize,
    rows: usize,
    json: bool,
}

#[inline(never)]
fn audio_wave(job: &WaveJob, out: &mut dyn std::io::Write) -> Result<u8, String> {
    let raw = unwrap_bank_file(&job.file)?;
    let limits = Limits::default();
    let bank = parse_bank(&raw, &limits).map_err(|e| format!("{}: {e}", job.file.display()))?;
    if job.index == 0 || job.index > bank.streams.len() {
        return Err(format!(
            "stream {} does not exist: the bank has {} (numbered from 1)",
            job.index,
            bank.streams.len()
        ));
    }
    let wav = bank
        .decode(&raw, job.index - 1)
        .map_err(|e| e.to_string())?
        .to_wav();
    let p =
        adv_core::wavepeaks::peaks(&wav, job.width.clamp(1, 4096)).map_err(|e| e.to_string())?;
    if job.json {
        let b: Vec<[i16; 2]> = p.buckets.iter().map(|b| [b.0, b.1]).collect();
        say!(
            out,
            "{}",
            serde_json::json!({
                "schema": 1, "stream": job.index, "seconds": p.seconds(), "rate": p.rate,
                "channels": p.channels, "frames": p.frames, "peak": p.peak,
                "clipped": p.clipped, "buckets": b
            })
        );
    } else {
        say!(
            out,
            "{:.2} s, {} Hz, {} ch, peak {} of 32767, clipped samples {}",
            p.seconds(),
            p.rate,
            p.channels,
            p.peak,
            p.clipped
        );
        for l in adv_core::wavepeaks::ascii(&p, job.rows.min(200)) {
            say!(out, "{l}");
        }
    }
    Ok(0)
}

#[inline(never)]
fn db_grep(
    file: &Path,
    text: &str,
    min_len: usize,
    limit: usize,
    json: bool,
    out: &mut dyn std::io::Write,
) -> Result<u8, String> {
    let (payload, db) = load_db(file)?;
    let hits = adv_core::dbgrep::grep(&payload, &db, text, min_len, limit);
    if json {
        let items: Vec<_> = hits
            .iter()
            .map(|m| {
                serde_json::json!({
                    "offset": m.offset, "text": m.text,
                    "resource": m.resource.as_ref().map(|r| &r.name),
                    "db_id": m.resource.as_ref().map(|r| r.db_id),
                    "struct": m.kind,
                })
            })
            .collect();
        say!(
            out,
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({"schema": 1, "hits": items}))
                .map_err(|e| e.to_string())?
        );
    } else {
        for m in &hits {
            let (name, kind) = m.resource.as_ref().map_or(("-", "-"), |r| {
                (r.name.as_str(), m.kind.as_deref().unwrap_or("?"))
            });
            say!(out, "{:>10}  {kind:<24} {name}  {:?}", m.offset, m.text);
        }
    }
    Ok(u8::from(hits.is_empty()))
}

#[inline(never)]
fn db_summary(file: &Path, json: bool, out: &mut dyn std::io::Write) -> Result<u8, String> {
    let (payload, db) = load_db(file)?;
    let types = db.type_tags(&payload);
    let mut counts: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for f in &db.files {
        *counts
            .entry(types.get(&f.db_id).copied().unwrap_or("?"))
            .or_default() += 1;
    }
    if json {
        say!(
            out,
            "{}",
            serde_json::to_string_pretty(
                &serde_json::json!({"schema": 1, "resources": db.files.len(), "structs": counts})
            )
            .map_err(|e| e.to_string())?
        );
    } else {
        say!(
            out,
            "{} resources, {} struct types in use",
            db.files.len(),
            counts.len()
        );
        let mut rows: Vec<_> = counts.into_iter().collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        for (name, n) in rows {
            say!(out, "{n:>8}  {name}");
        }
    }
    Ok(0)
}

/// The words of `adv deps`.
struct DepsArgs {
    folder: PathBuf,
    model: String,
    format: String,
    reverse: bool,
    under: String,
    limit: usize,
}

#[inline(never)]
fn cmd_fx(a: (PathBuf, bool), out: &mut dyn std::io::Write) -> Result<u8, String> {
    let (file, json) = a;
    let raw = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let data = adv_core::geometry::inflate(&raw, &Limits::default())
        .map_err(|e| format!("{}: {e}", file.display()))?;
    let word = |at: usize| -> Option<u32> {
        data.get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    // The chunk list `u32 id, u32 size`; the particle sets are chunk 0.
    let mut at = 0usize;
    let mut body = None;
    while at + 8 <= data.len() {
        let (Some(id), Some(size)) = (word(at), word(at + 4)) else {
            break;
        };
        let size = size as usize;
        if id == 0 {
            body = data.get(at + 8..at + 8 + size);
            break;
        }
        at += 8 + size;
    }
    let body = body.ok_or_else(|| format!("{}: no chunk 0 (particles)", file.display()))?;
    let sets = adv_core::particles::ParticleSets::parse(body)
        .map_err(|e| format!("{}: {e}", file.display()))?;
    let particles: usize = sets.emitters.iter().map(|e| e.particles.len()).sum();
    let frames = sets.duration();
    if json {
        let alive: Vec<usize> = (0..=frames).map(|f| sets.alive(f).len()).collect();
        let emitters: Vec<serde_json::Value> = sets
            .emitters
            .iter()
            .map(|e| {
                let first = e.particles.iter().map(|p| p.begin).min().unwrap_or(0);
                let last = e
                    .particles
                    .iter()
                    .map(|p| p.begin.saturating_add(p.duration))
                    .max()
                    .unwrap_or(0);
                serde_json::json!({
                    "bounds": e.bounds,
                    "particles": e.particles.len(),
                    "firstFrame": first,
                    "lastFrame": last,
                })
            })
            .collect();
        let doc = serde_json::json!({
            "schema": 1,
            "sprites": sets.sprites,
            "emitters": emitters,
            "particles": particles,
            "frames": frames,
            "alivePerFrame": alive,
        });
        say!(
            out,
            "{}",
            serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?
        );
    } else {
        say!(out, "Sprites: {}", sets.sprites);
        say!(out, "Emitters: {}", sets.emitters.len());
        say!(out, "Particles: {particles}");
        say!(out, "Frames: {frames}");
        for (n, e) in sets.emitters.iter().enumerate() {
            let b = e.bounds;
            let first = e.particles.iter().map(|p| p.begin).min().unwrap_or(0);
            let last = e
                .particles
                .iter()
                .map(|p| p.begin.saturating_add(p.duration))
                .max()
                .unwrap_or(0);
            say!(
                out,
                "emitter {}: box ({:.3}, {:.3}, {:.3}) size ({:.3}, {:.3}, {:.3}), sprite size {:.3} x {:.3}, {} particles, frames {}..{}",
                n + 1,
                b[0],
                b[1],
                b[2],
                b[3],
                b[4],
                b[5],
                b[6],
                b[7],
                e.particles.len(),
                first,
                last
            );
        }
    }
    Ok(0)
}

/// The words of adv vessel.
struct VesselArgs {
    folder: PathBuf,
    name: Option<String>,
    json: bool,
    export: Option<PathBuf>,
    paint: Option<String>,
    overwrite: bool,
    items: Vec<String>,
    glb: Option<PathBuf>,
}

#[inline(never)]
fn cmd_vessel(a: VesselArgs, out: &mut dyn std::io::Write) -> Result<u8, String> {
    let VesselArgs {
        folder,
        name,
        json,
        export,
        paint,
        overwrite,
        items,
        glb,
    } = a;
    use adv_session::Session;
    let session = Session::open(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let Some(name) = name else {
        let vessels = session.vessels().map_err(|e| e.to_string())?;
        say!(out, "{}", vessels.join("\n"));
        return Ok(0);
    };
    let chosen = (!items.is_empty()).then_some(items.as_slice());
    if let Some(file) = glb {
        let ship = session
            .ship_assemble(&name, chosen, paint.as_deref())
            .map_err(|e| e.to_string())?;
        if file.exists() && !overwrite {
            return Err(format!(
                "{}: exists; --overwrite replaces it",
                file.display()
            ));
        }
        std::fs::write(&file, &ship.glb).map_err(|e| format!("{}: {e}", file.display()))?;
        say!(
            out,
            "{}  ({} bytes, {} parts, {} animations)",
            file.display(),
            ship.glb.len(),
            ship.parts,
            ship.animations
        );
        for note in &ship.notes {
            say!(out, "  note: {note}");
        }
        return Ok(0);
    }
    if let Some(dir) = export {
        let started = std::time::Instant::now();
        let ship = session
            .ship_assemble(&name, chosen, paint.as_deref())
            .map_err(|e| e.to_string())?;
        let files = adv_session::ship_export::write_ship_export(&dir, &ship, overwrite)
            .map_err(|e| e.to_string())?;
        say!(out, "{}", dir.display());
        say!(
            out,
            "  {}.glb  ({} bytes, {} parts, {} animations)",
            ship.name,
            ship.glb.len(),
            ship.parts,
            ship.animations
        );
        say!(out, "  manifest.json, import_ship.py (Blender)");
        say!(out, "  sounds/  {} waves", ship.sounds.len());
        say!(out, "  fx/      {} effects", ship.effects.len());
        for note in &ship.notes {
            say!(out, "  note: {note}");
        }
        say!(
            out,
            "{} files, {:.1} s",
            files.len(),
            started.elapsed().as_secs_f64()
        );
        return Ok(0);
    }
    let ship = session.ship(&name).map_err(|e| e.to_string())?;
    if json {
        say!(out, "{}", adv_session::vessel::ship_json(&ship));
    } else {
        say!(out, "{}", adv_session::vessel::ship_text(&ship).trim_end());
    }
    Ok(0)
}

#[inline(never)]
fn cmd_export_all(
    folder: &std::path::Path,
    path: &str,
    mode: &str,
    output: &std::path::Path,
    out: &mut dyn std::io::Write,
) -> Result<u8, String> {
    let session =
        adv_session::Session::open(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    std::fs::create_dir_all(output).map_err(|e| format!("{}: {e}", output.display()))?;
    let r = session
        .export_folder(path, output, mode)
        .map_err(|e| e.to_string())?;
    say!(out, "{}  ({} files written)", r.folder.display(), r.written);
    for f in &r.failed {
        say!(out, "  failed: {f}");
    }
    Ok(u8::from(!r.failed.is_empty()))
}

fn cmd_deps(a: DepsArgs, out: &mut dyn std::io::Write) -> Result<u8, String> {
    let DepsArgs {
        folder,
        model,
        format,
        reverse,
        under,
        limit,
    } = a;
    use adv_session::deps::{deps_dot, deps_json, deps_text, uses_json};
    let session =
        adv_session::Session::open(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    if reverse {
        let uses = session
            .texture_users(&model, &under, limit)
            .map_err(|e| e.to_string())?;
        match format.as_str() {
            "text" => {
                for u in &uses {
                    say!(out, "{}\t{}\t{}", u.model, u.part, u.role);
                }
                if uses.is_empty() {
                    say!(out, "no model uses {model}");
                }
            }
            "json" => say!(out, "{}", uses_json(&model, &uses)),
            other => return Err(format!("unknown format {other:?}, use text or json")),
        }
        return Ok(u8::from(uses.is_empty()));
    }
    let deps = session.model_deps(&model).map_err(|e| e.to_string())?;
    let text = match format.as_str() {
        "text" => deps_text(&model, &deps),
        "json" => format!("{}\n", deps_json(&model, &deps)),
        "dot" => deps_dot(&model, &deps),
        other => return Err(format!("unknown format {other:?}, use text, json or dot")),
    };
    say!(out, "{}", text.trim_end());
    Ok(u8::from(deps.iter().any(|d| d.path.is_none())))
}

#[inline(never)]
fn cmd_convert_all(
    a: (PathBuf, Option<PathBuf>, String, bool, bool),
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> Result<u8, String> {
    let (folder, output, format, crop, overwrite) = a;
    let output = output.unwrap_or_else(|| {
        let name = folder.file_name().map_or_else(
            || "textures".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        work::work_dir().0.join(format!("{name}_{format}"))
    });
    let mut files = Vec::new();
    collect_files(&folder, &mut files).map_err(|e| format!("{}: {e}", folder.display()))?;
    files.retain(|f| {
        let n = f.file_name().and_then(|n| n.to_str()).unwrap_or("");
        n.to_ascii_lowercase().ends_with("(texture).bin")
    });
    let ext = if format == "dds" { "dds" } else { "png" };
    let (mut done, mut failed) = (0u64, 0u64);
    for f in &files {
        let rel = f.strip_prefix(&folder).unwrap_or(f);
        let mut target = output.join(rel);
        let stem = rel.file_name().and_then(|n| n.to_str()).map_or_else(
            || "texture".to_owned(),
            |n| n.trim_end_matches(".bin").to_owned(),
        );
        target.set_file_name(format!("{stem}.{ext}"));
        if let Some(dir) = target.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let job = ConvertJob {
            file: f.clone(),
            size: None,
            dxt: None,
            db: None,
            db_id: None,
            tdb: None,
            index: None,
            crop,
            format: format.clone(),
            mip: None,
            channel: None,
            output: target,
            overwrite,
        };
        match tex_convert(&job, err) {
            Ok(_) => done += 1,
            Err(e) => {
                say!(err, "{}: {e}", f.display());
                failed += 1;
            }
        }
    }
    say!(
        out,
        "Converted {done} texture(s) to {}, {failed} failed",
        output.display()
    );
    Ok(u8::from(failed > 0))
}

/// Runs a subcommand and returns the process exit code.
pub fn run(
    command: Command,
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> Result<u8, String> {
    match command {
        Command::Info { pak: path, json } => {
            let pak = open(&path)?;
            let total: u64 = pak.entries().iter().map(|e| e.size).sum();
            if json {
                let doc = serde_json::json!({
                    "schema": 1,
                    "file": path.display().to_string(),
                    "entries": pak.entries().len(),
                    "total_size": total,
                    "skipped": pak.skipped().iter().map(|s| serde_json::json!({"name": s.name, "reason": s.reason})).collect::<Vec<_>>(),
                });
                say!(
                    out,
                    "{}",
                    serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?
                );
                return Ok(u8::from(!pak.skipped().is_empty()) * 2);
            }
            say!(out, "File: {}", path.display());
            say!(out, "Entries: {}", pak.entries().len());
            say!(out, "Total size: {total} bytes");
            say!(out, "Skipped: {}", pak.skipped().len());
            warn_skipped(&pak, err);
            // The same code as `--json`: skipped entries make the result partial.
            Ok(u8::from(!pak.skipped().is_empty()) * 2)
        }
        Command::Tree {
            pak: path,
            dir,
            depth,
        } => {
            let pak = open(&path)?;
            let tree = adv_core::browse::build_tree(pak.entries());
            let node = tree
                .dir(&dir)
                .ok_or_else(|| format!("no such directory in the archive: {dir:?}"))?;
            print_tree(node, depth, 0, out);
            warn_skipped(&pak, err);
            Ok(0)
        }
        Command::List {
            pak: path,
            filter,
            long,
            sort,
            json,
        } => {
            let pak = open(&path)?;
            let mut list = selected(&pak, filter.as_deref());
            match sort.as_str() {
                "name" => list.sort_by(|a, b| a.path.as_str().cmp(b.path.as_str())),
                "size" => list.sort_by_key(|e| std::cmp::Reverse(e.size)),
                other => return Err(format!("unknown sort order {other:?}, use name or size")),
            }
            if json {
                let rows: Vec<_> = list
                    .iter()
                    .map(|e| {
                        serde_json::json!({
                            "path": e.path.as_str(),
                            "size": e.size,
                            "packed": e.packed_size,
                            "crc32": format!("{:08X}", e.crc32),
                            "method": format!("{:?}", e.method),
                        })
                    })
                    .collect();
                let doc = serde_json::json!({"schema": 1, "pack": path.display().to_string(), "entries": rows});
                say!(
                    out,
                    "{}",
                    serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?
                );
                return Ok(0);
            }
            for e in list {
                if long {
                    say!(
                        out,
                        "{:>12} {:>12} {:08X} {:?} {}",
                        e.size,
                        e.packed_size,
                        e.crc32,
                        e.method,
                        e.path
                    );
                } else {
                    say!(out, "{}", e.path);
                }
            }
            warn_skipped(&pak, err);
            Ok(0)
        }
        Command::DumpRecord { file, name, bytes } => {
            use adv_session::Session;
            let limits = Limits::default();
            let session = Session::open(file.parent().unwrap_or(Path::new("."))).ok();
            let raw = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let payload = adv_core::db::inflate_db(raw.as_slice(), &limits).unwrap_or(raw);
            let _ = session;
            let at = |e: adv_core::Error| format!("{}: {e}", file.display());
            // 32-bit first, then the V2 reader; both share the fixes+names shape
            let (files, data_range, fix_list) = match adv_core::db32::parse(&payload, &limits) {
                Ok(db) => {
                    let fx =
                        adv_core::fixes::parse_fixes(&payload, db.data.end, &limits).map_err(at)?;
                    let files: Vec<(u64, String)> =
                        db.files.iter().map(|f| (f.db_id, f.name.clone())).collect();
                    (files, db.data.clone(), fx)
                }
                Err(_e32) => {
                    let db = adv_core::db::parse_db(&payload, &limits).map_err(at)?;
                    let fx =
                        adv_core::fixes::parse_fixes(&payload, db.data.end, &limits).map_err(at)?;
                    let files: Vec<(u64, String)> =
                        db.files.iter().map(|f| (f.db_id, f.name.clone())).collect();
                    (files, db.data.clone(), fx)
                }
            };
            let data_start = data_range.start as u64;
            let lower = name.to_ascii_lowercase();
            let mut hits = 0;
            for (db_id, fname) in &files {
                if !fname.to_ascii_lowercase().contains(&lower) {
                    continue;
                }
                hits += 1;
                if bytes == 0 {
                    say!(out, "{fname} @ db_id={db_id}");
                    continue;
                }
                say!(
                    out,
                    "{fname} @ db_id={db_id} (payload {})",
                    data_start + db_id
                );
                let begin = (data_start + db_id) as usize;
                let end = (begin + bytes).min(payload.len());
                for row in (begin..end).step_by(16) {
                    let hex: String = payload[row..(row + 16).min(end)]
                        .iter()
                        .map(|b| format!("{b:02x} "))
                        .collect();
                    say!(out, "  {:08x}: {}", row, hex);
                }
                // PackFix.offset is relative to the data-image start (binding.rs keys
                // FixIndex with root db_id + field offset), so filter in that space.
                for f in &fix_list {
                    if f.offset >= *db_id && f.offset < db_id + bytes as u64 {
                        let resolved = files
                            .iter()
                            .find(|(id, _)| *id == f.value as u64)
                            .map(|(_, n)| n.as_str())
                            .unwrap_or("");
                        say!(
                            out,
                            "  fix@+{} tag={} value={} {}{}",
                            f.offset - *db_id,
                            f.tag,
                            f.value,
                            resolved,
                            if resolved.is_empty() {
                                format!(" -> payload+{}", data_start + f.value as u64)
                            } else {
                                String::new()
                            }
                        );
                    }
                }
                if hits >= 12 {
                    say!(out, "... (12 records shown, refine --name)");
                    break;
                }
            }
            if hits == 0 {
                say!(out, "no records match '{name}'");
            }
            Ok(0)
        }
        Command::Query {
            folder,
            under,
            kind,
            name,
            min_size,
            max_size,
            min_width,
            max_width,
            min_height,
            max_height,
            min_vertices,
            max_vertices,
            min_triangles,
            max_triangles,
            limit,
            format,
        } => cmd_query(
            QueryArgs {
                folder,
                under,
                kind,
                name,
                min_size,
                max_size,
                min_width,
                max_width,
                min_height,
                max_height,
                mesh: [min_vertices, max_vertices, min_triangles, max_triangles],
                limit,
                format,
            },
            out,
        ),
        Command::Deps {
            folder,
            model,
            format,
            reverse,
            under,
            limit,
        } => cmd_deps(
            DepsArgs {
                folder,
                model,
                format,
                reverse,
                under,
                limit,
            },
            out,
        ),
        Command::Vessel {
            folder,
            name,
            json,
            export,
            paint,
            overwrite,
            items,
            glb,
        } => cmd_vessel(
            VesselArgs {
                folder,
                name,
                json,
                export,
                paint,
                overwrite,
                items,
                glb,
            },
            out,
        ),
        Command::BindCoverage { folder, samples } => {
            use adv_session::Session;
            let session =
                Session::open(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
            match session.bind_coverage() {
                Some(c) => {
                    let pct = if c.elements_with_diffuse() == 0 {
                        100.0
                    } else {
                        100.0 * c.textures_resolved as f64 / c.elements_with_diffuse() as f64
                    };
                    say!(
                        out,
                        "record layout: {}
geometries: {}
elements: {} ({} without diffuse)
textures resolved: {}/{} ({pct:.1}%)
missing samples:",
                        c.layout,
                        c.geometries,
                        c.elements,
                        c.elements_no_diffuse,
                        c.textures_resolved,
                        c.elements_with_diffuse()
                    );
                    for m in c.missing_samples.iter().take(samples) {
                        say!(out, "  {m}");
                    }
                    Ok(0)
                }
                None => Err(format!(
                    "{}: the client database has no model bindings (32-bit clients 1.x-11 only)",
                    folder.display()
                )),
            }
        }
        Command::Db {
            command: DbCommand::Info { file },
        } => {
            let limits = Limits::default();
            let raw = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            // 32-bit databases (clients 1.x through 11, Cloud Pirates) and 64-bit V2 ones
            // (17.0) get their own summaries; some clients store pack.bin inflated.
            let payload = inflate_db(raw.as_slice(), &limits).unwrap_or(raw);
            if adv_core::db::probe_layout(&payload) == adv_core::db::Layout::Bits32 {
                let at = |e: adv_core::Error| format!("{}: {e}", file.display());
                let db = adv_core::db32::parse(&payload, &limits).map_err(at)?;
                let id = adv_core::version::identify(&payload);
                let sig = id
                    .as_ref()
                    .map(|i| adv_core::version::hex(&i.signature))
                    .unwrap_or_else(|| "unknown".to_owned());
                let client = id
                    .as_ref()
                    .and_then(|i| i.known.map(|k| k.client))
                    .unwrap_or("unknown client");
                say!(out, "Layout: 32-bit; version id {sig}; client: {client}");
                say!(out, "Inflated size: {} bytes", payload.len());
                say!(out, "Named resources: {}", db.files.len());
                say!(out, "Data image: {} bytes", db.data.end - db.data.start);
                say!(
                    out,
                    "Version id family: {}",
                    if db.is_7_0 { "7.0" } else { "older" }
                );
                return Ok(0);
            }
            let (payload, db) = load_db(&file)?;
            let hex: String = db.version.iter().map(|b| format!("{b:02X}")).collect();
            say!(
                out,
                "Layout: V2 {}",
                if db.pointer_size == 4 { "x86" } else { "x64" }
            );
            say!(out, "Version buffer: {hex}");
            say!(out, "Inflated size: {} bytes", payload.len());
            say!(out, "Named resources: {}", db.files.len());
            say!(out, "Data image: {} bytes", db.data.len());
            say!(out, "Pointer fixes: {}", db.fix_count);
            say!(out, "Referenced paks: {}", db.packs.len());
            say!(out, "Struct types ({}):", db.structs.len());
            for s in &db.structs {
                say!(out, "  {s}");
            }
            Ok(0)
        }
        Command::Db {
            command: DbCommand::Sound { file, filter },
        } => {
            let limits = Limits::default();
            let raw = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let payload = inflate_db(raw.as_slice(), &limits).unwrap_or(raw);
            let at = |e: adv_core::Error| format!("{}: {e}", file.display());
            let db = adv_core::db32::parse(&payload, &limits).map_err(at)?;
            let fixes = adv_core::fixes::parse_fixes(&payload, db.data.end, &limits).map_err(at)?;
            let pick = |n: &str| filter.as_deref().is_none_or(|p| wildcard(p, n));
            for (name, p) in adv_core::soundbind::all_projects(&db, &payload, &fixes, &limits)
                .map_err(at)?
                .iter()
                .filter(|(n, _)| pick(n))
            {
                say!(out, "{name}\n  events: {}", p.events_file);
                for b in &p.banks {
                    say!(out, "  bank: {b}");
                }
            }
            for (name, c) in adv_core::soundbind::all_characters(&db, &payload, &fixes, &limits)
                .map_err(at)?
                .iter()
                .filter(|(n, _)| pick(n))
            {
                say!(
                    out,
                    "{name}\n  project: {}",
                    c.project.as_deref().unwrap_or("-")
                );
                for e in &c.events {
                    say!(
                        out,
                        "  {} [{}] {}",
                        e.event,
                        e.kind,
                        e.project.as_deref().unwrap_or("-")
                    );
                }
            }
            Ok(0)
        }
        Command::Db {
            command: DbCommand::VisualItem { file, filter },
        } => visual_items(&file, filter.as_deref(), out, err),
        Command::Db {
            command: DbCommand::Geometry { file, filter },
        } => {
            let limits = Limits::default();
            let raw = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let payload = inflate_db(raw.as_slice(), &limits).unwrap_or(raw);
            let at = |e: adv_core::Error| format!("{}: {e}", file.display());
            let db = adv_core::db32::parse(&payload, &limits).map_err(at)?;
            if !db.is_7_0 {
                return Err(format!(
                    "{}: only the 7.0 database is supported",
                    file.display()
                ));
            }
            let fixes = adv_core::fixes::parse_fixes(&payload, db.data.end, &limits).map_err(at)?;
            let fixes = adv_core::material::FixIndex::new(&fixes);
            let names: std::collections::HashMap<u64, &str> = db
                .files
                .iter()
                .map(|f| (f.db_id, f.name.as_str()))
                .collect();
            let aabb = |b: adv_core::geom70::Aabb| serde_json::json!({"center": b.center, "extents": b.extents});
            let mut items = Vec::new();
            let mut failed = 0usize;
            for f in db
                .files
                .iter()
                .filter(|f| f.name.ends_with("(Geometry).xdb"))
                .filter(|f| filter.as_deref().is_none_or(|p| wildcard(p, &f.name)))
            {
                let Some(g) = adv_core::geom70::read(&db, &payload, &fixes, f.db_id) else {
                    failed += 1;
                    continue;
                };
                let joints: Vec<_> = g
                    .joints
                    .iter()
                    .map(|j| serde_json::json!({"id": j.id, "name": j.name, "scale": j.scale}))
                    .collect();
                let elements: Vec<_> = g
                    .elements
                    .iter()
                    .map(|e| {
                        let lods = e.lods.as_ref().map(|lods| {
                            lods.iter()
                                .map(|l| serde_json::json!({
                                    "indexBufferBegin": l.index.0, "indexBufferEnd": l.index.1,
                                    "vertexBufferBegin": l.vertex.0, "vertexBufferEnd": l.vertex.1,
                                }))
                                .collect::<Vec<_>>()
                        });
                        serde_json::json!({
                            "name": e.name, "materialName": e.material_name,
                            "diffuseTexture": e.diffuse.and_then(|id| names.get(&id)),
                            "lods": lods,
                        })
                    })
                    .collect();
                items.push(serde_json::json!({
                    "name": f.name, "aabb": aabb(g.aabb), "geometryBox": aabb(g.geometry_box),
                    "joints": joints, "modelElements": elements,
                }));
            }
            if failed > 0 {
                say!(err, "warning: {failed} Geometry records could not be read");
            }
            say!(out, "{}", serde_json::Value::Array(items));
            Ok(0)
        }
        Command::Db {
            command: DbCommand::Texture { file, filter },
        } => {
            let limits = Limits::default();
            let raw = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let payload = inflate_db(raw.as_slice(), &limits).unwrap_or(raw);
            let db = adv_core::db32::parse(&payload, &limits)
                .map_err(|e| format!("{}: {e}", file.display()))?;
            if !db.is_7_0 {
                return Err(format!(
                    "{}: only the 7.0 database is supported",
                    file.display()
                ));
            }
            let items: Vec<_> = db
                .files
                .iter()
                .filter(|f| f.name.ends_with("(Texture).xdb"))
                .filter(|f| filter.as_deref().is_none_or(|p| wildcard(p, &f.name)))
                .filter_map(|f| Some((f, db.texture_record_7_0(&payload, f.db_id)?)))
                .map(|(f, t)| {
                    serde_json::json!({
                        "name": f.name,
                        "binaryFile": {"pack": t.binary_file.0, "file": t.binary_file.1},
                        "binaryFile2": {"pack": t.binary_file2.0, "file": t.binary_file2.1},
                        "width": t.width, "height": t.height,
                        "realWidth": t.real_width, "realHeight": t.real_height,
                        "mipSW": t.mip_sw, "mipsNumber": t.mips_number,
                        "pool": t.pool, "type": t.element_type,
                        "sourceFileCRC": t.source_file_crc,
                        "alphaTex": t.alpha_tex, "atlasPart": t.atlas_part,
                        "disableLODControl": t.disable_lod_control,
                        "generateMipChain": t.generate_mip_chain, "wrap": t.wrap,
                    })
                })
                .collect();
            say!(out, "{}", serde_json::Value::Array(items));
            Ok(0)
        }
        Command::Db {
            command: DbCommand::Packs { file },
        } => {
            let (_, db) = load_db(&file)?;
            for p in &db.packs {
                say!(out, "{p}");
            }
            Ok(0)
        }
        Command::Db {
            command:
                DbCommand::Grep {
                    file,
                    text,
                    min_len,
                    limit,
                    json,
                },
        } => db_grep(&file, &text, min_len, limit, json, out),
        Command::Db {
            command: DbCommand::Summary { file, json },
        } => db_summary(&file, json, out),
        Command::Db {
            command:
                DbCommand::List {
                    file,
                    filter,
                    struct_name,
                    json,
                },
        } => {
            let (payload, db) = load_db(&file)?;
            let types = db.type_tags(&payload);
            let rows: Vec<_> = db
                .files
                .iter()
                .filter(|f| filter.as_deref().is_none_or(|p| wildcard(p, &f.name)))
                .filter(|f| {
                    struct_name.as_deref().is_none_or(|s| {
                        types
                            .get(&f.db_id)
                            .is_some_and(|t| t.eq_ignore_ascii_case(s))
                    })
                })
                .collect();
            if json {
                let items: Vec<_> = rows
                    .iter()
                    .map(|f| serde_json::json!({"db_id": f.db_id, "struct": types.get(&f.db_id), "name": f.name}))
                    .collect();
                let doc = serde_json::json!({"schema": 1, "resources": items});
                say!(
                    out,
                    "{}",
                    serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?
                );
            } else {
                for f in rows {
                    say!(
                        out,
                        "{:>12}  {:<24} {}",
                        f.db_id,
                        types.get(&f.db_id).copied().unwrap_or("?"),
                        f.name
                    );
                }
            }
            Ok(0)
        }
        Command::Blobs { file } => {
            let raw = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let data = adv_core::geometry::inflate(&raw, &Limits::default())
                .map_err(|e| format!("{}: {e}", file.display()))?;
            let blobs = adv_core::blob::parse_blobs(&data)
                .map_err(|e| format!("{}: {e}", file.display()))?;
            say!(out, "id\toffset\tsize");
            for b in blobs {
                say!(out, "{}\t{}\t{}", b.id, b.offset, b.size);
            }
            Ok(0)
        }
        Command::Census { folder, json } => census(&folder, json, out),
        Command::VersionDiff { a, b } => {
            let limits = Limits::default();
            let load = |p: &Path| -> Result<adv_core::gamever::GameVersion, String> {
                let len = std::fs::metadata(p)
                    .map_err(|e| format!("{}: {e}", p.display()))?
                    .len();
                if len > 64 * 1024 * 1024 {
                    return Err(format!(
                        "{}: the file is too large for game.version",
                        p.display()
                    ));
                }
                let raw = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
                adv_core::gamever::parse(&raw, &limits).map_err(|e| format!("{}: {e}", p.display()))
            };
            let (va, vb) = (load(&a)?, load(&b)?);
            let d = adv_core::gamever::diff(&va, &vb);
            say!(out, "A: {} ({})", va.version, va.tag);
            say!(out, "B: {} ({})", vb.version, vb.tag);
            for (title, list, sign) in [
                ("Added", &d.added, '+'),
                ("Removed", &d.removed, '-'),
                ("Changed", &d.changed, '~'),
            ] {
                say!(out, "{title}: {}", list.len());
                for p in list {
                    say!(out, "{sign} {p}");
                }
            }
            Ok(0)
        }
        Command::Diff {
            a,
            b,
            paths,
            limit,
            per_archive,
            sums,
            all_files,
        } => {
            if sums {
                return diff_sums(&a, &b, all_files, out);
            }
            let (la, lb) = (list_paks(&a)?, list_paks(&b)?);
            say!(out, "A: {} ({} archive(s))", a.display(), la.len());
            say!(out, "B: {} ({} archive(s))", b.display(), lb.len());
            // Two single files are compared directly, whatever they are called.
            let direct = a.is_file() && b.is_file();
            let (ga, gb) = (
                group_paks(&la, per_archive || direct),
                group_paks(&lb, per_archive || direct),
            );
            let pairs = pair_paks(&ga, &gb, direct);
            let mut totals = [0usize; 3];
            let mut changed_paks = 0usize;
            let mut broken = Vec::new();
            for (name, pa, pb) in &pairs.both {
                let diff = match (merged_entries(pa), merged_entries(pb)) {
                    (Ok(x), Ok(y)) => adv_core::pakdiff::diff_entries(&x, &y),
                    (Err(e), _) | (_, Err(e)) => {
                        broken.push(e);
                        continue;
                    }
                };
                if diff.is_empty() {
                    continue;
                }
                changed_paks += 1;
                totals[0] += diff.added.len();
                totals[1] += diff.removed.len();
                totals[2] += diff.changed.len();
                say!(
                    out,
                    "~ {name}  (+{} -{} ~{})",
                    diff.added.len(),
                    diff.removed.len(),
                    diff.changed.len()
                );
                if paths {
                    let cap = if limit == 0 { usize::MAX } else { limit };
                    let all = diff
                        .added
                        .iter()
                        .map(|p| ('+', p))
                        .chain(diff.removed.iter().map(|p| ('-', p)))
                        .chain(diff.changed.iter().map(|p| ('~', p)));
                    for (sign, p) in all.clone().take(cap) {
                        say!(out, "    {sign} {p}");
                    }
                    if all.count() > cap {
                        say!(
                            out,
                            "    ... more files differ; raise --limit (0 shows all)"
                        );
                    }
                }
            }
            say!(out, "Archives only in A: {}", pairs.only_a.len());
            for n in &pairs.only_a {
                say!(out, "- {n}");
            }
            say!(out, "Archives only in B: {}", pairs.only_b.len());
            for n in &pairs.only_b {
                say!(out, "+ {n}");
            }
            say!(out, "Archives changed: {changed_paks}");
            say!(
                out,
                "Files in changed archives: +{} -{} ~{}",
                totals[0],
                totals[1],
                totals[2]
            );
            if !broken.is_empty() {
                say!(out, "Archives that could not be read: {}", broken.len());
                for e in &broken {
                    say!(out, "! {e}");
                }
            }
            Ok(0)
        }
        Command::Doctor {
            path,
            json,
            manifest,
        } => {
            let checks = adv_session::doctor::run_with(&path, manifest.as_deref());
            if json {
                let doc = serde_json::json!({"schema":1,"path":path.display().to_string(),
                    "checks":checks.iter().map(|c| serde_json::json!({
                        "check":c.name,"status":c.status.name(),"message":c.message})).collect::<Vec<_>>()});
                say!(
                    out,
                    "{}",
                    serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?
                );
            } else {
                for c in &checks {
                    say!(out, "{:<5} {:>12}  {}", c.status.name(), c.name, c.message);
                }
            }
            let failed = checks
                .iter()
                .any(|c| c.status == adv_session::doctor::Status::Fail);
            Ok(u8::from(failed) * 2)
        }
        Command::Bev {
            file,
            json,
            unpack,
            overwrite,
            event,
        } => {
            let raw = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let limits = Limits::default();
            let fail = |e: adv_core::error::Error| format!("{}: {e}", file.display());
            if let Some(out) = &unpack {
                refuse_existing(out, overwrite)?;
                let data = adv_core::bev::unpack(&raw, &limits).map_err(fail)?;
                let mut f = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(!overwrite)
                    .truncate(overwrite)
                    .open(out)
                    .map_err(|e| format!("{}: {e}", out.display()))?;
                std::io::Write::write_all(&mut f, &data).map_err(|e| e.to_string())?;
                say!(err, "{} bytes written to {}", data.len(), out.display());
            }
            let b = adv_core::bev::parse(&raw, &limits).map_err(fail)?;
            let event_details: Vec<serde_json::Value> = if adv_core::fev1::is_fev1(&raw, &limits) {
                adv_core::fev1::parse(&raw, &limits)
                    .map_err(fail)?
                    .groups
                    .iter()
                    .flat_map(adv_core::fev1::EventGroup::events_with_paths)
                    .map(|(path, e)| {
                        let details = e.details.as_ref().map(|d| {
                            serde_json::json!({
                                "volume": d.volume,
                                "pitch": d.pitch,
                                "priority": d.priority,
                                "maxPlaybacks": d.max_playbacks,
                                "mode": d.mode,
                                "minDistance": d.min_distance,
                                "maxDistance": d.max_distance,
                                "layers": d.layers,
                            })
                        });
                        serde_json::json!({
                            "path": path,
                            "category": e.category,
                            "details": details,
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            };
            if json {
                let doc = serde_json::json!({
                    "version": b.version,
                    "project": b.project,
                    "languages": b.languages,
                    "waveBanks": b.banks,
                    "categories": b.categories,
                    "names": b.strings,
                    "waves": b.waves,
                    "events": event_details,
                    "soundDefs": b.sound_defs.iter().map(|d| serde_json::json!({
                        "name": d.name,
                        "mode": d.mode,
                        "entries": d.entries.iter().map(|e| match e {
                            adv_core::fev1::PlaylistEntry::Wave(w) => serde_json::json!({
                                "type": "wave", "weight": w.weight, "file": w.file,
                                "bank": w.bank, "index": w.index, "length": w.length,
                            }),
                            adv_core::fev1::PlaylistEntry::Silence { weight } => {
                                serde_json::json!({ "type": "pause", "weight": weight })
                            }
                        }).collect::<Vec<_>>(),
                    })).collect::<Vec<_>>(),
                });
                say!(
                    out,
                    "{}",
                    serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?
                );
            } else {
                say!(out, "Project: {}", b.project);
                say!(out, "Format version: 0x{:08X}", b.version);
                if !b.languages.is_empty() {
                    say!(out, "Languages: {}", b.languages.join(", "));
                }
                for (title, items) in [
                    ("Wave banks", &b.banks),
                    ("Categories", &b.categories),
                    ("Events", &b.events),
                    ("Names", &b.strings),
                    ("Wave files", &b.waves),
                ] {
                    if !items.is_empty() {
                        say!(out, "{title} ({}):", items.len());
                        for i in items {
                            say!(out, "  {i}");
                        }
                    }
                }
                if !b.sound_defs.is_empty() {
                    say!(out, "Sound definitions ({}):", b.sound_defs.len());
                    for line in adv_core::bev::sound_def_lines(&b.sound_defs) {
                        say!(out, "  {line}");
                    }
                }
            }
            if let Some(event) = event {
                say!(out, "Event {event}:");
                for (d, distance) in b.definitions_for(&event) {
                    say!(out, "  {}  (distance {distance})", d.name);
                    for line in adv_core::bev::sound_def_lines(std::slice::from_ref(d)) {
                        say!(out, "  {line}");
                    }
                }
            }
            Ok(0)
        }
        Command::Fx {
            command: FxCommand::Info { file, json },
        } => cmd_fx((file, json), out),
        Command::Anim { file, json } => {
            let raw = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let data = adv_core::geometry::inflate(&raw, &Limits::default())
                .map_err(|e| format!("{}: {e}", file.display()))?;
            let fail = |e: adv_core::error::Error| format!("{}: {e}", file.display());
            let info = adv_core::animation::parse(&data).map_err(fail)?;
            let names = adv_core::animation::bone_names(&data).map_err(fail)?;
            let materials = adv_core::animation::material_tracks(&data).map_err(fail)?;
            if json {
                let doc = serde_json::json!({
                    "fps": info.fps,
                    "frames": info.frames,
                    "seconds": info.seconds(),
                    "bones": names,
                    "materials": materials.iter().map(|m| serde_json::json!({
                        "name": m.name,
                        "transparency": m.has_transparency,
                        "translateU": m.has_translate_u,
                        "translateV": m.has_translate_v,
                    })).collect::<Vec<_>>(),
                });
                say!(
                    out,
                    "{}",
                    serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?
                );
            } else {
                say!(out, "Frame rate: {} per second", info.fps);
                say!(out, "Frames: {} ({:.2} s)", info.frames, info.seconds());
                say!(out, "Bones: {}", names.len());
                for (i, n) in names.iter().enumerate() {
                    say!(out, "  {i:3} {n}");
                }
                say!(out, "Material tracks: {}", materials.len());
                for m in &materials {
                    let mut ch = Vec::new();
                    if m.has_transparency {
                        ch.push("transparency");
                    }
                    if m.has_translate_u {
                        ch.push("U shift");
                    }
                    if m.has_translate_v {
                        ch.push("V shift");
                    }
                    say!(out, "  {}  ({})", m.name, ch.join(", "));
                }
            }
            Ok(0)
        }
        Command::Geom { command } => {
            let (file, stride) = match &command {
                GeomCommand::Info { file, stride }
                | GeomCommand::Obj { file, stride, .. }
                | GeomCommand::Uv { file, stride, .. }
                | GeomCommand::Glb { file, stride, .. } => (file.clone(), *stride),
            };
            let raw = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let data = adv_core::geometry::inflate(&raw, &Limits::default())
                .map_err(|e| format!("{}: {e}", file.display()))?;
            let g = adv_core::geometry::parse(&data, stride)
                .map_err(|e| format!("{}: {e}", file.display()))?;
            match command {
                GeomCommand::Info { .. } => {
                    say!(
                        out,
                        "Vertices: {} (stride {} bytes)\nTriangles: {}\nBlock after the indices: {} bytes",
                        g.vertex_data.len() / g.stride,
                        g.stride,
                        g.indices.len() / 3,
                        g.tail_block
                    );
                    if let Ok(sk) = g.skeleton() {
                        say!(out, "Bones: {}", sk.bones.len());
                        for (i, b) in sk.bones.iter().enumerate() {
                            let parent = b
                                .parent
                                .map_or_else(|| "-".to_owned(), |p| sk.bones[p].name.clone());
                            say!(out, "  {i:3} {}  (parent: {parent})", b.name);
                        }
                    }
                    if let Some(skin) = g.skin() {
                        let used = skin.iter().filter(|s| s.bones[0].is_some()).count();
                        say!(out, "Vertices with bone weights: {used} of {}", skin.len());
                    }
                }
                GeomCommand::Glb {
                    output,
                    anim,
                    overwrite,
                    ..
                } => {
                    refuse_existing(&output, overwrite)?;
                    let glb = if let Some(a) = anim {
                        let raw = std::fs::read(&a).map_err(|e| format!("{}: {e}", a.display()))?;
                        let data = adv_core::geometry::inflate(&raw, &Limits::default())
                            .map_err(|e| format!("{}: {e}", a.display()))?;
                        let clip = adv_core::animation::decode(&data)
                            .map_err(|e| format!("{}: {e}", a.display()))?;
                        let name = a.file_name().map_or_else(
                            || "clip".to_owned(),
                            |n| n.to_string_lossy().into_owned(),
                        );
                        g.to_glb_animated(&clip, &name)
                    } else {
                        g.to_glb()
                    }
                    .map_err(|e| format!("{}: {e}", file.display()))?;
                    std::fs::write(&output, glb)
                        .map_err(|e| format!("{}: {e}", output.display()))?;
                    say!(out, "Wrote {}", output.display());
                }
                GeomCommand::Uv {
                    output,
                    size,
                    overwrite,
                    ..
                } => geom_uv(&g, size, &output, overwrite, out)?,
                GeomCommand::Obj {
                    output, overwrite, ..
                } => {
                    refuse_existing(&output, overwrite)?;
                    let name = file
                        .file_name()
                        .map_or_else(|| "model".to_owned(), |n| n.to_string_lossy().into_owned());
                    std::fs::write(&output, g.to_obj(&name))
                        .map_err(|e| format!("{}: {e}", output.display()))?;
                    say!(out, "Wrote {}", output.display());
                }
            }
            Ok(0)
        }
        Command::Db {
            command: DbCommand::Find { paths, output },
        } => {
            let mut paks: Vec<PathBuf> = Vec::new();
            for p in &paths {
                if p.is_dir() {
                    let rd = std::fs::read_dir(p).map_err(|e| format!("{}: {e}", p.display()))?;
                    paks.extend(
                        rd.filter_map(Result::ok).map(|e| e.path()).filter(|f| {
                            f.extension().is_some_and(|x| x.eq_ignore_ascii_case("pak"))
                        }),
                    );
                } else {
                    paks.push(p.clone());
                }
            }
            paks.sort();
            let limits = Limits::default();
            let mut found = 0usize;
            for pak in &paks {
                let Ok(f) = File::open(pak) else {
                    say!(err, "warning: cannot open {}", pak.display());
                    continue;
                };
                let Ok(mut arc) = PakArchive::open(BufReader::new(f), limits) else {
                    say!(err, "warning: not a readable archive: {}", pak.display());
                    continue;
                };
                let entries = arc.entries().to_vec();
                for e in entries {
                    let name = e.path.to_string();
                    let leaf = name.rsplit('/').next().unwrap_or(&name);
                    if !leaf.to_lowercase().ends_with(".bin") || leaf.contains('(') {
                        continue;
                    }
                    let Ok((data, _)) = arc.read(&e, Layer::Raw) else {
                        continue;
                    };
                    let Some(ident) = adv_core::version::identify(&data) else {
                        continue;
                    };
                    found += 1;
                    let hex = ident.hex();
                    let client = ident.client();
                    let pak_name = pak
                        .file_name()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                    say!(out, "{pak_name}\t{name}\t{}\t{hex}\t{client}", e.size);
                    if let Some(out) = &output {
                        let stem = pak
                            .file_stem()
                            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                        let dir = out.join(&stem);
                        std::fs::create_dir_all(&dir)
                            .map_err(|er| format!("{}: {er}", dir.display()))?;
                        let target = dir.join(name.replace('/', "_"));
                        std::fs::write(&target, &data)
                            .map_err(|er| format!("{}: {er}", target.display()))?;
                    }
                }
            }
            say!(err, "{found} database(s) in {} pak file(s)", paks.len());
            Ok(0)
        }
        Command::Db {
            command: DbCommand::Textures { file, filter, json },
        } => {
            let (payload, db) = load_db(&file)?;
            let types = db.type_tags(&payload);
            let names: std::collections::HashMap<u64, &str> = db
                .files
                .iter()
                .map(|f| (f.db_id, f.name.as_str()))
                .collect();
            let mut rows: Vec<(adv_core::db::TextureRecord, Option<&str>)> = types
                .iter()
                .filter(|(_, s)| **s == "Texture")
                .filter_map(|(id, _)| db.texture_record(&payload, *id))
                .map(|r| (r, names.get(&r.db_id).copied()))
                .filter(|(_, n)| match (&filter, n) {
                    (None, _) => true,
                    (Some(p), Some(n)) => wildcard(p, n),
                    (Some(_), None) => false,
                })
                .collect();
            rows.sort_by_key(|(r, _)| r.db_id);
            if json {
                let items: Vec<_> = rows
                    .iter()
                    .map(|(r, n)| {
                        serde_json::json!({"db_id": r.db_id, "name": n, "type": r.kind,
                            "width": r.width, "height": r.height, "mips": r.mips})
                    })
                    .collect();
                let doc = serde_json::json!({"schema": 1, "textures": items});
                say!(
                    out,
                    "{}",
                    serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?
                );
            } else {
                for (r, n) in rows {
                    say!(
                        out,
                        "{:>12}  {:>5}x{:<5} type {} mips {}  {}",
                        r.db_id,
                        r.width,
                        r.height,
                        r.kind,
                        r.mips,
                        n.unwrap_or("-")
                    );
                }
            }
            Ok(0)
        }
        Command::Audio {
            command: AudioCommand::Scan { folder, json },
        } => audio_scan(&folder, json, out, err),
        Command::Audio {
            command:
                AudioCommand::Wave {
                    file,
                    index,
                    width,
                    rows,
                    json,
                },
        } => audio_wave(
            &WaveJob {
                file,
                index,
                width,
                rows,
                json,
            },
            out,
        ),
        Command::Audio {
            command: AudioCommand::List { file },
        } => {
            let bank = load_bank(&file)?;
            let codec = if bank.fsb4 {
                // FSB4 stores sample flags here, not an FSB5 codec number.
                bank.mode.to_string()
            } else {
                format!("{} ({})", bank.mode, adv_core::fsb::codec_name(bank.mode))
            };
            say!(
                out,
                "Streams: {} ({} version {}, codec mode {})",
                bank.streams.len(),
                if bank.fsb4 { "FSB4" } else { "FSB5" },
                bank.version,
                codec
            );
            for (i, s) in bank.streams.iter().enumerate() {
                let rate = s.frequency.map_or("?".to_owned(), |f| f.to_string());
                let secs = s.seconds().map_or("?".to_owned(), |v| format!("{v:.2}"));
                say!(
                    out,
                    "{:>4}  {rate:>6} Hz  {}ch  {secs:>8} s  {}",
                    i + 1,
                    s.channels,
                    s.name
                );
            }
            Ok(0)
        }
        Command::Audio {
            command:
                AudioCommand::Export {
                    file,
                    output,
                    overwrite,
                    vgmstream,
                    format,
                },
        } => {
            let bytes = unwrap_bank_file(&file)?;
            let output = match output {
                Some(o) => o,
                None => {
                    let work = work::work_dir().0;
                    let stem = file
                        .file_stem()
                        .map_or_else(|| "bank".to_owned(), |s| s.to_string_lossy().into_owned());
                    let ext = match format {
                        AudioFormat::Mp3 => "mp3",
                        AudioFormat::Ogg => "ogg",
                        AudioFormat::Wav => "wav",
                    };
                    work.join(format!("{stem}_{ext}"))
                }
            };
            std::fs::create_dir_all(&output).map_err(|e| format!("{}: {e}", output.display()))?;
            let external =
                vgmstream.or_else(|| std::env::var_os("ADV_VGMSTREAM").map(PathBuf::from));
            if external.is_some() && format != AudioFormat::Wav {
                return Err("--format mp3 and ogg work with the built-in decoder only".to_owned());
            }
            let Some(tool) = external else {
                let bank = parse_bank(&bytes, &Limits::default()).map_err(|e| e.to_string())?;
                let (mut done, mut failed, mut skipped) = (0usize, 0usize, 0usize);
                for (i, s) in bank.streams.iter().enumerate() {
                    let safe: String = s
                        .name
                        .chars()
                        .map(|c| {
                            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                                '_'
                            } else {
                                c
                            }
                        })
                        .collect();
                    let ext = match format {
                        AudioFormat::Mp3 => "mp3",
                        AudioFormat::Ogg => "ogg",
                        AudioFormat::Wav => "wav",
                    };
                    let target = output.join(format!("{safe}_{}.{ext}", i + 1));
                    if !overwrite && target.symlink_metadata().is_ok() {
                        say!(err, "exists, skipped: {}", target.display());
                        skipped += 1;
                        continue;
                    }
                    let encoded = match format {
                        AudioFormat::Ogg => bank.to_ogg(&bytes, i),
                        AudioFormat::Mp3 => bank.decode(&bytes, i).and_then(|p| p.to_mp3()),
                        AudioFormat::Wav => bank.decode(&bytes, i).map(|p| p.to_wav()),
                    };
                    match encoded {
                        Ok(data) => {
                            std::fs::write(&target, data)
                                .map_err(|e| format!("{}: {e}", target.display()))?;
                            done += 1;
                        }
                        Err(e) => {
                            say!(err, "stream {} ({}): {e}", i + 1, s.name);
                            failed += 1;
                        }
                    }
                }
                say!(
                    out,
                    "Decoded {done} stream(s){} to {}",
                    if skipped > 0 {
                        format!(", {skipped} existing kept")
                    } else {
                        String::new()
                    },
                    output.display()
                );
                return Ok(u8::from(failed > 0));
            };
            // vgmstream reads a plain .fsb, so a .bsb is inflated into a temporary file.
            let tmp = output.join(".adv-bank.tmp.fsb");
            std::fs::write(&tmp, &bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
            let result = std::process::Command::new(&tool)
                .current_dir(&output)
                .args(["-S", "0", "-o", "?n_?s.wav"])
                .arg(".adv-bank.tmp.fsb")
                .stdout(std::process::Stdio::null())
                .status();
            let _ = std::fs::remove_file(&tmp);
            match result {
                Ok(s) if s.success() => {
                    say!(
                        out,
                        "Decoded {} stream(s) to {}",
                        parse_bank(&bytes, &Limits::default()).map_or(0, |b| b.streams.len()),
                        output.display()
                    );
                    Ok(0)
                }
                Ok(s) => Err(format!("{} failed with {s}", tool.display())),
                Err(e) => Err(format!(
                    "cannot run {}: {e}. Install vgmstream-cli and pass --vgmstream <path> or set ADV_VGMSTREAM",
                    tool.display()
                )),
            }
        }
        Command::Tex {
            command: TexCommand::Info { file },
        } => {
            let levels = load_texture(&file)?;
            say!(out, "Levels: {}", levels.len());
            for l in &levels {
                say!(out, "  mip {:>2}: {} bytes", l.id, l.data.len());
            }
            if let Some(g) = adv_core::texheur::guess(&levels, None) {
                let (w, h) = g.size();
                say!(
                    out,
                    "Guess: {w}x{h} {:?} (candidates: {})",
                    g.format,
                    g.candidates
                        .iter()
                        .map(|(a, b)| format!("{a}x{b}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            match load_desc(&file) {
                Ok(d) => say!(
                    out,
                    "From .xdb: {}x{} (used {}x{}), {:?}, {} mip(s)",
                    d.width,
                    d.height,
                    d.real_width,
                    d.real_height,
                    d.format,
                    d.mips
                ),
                Err(_) => say!(
                    out,
                    "No .xdb next to the file: width, height and format must be given with --size and --dxt."
                ),
            }
            Ok(0)
        }
        Command::Tex {
            command:
                TexCommand::Convert {
                    file,
                    size,
                    dxt,
                    db,
                    db_id,
                    tdb,
                    index,
                    crop,
                    format,
                    mip,
                    channel,
                    output,
                    overwrite,
                },
        } => tex_convert(
            &ConvertJob {
                file,
                size,
                dxt,
                db,
                db_id,
                tdb,
                index,
                crop,
                format,
                mip,
                channel,
                output,
                overwrite,
            },
            err,
        ),
        Command::Tex {
            command:
                TexCommand::Import {
                    image,
                    like,
                    dxt,
                    output,
                    overwrite,
                },
        } => tex_import(&image, &like, dxt, &output, overwrite, out),
        Command::Tex {
            command:
                TexCommand::ConvertAll {
                    folder,
                    output,
                    format,
                    crop,
                    overwrite,
                },
        } => cmd_convert_all((folder, output, format, crop, overwrite), out, err),
        Command::Verify { path } => {
            let mut files = Vec::new();
            collect_files(&path, &mut files).map_err(|e| format!("{}: {e}", path.display()))?;
            files.retain(|f| {
                f.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("pak"))
            });
            let (mut ok, mut bad) = (0u64, 0u64);
            for f in files {
                let mut pak = match open(&f) {
                    Ok(p) => p,
                    Err(e) => {
                        bad += 1;
                        say!(err, "{e}");
                        continue;
                    }
                };
                let list: Vec<Entry> = pak.entries().to_vec();
                for e in &list {
                    match pak.read(e, Layer::Raw) {
                        Ok(_) => ok += 1,
                        Err(bind) => {
                            bad += 1;
                            say!(err, "{}!{}: {bind}", f.display(), e.path);
                        }
                    }
                }
                bad += pak.skipped().len() as u64;
            }
            say!(out, "Verified: {ok}, problems: {bad}");
            Ok(u8::from(bad > 0))
        }
        Command::Hex { command } => hex::run_hex(command, out),
        Command::Fs { command } => fs::run_fs(command, out),
        Command::Proc { command } => proc::run_proc(command, out),
        Command::ExportAll {
            folder,
            path,
            mode,
            output,
        } => cmd_export_all(&folder, &path, &mode, &output, out),
        Command::Watch {
            folder,
            interval,
            count,
            timeout,
            verify,
        } => watch::run_watch(&folder, interval, count, timeout, verify, out, err),
        Command::Work { command } => work::run_work(command, out),
        Command::Batch {
            plan,
            keep_going,
            dry_run,
        } => batch::run_batch(&plan, keep_going, dry_run, out, err),
        Command::Manifest { command } => manifest::run_manifest(command, out),
        Command::Loc {
            command:
                LocCommand::Dump {
                    file,
                    entry,
                    format,
                    output,
                    overwrite,
                    bom,
                },
        } => {
            let loc = load_loc(&file, entry.as_deref())?;
            let bytes = render(&loc, &format, bom)?;
            match output {
                Some(p) => {
                    refuse_existing(&p, overwrite)?;
                    std::fs::write(&p, bytes).map_err(|e| format!("{}: {e}", p.display()))?
                }
                None => out.write_all(&bytes).map_err(|e| e.to_string())?,
            }
            Ok(0)
        }
        Command::Search {
            path,
            query,
            keys,
            limit,
        } => {
            let q = query.to_lowercase();
            let mut files = Vec::new();
            collect_files(&path, &mut files).map_err(|e| format!("{}: {e}", path.display()))?;
            let (mut left, mut problems) = (limit, 0u64);
            for f in files {
                if left == 0 {
                    break;
                }
                let ext = f
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let label = f.display().to_string();
                if ext == "loc" {
                    match load_loc(&f, None) {
                        Ok(l) => search_items(&label, &l.items, &q, keys, &mut left, out),
                        Err(e) => {
                            problems += 1;
                            say!(err, "skipped: {e}");
                        }
                    }
                } else if ext == "pak" {
                    let Ok(pak) = open(&f) else { continue };
                    let names: Vec<String> = pak
                        .entries()
                        .iter()
                        .filter(|e| e.path.as_str().to_ascii_lowercase().ends_with(".loc"))
                        .map(|e| e.path.as_str().to_owned())
                        .collect();
                    for n in names {
                        match load_loc(&f, Some(&n)) {
                            Ok(l) => search_items(
                                &format!("{label}!{n}"),
                                &l.items,
                                &q,
                                keys,
                                &mut left,
                                out,
                            ),
                            Err(e) => {
                                problems += 1;
                                say!(err, "skipped: {e}");
                            }
                        }
                    }
                }
            }
            Ok(if problems > 0 { 2 } else { 0 })
        }
        Command::Pack {
            folder,
            source,
            output,
            i_know,
        } => pack_folder(&folder, &source, &output, i_know, out, err),
        Command::ExtractAll { pak, output } => extract_all(&pak, &output, out, err),
        Command::VerifyRoundtrip { pak, keep } => verify_roundtrip(&pak, keep.as_deref(), out, err),
        Command::Extract {
            pak: path,
            output,
            filter,
            raw,
            overwrite,
            flat,
        } => {
            let mut pak = open(&path)?;
            let list: Vec<Entry> = selected(&pak, filter.as_deref())
                .into_iter()
                .cloned()
                .collect();
            let options = ExtractOptions {
                layer: if raw { Layer::Raw } else { Layer::Decoded },
                overwrite,
                flat,
            };
            let (mut done, mut existing, mut failed) = (0u64, 0u64, 0u64);
            for e in &list {
                match extract_entry(&mut pak, e, &output, options) {
                    Ok(Outcome::Written { renamed, .. }) => {
                        done += 1;
                        if renamed {
                            say!(err, "renamed for this platform: {}", e.path);
                        }
                    }
                    Ok(Outcome::Exists(p)) => {
                        existing += 1;
                        say!(err, "exists, kept: {}", p.display());
                    }
                    Err(bind) => {
                        failed += 1;
                        say!(err, "failed {}: {bind}", e.path);
                    }
                }
            }
            warn_skipped(&pak, err);
            say!(
                out,
                "Extracted: {done}, kept existing: {existing}, failed: {failed}"
            );
            let partial = failed > 0 || existing > 0 || !pak.skipped().is_empty();
            Ok(if partial { 2 } else { 0 })
        }
    }
}

/// Stack of the thread that builds the command-line parser.
const PARSE_STACK_BYTES: usize = 16 * 1024 * 1024;

/// Parses `argv` (without the program name) and runs the command, writing the report into
/// `out` and diagnostics into `err`. This is what the binary calls and what the console of
/// the Tools tab calls.
///
/// # Errors
/// Propagates the command's own error string.
pub fn run_args(
    args: Vec<String>,
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> Result<u8, String> {
    // Building the parser of this many subcommands needs more stack than a test thread or the
    // worker of the console has in a debug build, so it is done on a thread of its own.
    let parse = |args: Vec<String>| {
        <Cli as clap::Parser>::try_parse_from(std::iter::once("adv".to_owned()).chain(args))
    };
    let parsed = std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(PARSE_STACK_BYTES)
            .spawn_scoped(scope, || parse(args.clone()))
            .ok()
            .and_then(|t| t.join().ok())
    })
    .unwrap_or_else(|| parse(args));
    match parsed {
        Ok(cli) => match cli.command {
            Some(command) => run(command, out, err),
            None => Ok(0),
        },
        Err(e) => {
            // `--version` and `--help` arrive here on purpose: they print to stdout and succeed.
            if matches!(
                e.kind(),
                clap::error::ErrorKind::DisplayVersion | clap::error::ErrorKind::DisplayHelp
            ) {
                let _ = std::write!(out, "{}", e.render());
                return Ok(0);
            }
            let _ = std::write!(err, "{}", e.render());
            Ok(2)
        }
    }
}

/// The core version, for the banner of the binary.
#[must_use]
pub fn core_version() -> &'static str {
    adv_core::version()
}

/// `adv diff --sums`: two folders (or two files) compared by the checksums of their files.
fn diff_sums(
    a: &Path,
    b: &Path,
    all_files: bool,
    out: &mut dyn std::io::Write,
) -> Result<u8, String> {
    let ext = (!all_files && (a.is_dir() || b.is_dir())).then_some("pak");
    let mut progress = |p: &str| eprintln!("hashing {p}");
    let r = adv_session::manifest::compare_folders(a, b, ext, &mut progress)?;
    say!(out, "A: {}", a.display());
    say!(out, "B: {}", b.display());
    for c in &r.changed {
        match &c.sums {
            None => say!(out, "~ {}  size {} -> {} B", c.path, c.size_a, c.size_b),
            Some((x, y)) => say!(out, "~ {}  sha256 {x} != {y}", c.path),
        }
    }
    say!(out, "Only in A: {}", r.only_a.len());
    for p in &r.only_a {
        say!(out, "- {p}");
    }
    say!(out, "Only in B: {}", r.only_b.len());
    for p in &r.only_b {
        say!(out, "+ {p}");
    }
    say!(
        out,
        "Compared: {} file(s), same: {}, different: {}; hashed {} MiB",
        r.compared,
        r.same,
        r.changed.len(),
        r.hashed_bytes / (1024 * 1024)
    );
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::{compare_files, locate_difference, wildcard};
    use std::io::Write;

    #[test]
    fn wildcard_matching() {
        assert!(wildcard("*.loc", "Bin/pack.rus.LOC"));
        assert!(wildcard("bin/*", "Bin/a/b"));
        assert!(wildcard("a*c*e", "abcde"));
        assert!(!wildcard("*.loc", "a.bin"));
        assert!(wildcard("*", ""));
        assert!(!wildcard("a", "ab"));
    }

    #[test]
    fn compare_files_finds_the_first_differing_byte() {
        let dir = tempfile::tempdir().expect("dir");
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        std::fs::write(&a, b"abcdefgh").expect("write");
        std::fs::write(&b, b"abcdefgh").expect("write");
        assert_eq!(compare_files(&a, &b).expect("compare"), None);
        // a difference inside the common prefix is reported, not the prefix end
        std::fs::write(&b, b"abcXefgh").expect("write");
        assert_eq!(compare_files(&a, &b).expect("compare"), Some(3));
        // a difference at byte 3 stays at byte 3 even when the length differs
        std::fs::write(&b, b"abcXefghijkl").expect("write");
        assert_eq!(compare_files(&a, &b).expect("compare"), Some(3));
        // an equal prefix before one file ends: the difference is the common end
        std::fs::write(&b, b"abcdefghXYZ").expect("write");
        assert_eq!(compare_files(&a, &b).expect("compare"), Some(8));
        // an empty second file differs at byte 0
        std::fs::write(&b, b"").expect("write");
        assert_eq!(compare_files(&a, &b).expect("compare"), Some(0));
    }

    #[test]
    fn locate_difference_names_the_entry_and_the_directory() {
        let dir = tempfile::tempdir().expect("dir");
        let pak = dir.path().join("t.pak");
        let mut f = zip::ZipWriter::new(std::fs::File::create(&pak).expect("create"));
        f.start_file(
            "a/b.txt",
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )
        .expect("start");
        f.write_all(b"hello world").expect("write");
        f.finish().expect("finish");
        let bytes = std::fs::read(&pak).expect("read");
        let data_at = bytes
            .windows(11)
            .position(|w| w == b"hello world")
            .expect("payload") as u64;
        let (region, name) = locate_difference(&pak, data_at);
        assert_eq!(region, "entry span");
        assert_eq!(name.as_deref(), Some("a/b.txt"));
        let end = bytes.len() - 22;
        let directory_at = u64::from(u32::from_le_bytes(
            bytes[end + 16..end + 20].try_into().expect("word"),
        ));
        let (region, name) = locate_difference(&pak, directory_at);
        assert_eq!(name, None);
        assert!(region.contains("central directory"), "{region}");
    }
}
