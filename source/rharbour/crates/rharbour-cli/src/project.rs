//! Project files (`.hbp`), option files (`.hbm`) and packages (`.hbc`) in
//! the format of hbmk2, the make tool of Harbour (`utils/hbmk2/hbmk2.prg`).
//!
//! A project is a list of command line options and file names. rHarbour
//! builds its Harbour sources; options for a C compiler or a linker have
//! no effect, and what cannot be done (C sources, resources, plugins) is
//! reported by a warning.

use rharbour_diagnostics::Diagnostic;
use rharbour_source::SourceMap;
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf, MAIN_SEPARATOR_STR};
use std::sync::atomic::{AtomicBool, Ordering};

/// Nesting of files that include each other (`_HBMK_NEST_MAX`).
const MAX_NESTING: usize = 10;

/// Read before everything else when it is in the current folder.
const AUTOMATIC: &str = "hbmk.hbm";

/// Extension of a library made from a project with `-hblib`.
pub const LIBRARY_EXTENSION: &str = "rbl";

/// Libraries whose functions are part of rHarbour, and the core libraries
/// that hbmk2 adds by itself.
const BUILT_IN_LIBRARIES: &[&str] = &[
    "hbct", "ct", "hbvm", "hbvmmt", "hbrtl", "hbrdd", "rddntx", "rddcdx", "rddfpt", "rdddbt",
    "hbsix", "hbmacro", "hbpp", "hbcommon", "hblang", "hbcpage", "codepage", "lang", "hbcplr",
    "hbdebug", "hbextern", "hbnf", "hbtip", "hbwin", "xhb", "gtcgi", "gtstd", "gttrm", "gtwin", "gtpca", "gtnul",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Program,
    /// `-hblib`: compiled modules in one file for `-l<name>`.
    Library,
    /// `-gh`: a `.hrb` module of each source.
    Modules,
    /// `-hbcontainer`: only builds the projects it refers to.
    Container,
}

/// One thing to build.
#[derive(Clone, Debug)]
pub struct Target {
    pub kind: Kind,
    /// Harbour sources; the first one is the main module.
    pub sources: Vec<PathBuf>,
    /// Headers read before every source (`.ch` among the sources).
    pub headers: Vec<PathBuf>,
    pub include_paths: Vec<PathBuf>,
    pub defines: Vec<(String, Option<String>)>,
    /// Output file without the extension of a program or library, unless
    /// the project gives one.
    pub output: PathBuf,
    /// `-main=`
    pub entry: Option<String>,
    /// Terminal driver of the program, when it is not the default one.
    pub gt: Option<String>,
    /// `-run` and `-runflag=`
    pub run: bool,
    pub run_args: Vec<String>,
    pub codepage: Option<String>,
    pub source_codepage: Option<String>,
    /// `-b`: with the debugger.
    pub debugger: bool,
    libraries: Vec<String>,
    library_paths: Vec<String>,
    folder: PathBuf,
}

/// One option or file name and where it was given.
#[derive(Clone, Debug)]
struct Param {
    text: String,
    /// `None` for the command line.
    file: Option<PathBuf>,
    line: usize,
}

impl Param {
    /// The folder relative names belong to.
    fn folder(&self) -> &Path {
        self.file
            .as_deref()
            .and_then(Path::parent)
            .unwrap_or(Path::new(""))
    }

    /// `text` as a path; relative ones start in the folder of the file.
    fn path(&self, text: &str) -> PathBuf {
        normalize(&self.folder().join(native(text)))
    }
}

/// Set by the language server, whose output belongs to the editor: no
/// warnings and texts of `-echo=`.
pub static QUIET: AtomicBool = AtomicBool::new(false);

/// Prints a text the project asked for.
fn say(message: &str) {
    if !QUIET.load(Ordering::Relaxed) {
        println!("{message}");
    }
}

pub fn warn(message: impl Into<String>) {
    if QUIET.load(Ordering::Relaxed) {
        return;
    }
    eprint!(
        "{}",
        Diagnostic::warning("W0002", message).render(&SourceMap::new())
    );
}

/// A warning about `param`.
fn warn_at(param: &Param, message: &str) {
    match &param.file {
        Some(file) => warn(format!(
            "{}:{}: `{}` {message}",
            file.display(),
            param.line,
            param.text
        )),
        None => warn(format!("`{}` {message}", param.text)),
    }
}

/// Both `/` and `\` separate folders in a project (`hb_DirSepToOS()`).
fn native(text: &str) -> String {
    text.replace(['/', '\\'], MAIN_SEPARATOR_STR)
}

/// Removes `.` and `name/..` from a path (`hb_PathNormalize()`).
fn normalize(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir
                if matches!(
                    result.components().next_back(),
                    Some(Component::Normal(_))
                ) =>
            {
                result.pop();
            }
            _ => result.push(part),
        }
    }
    result
}

fn extension(name: &str) -> String {
    Path::new(&native(name))
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// The rest of `text` after an option name of any case.
fn after<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let head = text.get(..name.len())?;
    head.eq_ignore_ascii_case(name).then(|| &text[name.len()..])
}

fn strip_quotes(text: &str) -> &str {
    text.strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .unwrap_or(text)
}

/// Splits a line at spaces outside of quotes; the quotes stay
/// (`hb_ATokens( cLine,, .T. )`).
fn tokens(line: &str) -> Vec<&str> {
    let mut result = Vec::new();
    let mut quote = None;
    let mut start = None;
    for (i, ch) in line.char_indices() {
        if quote.is_none() && ch.is_whitespace() {
            if let Some(start) = start.take() {
                result.push(&line[start..i]);
            }
            continue;
        }
        start.get_or_insert(i);
        match quote {
            Some(q) if q == ch => quote = None,
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            _ => {}
        }
    }
    result.extend(start.map(|start| &line[start..]));
    result
}

/// The text of a project file: UTF-8, up to the DOS end of file mark.
fn read_text(path: &Path) -> Result<String, String> {
    let data = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let text = String::from_utf8_lossy(&data);
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(&text);
    Ok(text.strip_suffix('\u{1A}').unwrap_or(text).to_string())
}

/// Whether a command line argument needs the project format.
pub fn is_project_file(arg: &str) -> bool {
    !arg.starts_with('-')
        && (arg.starts_with('@') || matches!(extension(arg).as_str(), "hbp" | "hbm" | "hbc"))
}

/// Files a name with `*` or `?` stands for, in alphabetical order.
fn expand(path: PathBuf) -> Vec<PathBuf> {
    let Some(pattern) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return vec![path];
    };
    if !pattern.contains(['*', '?']) {
        return vec![path];
    }
    let folder = path.parent().unwrap_or(Path::new("")).to_path_buf();
    let listed = if folder.as_os_str().is_empty() {
        Path::new(".")
    } else {
        &folder
    };
    let fold = |text: &str| -> Vec<char> {
        if cfg!(windows) {
            text.to_lowercase().chars().collect()
        } else {
            text.chars().collect()
        }
    };
    let pattern = fold(&pattern);
    let mut names: Vec<String> = std::fs::read_dir(listed)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| matches_wildcard(&pattern, &fold(name)))
        .collect();
    names.sort_by_key(|name| (name.to_lowercase(), name.clone()));
    names.into_iter().map(|name| folder.join(name)).collect()
}

