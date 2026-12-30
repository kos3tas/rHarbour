//! The files the server knows: sources in the folders of the editor,
//! projects, headers and the library of rHarbour.

use crate::scan::{self, Class, Function, Outline};
use crate::text::uri_path;
use rharbour_dap::json::Json;
use rharbour_source::{absolute_path, path_key, SourceEncoding, SourceMap};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// Most files of a folder tree that are indexed.
const MAX_FILES: usize = 20_000;
/// Larger files are not programs.
const MAX_SIZE: u64 = 8 << 20;
const MAX_DEPTH: usize = 24;

/// A program or library of a `.hbp` file.
#[derive(Clone, Debug, Default)]
pub struct Project {
    pub sources: Vec<PathBuf>,
    pub headers: Vec<PathBuf>,
    pub include_paths: Vec<PathBuf>,
    pub defines: Vec<(String, Option<String>)>,
    pub encoding: Option<SourceEncoding>,
    /// Upper-case names of the public functions of its compiled libraries.
    pub functions: Vec<String>,
}

/// What the command line program lends to the server.
#[derive(Clone, Copy)]
pub struct Host {
    pub projects: fn(&Path) -> Result<Vec<Project>, String>,
    /// The characters of a code page given by its id.
    pub encoding: fn(&str) -> Option<SourceEncoding>,
}

#[derive(Debug)]
pub struct SourceInfo {
    pub path: PathBuf,
    pub outline: Outline,
}

/// Settings of the editor, for files that are in no project.
#[derive(Clone, Debug)]
pub struct Settings {
    pub include_paths: Vec<PathBuf>,
    pub defines: Vec<(String, Option<String>)>,
    pub encoding: Option<SourceEncoding>,
    /// Whether to warn of calls of functions that are nowhere.
    pub unknown_functions: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            include_paths: Vec::new(),
            defines: Vec::new(),
            encoding: None,
            unknown_functions: true,
        }
    }
}

impl Settings {
    /// Reads `{ includePaths, defines, sourceCodepage, unknownFunctions }`.
    pub fn read(json: &Json, root: Option<&Path>, host: &Host) -> Self {
        let texts = |name: &str| {
            let items = json.get(name).items().iter();
            items.filter_map(Json::str).filter(|t| !t.is_empty()).map(str::to_string).collect::<Vec<_>>()
        };
        let folder = |path: String| match root {
            Some(root) => root.join(path),
            None => PathBuf::from(path),
        };
        Self {
            include_paths: texts("includePaths").into_iter().map(folder).collect(),
            defines: texts("defines")
                .into_iter()
                .map(|text| match text.split_once('=') {
                    Some((name, value)) => (name.to_string(), Some(value.to_string())),
                    None => (text, None),
                })
                .collect(),
            encoding: json.get("sourceCodepage").str().and_then(host.encoding),
            unknown_functions: *json.get("unknownFunctions") != Json::Bool(false),
        }
    }
}

/// The result of reading folders, made by a thread of its own.
#[derive(Default)]
pub struct Found {
    pub files: Vec<(PathBuf, Arc<SourceInfo>)>,
    pub projects: Vec<Project>,
    /// Projects that could not be read.
    pub problems: Vec<String>,
}

pub fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .is_some_and(|e| extensions.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// Reads all sources and projects in folders and below them.
pub fn read_folders(roots: &[PathBuf], recursive: bool, settings: &Settings, host: &Host) -> Found {
    let mut paths = Vec::new();
    for root in roots {
        walk(root, if recursive { 0 } else { MAX_DEPTH }, &mut paths);
    }
    let mut found = Found::default();
    for path in paths.iter().filter(|p| has_extension(p, &["hbp"])) {
        match (host.projects)(path) {
            Ok(projects) => found.projects.extend(projects),
            Err(e) => found.problems.push(format!("{}: {e}", path.display())),
        }
    }
    paths.retain(|p| !has_extension(p, &["hbp"]));
    // Sources of a project may be outside the folders.
    for project in &found.projects {
        paths.extend(project.sources.iter().chain(&project.headers).cloned());
    }
    let mut seen = HashSet::new();
    for path in paths {
        let key = path_key(&path);
        if !seen.insert(key.clone()) {
            continue;
        }
        let project = found.projects.iter().find(|p| p.has(&key));
        let encoding = project.map_or(&settings.encoding, |p| &p.encoding);
        if let Some(info) = read_source(&path, encoding.clone()) {
            found.files.push((key, Arc::new(info)));
        }
    }
    found
}

fn walk(folder: &Path, depth: usize, paths: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut folders = Vec::new();
    for entry in entries.flatten() {
        // Links are not followed, they could make a circle.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if kind.is_dir() {
            if depth < MAX_DEPTH && !name.starts_with('.') && !matches!(&*name, "target" | "node_modules") {
                folders.push(entry.path());
            }
        } else if has_extension(&entry.path(), &["prg", "ch", "hbp"]) && paths.len() < MAX_FILES {
            paths.push(entry.path());
        }
    }
    for folder in folders {
        walk(&folder, depth + 1, paths);
    }
}

