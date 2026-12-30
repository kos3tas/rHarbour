//! Command line interface of the rHarbour compiler and runtime.

mod exe;
mod project;

use exe::Image;
use project::{Kind, Target};
use rharbour_bytecode::{Module, Op};
use rharbour_diagnostics::{Diagnostic, Diagnostics};
use rharbour_source::SourceMap;
use rharbour_runtime::program::Program;
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
Usage:
  rharbour run <file.prg|file.rbc|file.hrb> [<module.prg> ...] [options]
               [-- <args>]
                                                compile if needed, then run;
                                                more modules are linked in,
                                                <args> go to the program
  rharbour build <file.prg|file.rbc> [<module.prg> ...] [-o <out>] [options]
                                                make one executable file; with
                                                -o <out.rbc> only bytecode
  rharbour build|run <project.hbp> [options]    the same for a project file of
                                                hbmk2; its options may be given
                                                here, too (-DNAME, -gtcgi, ...)
  rharbour cld <file.prg|project.hbp> [options] [-- <args>]
                                                like `run`, in the debugger on
                                                the screen of the terminal
  rharbour pp <file.prg> [options]              print the preprocessed source
  rharbour dap                                  debugger for editors with the
                                                Debug Adapter Protocol, on the
                                                standard input and output
  rharbour lsp                                  language server for editors with
                                                the Language Server Protocol, on
                                                the standard input and output
  rharbour --version                            print the version
  rharbour --help                               print this help

Options:
  -I <dir>          also search <dir> for #include files (repeatable)
  -D <name>[=<val>] define <name> for the preprocessor (repeatable)
  -gh               make a module `<name>.hrb` for hb_hrbLoad() of each source
                    instead of a program (`build`); `run` starts it, too
  -b                link in the debugger (`run` and `build`): AltD() or
                    Alt+D stops the program and opens it
  --codepage <ID>   code page of the program (CSKAM, CS852, CSWIN, ...);
                    string literals are converted to it and the program
                    prints to a UTF-8 terminal
  --source-codepage <ID>
                    code page of the source files (default UTF-8; a file
                    with a UTF-8 byte order mark stays UTF-8); without
                    --codepage, string literals keep their bytes
  --gt <name>       terminal driver of `run`: CGI (raw stream), DUMP (print
                    the screen at exit), TRM (Unix terminal), WIN (Windows
                    console); default: the screen driver on a terminal,
                    otherwise CGI
";

/// Options shared by `run` and `build`.
#[derive(Default)]
struct Options {
    output: Option<PathBuf>,
    codepage: Option<&'static rharbour_runtime::Codepage>,
    source_codepage: Option<&'static rharbour_runtime::Codepage>,
    gt: Option<String>,
    /// Arguments of the program (after `--`).
    args: Vec<OsString>,
    pp: rharbour_pp::Options,
    /// Function to start with instead of MAIN.
    entry: Option<String>,
    /// Terminal driver of the program without `--gt` or `//GT:`.
    default_gt: Option<String>,
    /// Library files (`.rbl`) of a project.
    libraries: Vec<PathBuf>,
    /// The debugger to connect to (`--debug-connect`, given by
    /// `rharbour dap`).
    debugger: Option<String>,
    /// The debugger in the terminal.
    cld: Cld,
    /// `-gh`: a module for `hb_hrbLoad()` of each source, no program.
    modules: bool,
}

/// Whether a program has the debugger in the terminal.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Cld {
    #[default]
    No,
    /// `-b`: it waits for `AltD()`, Alt+D, a breakpoint or an error.
    Linked,
    /// `rharbour cld`: it stops at the first line.
    Start,
}

fn usage_error(message: &str) -> ExitCode {
    eprint!("error: {message}\n\n{USAGE}");
    ExitCode::from(2)
}

/// Native stack of the program. Windows gives the main thread 1 MiB only,
/// where some 400 nested blocks would crash the program. The memory is only
/// reserved, it is taken as the stack grows.
const STACK_SIZE: usize = 256 << 20;

fn main() -> ExitCode {
    let thread = std::thread::Builder::new()
        .name("main".into())
        .stack_size(STACK_SIZE)
        .spawn(command_line);
    match thread {
        // A panic has printed its message; 101 is its exit code.
        Ok(thread) => thread.join().unwrap_or(ExitCode::from(101)),
        Err(e) => {
            eprintln!("error: cannot start the program: {e}");
            ExitCode::from(1)
        }
    }
}