fn matches_wildcard(pattern: &[char], name: &[char]) -> bool {
    match (pattern.split_first(), name.split_first()) {
        (None, None) => true,
        (Some(('*', rest)), _) => {
            matches_wildcard(rest, name)
                || name
                    .split_first()
                    .is_some_and(|(_, tail)| matches_wildcard(pattern, tail))
        }
        (Some(('?', rest)), Some((_, tail))) => matches_wildcard(rest, tail),
        (Some((p, rest)), Some((n, tail))) => p == n && matches_wildcard(rest, tail),
        _ => false,
    }
}

fn platform() -> &'static str {
    match std::env::consts::OS {
        "windows" => "win",
        "macos" => "darwin",
        "freebsd" | "netbsd" | "openbsd" | "dragonfly" => "bsd",
        other => other,
    }
}

fn cpu() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        other => other,
    }
}

/// Platforms, compilers, processors and target types of hbmk2: as filters
/// they are false when they are not the selected ones, without looking for
/// a variable of that name.
const FIXED_KEYWORDS: &[&str] = &[
    "win", "wce", "dos", "os2", "bsd", "hpux", "sunos", "beos", "qnx", "android", "vxworks",
    "symbian", "linux", "darwin", "cygwin", "minix", "aix", "msvc", "msvc64", "msvcia64",
    "msvcarm", "msvcarm64", "pocc", "pocc64", "poccarm", "xcc", "tcc", "zig", "mingw", "mingw64",
    "mingwarm", "bcc", "bcc64", "watcom", "gcc", "gccomf", "djgpp", "hblib", "hbdyn", "hbdynvm",
    "hbimplib", "hbexe", "icc", "iccia64", "clang", "open64", "sunpro", "diab", "pcc", "x86",
    "x86_64", "ia64", "arm", "arm64", "mips", "sh", "allgcc", "allmingw", "allmsvc", "allbcc",
    "allpocc", "allicc", "shared", "mt", "lngcpp", "lngc", "winuni", "xhb", "hb10", "hb20",
    "hb30", "abstr",
];

/// What the options say so far.
struct State {
    kind: Option<Kind>,
    gui: bool,
    debug: bool,
    level: usize,
    /// The project file of the target.
    project: Option<PathBuf>,
    sources: Vec<PathBuf>,
    headers: Vec<PathBuf>,
    include_paths: Vec<PathBuf>,
    defines: Vec<(String, Option<String>)>,
    output_dir: Option<PathBuf>,
    output_name: Option<String>,
    entry: Option<String>,
    gt_given: bool,
    gt: Option<String>,
    run: bool,
    run_args: Vec<String>,
    codepage: Option<String>,
    source_codepage: Option<String>,
    debugger: bool,
    libraries: Vec<String>,
    library_paths: Vec<String>,
    /// Options and packages already reported or read.
    seen: HashSet<String>,
    /// C sources and object files, reported together.
    left_out: Vec<String>,
    stopped: bool,
}

/// Reads projects; keeps what they share.
#[derive(Default)]
pub struct Loader {
    /// `-env:` changes: name and value, `None` when deleted.
    environment: Vec<(String, Option<String>)>,
    /// Projects being read, to find cycles.
    open: Vec<PathBuf>,
    /// Projects already read; each is built once.
    done: HashSet<PathBuf>,
    targets: Vec<Target>,
}

impl Loader {
    /// Reads a project (`None`: only the command line) with the parameters
    /// of the command line. The targets come in the order to build them;
    /// the last one is the project itself, unless it was stopped.
    pub fn load(mut self, project: Option<&Path>, args: &[String]) -> Result<Vec<Target>, String> {
        self.target(project, args)?;
        Ok(self.targets)
    }

    fn target(&mut self, project: Option<&Path>, args: &[String]) -> Result<(), String> {
        let key = project.map(|p| p.canonicalize().unwrap_or_else(|_| p.to_path_buf()));
        if let Some(key) = &key {
            if self.open.contains(key) {
                return Err(format!(
                    "project {} refers to itself through other projects",
                    key.display()
                ));
            }
            if !self.done.insert(key.clone()) {
                return Ok(());
            }
            self.open.push(key.clone());
        }
        let mut state = State {
            kind: None,
            gui: false,
            debug: false,
            level: self.open.len().max(1),
            project: project.map(Path::to_path_buf),
            sources: Vec::new(),
            headers: Vec::new(),
            include_paths: Vec::new(),
            defines: Vec::new(),
            output_dir: None,
            output_name: None,
            entry: None,
            gt_given: false,
            gt: None,
            run: false,
            run_args: Vec::new(),
            codepage: None,
            source_codepage: None,
            debugger: false,
            libraries: Vec::new(),
            library_paths: Vec::new(),
            seen: HashSet::new(),
            left_out: Vec::new(),
            stopped: false,
        };
        let mut params = Vec::new();
        let automatic = Path::new(AUTOMATIC);
        let disabled = args.iter().any(|arg| arg.eq_ignore_ascii_case("-autohbm-"));
        if automatic.is_file() && !disabled {
            self.read(&state, automatic, 1, None, &mut params)?;
        }
        if let Some(project) = project {
            self.read(&state, project, 1, Some(args), &mut params)?;
        }
        for arg in args {
            let param = Param {
                text: arg.clone(),
                file: None,
                line: 0,
            };
            self.collect(&state, param, 0, Some(args), &mut params)?;
        }
        for param in params {
            self.option(&mut state, &param)?;
            if state.stopped {
                break;
            }
        }
        if key.is_some() {
            self.open.pop();
        }
        if !state.stopped {
            let target = finish(state)?;
            self.targets.push(target);
        }
        Ok(())
    }

    /// Reads the options of a `.hbp` or `.hbm` file (`HBM_Load()`). With
    /// `args`, projects it refers to are read as targets of their own.
    fn read(
        &mut self,
        state: &State,
        path: &Path,
        nesting: usize,
        args: Option<&[String]>,
        params: &mut Vec<Param>,
    ) -> Result<(), String> {
        let text = read_text(path)?;
        for (index, line) in text.lines().enumerate() {
            if line.starts_with('#') {
                continue;
            }
            for token in tokens(line) {
                let token = strip_quotes(token);
                if token.eq_ignore_ascii_case("-skip") {
                    return Ok(());
                }
                let param = Param {
                    text: token.to_string(),
                    file: Some(path.to_path_buf()),
                    line: index + 1,
                };
                self.collect(state, param, nesting, args, params)?;
            }
        }
        Ok(())
    }

