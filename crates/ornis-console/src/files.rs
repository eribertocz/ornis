//! The files of the console, as its build made them (ARC-3.1): in the memory of the program, so that no request ever names a
//! file of the disk.

use crate::answer::Answer;
use crate::asked::Asked;
use bytes::Bytes;
use flate2::Compression;
use flate2::write::GzEncoder;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

/// The files that the build of this program was given.
const BUILT: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/files.rs"));
/// The page of the console: every address that is not of a file or of an operation is one of its own (ADM-2.5).
const PAGE: &str = "index.html";
/// The folder whose files have the digest of their content in their name.
const NAMED_BY_CONTENT: &str = "assets/";
const COMPRESSED: [&str; 4] = ["html", "js", "css", "svg"];

#[derive(Clone)]
struct File {
    kind: &'static str,
    whole: Bytes,
    /// The same with gzip, when that is shorter.
    compressed: Option<Bytes>,
}

/// Every file. Its copies are the same.
#[derive(Clone, Default)]
pub struct Files(BTreeMap<String, File>);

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

    /// `files`, each with its name inside the build.
    pub fn of(files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Self {
        let file = |(name, bytes): (String, Vec<u8>)| {
            let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
            let file = File {
                kind: kind_of(extension),
                compressed: COMPRESSED.contains(&extension).then(|| compressed(&bytes)).flatten(),
                whole: bytes.into(),
            };
            (name, file)
        };
        Self(files.into_iter().map(file).collect())
    }

    /// Whether there is a page to show.
    pub fn has_a_page(&self) -> bool {
        self.0.contains_key(PAGE)
    }

    /// The file that `asked` names, or the page of the console, which has its own addresses.
    pub(crate) fn answer(&self, asked: &Asked) -> Option<Answer> {
        let name = asked.path.strip_prefix('/').unwrap_or_default();
        let is_named_by_content = name.starts_with(NAMED_BY_CONTENT);
        let own = self.0.get(name).filter(|_| name != PAGE);
        let page = || self.0.get(PAGE).filter(|_| !is_named_by_content);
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
