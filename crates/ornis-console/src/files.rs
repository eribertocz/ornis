//! The files of the console, as its build made them (ARC-3.1): in the memory of the program, so that no request ever names a
//! file of the disk.

use crate::answer::Answer;
use crate::asked::Asked;
use bytes::Bytes;
use flate2::Compression;
use flate2::write::GzEncoder;
use ornis_catalog::Language;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

/// The files that the build of this program was given.
const BUILT: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/files.rs"));
/// The page of the console: every address that is not of a file or of an operation is one of its own (ADM-2.5).
const PAGE: &str = "index.html";
/// The folder whose files have the digest of their content in their name.
const NAMED_BY_CONTENT: &str = "assets/";
/// The letters of that digest.
const DIGEST: usize = 8;
/// Where the program of the console draws it, which is empty in the build.
const EMPTY: &str = r#"<div id="console"></div>"#;
/// How the build begins the page, in the language that it has before anybody reads it.
const IN_ENGLISH: &str = r#"<html lang="en">"#;
const COMPRESSED: [&str; 4] = ["html", "js", "css", "svg"];

#[derive(Clone)]
struct File {
    kind: &'static str,
    whole: Bytes,
    /// The same with gzip, when that is shorter.
    compressed: Option<Bytes>,
}

impl File {
    fn new(extension: &str, bytes: Vec<u8>) -> Self {
        Self {
            kind: kind_of(extension),
            compressed: COMPRESSED.contains(&extension).then(|| compressed(&bytes)).flatten(),
            whole: bytes.into(),
        }
    }
}

/// Every file. Its copies are the same.
#[derive(Clone, Default)]
pub struct Files {
    all: BTreeMap<String, File>,
    /// The page of the console in each language, with what a person reads until its program arrives.
    pages: BTreeMap<Language, File>,
}

fn kind_of(extension: &str) -> &'static str {
    match extension {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "png" => "image/png",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn compressed(bytes: &[u8]) -> Option<Bytes> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(bytes).ok()?;
    let compressed = encoder.finish().ok()?;
    (compressed.len() < bytes.len()).then(|| compressed.into())
}

impl Files {
    /// Those of this program; none when it was built without them.
    pub fn built() -> Self {
        Self::of(BUILT.iter().map(|(name, bytes)| ((*name).to_owned(), bytes.to_vec())))
    }

    /// Those of the folder `folder`, that a build made.
    pub fn read(folder: &Path) -> std::io::Result<Self> {
        let mut found = Vec::new();
        for (within, prefix) in [("", ""), ("assets", NAMED_BY_CONTENT)] {
            for entry in std::fs::read_dir(folder.join(within))? {
                let path = entry?.path();
                if let Some(name) = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .filter(|_| path.is_file())
                {
                    found.push((format!("{prefix}{name}"), std::fs::read(&path)?));
                }
            }
        }
        Ok(Self::of(found))
    }

    /// The addresses of the stylesheets.
    pub(crate) fn styles(&self) -> impl Iterator<Item = String> {
        let styles = self.all.keys().filter(|name| name.ends_with(".css"));
        styles.map(|name| format!("/{name}"))
    }

    /// The text of the stylesheets, one after the other, for a page that no browser can ask for a file: without the letters
    /// that they bring, which are files of their own.
    pub fn stylesheet(&self) -> String {
        let styles = self.all.iter().filter(|(name, _)| name.ends_with(".css"));
        let text: String = styles.map(|(_, file)| String::from_utf8_lossy(&file.whole)).collect();
        let mut parts = text.split("@font-face");
        let first = parts.next().unwrap_or_default().to_owned();
        let after = parts.filter_map(|part| part.split_once('}').map(|(_, rest)| rest));
        after.fold(first, |styles, rest| styles + rest)
    }

    /// The address of the drawing `name`, whose file has the digest of its content after its name.
    pub(crate) fn drawing(&self, name: &str) -> Option<String> {
        let is_it = |file: &&String| {
            let digest = file
                .strip_prefix(NAMED_BY_CONTENT)
                .and_then(|file| file.strip_prefix(name)?.strip_prefix('-'));
            digest
                .and_then(|digest| digest.strip_suffix(".svg"))
                .is_some_and(|digest| digest.len() == DIGEST)
        };
        self.all.keys().find(is_it).map(|file| format!("/{file}"))
    }

    /// `files`, each with its name inside the build.
    pub fn of(files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Self {
        let file = |(name, bytes): (String, Vec<u8>)| {
            let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
            let file = File::new(extension, bytes);
            (name, file)
        };
        Self {
            all: files.into_iter().map(file).collect(),
            pages: BTreeMap::new(),
        }
    }

    /// The same, where the page of the console is never blank: until its program arrives, or when it never does, it has in each
    /// language what `opening` says.
    #[must_use]
    pub(crate) fn with_opening(mut self, opening: impl Fn(&Self, Language) -> Option<String>) -> Self {
        let Some(page) = self.all.get(PAGE) else {
            return self;
        };
        let page = String::from_utf8_lossy(&page.whole).into_owned();
        let of = |language: Language| {
            let (start, end) = EMPTY.split_at(EMPTY.len() - "</div>".len());
            let filled = format!("{start}{}{end}", opening(&self, language)?);
            let own = format!(r#"<html lang="{language}">"#);
            let page = page.replacen(IN_ENGLISH, &own, 1).replacen(EMPTY, &filled, 1);
            Some((language, File::new("html", page.into_bytes())))
        };
        self.pages = Language::all().filter_map(of).collect();
        self
    }

    /// Whether there is a page to show.
    pub fn has_a_page(&self) -> bool {
        self.all.contains_key(PAGE)
    }

    /// The file that `asked` names, or the page of the console, which has its own addresses, in `language`.
    pub(crate) fn answer(&self, asked: &Asked, language: Language) -> Option<Answer> {
        let name = asked.path.strip_prefix('/').unwrap_or_default();
        let is_named_by_content = name.starts_with(NAMED_BY_CONTENT);
        let own = self.all.get(name).filter(|_| name != PAGE);
        let page = || {
            self.pages
                .get(&language)
                .or_else(|| self.all.get(PAGE))
                .filter(|_| !is_named_by_content)
        };
        let file = own.or_else(page)?;
        let takes = |encoding: &str| encoding.trim().split(';').next() == Some("gzip");
        let takes_gzip = asked
            .header("accept-encoding")
            .is_some_and(|all| all.split(',').any(takes));
        let (bytes, encoding) = match &file.compressed {
            Some(compressed) if takes_gzip => (compressed, Some("gzip")),
            _ => (&file.whole, None),
        };
        let mut answer = Answer::whole(200, file.kind, bytes.clone()).with("vary", "accept-encoding");
        if let Some(encoding) = encoding {
            answer = answer.with("content-encoding", encoding);
        }
        if is_named_by_content {
            // Another content has another name.
            answer.headers.retain(|(name, _)| *name != "cache-control");
            answer = answer.with("cache-control", "public, max-age=31536000, immutable");
        }
        Some(answer)
    }
}