    /// Follows a reference to another file or keeps the parameter.
    fn collect(
        &mut self,
        state: &State,
        param: Param,
        nesting: usize,
        args: Option<&[String]>,
        params: &mut Vec<Param>,
    ) -> Result<(), String> {
        if param.text.is_empty() {
            return Ok(());
        }
        let script = param.text.starts_with('@') && extension(&param.text) != "clp";
        let reference = param.text.starts_with('{') || !param.text.starts_with('-');
        let is = |ext: &str| reference && extension(&param.text) == ext;
        if !script && !is("hbm") && !is("hbp") {
            params.push(param);
            return Ok(());
        }
        let text = self.filter(state, &param.text, &param);
        let text = self.macros(state, &text, &param);
        let name = text.strip_prefix('@').unwrap_or(&text);
        if name.is_empty() {
            return Ok(());
        }
        // Scripts of hbmk2 itself: a dynamic library, installing.
        if name.starts_with("$hb_pkg_") {
            warn_at(&param, "is ignored: rHarbour does not have it");
            return Ok(());
        }
        let mut path = param.path(name);
        if script && path.extension().is_none() {
            path.set_extension("hbm");
        }
        if extension(name) != "hbp" {
            if nesting >= MAX_NESTING {
                return Err(format!("{}: files are nested too deep", path.display()));
            }
            return self.read(state, &path, nesting + 1, args, params);
        }
        let Some(args) = args else {
            warn_at(&param, "is ignored: a project cannot be started from here");
            return Ok(());
        };
        if self.open.len() >= MAX_NESTING {
            return Err(format!("{}: projects are nested too deep", path.display()));
        }
        if !path.is_file() {
            warn_at(&param, "is ignored: the project was not found");
            return Ok(());
        }
        // Options for all projects; files, the output and the start belong
        // to the project on the command line.
        let shared: Vec<String> = args
            .iter()
            .filter(|arg| {
                arg.starts_with('-')
                    && !arg.starts_with("-o")
                    && after(arg, "-run").is_none()
                    && after(arg, "-main=").is_none()
            })
            .cloned()
            .collect();
        self.target(Some(&path), &shared)
    }

    // ----- options ------------------------------------------------------

    /// One parameter, as the second pass of `__hbmk()` takes it.
    fn option(&mut self, state: &mut State, param: &Param) -> Result<(), String> {
        let text = self.filter(state, &param.text, param);
        if text.is_empty() {
            return Ok(());
        }
        if !text.starts_with('-') && !(cfg!(windows) && text.starts_with('/')) {
            let name = self.macros(state, &text, param);
            return self.input(state, &name, param);
        }
        if let Some(value) = after(&text, "-env:") {
            self.set_environment(value);
            return Ok(());
        }
        let text = self.macros(state, &text, param);
        let lower = text.to_ascii_lowercase();
        match lower.as_str() {
            "-hbexe" => state.kind = state.kind.or(Some(Kind::Program)),
            "-hblib" => state.kind = state.kind.or(Some(Kind::Library)),
            "-hbcontainer" => state.kind = state.kind.or(Some(Kind::Container)),
            "-hbdyn" | "-hbdynvm" | "-hbimplib" => {
                return Err(format!(
                    "{}: `{text}` is not possible, only programs (-hbexe) and libraries (-hblib)",
                    place(param)
                ));
            }
            "-clean" => return Err("`-clean` is not supported".into()),
            "-gui" | "-mwindows" => {
                state.gui = true;
                self.unsupported(state, param, "programs always run in a console");
            }
            "-std" | "-mconsole" => state.gui = false,
            "-debug" => state.debug = true,
            "-debug-" => state.debug = false,
            "-run" => state.run = true,
            "-run-" => state.run = false,
            "-stop" => state.stopped = true,
            _ => {
                if let Some(message) = after(&text, "-stop=") {
                    say(message);
                    state.stopped = true;
                } else if let Some(message) = after(&text, "-echo=") {
                    say(message);
                } else if !self.valued_option(state, &text, param) {
                    self.compiler_option(state, &text, param);
                }
            }
        }
        Ok(())
    }

    /// Options with a value and options without effect. `false` leaves the
    /// option to the compiler.
    fn valued_option(&mut self, state: &mut State, text: &str, param: &Param) -> bool {
        /// Options of the C compiler, the linker and the make process.
        const NO_EFFECT: &[&str] = &[
            "-inc", "-inc-", "-mt", "-st", "-shared", "-fullshared", "-fixshared", "-static",
            "-fullstatic", "-pic", "-pic-", "-nohblib", "-nohblib-", "-nomiscsyslib",
            "-nomiscsyslib-", "-nolibgrouping", "-nolibgrouping-", "-bldf", "-bldf-", "-optim",
            "-optim-", "-nooptim", "-nodebug", "-nulrdd", "-nulrdd-", "-nodefgt", "-nodefgt-",
            "-map", "-map-", "-nomap", "-implib", "-implib-", "-noimplib", "-winuni", "-winuni-",
            "-beep", "-beep-", "-nobeep", "-rebuild", "-rebuildall", "-rebuildpo", "-minipo",
            "-minipo-", "-nominipo", "-noinc", "-ignore", "-ignore-", "-noignore", "-hbcppmm",
            "-hbcppmm-", "-nohbcppmm", "-strip", "-strip-", "-nostrip", "-depimplib",
            "-depimplib-", "-instforce", "-instforce-", "-warn", "-warn-", "-nowarn", "-safe",
            "-safe-", "-compr", "-compr-", "-nocompr", "-head", "-head-", "-nohead", "-cpp",
            "-cpp-", "-nocpp", "-norun", "-trace", "-trace-", "-notrace", "-quiet", "-quiet-",
            "-info", "-pause", "-exitstr", "-autohbm", "-autohbm-", "-shl",
        ];
        const NO_EFFECT_VALUE: &[&str] = &[
            "-3rd=", "-bldf=", "-c=", "-cpp=", "-warn=", "-compr=", "-head=", "-jobs=", "-workdir=",
            "-implib=", "-lng=", "-hbx=", "-cflag=", "-cflag+=", "-ldflag=", "-ldflag+=",
            "-dflag=", "-dflag+=", "-aflag=", "-iflag=", "-resflag=", "-request=", "-autohbc=",
            "-deppkgname=", "-depkeyhead=", "-depoptional=", "-depcontrol=", "-depincroot=",
            "-depincpath=", "-depincpathlocal=", "-depimplibs=", "-depimplibd=", "-depfinish=",
            "-width=", "-lang=", "-build=", "-f",
        ];
        const NOT_YET: &[&str] = &[
            "-icon=", "-manifest=", "-sign=", "-signpw=", "-signflag=", "-instfile=",
            "-instpath=", "-vcshead=", "-tshead=", "-hbl", "-po=", "-plugin=", "-pi=", "-pflag=",
            "-ln=", "-comp=", "-plat=", "-cpu=",
        ];
        if let Some(value) = after(text, "-3rd=rharbour_") {
            match value.split_once('=') {
                Some(("codepage", id)) => state.codepage = Some(id.to_string()),
                Some(("source_codepage", id)) => state.source_codepage = Some(id.to_string()),
                _ => warn_at(param, "is ignored: unknown rHarbour option"),
            }
            return true;
        }
        if NO_EFFECT.iter().any(|name| text.eq_ignore_ascii_case(name)) {
            return true;
        }
        if NOT_YET.iter().any(|name| after(text, name).is_some()) {
            self.unsupported(state, param, "is not supported yet");
            return true;
        }
        if NO_EFFECT_VALUE.iter().any(|name| after(text, name).is_some()) {
            return true;
        }
        if let Some(name) = after(text, "-main=") {
            state.entry = Some(name.to_string());
        } else if let Some(value) = after(text, "-runflag=") {
            state.run_args.push(strip_quotes(value).to_string());
        } else if let Some(value) = after(text, "-prgflag=") {
            self.compiler_option(state, strip_quotes(value), param);
        } else if let Some(value) = after(text, "-incpath=") {
            add_include(state, param, value);
        } else if let Some(name) = after(text, "-gt") {
            self.terminal(state, name, param);
        } else if let Some(value) = text.strip_prefix("-o") {
            output(state, strip_quotes(value), param);
        } else if let Some(value) = text.strip_prefix("-L") {
            for path in strip_quotes(value).split(';').filter(|p| !p.is_empty()) {
                add_library_path(state, param, path);
            }
        } else if let Some(name) = text.strip_prefix("-l").filter(|n| !matches!(*n, "" | "-")) {
            add_library(state, strip_quotes(name));
        } else {
            return false;
        }
        true
    }