fn command_line() -> ExitCode {
    // A program made by `rharbour build` is this executable with the
    // program attached; its whole command line belongs to the program.
    match exe::attached() {
        Ok(None) => {}
        Ok(Some(program)) => return run_attached(program),
        Err(e) => {
            eprintln!("error[E0006]: {e}");
            rharbour_runtime::gt::hold_console();
            return ExitCode::from(1);
        }
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (command, rest) = match args.split_first() {
        None => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Some((command, rest)) => (command.as_str(), rest),
    };
    match command {
        "--version" | "-V" if rest.is_empty() => {
            println!("rharbour {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        "--help" | "-h" if rest.is_empty() => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        "dap" if rest.is_empty() => {
            return match rharbour_dap::adapter::run() {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::from(1)
                }
            };
        }
        // Some editors add `--stdio`, the only way there is.
        "lsp" if rest.iter().all(|arg| arg == "--stdio") => return language_server(),
        "run" | "build" | "cld" | "pp" => {}
        _ => return usage_error("unrecognized arguments"),
    }
    // The arguments after `--` belong to the program.
    let own = rest.iter().take_while(|arg| *arg != "--");
    let in_project = command != "pp" && own.clone().any(|arg| project_file(arg).is_some());
    let mut project_args = Vec::new();
    let mut options = Options::default();
    // The debugger only runs the program in another way.
    let command = if command == "cld" {
        options.cld = Cld::Start;
        "run"
    } else {
        command
    };
    let mut file = None;
    let mut modules = Vec::new();
    let mut iter = rest.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-o" if command == "build" => match iter.next() {
                Some(path) => options.output = Some(PathBuf::from(path)),
                None => return usage_error("`-o` needs a file name"),
            },
            "-gh" if command == "build" && !in_project => options.modules = true,
            "--" if command == "run" => options.args = iter.by_ref().map(OsString::from).collect(),
            "--gt" if command == "run" => match iter.next() {
                Some(name) if rharbour_runtime::gt::Gt::is_driver(name) => {
                    options.gt = Some(name.clone())
                }
                Some(name) => return usage_error(&format!("unknown terminal driver `{name}`")),
                None => return usage_error("`--gt` needs a driver name"),
            },
            "--debug-connect" if command == "run" => match iter.next() {
                Some(address) => options.debugger = Some(address.clone()),
                None => return usage_error("`--debug-connect` needs an address"),
            },
            "-b" if command != "pp" && !in_project => {
                if options.cld == Cld::No {
                    options.cld = Cld::Linked;
                }
            }
            option @ ("--codepage" | "--source-codepage") => {
                let Some(id) = iter.next() else {
                    return usage_error(&format!("`{option}` needs a code page id"));
                };
                let page = if option == "--codepage" {
                    &mut options.codepage
                } else {
                    &mut options.source_codepage
                };
                match find_codepage(id) {
                    Ok(found) => *page = Some(found),
                    Err(code) => return code,
                }
            }
            // Options of hbmk2 are read with the project.
            option @ ("-I" | "-i" | "-D" | "-d") if in_project => match iter.next() {
                Some(value) => project_args.push(format!("{option}{value}")),
                None => return usage_error(&format!("`{option}` needs a value")),
            },
            _ if in_project => project_args.push(arg.clone()),
            _ if arg.starts_with("-I") || arg.starts_with("-i") => {
                let dir = match &arg[2..] {
                    "" => match iter.next() {
                        Some(dir) => dir.clone(),
                        None => return usage_error("`-I` needs a directory"),
                    },
                    dir => dir.to_string(),
                };
                options.pp.include_paths.push(PathBuf::from(dir));
            }
            _ if arg.starts_with("-D") || arg.starts_with("-d") => {
                let def = match &arg[2..] {
                    "" => match iter.next() {
                        Some(def) => def.clone(),
                        None => return usage_error("`-D` needs a name"),
                    },
                    def => def.to_string(),
                };
                let (name, value) = match def.split_once('=') {
                    Some((name, value)) => (name.to_string(), Some(value.to_string())),
                    None => (def, None),
                };
                if name.is_empty() {
                    return usage_error("`-D` needs a name");
                }
                options.pp.defines.push((name, value));
            }
            _ if file.is_none() && !arg.starts_with('-') => file = Some(PathBuf::from(arg)),
            _ if command != "pp" && !arg.starts_with('-') => modules.push(PathBuf::from(arg)),
            _ => return usage_error(&format!("unexpected argument `{arg}`")),
        }
    }
    if in_project {
        return projects(&project_args, &options, command == "run");
    }
    let Some(file) = file else {
        return usage_error("missing input file");
    };
    if command == "pp" {
        return print_preprocessed(&file, &options);
    }
    modules.insert(0, file);
    if command == "run" {
        run(&modules, &options, &modules[0])
    } else {
        build(&modules, &options)
    }
}