/// The text of a file as the compiler reads it; bytes that are not UTF-8
/// become replacement characters.
pub fn read_text(path: &Path, encoding: Option<SourceEncoding>) -> Option<String> {
    if std::fs::metadata(path).ok()?.len() > MAX_SIZE {
        return None;
    }
    let mut sources = SourceMap::new();
    sources.set_encoding(encoding);
    sources.set_lossy(true);
    let id = sources.load(path).ok()?;
    Some(sources.file(id).text().to_string())
}

fn read_source(path: &Path, encoding: Option<SourceEncoding>) -> Option<SourceInfo> {
    let text = read_text(path, encoding)?;
    Some(SourceInfo {
        path: absolute_path(path),
        outline: scan::outline(&text, &scan::tokens(&text)),
    })
}

fn embedded(name: &str, text: &str) -> SourceInfo {
    SourceInfo {
        path: PathBuf::from(name),
        outline: scan::outline(text, &scan::tokens(text)),
    }
}

/// The library of rHarbour written in PRG.
pub fn library() -> &'static [SourceInfo] {
    static LIBRARY: OnceLock<Vec<SourceInfo>> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        let own = ("builtin.prg", include_str!("builtin.prg"));
        std::iter::once(&own)
            .chain(rharbour_compiler::library_sources())
            .map(|(name, text)| embedded(name, text))
            .collect()
    })
}

/// The standard headers; `std.ch` is the first one.
pub fn headers() -> &'static [SourceInfo] {
    static HEADERS: OnceLock<Vec<SourceInfo>> = OnceLock::new();
    HEADERS.get_or_init(|| {
        std::iter::once(("std.ch", rharbour_pp::STD_CH))
            .chain(rharbour_pp::builtin_headers())
            .map(|(name, text)| embedded(name, text))
            .collect()
    })
}

impl Project {
    pub fn has(&self, key: &Path) -> bool {
        self.sources.iter().chain(&self.headers).any(|path| path_key(path) == key)
    }
}

/// A function a call can reach.
#[derive(Clone, Copy)]
pub enum Callee<'a> {
    Source(Place<'a>, &'a Function),
    Builtin(&'static crate::functions::Builtin),
}

/// Where a declaration is: a file, or a part of rHarbour.
#[derive(Clone, Copy)]
pub enum Place<'a> {
    File(&'a SourceInfo),
    BuiltIn(&'a SourceInfo),
}

impl<'a> Place<'a> {
    pub fn info(self) -> &'a SourceInfo {
        match self {
            Place::File(info) | Place::BuiltIn(info) => info,
        }
    }
}

#[derive(Default)]
pub struct Workspace {
    pub settings: Settings,
    pub roots: Vec<PathBuf>,
    files: HashMap<PathBuf, Arc<SourceInfo>>,
    projects: Vec<Project>,
    /// Whether the folders were read already.
    pub ready: bool,
}

impl Workspace {
    pub fn add(&mut self, found: Found, whole: bool) {
        if whole {
            self.files.clear();
            self.projects = found.projects;
            self.ready = true;
        } else {
            self.projects.extend(found.projects);
        }
        self.files.extend(found.files);
    }

    pub fn set_file(&mut self, path: &Path, outline: Outline) {
        let info = SourceInfo { path: absolute_path(path), outline };
        self.files.insert(path_key(path), Arc::new(info));
    }

    /// Reads a file that changed on the disk again.
    pub fn reload(&mut self, path: &Path) {
        let key = path_key(path);
        match read_source(path, self.encoding(&key)) {
            Some(info) => self.files.insert(key, Arc::new(info)),
            None => self.files.remove(&key),
        };
    }

    pub fn file(&self, key: &Path) -> Option<&SourceInfo> {
        self.files.get(key).map(|info| &**info)
    }

