//! Embedded Typst `World` implementation with deterministic fonts and virtual
//! `@sculta/doc:0.1` package loading.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

/// Embedded `@sculta/doc:0.1` standard library source.
pub const STDLIB_SRC: &str = include_str!("../stdlib/sculta-doc.typ");

const STDLIB_MANIFEST: &str = "\
[package]\n\
name = \"doc\"\n\
version = \"0.1.0\"\n\
entrypoint = \"lib.typ\"\n";

struct EmbeddedFonts {
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

static EMBEDDED_FONTS: OnceLock<EmbeddedFonts> = OnceLock::new();

fn embedded_fonts() -> &'static EmbeddedFonts {
    EMBEDDED_FONTS.get_or_init(|| {
        let mut fonts = Vec::new();
        for data in typst_assets::fonts() {
            for font in Font::iter(Bytes::new(data)) {
                fonts.push(font);
            }
        }
        let book = LazyHash::new(FontBook::from_fonts(&fonts));
        EmbeddedFonts { book, fonts }
    })
}

/// Returns the number of embedded deterministic fonts bundled in the binary.
#[must_use]
pub fn embedded_font_count() -> usize {
    embedded_fonts().fonts.len()
}

/// Result of compiling Typst source via [`compile_source`].
#[derive(Debug, Clone)]
pub struct CompileOutput {
    /// Compiled paged document ready for Frame inspection and export.
    pub document: PagedDocument,
    /// Main Typst source used to resolve span line numbers.
    pub main_source: Source,
    /// Compiler warnings formatted as diagnostic strings.
    pub warnings: Vec<String>,
    /// Compilation duration in milliseconds.
    pub elapsed_ms: u64,
}

/// Closed-world Typst `World` backed by embedded fonts and virtual `@sculta/doc:0.1`.
pub struct ScultaWorld {
    library: LazyHash<Library>,
    main_id: FileId,
    main_source: Source,
    root_dir: Option<PathBuf>,
    today: Datetime,
}

impl ScultaWorld {
    /// Creates a new `ScultaWorld` for `source` and optional asset `root_dir`.
    pub fn new(source: &str, root_dir: Option<&Path>) -> Result<Self, String> {
        let vpath =
            VirtualPath::new("main.typ").map_err(|e| format!("invalid main vpath: {e:?}"))?;
        let main_id = RootedPath::new(VirtualRoot::Project, vpath).intern();
        let canonical_root = match root_dir {
            Some(dir) => Some(
                fs::canonicalize(dir)
                    .map_err(|e| format!("failed to resolve root `{}`: {e}", dir.display()))?,
            ),
            None => None,
        };
        let today = Datetime::from_ymd(2026, 1, 1)
            .ok_or_else(|| String::from("invalid deterministic date"))?;

        Ok(Self {
            library: LazyHash::new(Library::default()),
            main_id,
            main_source: Source::new(main_id, source.to_owned()),
            root_dir: canonical_root,
            today,
        })
    }

    fn is_sculta_doc_package(id: FileId) -> bool {
        let VirtualRoot::Package(pkg) = id.root() else {
            return false;
        };
        pkg.namespace == "sculta"
            && pkg.name == "doc"
            && pkg.version.major == 0
            && pkg.version.minor == 1
    }

    fn resolve_project_path(&self, id: FileId) -> FileResult<PathBuf> {
        if matches!(id.root(), VirtualRoot::Package(_)) && !Self::is_sculta_doc_package(id) {
            return Err(FileError::Package(typst::diag::PackageError::Other(Some(
                typst::ecow::eco_format!("external packages are disabled in closed-world mode"),
            ))));
        }
        let Some(root) = &self.root_dir else {
            return Err(FileError::NotFound(PathBuf::from(
                id.vpath().get_without_slash(),
            )));
        };
        let realized = id
            .vpath()
            .realize(root)
            .map_err(|_| FileError::AccessDenied)?;
        let canonical = fs::canonicalize(&realized).map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => FileError::NotFound(realized.clone()),
            std::io::ErrorKind::PermissionDenied => FileError::AccessDenied,
            _ => FileError::Other(Some(typst::ecow::eco_format!("{err}"))),
        })?;
        if !canonical.starts_with(root) {
            return Err(FileError::AccessDenied);
        }
        Ok(canonical)
    }
}

impl World for ScultaWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &embedded_fonts().book
    }

    fn main(&self) -> FileId {
        self.main_id
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main_id {
            return Ok(self.main_source.clone());
        }
        if Self::is_sculta_doc_package(id) {
            return match id.vpath().get_without_slash() {
                "lib.typ" => Ok(Source::new(id, STDLIB_SRC.to_owned())),
                other => Err(FileError::NotFound(PathBuf::from(other))),
            };
        }

        let path = self.resolve_project_path(id)?;
        let text = fs::read_to_string(&path).map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => FileError::NotFound(path.clone()),
            std::io::ErrorKind::InvalidData => FileError::InvalidUtf8,
            _ => FileError::Other(Some(typst::ecow::eco_format!("{err}"))),
        })?;
        Ok(Source::new(id, text))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.main_id {
            return Ok(Bytes::from_string(self.main_source.text().to_owned()));
        }
        if Self::is_sculta_doc_package(id) {
            match id.vpath().get_without_slash() {
                "typst.toml" => return Ok(Bytes::from_string(STDLIB_MANIFEST)),
                "lib.typ" => return Ok(Bytes::from_string(STDLIB_SRC)),
                _ => {}
            }
        }

        let path = self.resolve_project_path(id)?;
        let bytes = fs::read(&path).map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => FileError::NotFound(path.clone()),
            std::io::ErrorKind::PermissionDenied => FileError::AccessDenied,
            _ => FileError::Other(Some(typst::ecow::eco_format!("{err}"))),
        })?;
        Ok(Bytes::new(bytes))
    }

    fn font(&self, index: usize) -> Option<Font> {
        embedded_fonts().fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        Some(self.today)
    }
}

fn format_diagnostic(diag: &SourceDiagnostic) -> String {
    if diag.hints.is_empty() {
        diag.message.to_string()
    } else {
        let hints: Vec<&str> = diag.hints.iter().map(|h| h.v.as_str()).collect();
        format!("{} (hint: {})", diag.message, hints.join("; "))
    }
}

/// Compiles Typst `source` in memory using embedded fonts and `@sculta/doc:0.1`.
pub fn compile_source(source: &str, root_dir: Option<&Path>) -> Result<CompileOutput, Vec<String>> {
    let start = Instant::now();
    let world = ScultaWorld::new(source, root_dir).map_err(|e| vec![e])?;
    let warned = typst::compile::<PagedDocument>(&world);
    let warnings = warned.warnings.iter().map(format_diagnostic).collect();

    match warned.output {
        Ok(document) => {
            let elapsed_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
            Ok(CompileOutput {
                document,
                main_source: world.main_source,
                warnings,
                elapsed_ms,
            })
        }
        Err(errors) => Err(errors.iter().map(format_diagnostic).collect()),
    }
}