fn language_server() -> ExitCode {
    // The standard output belongs to the editor.
    project::QUIET.store(true, std::sync::atomic::Ordering::Relaxed);
    let host = rharbour_lsp::workspace::Host {
        projects: editor_projects,
        encoding: |id| rharbour_runtime::codepage::find(id).map(source_encoding),
    };
    match rharbour_lsp::server::run(host) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}

/// The programs and libraries of a project file, for the language server.
fn editor_projects(path: &Path) -> Result<Vec<rharbour_lsp::workspace::Project>, String> {
    let targets = project::Loader::default().load(Some(path), &[])?;
    let project = |target: Target| {
        let libraries = target.library_files();
        let modules = libraries.iter().filter_map(|path| exe::read_library(path).ok()).flatten();
        let functions = modules.flat_map(|m| m.functions).filter(|f| !f.is_static);
        let page = target.source_codepage.as_deref().and_then(rharbour_runtime::codepage::find);
        rharbour_lsp::workspace::Project {
            functions: functions.map(|f| f.name).collect(),
            sources: target.sources,
            headers: target.headers,
            include_paths: target.include_paths,
            defines: target.defines,
            encoding: page.map(source_encoding),
        }
    };
    let targets = targets.into_iter().filter(|t| t.kind != Kind::Container);
    Ok(targets.map(project).collect())
}

/// The project a command line argument names, or `None` when it is another
/// kind of argument. A name without extension is a project when there is
/// a `.hbp` file of that name.
fn project_file(arg: &str) -> Option<PathBuf> {
    if project::is_project_file(arg) {
        return Some(PathBuf::from(arg));
    }
    let path = Path::new(arg);
    if arg.starts_with('-') || path.extension().is_some() {
        return None;
    }
    let path = path.with_extension("hbp");
    path.is_file().then_some(path)
}

/// `rharbour build` and `rharbour run` with project files.
fn projects(args: &[String], options: &Options, run_it: bool) -> ExitCode {
    let mut files = Vec::new();
    let mut shared = Vec::new();
    for arg in args {
        match project_file(arg) {
            Some(path) if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("hbp")) => {
                files.push(Some(path));
            }
            _ => shared.push(arg.clone()),
        }
    }
    if files.len() > 1 && (run_it || options.output.is_some()) {
        return usage_error("only one project can be run or have an output name");
    }
    if files.is_empty() {
        files.push(None);
    }
    for file in files {
        let targets = match project::Loader::default().load(file.as_deref(), &shared) {
            Ok(targets) => targets,
            Err(e) => return fail(Diagnostic::error("E0007", e), &SourceMap::new()),
        };
        let count = targets.len();
        for (index, target) in targets.into_iter().enumerate() {
            let is_last = index + 1 == count;
            let output = options.output.as_deref().filter(|_| is_last);
            let settings = match target_options(&target, options, output) {
                Ok(settings) => settings,
                Err(code) => return code,
            };
            let code = match target.kind {
                Kind::Container if run_it && is_last => {
                    return usage_error("this project makes no program to run");
                }
                Kind::Library if run_it && is_last => {
                    return usage_error("this project makes a library, not a program");
                }
                Kind::Container => ExitCode::SUCCESS,
                Kind::Library => build_library(&target.sources, &settings),
                Kind::Modules if run_it && is_last => {
                    return usage_error("this project makes modules (-gh), not a program");
                }
                Kind::Modules => build_modules(&target.sources, &settings),
                Kind::Program if run_it && is_last => {
                    let program = program_file(&settings, &target.sources[0]);
                    return run(&target.sources, &settings, &program);
                }
                Kind::Program => build(&target.sources, &settings),
            };
            if code != ExitCode::SUCCESS {
                return code;
            }
            if target.run && is_last && target.kind == Kind::Program {
                return start(&program_file(&settings, &target.sources[0]), &settings.args);
            }
        }
    }
    ExitCode::SUCCESS
}

