//! Embedded Typst `World` implementation with curated OFL open fonts,
//! virtual `@sculta/doc:0.1.0` package loading, root-jailed local assets, and
//! deterministic UTC date resolution.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use sculta_core::meta::sha256_hex;
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{DiagSpanKind, FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

/// Embedded `@sculta/doc:0.1.0` standard library source.
pub const STDLIB_SRC: &str = include_str!("../stdlib/sculta-doc.typ");

const STDLIB_MANIFEST: &str = "\
[package]\n\
name = \"doc\"\n\
version = \"0.1.0\"\n\
entrypoint = \"lib.typ\"\n";

const BUNDLED_FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/IBMPlexSans-Regular.otf"),
    include_bytes!("../assets/fonts/IBMPlexSans-Italic.otf"),
    include_bytes!("../assets/fonts/IBMPlexSans-Medium.otf"),
    include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.otf"),
    include_bytes!("../assets/fonts/IBMPlexSans-Bold.otf"),
    include_bytes!("../assets/fonts/IBMPlexSans-BoldItalic.otf"),
    include_bytes!("../assets/fonts/IBMPlexSerif-Regular.otf"),
    include_bytes!("../assets/fonts/IBMPlexSerif-Italic.otf"),
    include_bytes!("../assets/fonts/IBMPlexSerif-Bold.otf"),
    include_bytes!("../assets/fonts/IBMPlexSerif-BoldItalic.otf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Italic.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf"),
];

struct EmbeddedFonts {
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    families: Vec<String>,
}

static EMBEDDED_FONTS: OnceLock<EmbeddedFonts> = OnceLock::new();

fn embedded_fonts() -> &'static EmbeddedFonts {
    EMBEDDED_FONTS.get_or_init(|| {
        let mut fonts = Vec::new();
        for data in BUNDLED_FONTS {
            for font in Font::iter(Bytes::new(*data)) {
                fonts.push(font);
            }
        }
        for data in typst_assets::fonts() {
            for font in Font::iter(Bytes::new(data)) {
                fonts.push(font);
            }
        }
        let families: Vec<String> = fonts
            .iter()
            .map(|f| f.info().family.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let book = LazyHash::new(FontBook::from_fonts(&fonts));
        EmbeddedFonts {
            book,
            fonts,
            families,
        }
    })
}

/// Returns the number of embedded deterministic font faces bundled in the binary.
#[must_use]
pub fn embedded_font_count() -> usize {
    embedded_fonts().fonts.len()
}

/// Returns the sorted list of unique embedded font family names bundled in the binary.
#[must_use]
pub fn embedded_font_families() -> Vec<String> {
    embedded_fonts().families.clone()
}

/// Parses an ISO-8601 UTC date (`YYYY-MM-DD`) into a Typst [`Datetime`].
pub fn parse_iso_date(raw: &str) -> Result<Datetime, String> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(format!("invalid ISO date `{raw}` (expected `YYYY-MM-DD`)"));
    }
    let year: i32 = trimmed[0..4]
        .parse()
        .map_err(|_| format!("invalid year in date `{raw}`"))?;
    let month: u8 = trimmed[5..7]
        .parse()
        .map_err(|_| format!("invalid month in date `{raw}`"))?;
    let day: u8 = trimmed[8..10]
        .parse()
        .map_err(|_| format!("invalid day in date `{raw}`"))?;
    Datetime::from_ymd(year, month, day)
        .ok_or_else(|| format!("calendar date `{raw}` does not exist"))
}

/// Formats a Typst [`Datetime`] as `YYYY-MM-DD`.
#[must_use]
pub fn format_iso_date(dt: Datetime) -> String {
    let y = dt.year().unwrap_or(2026);
    let m = dt.month().unwrap_or(1);
    let d = dt.day().unwrap_or(1);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Resolves the current UTC calendar date (honoring `SOURCE_DATE_EPOCH` if set).
#[must_use]
pub fn current_utc_date() -> Datetime {
    let secs = std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| i64::try_from(d.as_secs()).unwrap_or(1_767_225_600))
                .unwrap_or(1_767_225_600)
        });
    let days = secs.div_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    Datetime::from_ymd(year, month, day).unwrap_or_else(|| {
        Datetime::from_ymd(2026, 1, 1)
            .unwrap_or_else(|| Datetime::from_ymd(2000, 1, 1).expect("valid fallback date"))
    })
}