    pub fn files(&self) -> impl Iterator<Item = &SourceInfo> {
        self.files.values().map(|info| &**info)
    }

    pub fn is_inside(&self, key: &Path) -> bool {
        self.files.contains_key(key) || self.roots.iter().any(|root| key.starts_with(path_key(root)))
    }

    pub fn project(&self, key: &Path) -> Option<&Project> {
        // A header of no project shares the settings of the project whose
        // sources are beside it.
        self.projects.iter().find(|p| p.has(key)).or_else(|| {
            let folder = key.parent().filter(|_| has_extension(key, &["ch"]))?;
            self.projects
                .iter()
                .find(|p| p.sources.iter().any(|s| path_key(s).parent() == Some(folder)))
        })
    }

    pub fn encoding(&self, key: &Path) -> Option<SourceEncoding> {
        match self.project(key) {
            Some(project) => project.encoding.clone(),
            None => self.settings.encoding.clone(),
        }
    }

    /// The settings of the preprocessor for a file.
    pub fn options(&self, key: &Path) -> rharbour_pp::Options {
        match self.project(key) {
            Some(project) => rharbour_pp::Options {
                include_paths: project.include_paths.clone(),
                defines: project.defines.clone(),
                headers: project.headers.clone(),
                texts: Vec::new(),
            },
            None => rharbour_pp::Options {
                include_paths: self.settings.include_paths.clone(),
                defines: self.settings.defines.clone(),
                headers: Vec::new(),
                texts: Vec::new(),
            },
        }
    }

    /// The sources that make one program with a file, the file first: those
    /// of its project, or else those in its folder and below.
    pub fn program(&self, key: &Path) -> Vec<&SourceInfo> {
        let mut program: Vec<&SourceInfo> = self.file(key).into_iter().collect();
        if let Some(project) = self.project(key) {
            let sources = project.sources.iter().map(|path| path_key(path));
            program.extend(sources.filter(|k| k != key).filter_map(|k| self.file(&k)));
            return program;
        }
        let folder = key.parent().unwrap_or(key);
        let mut beside: Vec<_> = self
            .files
            .iter()
            .filter(|(k, _)| k.as_path() != key && k.starts_with(folder) && has_extension(k, &["prg"]))
            .collect();
        beside.sort_by_key(|(k, _)| *k);
        program.extend(beside.into_iter().map(|(_, info)| &**info));
        program
    }