/// The options of one project. Those of rHarbour on the command line have
/// precedence.
fn target_options(
    target: &Target,
    given: &Options,
    output: Option<&Path>,
) -> Result<Options, ExitCode> {
    let page = |given: Option<&'static rharbour_runtime::Codepage>, id: &Option<String>| match id {
        Some(id) if given.is_none() => find_codepage(id).map(Some),
        _ => Ok(given),
    };
    let mut args: Vec<OsString> = target.run_args.iter().map(OsString::from).collect();
    args.extend(given.args.iter().cloned());
    Ok(Options {
        output: Some(output.unwrap_or(&target.output).to_path_buf()),
        codepage: page(given.codepage, &target.codepage)?,
        source_codepage: page(given.source_codepage, &target.source_codepage)?,
        gt: given.gt.clone(),
        args,
        pp: rharbour_pp::Options {
            include_paths: target.include_paths.clone(),
            defines: target.defines.clone(),
            headers: target.headers.clone(),
            texts: Vec::new(),
        },
        entry: target.entry.clone(),
        default_gt: target.gt.clone(),
        libraries: match target.kind {
            Kind::Program => target.library_files(),
            _ => Vec::new(),
        },
        debugger: given.debugger.clone(),
        cld: match given.cld {
            Cld::No if target.debugger => Cld::Linked,
            given => given,
        },
        modules: target.kind == Kind::Modules,
    })
}

fn find_codepage(id: &str) -> Result<&'static rharbour_runtime::Codepage, ExitCode> {
    rharbour_runtime::codepage::find(id).ok_or_else(|| {
        let known: Vec<_> = rharbour_runtime::codepage::ids().collect();
        usage_error(&format!(
            "unknown code page `{id}`; known: {}",
            known.join(", ")
        ))
    })
}

/// Starts a program that was built (`-run` in a project).
fn start(program: &Path, args: &[OsString]) -> ExitCode {
    // A name without a folder would be searched in PATH.
    let program = std::path::absolute(program).unwrap_or_else(|_| program.to_path_buf());
    match std::process::Command::new(&program).args(args).status() {
        Ok(status) => ExitCode::from(status.code().unwrap_or(1) as u8),
        Err(e) => fail(
            Diagnostic::error("E0008", format!("cannot start {}: {e}", program.display())),
            &SourceMap::new(),
        ),
    }
}

fn fail(diagnostic: Diagnostic, sources: &SourceMap) -> ExitCode {
    eprint!("{}", diagnostic.render(sources));
    ExitCode::from(1)
}

/// Loads and preprocesses a source file. `#stdout` texts are printed.
fn preprocess(
    path: &Path,
    options: &Options,
    sources: &mut SourceMap,
    diagnostics: &mut Diagnostics,
) -> Result<rharbour_lexer::TokenStream, ExitCode> {
    sources.set_encoding(options.source_codepage.map(source_encoding));
    let id = sources
        .load(path)
        .map_err(|e| fail(Diagnostic::error("E0001", e.to_string()), sources))?;
    let output = rharbour_pp::preprocess(sources, id, &options.pp, diagnostics);
    for message in &output.messages {
        println!("{message}");
    }
    if diagnostics.has_errors() {
        eprint!("{}", diagnostics.render(sources));
        return Err(ExitCode::from(1));
    }
    Ok(output.stream)
}

/// The characters of a code page's bytes 0x80..=0xFF for reading sources.
fn source_encoding(page: &'static rharbour_runtime::Codepage) -> rharbour_source::SourceEncoding {
    let mut high = ['\u{FFFD}'; 128];
    for (i, ch) in high.iter_mut().enumerate() {
        let code = page.to_unicode(0x80 + i as u8);
        if code != 0 {
            *ch = char::from_u32(u32::from(code)).unwrap_or('\u{FFFD}');
        }
    }
    rharbour_source::SourceEncoding::new(high)
}