    /// Options of the Harbour compiler (`source/compiler/cmdcheck.c`).
    fn compiler_option(&mut self, state: &mut State, text: &str, param: &Param) {
        let option = &text[text.len().min(1)..];
        let lower = option.to_ascii_lowercase();
        let ignored = |state: &mut State, reason: &str| {
            if state.seen.insert(lower.clone()) {
                warn_at(param, reason);
            }
        };
        if !(text.starts_with('-') || cfg!(windows) && text.starts_with('/')) || option.is_empty() {
            return ignored(state, "is ignored: not an option of the compiler");
        }
        if let Some(name) = after(option, "undef:") {
            state.defines.retain(|(defined, _)| defined != name);
            return;
        }
        let first = lower.as_bytes()[0];
        match first {
            b'd' => {
                let (name, value) = match option[1..].split_once('=') {
                    Some((name, value)) => (name, Some(value.to_string())),
                    None => (&option[1..], None),
                };
                if name.is_empty() {
                    return ignored(state, "is ignored: a name is missing");
                }
                state.defines.retain(|(defined, _)| defined != name);
                state.defines.push((name.to_string(), value));
            }
            b'i' => {
                if !matches!(&option[1..], "" | "-" | "+") {
                    add_include(state, param, &option[1..]);
                }
            }
            b'u' if option[1..].starts_with('+') && option.len() > 2 => {
                push_new(&mut state.headers, param.path(strip_quotes(&option[2..])));
            }
            // They change what the program means.
            b'a' | b'k' | b'u' | b'v' | b'z' => ignored(
                state,
                "is ignored: rHarbour does not have this mode of the Harbour compiler",
            ),
            b'p' | b's' | b'j' => ignored(state, "is ignored: no such output"),
            // As in hbmk2, whatever the project makes otherwise.
            b'g' if lower.starts_with("gh") => state.kind = Some(Kind::Modules),
            b'b' if matches!(&option[1..], "" | "+" | "-") => state.debugger = &option[1..] != "-",
            // Warnings, line numbers, output format.
            b'b' | b'e' | b'g' | b'l' | b'm' | b'n' | b'q' | b'r' | b'w' => {}
            _ => ignored(state, "is ignored: unknown option"),
        }
    }

    /// `-gt<name>`: the first one is the default driver of the program.
    fn terminal(&mut self, state: &mut State, name: &str, param: &Param) {
        if state.gt_given || name.is_empty() {
            return;
        }
        state.gt_given = true;
        match name.to_ascii_lowercase().as_str() {
            "cgi" | "std" => state.gt = Some("CGI".into()),
            // The screen driver of each system, used when there is a
            // terminal.
            "win" | "trm" => {}
            _ => self.unsupported(
                state,
                param,
                "is not available, the program uses the default terminal driver",
            ),
        }
    }

    /// Reports a file, or an option once for all its values.
    fn unsupported(&self, state: &mut State, param: &Param, reason: &str) {
        let name = match param.text.split_once('=') {
            Some((name, _)) if name.starts_with('-') => name,
            _ => &param.text,
        };
        if state.seen.insert(format!("{name} {reason}")) {
            warn_at(param, reason);
        }
    }

    // ----- files --------------------------------------------------------

    /// A file name among the options.
    fn input(&mut self, state: &mut State, name: &str, param: &Param) -> Result<(), String> {
        let name = strip_quotes(name);
        if name.is_empty() {
            return Ok(());
        }
        match extension(name).as_str() {
            "hbc" => return self.find_package(state, name, param, 1),
            "lib" | "dll" | "so" | "dylib" | LIBRARY_EXTENSION => add_library(state, name),
            "" => {
                let mut path = param.path(name);
                path.set_extension("prg");
                push_new(&mut state.sources, path);
            }
            "ch" => {
                for path in expand(param.path(name)) {
                    push_new(&mut state.headers, path);
                }
            }
            "c" | "cpp" | "cc" | "cxx" | "cx" | "m" | "mm" | "o" | "obj" | "a" => {
                state.left_out.push(name.to_string());
            }
            "rc" | "res" | "def" | "po" | "pot" | "hbl" | "hrb" | "clp" => {
                self.unsupported(state, param, "is not supported yet");
            }
            "d" | "hbx" | "framework" | "h" => {}
            _ => {
                let found = expand(param.path(name));
                if found.is_empty() {
                    warn_at(param, "matches no file");
                }
                for path in found {
                    push_new(&mut state.sources, path);
                }
            }
        }
        Ok(())
    }

    /// `HBC_Find()`: the package beside the project or in the library
    /// folders. A package of a library built into rHarbour needs no file.
    fn find_package(
        &mut self,
        state: &mut State,
        name: &str,
        param: &Param,
        nesting: usize,
    ) -> Result<(), String> {
        let path = param.path(name);
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut places = vec![path.clone()];
        if let Some(file) = path.file_name() {
            for folder in &state.library_paths {
                places.push(library_folder(folder, &stem).join(file));
            }
        }
        match places.into_iter().find(|p| p.is_file()) {
            Some(found) => self.package(state, &found, nesting),
            None if is_built_in(&stem) => {
                define_package(state, &stem, "1");
                Ok(())
            }
            None => {
                // One of several packages on the line.
                let package = Param { text: name.to_string(), ..param.clone() };
                self.unsupported(state, &package, "was not found, its functions will be missing");
                Ok(())
            }
        }
    }

