// Help for the console in the style of a network device's CLI: "?" after a command (or a part of
// one) explains it with a usage line and examples, "man <command>" and "help <command>" do the same.

/** The commands of `adv` (the headings of docs/CLI.md), used for completion and help. */
export const ADV_COMMANDS = [
  "anim", "audio export", "audio list", "audio scan", "audio wave", "batch", "bev", "blobs", "census", "db geometry", "db grep", "db summary", "db texture", "db visual-item", "deps", "diff", "bind-coverage", "dump-record",
  "doctor", "export-all", "extract", "extract-all", "fx info", "fs cp", "fs ls", "fs mkdir", "fs mv", "geom glb", "geom info", "geom obj", "geom uv", "hex diff", "hex dump", "hex entropy", "hex extract", "hex carve", "hex find", "hex histogram", "hex inspect", "hex patch", "hex sigs", "hex strings", "hex sum", "hex template", "info", "list", "loc dump", "manifest check", "manifest create", "pack",
  "proc dump", "proc list", "proc modules", "proc read", "proc regions", "proc stack", "proc strings", "proc threads",
  "query", "search", "tex convert", "tex convert-all", "tex import", "tex info", "tree", "verify", "verify-roundtrip", "version-diff", "vessel", "watch", "work",
] as const;

/** Words the console itself answers (they are not `adv` commands). */
export const BUILTINS = ["cd", "pwd", "ls", "dir", "mkdir", "md", "mv", "move", "ren", "rename", "cp", "copy", "clear", "cls", "help", "man"] as const;

/** Shell words (Linux and Windows) mapped to the `adv fs` command that does the job. */
export const SHELL_ALIASES: Record<string, string> = { ls: "fs ls", dir: "fs ls", mkdir: "fs mkdir", md: "fs mkdir", mv: "fs mv", move: "fs mv", ren: "fs mv", rename: "fs mv", cp: "fs cp", copy: "fs cp" };

/** `adv` arguments for a shell line such as `dir`, `copy a b /y`, `ls -l`; undefined when it is not one. */
export function shellArgs(words: string[], cwd: string): string[] | undefined {
  const sub = SHELL_ALIASES[(words[0] ?? "").toLowerCase()];
  if (sub === undefined) return undefined;
  const rest = words.slice(1).flatMap((w) => (/^(\/y|-f|-y|--force)$/i.test(w) ? ["--overwrite"] : /^(-[a-z]+|\/[a-z])$/i.test(w) ? [] : [w]));
  if (sub === "fs ls" && rest.length === 0 && cwd !== "") rest.push(cwd);
  return [...sub.split(" "), ...rest];
}