/// `rharbour pp`: one statement per line, tokens separated by spaces.
fn print_preprocessed(path: &Path, options: &Options) -> ExitCode {
    let mut sources = SourceMap::new();
    let mut diagnostics = Diagnostics::new();
    let stream = match preprocess(path, options, &mut sources, &mut diagnostics) {
        Ok(stream) => stream,
        Err(code) => return code,
    };
    if !diagnostics.is_empty() {
        eprint!("{}", diagnostics.render(&sources));
    }
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    let mut line: Vec<&str> = Vec::new();
    for token in &stream.tokens {
        match token.kind {
            rharbour_lexer::TokenKind::Newline => {
                let _ = writeln!(out, "{}", line.join(" "));
                line.clear();
            }
            rharbour_lexer::TokenKind::Eof => {}
            _ => line.push(stream.text(&sources, *token)),
        }
    }
    if out.flush().is_err() {
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

/// Runs the whole compiler pipeline on a source file.
fn compile(path: &Path, options: &Options) -> Result<Module, ExitCode> {
    let mut sources = SourceMap::new();
    let mut diagnostics = Diagnostics::new();
    let stream = preprocess(path, options, &mut sources, &mut diagnostics)?;
    let stem = path
        .file_stem()
        .map_or_else(|| "MAIN".into(), |s| s.to_string_lossy());
    let file_name = path.file_name().map_or_else(
        || path.display().to_string(),
        |s| s.to_string_lossy().into_owned(),
    );

    let compiled =
        rharbour_compiler::compile_tokens(&sources, &stream, &stem, &file_name, &mut diagnostics);
    if !diagnostics.is_empty() {
        eprint!("{}", diagnostics.render(&sources));
    }
    let Some((mut module, hir)) = compiled else {
        return Err(ExitCode::from(1));
    };
    // Literals go to the program's code page; with only a source code page
    // they get back the bytes they had in the file, as in Clipper.
    if let Some(page) = options.codepage.or(options.source_codepage) {
        convert_literals(&mut module, page);
    }
    module.codepage = options.codepage.map(|page| page.id.to_string());
    if options.debugger.is_some() || options.cld != Cld::No {
        let mut info = rharbour_compiler::debug_info(&hir, &sources);
        info.source_codepage = options.source_codepage.map(|page| page.id.to_string());
        module.debug = Some(Box::new(info));
    }
    Ok(module)
}

fn load_bytecode(path: &Path) -> Result<Module, ExitCode> {
    let sources = SourceMap::new();
    let bytes = std::fs::read(path).map_err(|e| {
        fail(
            Diagnostic::error("E0001", format!("cannot read {}: {e}", path.display())),
            &sources,
        )
    })?;
    let decode = if rharbour_bytecode::is_hrb(&bytes) {
        rharbour_bytecode::decode_hrb
    } else {
        rharbour_bytecode::decode
    };
    let module = decode(&bytes).map_err(|e| {
        fail(
            Diagnostic::error("E0002", format!("{}: {e}", path.display())),
            &sources,
        )
    })?;
    rharbour_bytecode::verify(&module).map_err(|e| {
        fail(
            Diagnostic::error("E0003", format!("{}: {e}", path.display())),
            &sources,
        )
    })?;
    if let Some(id) = &module.codepage {
        if rharbour_runtime::codepage::find(id).is_none() {
            return Err(fail(
                Diagnostic::error(
                    "E0005",
                    format!("{}: unknown code page `{id}`", path.display()),
                ),
                &sources,
            ));
        }
    }
    Ok(module)
}

/// Converts string constants from UTF-8 (the compiler's text) to a code page.
fn convert_literals(module: &mut Module, page: &'static rharbour_runtime::Codepage) {
    use rharbour_runtime::codepage;
    for text in &mut module.strings {
        let converted = codepage::from_utf8(page, text);
        if codepage::to_utf8(page, &converted) != *text {
            eprintln!(
                "warning[W0001]: string \"{}\" has characters that code page {} cannot represent; they become `?`",
                String::from_utf8_lossy(text),
                page.id
            );
        }
        *text = converted;
    }
}

fn is_bytecode(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("rbc") || ext.eq_ignore_ascii_case("hrb"))
}

/// A file for `hb_hrbLoad()`.
fn is_hrb(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("hrb"))
}

/// Compiles all sources, so that one run shows the errors of all.
fn compile_all(sources: &[PathBuf], options: &Options) -> Result<Vec<Module>, ExitCode> {
    let mut modules = Vec::new();
    let mut failure = None;
    for path in sources {
        match compile(path, options) {
            Ok(module) => modules.push(module),
            Err(code) => failure = Some(code),
        }
    }
    match failure {
        Some(code) => Err(code),
        None => Ok(modules),
    }
}