    /// The headers a file includes, also through other headers, and the
    /// ones read before every source.
    pub fn included(&self, key: &Path) -> Vec<Place<'_>> {
        let options = self.options(key);
        let mut result = vec![Place::BuiltIn(&headers()[0])];
        let mut seen = HashSet::new();
        let mut queue: Vec<PathBuf> = vec![key.to_path_buf()];
        queue.extend(options.headers.iter().map(|path| path_key(path)));
        let mut at = 0;
        while at < queue.len() {
            let current = queue[at].clone();
            at += 1;
            let Some(info) = self.file(&current) else {
                continue;
            };
            if current != key {
                result.push(Place::File(info));
            }
            for include in &info.outline.includes {
                if !seen.insert((info.path.parent(), include.name.to_ascii_lowercase())) {
                    continue;
                }
                match self.include_path(info, &include.name, &options) {
                    Some(path) => {
                        let path = path_key(&path);
                        if !queue.contains(&path) {
                            queue.push(path);
                        }
                    }
                    None => {
                        let found = headers().iter().skip(1).find(|h| {
                            h.path.to_string_lossy().eq_ignore_ascii_case(&include.name)
                        });
                        if let Some(header) = found.filter(|h| {
                            !result.iter().any(|p| std::ptr::eq(p.info(), *h))
                        }) {
                            result.push(Place::BuiltIn(header));
                        }
                    }
                }
            }
        }
        result
    }

    /// The file an `#include` of a source reads, when there is one.
    pub fn include_path(&self, from: &SourceInfo, name: &str, options: &rharbour_pp::Options) -> Option<PathBuf> {
        let folders = from.path.parent().into_iter().map(Path::to_path_buf);
        folders
            .chain(options.include_paths.iter().cloned())
            .map(|folder| folder.join(name))
            .find(|path| path.is_file())
    }

    /// Reads headers a file includes from folders that are not indexed.
    pub fn load_includes(&mut self, key: &Path) {
        let options = self.options(key);
        let mut queue = vec![key.to_path_buf()];
        queue.extend(options.headers.iter().map(|path| path_key(path)));
        let mut at = 0;
        while at < queue.len() {
            let current = queue[at].clone();
            at += 1;
            if !self.files.contains_key(&current) {
                let Some(info) = read_source(&current, self.encoding(key)) else {
                    continue;
                };
                self.files.insert(current.clone(), Arc::new(info));
            }
            let info = self.files[&current].clone();
            for include in &info.outline.includes {
                if let Some(path) = self.include_path(&info, &include.name, &options) {
                    let path = path_key(&path);
                    if !queue.contains(&path) {
                        queue.push(path);
                    }
                }
            }
        }
    }

    /// The function that a call from a file reaches: a public one, or
    /// a static one of the file. Methods are not functions.
    pub fn function(&self, key: &Path, name: &str) -> Option<Callee<'_>> {
        // An included file is a part of the file, with its static functions.
        let mut parts: Vec<Place<'_>> = self.file(key).into_iter().map(Place::File).collect();
        parts.extend(self.included(key));
        let is_part = |info: &SourceInfo| parts.iter().any(|p| std::ptr::eq(p.info(), info));
        let find = |place: Place<'_>| {
            let info = place.info();
            info.outline.functions.iter().position(|f| {
                f.class.is_none() && f.name.is(name) && (!f.is_static || is_part(info))
            })
        };
        let source = |place: Place<'_>| find(place).is_some();
        let mut near = parts.iter().copied().chain(self.program(key).into_iter().map(Place::File));
        // The rest of the folders comes last: the program may be made of
        // files that no project joins.
        let place = near.find(|p| source(*p)).or_else(|| {
            if crate::functions::find(name).is_some() {
                return None;
            }
            let library = library().iter().map(Place::BuiltIn);
            library.chain(self.files().map(Place::File)).find(|p| source(*p))
        });
        match place {
            Some(place) => {
                let index = find(place)?;
                Some(Callee::Source(place, &place.info().outline.functions[index]))
            }
            None => crate::functions::find(name).map(Callee::Builtin),
        }
    }

    pub fn class(&self, key: &Path, name: &str) -> Option<(Place<'_>, &Class)> {
        let program = self.program(key).into_iter().map(Place::File);
        let headers = self.included(key).into_iter();
        let others = self.files().map(Place::File);
        let library = library().iter().map(Place::BuiltIn);
        program.chain(headers).chain(library).chain(others).find_map(|place| {
            let mut classes = place.info().outline.classes.iter();
            classes.find(|c| c.name.is(name)).map(|class| (place, class))
        })
    }

    /// Upper-case names of all functions a program can call.
    pub fn callable(&self, key: &Path) -> HashSet<String> {
        let upper = |text: &str| text.to_ascii_uppercase();
        let mut names: HashSet<String> = crate::functions::all().iter().map(|f| upper(f.name)).collect();
        let mut parts: Vec<&SourceInfo> = self.file(key).into_iter().collect();
        parts.extend(self.included(key).into_iter().map(Place::info));
        for info in self.files().chain(library()) {
            let is_own = parts.iter().any(|p| std::ptr::eq(*p, info));
            let functions = info.outline.functions.iter();
            names.extend(
                functions
                    .filter(|f| f.class.is_none() && (is_own || !f.is_static))
                    .map(|f| upper(&f.name.text)),
            );
            names.extend(info.outline.classes.iter().map(|c| upper(&c.name.text)));
            if is_own {
                // A method is a static function `Class_Method`.
                let methods = info.outline.functions.iter();
                names.extend(methods.filter_map(|f| {
                    f.class.as_ref().map(|class| upper(&format!("{class}_{}", f.name.text)))
                }));
            }
        }
        if let Some(project) = self.project(key) {
            names.extend(project.functions.iter().cloned());
        }
        names
    }
}

/// The folders of an `initialize` request.
pub fn roots(params: &Json) -> Vec<PathBuf> {
    let folders = params.get("workspaceFolders").items().iter();
    let mut roots: Vec<PathBuf> =
        folders.filter_map(|f| f.get("uri").str()).filter_map(uri_path).collect();
    if roots.is_empty() {
        roots.extend(params.get("rootUri").str().and_then(uri_path));
    }
    if roots.is_empty() {
        roots.extend(params.get("rootPath").str().map(PathBuf::from));
    }
    roots.into_iter().map(|root| absolute_path(&root)).collect()
}