    /// Reads a package (`HBC_ProcessOne()`).
    fn package(&mut self, state: &mut State, path: &Path, nesting: usize) -> Result<(), String> {
        if nesting > MAX_NESTING {
            return Err(format!("{}: packages are nested too deep", path.display()));
        }
        if !state.seen.insert(format!("package {}", path.display())) {
            return Ok(());
        }
        let text = read_text(path)?;
        let mut version = "1".to_string();
        for (index, line) in text.lines().enumerate() {
            let mut param = Param {
                text: line.trim().to_string(),
                file: Some(path.to_path_buf()),
                line: index + 1,
            };
            if param.text.starts_with('#') {
                continue;
            }
            param.text = self.filter(state, &param.text, &param).trim().to_string();
            let Some((key, value)) = param.text.split_once('=') else {
                continue;
            };
            let key = key.to_ascii_lowercase();
            let value = value.to_string();
            let mut items = Vec::new();
            for item in tokens(&value) {
                let item = self.macros(state, strip_quotes(item), &param);
                if !item.is_empty() {
                    items.push(item);
                }
            }
            let prefix = match key.as_str() {
                "skip" | "stop" | "echo" => {
                    let message = self.macros(state, &value, &param);
                    if !message.is_empty() {
                        say(&message);
                    }
                    if key == "echo" {
                        continue;
                    }
                    state.stopped |= key == "stop";
                    break;
                }
                "sources" => {
                    for item in &items {
                        self.input(state, item, &param)?;
                    }
                    continue;
                }
                "headers" => {
                    for item in &items {
                        if !matches!(extension(item).as_str(), "" | "h" | "hpp" | "hh" | "mm") {
                            for path in expand(param.path(item)) {
                                push_new(&mut state.headers, path);
                            }
                        }
                    }
                    continue;
                }
                "hbcs" => {
                    for item in &items {
                        let name = match extension(item).as_str() {
                            "" => format!("{item}.hbc"),
                            _ => item.clone(),
                        };
                        self.find_package(state, &name, &param, nesting + 1)?;
                    }
                    continue;
                }
                "libs" => {
                    for item in &items {
                        if extension(item) == "hbc" {
                            self.find_package(state, item, &param, nesting + 1)?;
                        } else {
                            add_library(state, item);
                        }
                    }
                    continue;
                }
                "version" => {
                    if let Some(number) = version_number(value.trim()) {
                        version = number;
                    }
                    continue;
                }
                "env" => {
                    self.set_environment(&value);
                    continue;
                }
                "gt" | "gtdef" => {
                    let name = self.macros(state, &value, &param);
                    self.terminal(state, after(&name, "gt").unwrap_or(&name), &param);
                    continue;
                }
                "gui" | "run" | "debug" => {
                    let option = match (key.as_str(), value.eq_ignore_ascii_case("yes")) {
                        ("gui", false) => "-std".to_string(),
                        (key, true) => format!("-{key}"),
                        (key, false) => format!("-{key}-"),
                    };
                    let option = Param {
                        text: option,
                        ..param.clone()
                    };
                    self.option(state, &option)?;
                    continue;
                }
                "incpaths" => "-incpath=",
                "libpaths" => "-L",
                "prgflags" => "-prgflag=",
                "instfiles" => "-instfile=",
                "instpaths" => "-instpath=",
                "plugins" => "-plugin=",
                "psources" => "-pi=",
                // The rest is for the C compiler and the linker, or it
                // only describes the package.
                _ => continue,
            };
            for item in &items {
                self.valued_option(state, &format!("{prefix}{item}"), &param);
            }
        }
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        define_package(state, &stem, &version);
        Ok(())
    }

    // ----- filters and macros -------------------------------------------

    /// `ArchCompFilter()`: `{win&!gui}` in a parameter keeps it only when
    /// the expression is true. Braces after `$` and `%` are macros.
    fn filter(&self, state: &State, text: &str, param: &Param) -> String {
        let mut from = 0;
        while let Some(start) = text[from..].find('{').map(|p| p + from) {
            let Some(end) = text[start..].find('}').map(|p| p + start) else {
                break;
            };
            if text[..start].ends_with(['$', '%']) {
                from = end + 1;
                continue;
            }
            let expression = &text[start + 1..end];
            let rest = format!("{}{}", &text[..start], &text[end + 1..]);
            if expression.is_empty() {
                return rest;
            }
            let mut parser = Filter {
                loader: self,
                state,
                param,
                rest: expression,
            };
            return match parser.or() {
                Some(value) if parser.rest.trim_start().is_empty() => {
                    if value {
                        rest
                    } else {
                        String::new()
                    }
                }
                _ => {
                    warn_at(param, "is ignored: error in the filter expression");
                    String::new()
                }
            };
        }
        text.to_string()
    }

    /// `hbmk_KEYW()`: the value of a word in a filter.
    fn keyword(
        &self,
        state: &State,
        param: &Param,
        word: &str,
        comparison: Option<(char, &str)>,
    ) -> bool {
        if comparison.is_none() {
            match word {
                "rharbour" | "std" | "nodebug" | "static" | "st" | "winansi" | "unix"
                | "allwin" | "gui" | "debug" | "int64" => {
                    return match word {
                        "gui" => state.gui,
                        "std" => !state.gui,
                        "debug" => state.debug,
                        "nodebug" => !state.debug,
                        "unix" => cfg!(unix),
                        "allwin" => cfg!(windows),
                        _ => true,
                    }
                }
                _ if word == platform() || word == cpu() || word == target_type(state) => {
                    return true
                }
                _ if FIXED_KEYWORDS.contains(&word) => return false,
                _ => {}
            }
        }
        if let ("hb_ispath", Some(('=', value))) = (word, comparison) {
            let value = self.macros(state, value, param);
            let path = param.path(&value);
            return if value.ends_with(['/', '\\']) {
                path.is_dir()
            } else {
                path.is_file()
            };
        }
        let value = self.macro_value(state, word, param).to_lowercase();
        match comparison {
            None => !matches!(value.as_str(), "" | "0" | "no"),
            Some((operator, other)) => match operator {
                '=' => value == other.to_lowercase(),
                '>' => value > other.to_lowercase(),
                _ => value < other.to_lowercase(),
            },
        }
    }

    /// `MacroProc()`: replaces `${name}`.
    fn macros(&self, state: &State, text: &str, param: &Param) -> String {
        let mut result = String::new();
        let mut rest = text;
        while let Some(start) = rest.find("${") {
            let Some(end) = rest[start..].find('}').map(|p| p + start) else {
                break;
            };
            result.push_str(&rest[..start]);
            result.push_str(&self.macro_value(state, &rest[start + 2..end], param));
            rest = &rest[end + 1..];
        }
        result.push_str(rest);
        result
    }