/// Warns of public functions that more modules define: calls go to the
/// first one.
fn report_duplicates(sources: &[PathBuf], modules: &[Module]) {
    let mut defined: HashMap<&str, usize> = HashMap::new();
    for (index, module) in modules.iter().enumerate() {
        for function in module.functions.iter().filter(|f| !f.is_static) {
            let first = *defined.entry(&function.name).or_insert(index);
            if first != index {
                let message = format!(
                    "function {} is defined in {} and in {}; the first one is used",
                    function.name,
                    sources[first].display(),
                    sources[index].display()
                );
                eprint!(
                    "{}",
                    Diagnostic::warning("W0003", message).render(&SourceMap::new())
                );
            }
        }
    }
}

/// Warns of functions that a program calls and nobody defines, like
/// a linker. It is no error: the program may never get to the call, or it
/// asks `IsFunction()` first.
fn report_undefined(program: &Image) {
    let mut defined: HashSet<&str> = rharbour_vm::function_names().collect();
    for module in &program.modules {
        let functions = module.functions.iter();
        defined.extend(functions.filter(|f| !f.is_static).map(|f| f.name.as_str()));
    }
    // By the function: the first place and the number of places.
    let mut missing: Vec<(&str, String, usize)> = Vec::new();
    let mut index: HashMap<&str, usize> = HashMap::new();
    for module in &program.modules[..program.own] {
        let own: HashSet<&str> = module.functions.iter().map(|f| f.name.as_str()).collect();
        for (number, function) in module.functions.iter().enumerate() {
            for (pc, op) in function.code.iter().enumerate() {
                let (Op::Call { symbol, .. } | Op::CallList(symbol) | Op::PushFunc(symbol)) = op
                else {
                    continue;
                };
                let name = module.symbols[*symbol as usize].as_str();
                if defined.contains(name)
                    || own.contains(name)
                    || rharbour_vm::abbreviated(name).is_some()
                {
                    continue;
                }
                let at = *index.entry(name).or_insert_with(|| {
                    let line = module.line_at(number, pc);
                    missing.push((name, format!("{}:{line}", module.source_name), 0));
                    missing.len() - 1
                });
                missing[at].2 += 1;
            }
        }
    }
    if missing.is_empty() {
        return;
    }
    missing.sort();
    let mut message = String::from("functions that nobody defines; calling them ends the program:");
    let width = missing.iter().map(|m| m.0.len()).max().unwrap_or(0);
    for (name, place, count) in &missing {
        message.push_str(&format!("\n  {name:width$}  {place}"));
        if *count > 1 {
            message.push_str(&format!(" and {} more", count - 1));
        }
    }
    eprint!("{}", Diagnostic::warning("W0004", message).render(&SourceMap::new()));
}

/// Links a program: its modules (the first one is the main one), the
/// libraries of the project and the PRG library.
fn load_program(sources: &[PathBuf], options: &Options) -> Result<Image, ExitCode> {
    let codepages = options.codepage.is_some() || options.source_codepage.is_some();
    let mut modules = Vec::new();
    let mut rest = sources;
    if is_bytecode(&sources[0]) {
        if codepages {
            return Err(usage_error(
                "code pages are given when compiling, not for a .rbc or .hrb file",
            ));
        }
        modules.push(load_bytecode(&sources[0])?);
        rest = &sources[1..];
    }
    if rest.iter().any(|path| is_bytecode(path)) {
        return Err(usage_error("modules are linked from .prg sources"));
    }
    modules.extend(compile_all(rest, options)?);
    report_duplicates(sources, &modules);
    if let Some(name) = &options.entry {
        let name = name.to_ascii_uppercase();
        let mut functions = modules.iter().flat_map(|m| &m.functions);
        if !functions.any(|f| f.name == name && !f.is_static) {
            return Err(fail(
                Diagnostic::error("E0009", format!("no function {name} to start with (-main=)")),
                &SourceMap::new(),
            ));
        }
    }
    for path in &options.libraries {
        let library = exe::read_library(path).map_err(|e| {
            fail(
                Diagnostic::error("E0002", format!("{}: {e}", path.display())),
                &SourceMap::new(),
            )
        })?;
        modules.extend(library);
    }
    let own = modules.len();
    // The PRG library goes in compiled, so the program starts at once.
    modules.extend(rharbour_compiler::library());
    Ok(Image {
        modules,
        own,
        entry: options.entry.clone(),
        gt: options.default_gt.clone(),
    })
}