/// Howard Hinnant's civil-from-days algorithm (`1970-01-01` = day `0`).
const fn civil_from_days(z: i64) -> (i32, u8, u8) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year as i32, m as u8, d as u8)
}

/// Resolves `rel_path` strictly inside canonicalized `root_dir`, rejecting traversal escapes.
pub fn resolve_contained_path(root_dir: &Path, rel_path: &str) -> Result<PathBuf, String> {
    let trimmed = rel_path.trim();
    if trimmed.is_empty() {
        return Err(String::from("empty relative path"));
    }
    let rel = Path::new(trimmed);
    if rel.is_absolute() {
        return Err(format!("absolute path `{trimmed}` escapes root directory"));
    }
    let vpath =
        VirtualPath::new(trimmed).map_err(|e| format!("invalid path `{trimmed}`: {e:?}"))?;
    let canonical_root = fs::canonicalize(root_dir)
        .map_err(|e| format!("failed to resolve root `{}`: {e}", root_dir.display()))?;
    let realized = vpath
        .realize(&canonical_root)
        .map_err(|_| format!("path `{trimmed}` escapes root directory"))?;
    let canonical = fs::canonicalize(&realized)
        .map_err(|e| format!("failed to resolve `{}`: {e}", realized.display()))?;
    if !canonical.starts_with(&canonical_root) {
        return Err(format!("path `{trimmed}` escapes root directory"));
    }
    Ok(canonical)
}

/// Computes a deterministic SHA-256 digest over sorted accessed external assets and includes.
#[must_use]
pub fn compute_assets_digest(accessed_assets: &BTreeMap<String, String>) -> Option<String> {
    if accessed_assets.is_empty() {
        return None;
    }
    let mut manifest = String::new();
    for (path, hash) in accessed_assets {
        let _ = writeln!(manifest, "{path}:{hash}");
    }
    Some(sha256_hex(manifest.as_bytes()))
}

/// Compilation options passed to [`compile_source_with_options`].
#[derive(Debug, Clone, Default)]
pub struct CompileOptions<'a> {
    /// Optional canonical asset/include root directory.
    pub root_dir: Option<&'a Path>,
    /// Optional explicit UTC date returned by Typst `#datetime.today()`.
    pub today: Option<Datetime>,
}

/// Result of compiling Typst source via [`compile_source_with_options`].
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
    /// UTC date supplied to Typst `#datetime.today()` during this compilation.
    pub resolved_date: Datetime,
    /// SHA-256 digests of project `.typ` includes and external assets accessed during compile.
    pub accessed_assets: BTreeMap<String, String>,
}

/// Closed-world Typst `World` backed by embedded fonts and virtual `@sculta/doc:0.1.0`.
pub struct ScultaWorld {
    library: LazyHash<Library>,
    main_id: FileId,
    main_source: Source,
    root_dir: Option<PathBuf>,
    today: Datetime,
    accessed_files: Mutex<BTreeMap<String, String>>,
    source_cache: Mutex<HashMap<FileId, Source>>,
}