    /// `MacroGet()`: a predefined macro, else an environment variable.
    fn macro_value(&self, state: &State, name: &str, param: &Param) -> String {
        let with_separator = |path: &Path| {
            let mut text = path.display().to_string();
            if !text.is_empty() && !text.ends_with(std::path::is_separator) {
                text.push_str(MAIN_SEPARATOR_STR);
            }
            text
        };
        let stem = |path: Option<&Path>| {
            path.and_then(Path::file_stem)
                .map(|s| s.to_string_lossy().into_owned())
        };
        let file = param.file.as_deref();
        let text = match name.to_ascii_lowercase().as_str() {
            "hb_root" => std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(with_separator))
                .unwrap_or_default(),
            "hb_dir" => with_separator(param.folder()),
            "hb_dirname" => std::path::absolute(param.folder().join("."))
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                .unwrap_or_default(),
            "hb_name" => stem(file).unwrap_or_default(),
            "hb_self" => file.map(|p| p.display().to_string()).unwrap_or_default(),
            "hb_curdir" => std::env::current_dir()
                .map(|p| with_separator(&p))
                .unwrap_or_default(),
            "hb_tempdir" => with_separator(&std::env::temp_dir()),
            "hb_targetname" => {
                stem(state.project.as_deref()).unwrap_or_else(|| ".adhoc.".to_string())
            }
            "hb_targettype" => target_type(state).into(),
            "hb_plat" | "hb_platform" | "hb_host_plat" => platform().into(),
            "hb_host_plat_unix" => if cfg!(unix) { "1" } else { "" }.into(),
            "hb_comp" | "hb_compiler" => "rharbour".into(),
            "hb_cpu" => cpu().into(),
            // The same version as `__HARBOUR__` in the preprocessor.
            "hb_ver" => "010302".into(),
            "hb_verstr" => "1.3.2".into(),
            "hb_major" => "1".into(),
            "hb_minor" => "3".into(),
            "hb_release" => "2".into(),
            "hb_first" => stem(state.sources.first().map(PathBuf::as_path)).unwrap_or_default(),
            "hb_outputdir" => state
                .output_dir
                .as_deref()
                .map(with_separator)
                .unwrap_or_default(),
            "hb_outputname" => {
                stem(state.output_name.as_deref().map(Path::new)).unwrap_or_default()
            }
            "hb_level" => state.level.to_string(),
            "hb_comp_ver" | "hb_build" | "hb_work" | "hb_workdynsub" | "hb_dynprefix"
            | "hb_dynsuffix" | "hb_dynext" | "hb_status" | "hb_revision" | "hb_bin" | "hb_lib"
            | "hb_lib3rd" | "hb_dyn" | "hb_inc" | "hb_addons" => String::new(),
            _ => self.variable(name),
        };
        text
    }

    fn variable(&self, name: &str) -> String {
        let same = |other: &str| {
            if cfg!(windows) {
                other.eq_ignore_ascii_case(name)
            } else {
                other == name
            }
        };
        match self.environment.iter().rev().find(|(n, _)| same(n)) {
            Some((_, value)) => value.clone().unwrap_or_default(),
            None if name.is_empty() || name.contains(['=', '\0']) => String::new(),
            None => std::env::var(name).unwrap_or_default(),
        }
    }

    /// `ProcEnvOption()`: `name=value`, `name+value` (append),
    /// `name#value` (insert before), `name-` (delete).
    fn set_environment(&mut self, text: &str) {
        let change = ['=', '+', '#', '-']
            .into_iter()
            .find_map(|op| text.split_once(op).map(|(name, value)| (op, name, value)))
            .filter(|(_, name, _)| !name.is_empty());
        let (name, value) = match change {
            Some(('=', name, value)) => (name, Some(value.to_string())),
            Some(('+', name, value)) => (name, Some(self.variable(name) + value)),
            Some(('#', name, value)) => (name, Some(value.to_string() + &self.variable(name))),
            Some((_, name, _)) => (name, None),
            None => (text, Some(String::new())),
        };
        self.environment.push((name.to_string(), value));
    }
}

fn place(param: &Param) -> String {
    match &param.file {
        Some(file) => format!("{}:{}", file.display(), param.line),
        None => "command line".into(),
    }
}

fn target_type(state: &State) -> &'static str {
    match state.kind {
        None | Some(Kind::Program) => "hbexe",
        Some(Kind::Library) => "hblib",
        Some(Kind::Modules) => "hbhrb",
        Some(Kind::Container) => "hbcontainer",
    }
}

fn push_new(list: &mut Vec<PathBuf>, path: PathBuf) {
    if !list.contains(&path) {
        list.push(path);
    }
}

fn add_include(state: &mut State, param: &Param, value: &str) {
    for path in strip_quotes(value).split(';').filter(|p| !p.is_empty()) {
        push_new(&mut state.include_paths, param.path(path));
    }
}

fn add_library(state: &mut State, name: &str) {
    if let Some(name) = name.strip_prefix('-') {
        state.libraries.retain(|n| !n.eq_ignore_ascii_case(name));
    } else if !name.is_empty() && !state.libraries.iter().any(|n| n == name) {
        state.libraries.push(name.to_string());
    }
}

/// Library folders keep `%{hb_name}`, which is the name of the library or
/// package that is searched.
fn add_library_path(state: &mut State, param: &Param, value: &str) {
    let path = param.path(value).display().to_string();
    if !state.library_paths.contains(&path) {
        state.library_paths.push(path);
    }
}

fn library_folder(folder: &str, name: &str) -> PathBuf {
    PathBuf::from(folder.replace("%{hb_name}", name))
}

fn is_built_in(name: &str) -> bool {
    BUILT_IN_LIBRARIES
        .iter()
        .any(|known| known.eq_ignore_ascii_case(name))
}

/// `HBMK_HAS_<NAME>` tells the sources that a package is linked.
fn define_package(state: &mut State, name: &str, version: &str) {
    let name: String = name
        .to_uppercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let name = format!("HBMK_HAS_{name}");
    state.defines.retain(|(defined, _)| *defined != name);
    state.defines.push((name, Some(version.to_string())));
}

/// `x.y.z` as one number, a byte for each part.
fn version_number(text: &str) -> Option<String> {
    let mut parts = [0u32; 3];
    for (part, text) in parts.iter_mut().zip(text.split('.')) {
        *part = u32::from(text.trim().parse::<u8>().ok()?);
    }
    Some(((parts[0] << 16) + (parts[1] << 8) + parts[2]).to_string())
}