/// Compiles and runs a program; `file` counts as its program file.
fn run(sources: &[PathBuf], options: &Options, file: &Path) -> ExitCode {
    // Connected first, so that the editor learns of a failed compilation.
    let debugger = match options.debugger.as_deref().map(rharbour_dap::session::connect) {
        None => None,
        Some(Ok(link)) => Some(link),
        Some(Err(e)) => {
            eprintln!("error: cannot connect to the debugger: {e}");
            return ExitCode::from(2);
        }
    };
    let program = match load_program(sources, options) {
        Ok(program) => program,
        Err(code) => return code,
    };
    let mut args = vec![file.as_os_str().to_os_string()];
    args.extend(options.args.iter().cloned());
    let program_info = Program {
        args,
        file: std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf()),
    };
    execute(program, program_info, options.gt.clone(), debugger, options.cld == Cld::Start).0
}

/// Runs the program attached to this executable.
fn run_attached(program: Image) -> ExitCode {
    let program_info = Program {
        args: std::env::args_os().collect(),
        file: std::env::current_exe().unwrap_or_default(),
    };
    // `//GT:name` chooses the terminal driver, as in Harbour.
    let gt = program_info.switch("GT");
    let (code, failed) = execute(program, program_info, gt, None, false);
    if failed {
        rharbour_runtime::gt::hold_console();
    }
    code
}

/// Runs a program with the terminal driver `gt`, else its default one.
/// `stop_at_start` opens the debugger in the terminal at the first line.
/// Returns the exit code and whether an error ended it.
fn execute(
    image: Image,
    program: Program,
    gt: Option<String>,
    debugger: Option<rharbour_dap::session::Link>,
    stop_at_start: bool,
) -> (ExitCode, bool) {
    let gt = gt.or(image.gt);
    let own = &image.modules[..image.own];
    let has_debugger = debugger.is_none() && own.iter().any(|module| module.debug.is_some());
    let mut modules = image.modules.into_iter();
    let Some(main) = modules.next() else {
        return (ExitCode::SUCCESS, false);
    };
    let gt = match &gt {
        Some(name) if !rharbour_runtime::gt::Gt::is_driver(name) => {
            eprintln!("error: unknown terminal driver `{name}`");
            return (ExitCode::from(2), true);
        }
        Some(name) => match rharbour_runtime::gt::Gt::by_name(name) {
            Some(gt) => Some(gt),
            None => {
                eprintln!(
                    "error: the terminal driver needs a terminal (console) for input and output"
                );
                return (ExitCode::from(2), true);
            }
        },
        None => rharbour_runtime::gt::Gt::terminal(),
    };
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    let mut vm = rharbour_vm::Vm::new(&main);
    vm.set_macro_compiler(rharbour_compiler::compile_macro);
    vm.set_module_compiler(rharbour_compiler::compile_modules);
    vm.set_stack_size(STACK_SIZE);
    for (index, module) in (1..).zip(modules) {
        if index < image.own {
            vm.add_module(module);
        } else {
            vm.add_library(module);
        }
    }
    if let Some(name) = &image.entry {
        vm.set_entry(name);
    }
    vm.settings.program = program;
    if let Some(gt) = gt {
        vm.gt = gt;
    }
    if stop_at_start && !has_debugger {
        eprintln!("error: the program has no debug information; compile it with `-b`");
        return (ExitCode::from(2), true);
    }
    if stop_at_start && !vm.gt.has_device() {
        eprintln!("error: the debugger needs a terminal (console) for input and output");
        return (ExitCode::from(2), true);
    }
    // A program built with `-b` runs without a screen, too.
    if has_debugger && vm.gt.has_device() {
        rharbour_cld::attach(&mut vm, stop_at_start);
    }
    let ending = match debugger.map(|link| link.start(&mut vm)) {
        None => None,
        Some(Some(ending)) => Some(ending),
        // The editor ended the session before the program started.
        Some(None) => return (ExitCode::SUCCESS, false),
    };
    let exit = vm.run(&mut out);
    let flushed = out.flush().is_ok();
    if let Some(ending) = ending {
        ending.exited(exit.code);
    }
    if let Some(message) = &exit.message {
        eprint!("{message}");
    }
    if !flushed {
        return (ExitCode::from(1), exit.failed);
    }
    // Exit codes are bytes; ErrorLevel() keeps the low byte, as on DOS.
    (ExitCode::from(exit.code as u8), exit.failed)
}