impl ScultaWorld {
    /// Creates a new `ScultaWorld` for `source` and optional asset `root_dir` / `today`.
    pub fn new(
        source: &str,
        root_dir: Option<&Path>,
        today: Option<Datetime>,
    ) -> Result<Self, String> {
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
        let resolved_today = today.unwrap_or_else(current_utc_date);

        Ok(Self {
            library: LazyHash::new(Library::default()),
            main_id,
            main_source: Source::new(main_id, source.to_owned()),
            root_dir: canonical_root,
            today: resolved_today,
            accessed_files: Mutex::new(BTreeMap::new()),
            source_cache: Mutex::new(HashMap::new()),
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

    fn record_accessed(&self, id: FileId, bytes: &[u8]) {
        let key = id
            .vpath()
            .get_without_slash()
            .trim_start_matches('/')
            .to_owned();
        if let Ok(mut guard) = self.accessed_files.lock() {
            guard.insert(key, sha256_hex(bytes));
        }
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
        if let Ok(guard) = self.source_cache.lock()
            && let Some(cached) = guard.get(&id)
        {
            return Ok(cached.clone());
        }

        let path = self.resolve_project_path(id)?;
        let text = fs::read_to_string(&path).map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => FileError::NotFound(path.clone()),
            std::io::ErrorKind::InvalidData => FileError::InvalidUtf8,
            _ => FileError::Other(Some(typst::ecow::eco_format!("{err}"))),
        })?;
        self.record_accessed(id, text.as_bytes());
        let source = Source::new(id, text);
        if let Ok(mut guard) = self.source_cache.lock() {
            guard.insert(id, source.clone());
        }
        Ok(source)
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
        self.record_accessed(id, &bytes);
        Ok(Bytes::new(bytes))
    }

    fn font(&self, index: usize) -> Option<Font> {
        embedded_fonts().fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        Some(self.today)
    }
}

fn cached_source_for(world: &ScultaWorld, id: FileId) -> Option<Source> {
    if id == world.main_id {
        return Some(world.main_source.clone());
    }
    if ScultaWorld::is_sculta_doc_package(id) {
        return None;
    }
    world
        .source_cache
        .lock()
        .ok()
        .and_then(|guard| guard.get(&id).cloned())
}

fn span_location_label(
    world: &ScultaWorld,
    span: impl Into<typst::syntax::DiagSpan>,
) -> Option<String> {
    let diag_span = span.into();
    let (id, range) = match diag_span.get() {
        DiagSpanKind::Detached => return None,
        DiagSpanKind::Number { id, num, sub_range } => {
            let source = cached_source_for(world, id)?;
            let range = source.range(num, sub_range)?;
            (id, range)
        }
        DiagSpanKind::Range { id, range } => (id, range),
    };
    let source = cached_source_for(world, id)?;
    let lines = source.lines();
    let line = lines.byte_to_line(range.start)? + 1;
    let col = lines.byte_to_column(range.start).unwrap_or(0) + 1;
    if id == world.main_id {
        Some(format!("line {line}:{col}"))
    } else {
        let vpath = id.vpath().get_without_slash().trim_start_matches('/');
        Some(format!("{vpath}:{line}:{col}"))
    }
}

fn format_diagnostic(world: &ScultaWorld, diag: &SourceDiagnostic) -> String {
    let is_stdlib = diag
        .span
        .id()
        .is_some_and(ScultaWorld::is_sculta_doc_package);
    let main_call_site = if diag.span.id() != Some(world.main_id) {
        diag.trace
            .iter()
            .find(|t| t.span.id() == Some(world.main_id))
            .and_then(|t| span_location_label(world, t.span))
    } else {
        None
    };

    let (loc_prefix, call_site) = if is_stdlib {
        let suffix = match main_call_site {
            Some(loc) => format!(" (called from {loc} via @sculta/doc:0.1.0)"),
            None => {
                String::from(" (inside @sculta/doc:0.1.0 primitive; check primitive arguments)")
            }
        };
        (String::new(), suffix)
    } else {
        let prefix = span_location_label(world, diag.span)
            .map(|loc| format!("{loc}: "))
            .unwrap_or_default();
        let suffix = main_call_site
            .map(|loc| format!(" (called from {loc})"))
            .unwrap_or_default();
        (prefix, suffix)
    };
    if diag.hints.is_empty() {
        format!("{loc_prefix}{}{call_site}", diag.message)
    } else {
        let hints: Vec<&str> = diag.hints.iter().map(|h| h.v.as_str()).collect();
        format!(
            "{loc_prefix}{}{call_site} (hint: {})",
            diag.message,
            hints.join("; ")
        )
    }
}

/// Compiles Typst `source` in memory using default [`CompileOptions`] (`root_dir`).
pub fn compile_source(source: &str, root_dir: Option<&Path>) -> Result<CompileOutput, Vec<String>> {
    compile_source_with_options(
        source,
        &CompileOptions {
            root_dir,
            today: None,
        },
    )
}

/// Compiles Typst `source` in memory using embedded fonts, `@sculta/doc:0.1.0`,
/// and explicit [`CompileOptions`].
pub fn compile_source_with_options(
    source: &str,
    opts: &CompileOptions<'_>,
) -> Result<CompileOutput, Vec<String>> {
    let start = Instant::now();
    let world = ScultaWorld::new(source, opts.root_dir, opts.today).map_err(|e| vec![e])?;
    let warned = typst::compile::<PagedDocument>(&world);
    let accessed_assets = world
        .accessed_files
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    let warnings = warned
        .warnings
        .iter()
        .map(|d| format_diagnostic(&world, d))
        .collect();

    match warned.output {
        Ok(document) => {
            let elapsed_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
            Ok(CompileOutput {
                document,
                main_source: world.main_source,
                warnings,
                elapsed_ms,
                resolved_date: world.today,
                accessed_assets,
            })
        }
        Err(errors) => Err(errors
            .iter()
            .map(|d| format_diagnostic(&world, d))
            .collect()),
    }
}