/** The synopsis (as in docs/CLI.md) and one or two examples of every command. */
export const ADV_USAGE: Record<(typeof ADV_COMMANDS)[number], { usage: string; examples: string[] }> = {
  anim: { usage: "anim <FILE> [--json]", examples: ["anim Clip.bin", "anim Clip.bin --json"] },
  "audio export": { usage: "audio export <FILE> -o <DIR> [--format wav|mp3] [--overwrite] [--vgmstream PATH]", examples: ["audio export Bank5.0.bsb -o out --format wav"] },
  "audio wave": { usage: "audio wave <FILE> [--index N] [--width N] [--rows N] [--json]", examples: ["audio wave Bank5.0.bsb --index 3", "audio wave Bank5.0.bsb --index 3 --json"] },
  "audio list": { usage: "audio list <FILE>", examples: ["audio list Bank5.0.bsb"] },
  "audio scan": { usage: "audio scan <FOLDER> [--json]", examples: ['audio scan "C:\\Games\\Allods\\data\\Packs"'] },
  bev: { usage: "bev <FILE> [--json] [--unpack PATH] [--overwrite] [--event EVENT]", examples: ["bev Sounds.bev", "bev Sounds.bev --unpack out --overwrite", "bev ASS.bev --event Cannons/Cannon_Common/Small"] },
  blobs: { usage: "blobs <FILE>", examples: ["blobs Model.bin"] },
  "db grep": { usage: "db grep <pack.bin> <TEXT> [--min-len N] [--limit N] [--json]", examples: ['db grep pack.bin wolf --limit 20'] },
  "db summary": { usage: "db summary <pack.bin> [--json]", examples: ["db summary pack.bin"] },
  "db geometry": { usage: "db geometry <pack.bin> [--filter <wildcard>]", examples: ['db geometry pack.bin --filter "*Wolf*"'] },
  "db texture": { usage: "db texture <pack.bin> [--filter <wildcard>]", examples: ['db texture pack.bin --filter "*Icon*"'] },
  "db visual-item": { usage: "db visual-item <pack.bin> [--filter <wildcard>]", examples: ['db visual-item pack.bin --filter "*Sword*"'] },
  diff: { usage: "diff <A> <B> [--paths] [--limit N] [--per-archive]", examples: ['diff "C:\\old\\data\\Packs" "C:\\new\\data\\Packs" --per-archive'] },
  "batch": { usage: "batch <plan.json> [--keep-going] [--dry-run]", examples: ["batch plan.json --dry-run", "batch plan.json --keep-going"] },
  census: { usage: "census <FOLDER> [--json]", examples: ['census "C:\\Games\\Allods"'] },
  "bind-coverage": { usage: "bind-coverage <client-folder> [--samples <N>]", examples: ['bind-coverage "C:\\Games\\Allods" --samples 20'] },
  census: { usage: "census <FOLDER> [--json]", examples: ['census "C:\\Games\\Allods"'] },
  "dump-record": { usage: "dump-record <pack.bin> <name-substring> [--bytes <N>]", examples: ["dump-record pack.bin Wolf --bytes 64"] },
  doctor: { usage: "doctor [PATH] [--manifest FILE] [--json]", examples: ['doctor "C:\\Games\\Allods"'] },
  extract: { usage: "extract <PAK> -o <DIR> [--filter PATTERN] [--raw] [--overwrite] [--flat]", examples: ['extract T.pak -o out --filter "*.txt"', "extract T.pak -o out --overwrite"] },
  "extract-all": { usage: "extract-all <pak> -o <folder>", examples: ["extract-all T.pak -o out"] },
  "geom glb": { usage: "geom glb <FILE> -o <OUT.glb> [--stride N] [--anim CLIP.bin] [--overwrite]", examples: ["geom glb Wolf.bin -o Wolf.glb --anim Run.bin"] },
  "geom info": { usage: "geom info <FILE> [--stride N]", examples: ["geom info Wolf.bin"] },
  "geom uv": { usage: "geom uv <FILE> -o <OUT.png> [--size N] [--stride N] [--overwrite]", examples: ["geom uv Wolf.bin -o Wolf_uv.png --size 2048"] },
  "geom obj": { usage: "geom obj <FILE> -o <OUT.obj> [--stride N] [--overwrite]", examples: ["geom obj Wolf.bin -o Wolf.obj"] },
  "fs cp": { usage: "fs cp <FROM> <TO> [--overwrite]   (console: cp, copy)", examples: ["fs cp Data.pak backup", "fs cp a.txt b.txt --overwrite"] },
  "fs ls": { usage: "fs ls [DIR]   (console: ls, dir)", examples: ["fs ls C:\\Games\\Allods", "fs ls"] },
  "fs mkdir": { usage: "fs mkdir <DIR>   (console: mkdir, md)", examples: ["fs mkdir out\\sounds", "fs mkdir out"] },
  "fs mv": { usage: "fs mv <FROM> <TO> [--overwrite]   (console: mv, move, ren, rename)", examples: ["fs mv a.txt b.txt", "fs mv a.txt out"] },
  "hex carve": { usage: "hex carve <FILE> [-o DIR] [--piece-max N] [--limit N] [--overwrite] [--json]", examples: ["hex carve Blob.bin", "hex carve Blob.bin -o pieces"] },
  "hex diff": { usage: "hex diff <A> <B> [--entry-a ENTRY] [--entry-b ENTRY] [--max-size N] [--limit N] [--json]", examples: ["hex diff old.bin new.bin"] },
  "hex dump": { usage: "hex dump <FILE> [--width N] [--json]", examples: ["hex dump Model.bin --offset 0x100 --length 64"] },
  "hex entropy": { usage: "hex entropy <FILE> [--block N] [--max-blocks N] [--json]", examples: ["hex entropy Sounds.bev --block 4096"] },
  "hex patch": { usage: "hex patch <FILE> [--set OFFSET=HEX]... [--insert OFFSET=HEX]... [--delete OFFSET:COUNT]... [-o <COPY>] [--overwrite]", examples: ["hex patch Model.bin --set 0x10=DEADBEEF", "hex patch Model.bin --delete 0x20:4 --insert 0x10=00"] },
  "hex extract": { usage: "hex extract <FILE> -o <OUTPUT> [--overwrite]", examples: ["hex extract pack.bin --offset 0x40 --length 256 -o part.bin"] },
  "hex find": { usage: "hex find <FILE> <PATTERN> [--text ENCODING | --regex [-i]] [--limit N] [--json]", examples: ["hex find Model.bin \"DE AD ?? EF\"", "hex find Model.bin Wolf --text utf16le", "hex find Model.bin \"ID=\\d{3}\" --regex"] },
  "hex histogram": { usage: "hex histogram <FILE> [--top N] [--json]", examples: ["hex histogram Model.bin --top 8"] },
  "hex inspect": { usage: "hex inspect <FILE> [--at OFFSET] [--json]", examples: ["hex inspect Model.bin --at 0x10"] },
  "hex template": { usage: "hex template <FILE> [-t <TEMPLATE.json> | --builtin NAME] [--json]", examples: ["hex template Blob.bin -t header.json", "hex template Model.(Geometry).bin --builtin geometry"] },
  "hex sigs": { usage: "hex sigs <FILE> [--limit N] [--json]", examples: ["hex sigs Blob.bin"] },
  "hex strings": { usage: "hex strings <FILE> [--min N] [--utf16] [--limit N] [--json]", examples: ["hex strings Model.bin --min 6 --utf16"] },
  "hex sum": { usage: "hex sum <FILE> [--compare OTHER] [--json]", examples: ["hex sum Data.pak", "hex sum Data.pak --compare Backup/Data.pak"] },
  "manifest check": { usage: "manifest check <DIR> <MANIFEST> [--json]", examples: ["manifest check \"allods 7.0\" allods-7.0.json"] },
  "manifest create": { usage: "manifest create <DIR> -o <FILE> [--overwrite]", examples: ["manifest create \"allods 7.0\" -o allods-7.0.json"] },
  info: { usage: "info <PAK> [--json]", examples: ["info T.pak", "info T.pak --json"] },
  list: { usage: "list <PAK> [--filter PATTERN] [--long] [--sort name|size] [--json]", examples: ["list T.pak --long", "list T.pak --filter *.txt --sort size"] },
  "loc dump": { usage: "loc dump <FILE> [--entry ENTRY] [--format csv|tsv|json] [-o FILE] [--overwrite] [--bom]", examples: ["loc dump Strings.bin --format csv -o strings.csv"] },
  pack: { usage: "pack <folder> --source <pak> -o <new.pak>", examples: ["pack out --source T.pak -o New.pak"] },
  search: { usage: "search <PATH> <QUERY> [--keys] [--limit N]", examples: ["search T.pak ok", "search T.pak ok --limit 20"] },
  "tex convert": { usage: "tex convert <FILE> -o <OUT> [--format png|dds] [--size WxH] [--dxt 1|3|5] [--db PACK.bin [--db-id ID]] [--tdb LIST] [--index N] [--crop] [--mip N] [--channel rgb|r|g|b|a] [--overwrite]", examples: ["tex convert Icon.bin -o icon.png", "tex convert Icon.bin -o icon.dds --format dds --dxt 5"] },
  "tex convert-all": { usage: "tex convert-all <FOLDER> -o <DIR> [--format png|dds] [--crop] [--overwrite]", examples: ["tex convert-all extracted -o pictures", "tex convert-all extracted -o dds --format dds"] },
  "deps": { usage: "deps <client-folder> <model> [--format text|json|dot] [--reverse [--under PATH] [--limit N]]", examples: ['deps "C:\\Games\\Allods" "Data.pak/UI/Icon.(Texture).bin" --reverse', 'deps "C:\\Games\\Allods" "Data.pak/Models/x.(Geometry).bin" --format dot'] },
  "query": { usage: "query <folder> [--kind K] [--name GLOB] [--min-size N] [--min-width N] [--min-vertices N] [--max-triangles N] [--limit N] [--format text|json]", examples: ['query "C:\\Games\\Allods" --kind model --min-vertices 20000', 'query "C:\\Games\\Allods" --kind texture --min-width 2048', 'query "C:\\Games\\Allods" --name "hero*" --kind model'] },
  "proc list": { usage: "proc list [--name TEXT]", examples: ["proc list", "proc list --name allods"] },
  "proc modules": { usage: "proc modules <PID>", examples: ["proc modules 4242"] },
  "proc regions": { usage: "proc regions <PID> [--readable]", examples: ["proc regions 4242 --readable"] },
  "proc threads": { usage: "proc threads <PID>", examples: ["proc threads 4242"] },
  "proc read": { usage: "proc read <PID> <ADDRESS> [SIZE]", examples: ["proc read 4242 0x140000000 64"] },
  "proc dump": { usage: "proc dump <PID> (--module NAME | --address A --size N | --all) [--minidump] [-o FILE] [--overwrite] [--limit-mib N]", examples: ["proc dump 4242 --module game.exe -o game.bin", "proc dump 4242 --all --minidump -o game.dmp"] },
  "proc strings": { usage: "proc strings <PID> [--module NAME] [--min-len N] [--grep TEXT] [--limit N]", examples: ["proc strings 4242 --grep .pak --limit 50"] },
  "proc stack": { usage: "proc stack <PID> [--tid N] [--ptr-size 4|8] [--limit N]", examples: ["proc stack 4242", "proc stack 4242 --tid 7788 --ptr-size 4"] },
  "fx info": { usage: "fx info <FILE> [--json]", examples: ["fx info Cannon_Shot01.(ParticleAnimation).bin", "fx info HitBody_Grade01.(ParticleAnimation).bin --json"] },
  vessel: { usage: "vessel <client-folder> [name] [--json] [--item ITEM] [--paint STATE] [--glb FILE | --export DIR]", examples: ['vessel "C:\\Games\\Cloud Pirates" Ship1 --glb D:\\out\\ship1.glb', 'vessel "C:\\Games\\Cloud Pirates" Ship1 --export D:\\out --paint Color_02', 'vessel "C:\\Games\\Cloud Pirates"', 'vessel "C:\\Games\\Cloud Pirates" Board_small_00 --json'] },
  "export-all": { usage: "export-all <folder> <path> --mode raw|png|dds|glb|obj|video|avi -o <dir>", examples: ['export-all "C:\\Games\\Allods" Packs/Creatures.p3.pak --mode glb -o D:\\out'] },
  "watch": { usage: "watch <folder> [--interval S] [--count N] [--timeout S] [--verify]", examples: ['watch "C:\\Games\\Allods\\Packs" --verify --count 1'] },
  "work": { usage: "work [show | set PATH | default PATH | clear]", examples: ["work", "work default D:\\Allods\\out", "work clear"] },
  "tex import": { usage: "tex import <IMAGE> --like <ORIGINAL.bin> -o <NEW.bin> [--dxt 1|3|5]", examples: ['tex import new.png --like "a.(Texture).bin" -o "out\\a.(Texture).bin" --dxt 5'] },
  "tex info": { usage: "tex info <FILE>", examples: ["tex info Icon.bin"] },
  tree: { usage: "tree <PAK> [--dir DIR] [--depth N]", examples: ["tree T.pak --dir Data --depth 1"] },
  verify: { usage: "verify <PATH>", examples: ["verify T.pak"] },
  "verify-roundtrip": { usage: "verify-roundtrip <PAK> [--keep DIR]", examples: ["verify-roundtrip T.pak"] },
  "version-diff": { usage: "version-diff <A> <B>", examples: ['version-diff "C:\\old\\game.version" "C:\\new\\game.version"'] },
};