/// The output of a build: `-o`, else a file beside the main source, with
/// the extension of a program when there is none.
fn program_file(options: &Options, source: &Path) -> PathBuf {
    match &options.output {
        // On Windows a program needs its extension to start.
        Some(path) if path.extension().is_none() => {
            path.with_extension(std::env::consts::EXE_EXTENSION)
        }
        Some(path) => path.clone(),
        None => source.with_extension(std::env::consts::EXE_EXTENSION),
    }
}

/// Refuses an output that is one of the files the build reads.
fn check_output(output: &Path, sources: &[PathBuf], options: &Options) -> Result<(), ExitCode> {
    let same = |a: &Path, b: &Path| match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    let mut inputs = sources.iter().chain(&options.libraries);
    if inputs.any(|input| same(input, output))
        || std::env::current_exe().is_ok_and(|own| same(&own, output))
    {
        return Err(usage_error(&format!(
            "the output {} would replace a file the build reads; choose another with `-o`",
            output.display()
        )));
    }
    Ok(())
}

/// Writes the output with `write`; its folder is made when it is missing.
fn write_output(output: &Path, write: impl FnOnce(&Path) -> std::io::Result<()>) -> ExitCode {
    let folder = output.parent().filter(|p| !p.as_os_str().is_empty());
    let result = folder
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| write(output));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(
            Diagnostic::error("E0004", format!("cannot write {}: {e}", output.display())),
            &SourceMap::new(),
        ),
    }
}

/// `rharbour build`: an executable file, or bytecode for `-o <out.rbc>`.
fn build(sources: &[PathBuf], options: &Options) -> ExitCode {
    if options.modules {
        return build_modules(sources, options);
    }
    let output = program_file(options, &sources[0]);
    if is_bytecode(&output) && (is_bytecode(&sources[0]) || sources.len() > 1) {
        return usage_error("a .rbc or .hrb file is made from one .prg source");
    }
    if let Err(code) = check_output(&output, sources, options) {
        return code;
    }
    let program = match load_program(sources, options) {
        Ok(program) => program,
        Err(code) => return code,
    };
    if is_bytecode(&output) {
        // One module: the others may define what it calls.
        return write_output(&output, |path| {
            let module = &program.modules[0];
            let data = if is_hrb(path) {
                rharbour_bytecode::encode_hrb(module)
            } else {
                rharbour_bytecode::encode(module)
            };
            std::fs::write(path, data)
        });
    }
    report_undefined(&program);
    write_output(&output, |path| exe::write(path, &program))
}

/// A project with `-hblib`: its compiled modules in one file.
fn build_library(sources: &[PathBuf], options: &Options) -> ExitCode {
    let mut output = options.output.clone().unwrap_or_default();
    let has_extension = output
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(project::LIBRARY_EXTENSION));
    if !has_extension {
        output.as_mut_os_string().push(".");
        output.as_mut_os_string().push(project::LIBRARY_EXTENSION);
    }
    if let Err(code) = check_output(&output, sources, options) {
        return code;
    }
    match compile_all(sources, options) {
        Ok(modules) => {
            report_duplicates(sources, &modules);
            write_output(&output, |path| exe::write_library(path, &modules))
        }
        Err(code) => code,
    }
}

/// `-gh`: a `.hrb` file of each source. `-o` names the file of a single
/// source, else a folder.
fn build_modules(sources: &[PathBuf], options: &Options) -> ExitCode {
    if sources.iter().any(|path| is_bytecode(path)) {
        return usage_error("modules (-gh) are made from .prg sources");
    }
    let outputs: Vec<PathBuf> = sources
        .iter()
        .map(|source| match &options.output {
            Some(folder) if sources.len() > 1 || folder.is_dir() => {
                folder.join(source.with_extension("hrb").file_name().unwrap_or_default())
            }
            Some(file) if is_hrb(file) => file.clone(),
            Some(file) => {
                let mut name = file.clone().into_os_string();
                name.push(".hrb");
                name.into()
            }
            None => source.with_extension("hrb"),
        })
        .collect();
    let modules = match compile_all(sources, options) {
        Ok(modules) => modules,
        Err(code) => return code,
    };
    for (output, module) in outputs.iter().zip(&modules) {
        let code = write_output(output, |path| {
            std::fs::write(path, rharbour_bytecode::encode_hrb(module))
        });
        if code != ExitCode::SUCCESS {
            return code;
        }
    }
    ExitCode::SUCCESS
}