/// `-o<name>`: a name, a folder (with a separator at the end) or both.
fn output(state: &mut State, value: &str, param: &Param) {
    if value.is_empty() {
        state.output_dir = None;
        state.output_name = None;
        return;
    }
    let value = native(value);
    let path = param.path(&value);
    if value.ends_with(std::path::is_separator) {
        state.output_dir = Some(path);
        return;
    }
    let has_folder = value.contains(std::path::is_separator);
    if has_folder || state.output_dir.is_none() {
        state.output_dir = Some(path.parent().unwrap_or(Path::new("")).to_path_buf());
    }
    state.output_name = path.file_name().map(|n| n.to_string_lossy().into_owned());
}

fn finish(state: State) -> Result<Target, String> {
    let kind = state.kind.unwrap_or(Kind::Program);
    let folder = state
        .project
        .as_deref()
        .or(state.sources.first().map(PathBuf::as_path))
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_default();
    if state.sources.is_empty() && kind != Kind::Container {
        return Err(match &state.project {
            Some(project) => format!("{}: the project has no Harbour sources", project.display()),
            None => "no Harbour sources are given".into(),
        });
    }
    if !state.left_out.is_empty() {
        let place = match &state.project {
            Some(project) => format!("{}: ", project.display()),
            None => String::new(),
        };
        warn(format!(
            "{place}only Harbour sources are built, functions of these files will be missing: {}",
            state.left_out.join(", ")
        ));
    }
    let folder_only = kind == Kind::Modules && state.sources.len() > 1;
    let name = state.output_name.filter(|_| !folder_only).unwrap_or_else(|| {
        state
            .sources
            .first()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    let mut include_paths = state.include_paths;
    // hbmk2 is started in the folder of the project, where the compiler
    // looks for headers, too.
    push_new(&mut include_paths, folder.clone());
    Ok(Target {
        kind,
        output: match state.output_dir.unwrap_or_else(|| folder.clone()) {
            // More modules go to a folder under the names of their sources.
            output if folder_only => output,
            output => output.join(name),
        },
        sources: state.sources,
        headers: state.headers,
        include_paths,
        defines: state.defines,
        entry: state.entry,
        gt: state.gt,
        run: state.run,
        run_args: state.run_args,
        codepage: state.codepage,
        source_codepage: state.source_codepage,
        debugger: state.debugger,
        libraries: state.libraries,
        library_paths: state.library_paths,
        folder,
    })
}

impl Target {
    /// The library files of `-l`: in the folders of `-L`, then beside the
    /// project. Names without a file are reported, unless rHarbour has
    /// their functions. Call when the projects before this one are built.
    pub fn library_files(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut missing = Vec::new();
        for library in &self.libraries {
            let name = native(library);
            let mut file = PathBuf::from(&name);
            if matches!(extension(&name).as_str(), "lib" | "dll" | "so" | "dylib") {
                file.set_extension("");
            }
            let stem = file.display().to_string();
            if extension(&stem) != LIBRARY_EXTENSION {
                // The name may have a dot of its own.
                file = PathBuf::from(format!("{stem}.{LIBRARY_EXTENSION}"));
            }
            let place = self
                .library_paths
                .iter()
                .map(|folder| library_folder(folder, &stem))
                .chain([self.folder.clone()])
                .map(|folder| folder.join(&file))
                .find(|path| path.is_file());
            match place {
                Some(path) => push_new(&mut found, path),
                None if is_built_in(&stem) => {}
                None => missing.push(library.as_str()),
            }
        }
        if !missing.is_empty() && self.kind == Kind::Program {
            warn(format!(
                "{}: libraries not found, their functions will be missing: {}",
                self.output.display(),
                missing.join(", ")
            ));
        }
        found
    }
}

/// A filter expression: `!`, `&`, `|` and parentheses.
struct Filter<'a> {
    loader: &'a Loader,
    state: &'a State,
    param: &'a Param,
    rest: &'a str,
}

impl<'a> Filter<'a> {
    fn accept(&mut self, ch: char) -> bool {
        self.rest = self.rest.trim_start();
        match self.rest.strip_prefix(ch) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    fn or(&mut self) -> Option<bool> {
        let mut value = self.and()?;
        while self.accept('|') {
            self.accept('|');
            value |= self.and()?;
        }
        Some(value)
    }

    fn and(&mut self) -> Option<bool> {
        let mut value = self.not()?;
        while self.accept('&') {
            self.accept('&');
            value &= self.not()?;
        }
        Some(value)
    }

    fn not(&mut self) -> Option<bool> {
        if self.accept('!') {
            return self.not().map(|value| !value);
        }
        if self.accept('(') {
            let value = self.or()?;
            return self.accept(')').then_some(value);
        }
        let text: &'a str = self.rest;
        let length = text
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .unwrap_or(text.len());
        let (word, rest) = text.split_at(length);
        if word.is_empty() || word.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        self.rest = rest;
        let mut comparison = None;
        if let Some(operator) = rest.chars().next().filter(|c| "=<>".contains(*c)) {
            let (value, rest) = rest[1..].strip_prefix('\'')?.split_once('\'')?;
            comparison = Some((operator, value));
            self.rest = rest;
        }
        Some(
            self.loader
                .keyword(self.state, self.param, word, comparison),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("rharbour-project-{name}-{}", std::process::id()));
        for (file, text) in files {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        root
    }

    fn load(root: &Path, file: &str, args: &[&str]) -> Result<Vec<Target>, String> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        Loader::default().load(Some(&root.join(file)), &args)
    }

    /// Loads a project of one file.
    fn one(name: &str, text: &str, args: &[&str]) -> (PathBuf, Target) {
        let root = folder(name, &[("app.hbp", text)]);
        let mut targets = load(&root, "app.hbp", args).unwrap();
        std::fs::remove_dir_all(&root).ok();
        (root, targets.pop().unwrap())
    }

    #[test]
    fn lines_split_at_spaces_outside_quotes() {
        assert_eq!(
            tokens("  a.prg \"my file.prg\"\t-DT=\"a b\" 'x y'"),
            ["a.prg", "\"my file.prg\"", "-DT=\"a b\"", "'x y'"]
        );
    }

    #[test]
    fn sources_options_and_comments() {
        let (root, target) = one(
            "basic",
            "\u{FEFF}# main program -hblib\r\n-obin/shop -n -w3 -es2 -inc\r\n\
             main src\\list.prg \"my file.prg\" main.prg\r\n\
             -iinclude;inc2 -DDEBUG -DNAME=\"a b\" -main=Start\r\n -gtcgi -gtwin\n\u{1A}",
            &[],
        );
        assert_eq!(target.kind, Kind::Program);
        let names = ["main.prg", "src/list.prg", "my file.prg"];
        assert_eq!(target.sources, names.map(|n| root.join(native(n))));
        assert_eq!(target.output, root.join("bin").join("shop"));
        assert_eq!(
            target.include_paths,
            [root.join("include"), root.join("inc2"), root.clone()]
        );
        assert_eq!(
            target.defines,
            [
                ("DEBUG".to_string(), None),
                ("NAME".to_string(), Some("\"a b\"".to_string()))
            ]
        );
        assert_eq!(target.entry.as_deref(), Some("Start"));
        assert_eq!(target.gt.as_deref(), Some("CGI"));
    }

    #[test]
    fn output_is_named_after_the_first_source() {
        let (root, target) = one("name", "src/first.prg second.prg", &[]);
        assert_eq!(target.output, root.join("first"));
        let (root, target) = one("dir", "-obin/ src/first.prg -oshop", &[]);
        assert_eq!(target.output, root.join("bin").join("shop"));
        let (_, target) = one("args", "first.prg -oshop", &["-oother", "extra.prg"]);
        assert_eq!(target.output.file_name().unwrap(), "other");
        assert_eq!(target.sources[1], Path::new("extra.prg"));
    }

    #[test]
    fn filters() {
        let own = platform();
        let other = if own == "win" { "linux" } else { "win" };
        let text = format!(
            "a {{{own}}}b {{!{own}}}c {{{other}|(rharbour&std)}}d {{{other}&std|std}}e \
             {{gui}}f -DX{{!!hbexe}} {{hb_plat='{own}'}}g {{hb_ver>'030000'}}h {{NO_SUCH_VAR}}i \
             -env:FLAG=yes {{FLAG}}j {{hb_ispath='app.hbp'}}k {{std&}}l"
        );
        let (_, target) = one("filter", &text, &[]);
        let names: String = target
            .sources
            .iter()
            .map(|p| p.file_stem().unwrap().to_string_lossy())
            .collect();
        assert_eq!(names, "abdegjk");
        assert_eq!(target.defines, [("X".to_string(), None)]);
    }

    #[test]
    fn macros() {
        let (root, target) = one(
            "macro",
            "-env:PART=x -env:PART+y -env:PART#z ${PART}.prg -o${hb_name}-${hb_plat} \
             -i${hb_dir}inc -L%{hb_name}/lib",
            &[],
        );
        assert_eq!(target.sources, [root.join("zxy.prg")]);
        assert_eq!(
            target.output,
            root.join(format!("app-{}", platform()))
        );
        assert_eq!(target.include_paths[0], root.join("inc"));
        assert_eq!(
            target.library_paths,
            [root.join("%{hb_name}").join("lib").display().to_string()]
        );
    }

    #[test]
    fn option_files_and_wildcards() {
        let root = folder(
            "files",
            &[
                ("app.hbp", "main.prg src/*.prg opt/common.hbm @opt/more\n-skip\nno.prg"),
                ("opt/common.hbm", "-iinc ../shared.prg"),
                ("opt/more.hbm", "-DMORE"),
                ("src/B.prg", ""),
                ("src/a.prg", ""),
                ("src/a.txt", ""),
            ],
        );
        let target = load(&root, "app.hbp", &[]).unwrap().pop().unwrap();
        std::fs::remove_dir_all(&root).ok();
        let names = ["main.prg", "src/a.prg", "src/B.prg", "shared.prg"];
        assert_eq!(target.sources, names.map(|n| root.join(native(n))));
        assert_eq!(target.include_paths[0], root.join("opt").join("inc"));
        assert_eq!(target.defines, [("MORE".to_string(), None)]);
    }

    #[test]
    fn packages() {
        let root = folder(
            "packages",
            &[
                ("app.hbp", "main.prg tools/tools.hbc hbct.hbc none.hbc"),
                (
                    "tools/tools.hbc",
                    "# package\nversion=1.2.3\nincpaths=include\nsources=extra.prg\n\
                     headers=common.ch\nprgflags=-DTOOLS -w3\nlibs=tools ${hb_name}x\n\
                     {gui}sources=no.prg\nhbcs=other\ncflags=-O3\nskip=\nsources=no.prg",
                ),
                ("tools/other.hbc", "hbcs=tools\nlibpaths=lib"),
            ],
        );
        let target = load(&root, "app.hbp", &[]).unwrap().pop().unwrap();
        std::fs::remove_dir_all(&root).ok();
        let tools = root.join("tools");
        assert_eq!(target.sources, [root.join("main.prg"), tools.join("extra.prg")]);
        assert_eq!(target.headers, [tools.join("common.ch")]);
        assert_eq!(target.include_paths[0], tools.join("include"));
        assert_eq!(target.libraries, ["tools", "toolsx"]);
        assert_eq!(target.library_paths, [tools.join("lib").display().to_string()]);
        let defines: Vec<_> = target
            .defines
            .iter()
            .map(|(name, value)| format!("{name}={}", value.as_deref().unwrap_or("")))
            .collect();
        assert_eq!(
            defines,
            ["TOOLS=", "HBMK_HAS_OTHER=1", "HBMK_HAS_TOOLS=66051", "HBMK_HAS_HBCT=1"]
        );
    }

    #[test]
    fn projects_in_projects_come_first_and_once() {
        let root = folder(
            "nested",
            &[
                ("all.hbp", "-hbcontainer lib/lib.hbp app/app.hbp"),
                ("lib/lib.hbp", "-hblib lib.prg"),
                ("app/app.hbp", "../lib/lib.hbp app.prg -L../lib -llib -lhbct"),
                ("a.hbp", "b.hbp a.prg"),
                ("b.hbp", "a.hbp b.prg"),
            ],
        );
        let targets = load(&root, "all.hbp", &["-DX", "-oname", "-run"]).unwrap();
        let cycle = load(&root, "a.hbp", &[]);
        std::fs::write(root.join("lib/lib.rbl"), "").unwrap();
        let libraries = targets[1].library_files();
        std::fs::remove_dir_all(&root).ok();
        let kinds: Vec<_> = targets.iter().map(|t| t.kind).collect();
        assert_eq!(kinds, [Kind::Library, Kind::Program, Kind::Container]);
        assert!(targets.iter().all(|t| t.defines.len() == 1));
        assert_eq!(targets[1].output, root.join("app").join("app"));
        assert!(!targets[1].run && targets[2].run);
        assert_eq!(libraries, [root.join("lib").join("lib.rbl")]);
        assert!(cycle.unwrap_err().contains("refers to itself"));
    }

    #[test]
    fn stop_and_errors() {
        let root = folder(
            "stop",
            &[
                ("stop.hbp", "a.prg -stop{rharbour} b.prg"),
                ("dll.hbp", "-hbdyn a.prg"),
                ("empty.hbp", "-inc"),
            ],
        );
        assert!(load(&root, "stop.hbp", &[]).unwrap().is_empty());
        assert!(load(&root, "dll.hbp", &[]).unwrap_err().contains("-hbdyn"));
        assert!(load(&root, "empty.hbp", &[]).is_err());
        assert!(load(&root, "missing.hbp", &[]).is_err());
        std::fs::remove_dir_all(&root).ok();
    }
}