/** Commands, subcommands and console words that start with what is typed (the typed text may be several words). */
export function commandMatches(typed: string): string[] {
  const t = typed.replace(/^\s+/, "").replace(/^adv\s+/, "").replace(/\s+/g, " ");
  return [...ADV_COMMANDS, ...BUILTINS].filter((c) => c.startsWith(t) && c !== t);
}

/** The longest command named at the start of `words`, or undefined. */
export function commandOf(words: string[]): (typeof ADV_COMMANDS)[number] | undefined {
  return [...ADV_COMMANDS].sort((a, b) => b.length - a.length).find((c) => {
    const w = c.split(" ");
    return w.every((x, i) => words[i] === x);
  });
}

/** Strips a leading "adv" and splits the rest. */
function words(text: string, split: (s: string) => string[]): string[] {
  return split(text.replace(/^\s*adv(\s+|$)/, ""));
}

/**
 * What "?" prints for `text` (the line without the "?"): the engine's own `--help` of the command,
 * its usage and examples; for a part of a command the commands that continue it; for nothing the list of all.
 * `run` runs `adv <args>` and returns its output.
 */
export async function helpFor(text: string, split: (s: string) => string[], run: (args: string[]) => Promise<string>, labels: { examples: string; none: string }): Promise<string> {
  let w = words(text, split);
  const alias = SHELL_ALIASES[(w[0] ?? "").toLowerCase()];
  if (alias !== undefined) w = [...alias.split(" "), ...w.slice(1)];
  const cmd = commandOf(w);
  if (cmd !== undefined) {
    const u = ADV_USAGE[cmd];
    const engine = (await run([...cmd.split(" "), "--help"])).trimEnd();
    return `${engine}\n\nadv ${u.usage}\n${labels.examples}:\n${u.examples.map((e) => `  adv ${e}`).join("\n")}`;
  }
  const typed = w.join(" ");
  const found = typed === "" ? [...ADV_COMMANDS] : commandMatches(typed).filter((c): c is (typeof ADV_COMMANDS)[number] => c in ADV_USAGE);
  if (found.length === 0) return `${labels.none}: ${typed}`;
  return found.map((c) => `adv ${ADV_USAGE[c].usage}`).join("\n");
}

/** One step of Tab completion: the new line and, when there is more than one way on, the options. */
export function completeLine(line: string, places: string[]): { line: string; options: string[] } {
  const lead = /^\s*adv\s+/.exec(line)?.[0] ?? "";
  const body = line.slice(lead.length);
  const cut = body.search(/\S*$/);
  const head = body.slice(0, cut);
  const last = body.slice(cut);
  const none = { line, options: [] as string[] };
  const make = (xs: string[], quoteIt = false): { line: string; options: string[] } => {
    if (xs.length === 0) return none;
    const one = xs[0] ?? "";
    const q = (x: string): string => (quoteIt && /\s/.test(x) ? `"${x}"` : x);
    return xs.length === 1 ? { line: `${lead}${head}${q(one)} `, options: [] } : { line: `${lead}${head}${commonPrefix(xs)}`, options: xs };
  };
  const w = splitSimple(head);
  const cmd = commandOf(w);
  if (cmd === undefined && w[0] !== "cd" && SHELL_ALIASES[w[0] ?? ""] === undefined) {
    // a command or a subcommand: complete the word being typed, whole commands decide which words fit
    const hits = commandMatches(body);
    return make([...new Set(hits.map((c) => c.split(" ")[w.length]).filter((x): x is string => x !== undefined && x.startsWith(last)))]);
  }
  if (last.startsWith("-") && cmd !== undefined) {
    return make([...new Set(ADV_USAGE[cmd].usage.match(/--?[A-Za-z][\w-]*/g) ?? [])].filter((f) => f.startsWith(last) && f !== last));
  }
  const q = last.replace(/^["']/, "");
  return make(places.filter((p) => p.toLowerCase().startsWith(q.toLowerCase()) && p !== q), true);
}

function splitSimple(s: string): string[] {
  return s.split(/\s+/).filter((x) => x !== "");
}

function commonPrefix(xs: string[]): string {
  let p = xs[0] ?? "";
  for (const x of xs) while (!x.startsWith(p)) p = p.slice(0, -1);
  return p;
}
