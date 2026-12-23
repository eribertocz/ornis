//! What the check reads in an image is what runs (DLV-3.8, DLV-3.9), with the test cases 7e to 7n and 7r
//! of `spec/delivery/contract.md` and the images that the reviews of #225 found.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_archive::{ArchiveError, Limit};
use ornis_findings::{Code, Finding, Rule};
use ornis_image::{ImageError, read_image};
use ornis_release_files::Sha256;
use ornis_test_fixtures::{ImageDocument, ImageLayer, ImagePart};
use std::io::Cursor;
use support::{
    LINUX, PROGRAM, RIGHT, assert_accepted, assert_mismatch, assert_one, assert_release_mismatch, findings_of, layer,
    release,
};

/// Another program written through a link, when `link` leads to `usr`.
fn through(link: &str) -> ImageLayer {
    layer().with_file(&format!("{link}/local/bin/accipiter"), b"another program")
}

#[test]
fn dlv_3_8_case_7e_an_entry_through_a_link() {
    for target in ["usr", "/usr", "../usr", "usr/local/..", "etc", "nowhere"] {
        let link = layer().with_link("alias", target);
        assert_accepted(std::slice::from_ref(&link));
        assert_mismatch(&[link.clone(), through("alias")]);
        assert_mismatch(&[link.with_file("alias/local/bin/accipiter", RIGHT)]);
    }
    let two_steps = layer()
        .with_link("opt/second", "../usr")
        .with_link("opt/first", "second");
    assert_mismatch(&[two_steps, through("opt/first")]);
}

#[test]
fn dlv_3_8_the_links_that_an_engine_does_not_follow() {
    let below = layer().with_link("b", "/etc");
    let own = layer()
        .with_link("b/c", "/usr")
        .with_directory("etc/c")
        .with_file("b/c/local/bin/accipiter", b"another program");
    assert_mismatch(&[below, own]);
}

#[test]
fn dlv_3_8_case_7f_a_link_that_a_folder_replaces() {
    let link = layer().with_link("lib", "usr/lib");
    assert_mismatch(&[link.clone(), layer().with_file("lib/x", b"x")]);
    let folder = layer().with_directory("lib").with_file("lib/x", b"x");
    assert_accepted(&[link.clone(), folder.clone()]);
    assert_accepted(&[link.clone(), folder, layer().with_file("lib/y", b"x")]);
    assert_mismatch(&[link, layer().with_file("lib/x", b"x").with_directory("lib")]);
}

#[test]
fn dlv_3_8_case_7g_links_that_lead_to_themselves_or_through_another() {
    let circle = layer().with_link("a", "a");
    assert_accepted(std::slice::from_ref(&circle));
    assert_mismatch(&[circle, layer().with_file("a/x", b"x")]);
    let folders = layer().with_directory("opt/deep").with_link("x", "/opt/deep");
    assert_mismatch(&[folders.with_link("a", "x/../usr"), through("a")]);
}

#[test]
fn dlv_3_8_every_kind_of_entry_through_a_link() {
    let link = layer().with_link("lib", "usr/lib");
    for entry in [
        layer().with_file("lib/x", b"x"),
        layer().with_directory("lib/x"),
        layer().with_directory("./lib//x/"),
        layer().with_link("lib/x", "y"),
        layer().with_file("lib/.wh.x", b""),
        layer().with_file("lib/.wh..wh..opq", b""),
        layer().with_file("lib/x/y/z", b"x"),
    ] {
        assert_mismatch(&[link.clone(), entry.clone()]);
        assert_accepted(&[layer().with_link("li", "usr"), layer().with_link("lib-x", "usr"), entry]);
    }
}

#[test]
fn dlv_3_8_a_link_that_is_no_longer_there() {
    let link = layer().with_link("opt/alias", "/usr");
    for gone in [
        layer().with_file("opt/.wh.alias", b""),
        layer().with_file(".wh.opt", b""),
        layer().with_file("opt/.wh..wh..opq", b""),
        layer().with_file("opt/alias", b"x"),
        layer().with_directory("opt/alias"),
    ] {
        assert_accepted(&[link.clone(), gone.clone(), layer().with_file("opt/alias/x", b"x")]);
    }
    for kept in [
        layer().with_file(".wh.alias", b""),
        layer().with_directory("opt"),
        layer().with_link("opt/alias", "etc"),
        layer().with_file("opt/x", b"x"),
    ] {
        assert_mismatch(&[link.clone(), kept, layer().with_file("opt/alias/x", b"x")]);
    }
    // A whiteout does not remove what its own layer holds.
    let own = layer().with_link("alias", "usr").with_file(".wh.alias", b"");
    assert_mismatch(&[own, layer().with_file("alias/x", b"x")]);
}

#[test]
fn dlv_3_8_case_7k_a_hard_link() {
    let file = layer().with_file("etc/x", b"x");
    for target in ["etc/x", "/etc/x", "./etc//x"] {
        assert_accepted(&[file.clone().with_hard_link("etc/y", target)]);
    }
    assert_accepted(&[file
        .clone()
        .with_hard_link("etc/y", "etc/x")
        .with_hard_link("etc/z", "etc/y")]);
    assert_mismatch(&[file.clone(), layer().with_hard_link("etc/y", "etc/x")]);
    assert_mismatch(&[layer().with_link("etc/x", "z").with_hard_link("etc/y", "etc/x")]);
    let folder = file.clone().with_link("alias", "etc");
    assert_mismatch(&[folder.with_hard_link("etc/y", "alias/x")]);
    for target in ["etc/none", "etc", "", "/", "../etc/x", "etc/../etc/x"] {
        assert_mismatch(&[file.clone().with_hard_link("etc/y", target)]);
    }
    assert_mismatch(&[layer().with_hard_link("etc/y", "etc/x").with_file("etc/x", b"x")]);
    for replaced in ["etc/x", "etc"] {
        let layer = file.clone().with_link(replaced, "z");
        assert_mismatch(&[layer.with_hard_link("y", "etc/x")]);
    }
    assert_mismatch(&[file.with_file("etc", b"x").with_hard_link("y", "etc/x")]);
}

#[test]
fn dlv_3_8_case_7h_what_a_digest_covers_is_what_it_says() {
    let above = [layer().with_file("etc/x", b"x")];
    assert_accepted(&above);
    for part in [
        ImagePart::Manifest,
        ImagePart::Configuration,
        ImagePart::Layer,
        ImagePart::LayerSize,
        ImagePart::DiffId,
        ImagePart::MissingDiffId,
        ImagePart::ExtraDiffId,
    ] {
        let release = release(&above).with_image_part_changed(LINUX, part);
        assert_release_mismatch(&release, &format!("{part:?}"));
    }
}

#[test]
fn dlv_3_8_case_7i_the_keys_of_the_documents() {
    use ImageDocument::{Configuration, Index, Manifest};
    for (document, text, by) in [
        (Manifest, "\"layers\":", "\"Layers\":[],\"layers\":"),
        (Manifest, "\"layers\":", "\"layer\u{17f}\":[],\"layers\":"),
        (Manifest, "\"layers\":", "\"\\u004cayers\":[],\"layers\":"),
        (Manifest, "\"digest\":", "\"Digest\":\"\",\"digest\":"),
        (Configuration, "\"rootfs\":", "\"rootfs\":{},\"rootfs\":"),
        (Configuration, "\"rootfs\":", "\"Rootfs\":{},\"rootfs\":"),
        (Configuration, "\"rootfs\":", "\"\\u0072ootfs\":{},\"rootfs\":"),
        (Configuration, "\"config\":", "\"Config\":{},\"config\":"),
        (Configuration, "\"User\":", "\"user\":\"0\",\"User\":"),
        (
            Configuration,
            "\"User\":",
            "\"Labels\":{\"a\":\"\",\"a\":\"\"},\"User\":",
        ),
        (
            Configuration,
            "\"User\":",
            "\"x\":[{\"a\":1,\"b\":[],\"a\":2}],\"User\":",
        ),
        (Index, "\"manifests\":", "\"Manifests\":[],\"manifests\":"),
        (Index, "\"digest\":", "\"digest\":\"sha256:00\",\"digest\":"),
    ] {
        let release = release(&[]).with_image_document_text(LINUX, document, text, by);
        assert_release_mismatch(&release, by);
    }
    for (document, text, by) in [
        (
            Configuration,
            "\"User\":",
            "\"Labels\":{\"a\":\"}\\\"\",\"A\":\"{\"},\"User\":",
        ),
        (
            Configuration,
            "\"User\":",
            "\"Volumes\":{\"/a\":{},\"/A\":{}},\"User\":",
        ),
        (
            Configuration,
            "\"config\":",
            "\"container\":\"x\",\"Container\":[1,-2.5e3,null],\"config\":",
        ),
        (
            Manifest,
            "\"layers\":",
            " \"annotations\" : { \"Layers\" : \"\" } ,\n\"layers\":",
        ),
    ] {
        let release = release(&[]).with_image_document_text(LINUX, document, text, by);
        assert_eq!(findings_of(&release), Vec::<Finding>::new(), "{by}");
    }
}

#[test]
fn dlv_3_8_case_7j_the_archive_of_the_image() {
    for path in ["index.json", "./index.json", "oci-layout"] {
        assert_release_mismatch(&release(&[]).with_image_file(LINUX, path, b"{}"), path);
    }
    let twice = release(&[])
        .with_image_file(LINUX, "x", b"1")
        .with_image_file(LINUX, "x", b"1");
    assert_release_mismatch(&twice, "any file");
    for path in ["manifest.json", "repositories", "./manifest.json"] {
        assert_release_mismatch(&release(&[]).with_image_file(LINUX, path, b"[]"), path);
    }
    let other = release(&[]).with_image_file(LINUX, "x/manifest.json", b"[]");
    assert_eq!(findings_of(&other), Vec::<Finding>::new());
    // A folder may be given twice, also beside the files that it holds.
    let folders = release(&[])
        .with_image_folder(LINUX, "blobs/")
        .with_image_folder(LINUX, "blobs");
    assert_eq!(findings_of(&folders), Vec::<Finding>::new());
    for folder in ["index.json", "index.json/", "oci-layout"] {
        let both = release(&[]).with_image_folder(LINUX, folder);
        assert_release_mismatch(&both, "a folder and a file");
    }
    let without = release(&[]).with_image_part_changed(LINUX, ImagePart::LayoutFile);
    assert_release_mismatch(&without, "without oci-layout");
}

#[test]
fn dlv_3_8_what_is_around_a_document() {
    use ImageDocument::{Configuration, Index, Manifest};
    for document in [Index, Manifest, Configuration] {
        for (text, by) in [("{", "\u{feff}{"), ("{", "{}{"), ("{", "0 {")] {
            let release = release(&[]).with_image_document_text(LINUX, document, text, by);
            assert_release_mismatch(&release, by);
        }
        let blanks = release(&[]).with_image_document_text(LINUX, document, "{", " \t\r\n{");
        assert_eq!(findings_of(&blanks), Vec::<Finding>::new());
    }
}

#[test]
fn dlv_3_8_case_7n_the_whiteouts() {
    let below = layer().with_file("etc/x", b"x").with_file("opt/x", b"x");
    for name in [
        ".wh.",
        ".wh..",
        ".wh...",
        ".wh..wh.x",
        ".wh..wh.",
        ".wh..wh..wh..opq",
        ".wh..wh.plnk",
    ] {
        assert_mismatch(&[below.clone(), layer().with_file(&format!("etc/{name}"), b"")]);
    }
    for (what, whiteout) in [
        ("of 1 byte", layer().with_file("etc/.wh.x", b"x")),
        ("an opaque one of 1 byte", layer().with_file("etc/.wh..wh..opq", b"x")),
        ("a folder", layer().with_directory("etc/.wh.x")),
        ("a link", layer().with_link("etc/.wh.x", "y")),
        (
            "a hard link",
            layer().with_file("y", b"").with_hard_link("etc/.wh.x", "y"),
        ),
    ] {
        assert_eq!(findings_of(&release(&[below.clone(), whiteout])).len(), 1, "{what}");
    }
    let hides = |layer: ImageLayer| layer.with_file("etc/.wh.x", b"");
    for own in [
        layer().with_file("etc/x", b""),
        layer().with_directory("etc/x"),
        layer().with_link("etc/x", "y"),
        layer().with_file("etc/x/y/z", b""),
        layer().with_file("etc/x/.wh.y", b""),
        layer().with_file("etc/x/.wh..wh..opq", b""),
    ] {
        assert_mismatch(&[below.clone(), hides(own.clone())]);
        assert_mismatch(&[below.clone(), hides(layer()).with_entries_of(&own)]);
    }
    for own in [
        layer().with_file("etc/x-y", b""),
        layer().with_file("etc/xy/z", b""),
        layer().with_file("x", b""),
        layer().with_file("etc/.wh.y", b""),
        layer().with_file("etc/.wh..wh..opq", b""),
    ] {
        assert_accepted(&[below.clone(), hides(own)]);
    }
    let opaque = layer().with_file("etc/.wh..wh..opq", b"").with_file("etc/y", b"");
    assert_accepted(&[below, opaque.with_file("etc/x", b"")]);
}

#[test]
fn dlv_3_8_case_7r_an_opaque_whiteout_comes_first() {
    let below = || layer().with_file("etc/x", b"x");
    for own in [
        layer().with_file("etc/y", b""),
        layer().with_directory("etc/y"),
        layer().with_link("etc/y", "x"),
        layer().with_file("etc/y/z/w", b""),
        layer().with_file("etc/.wh.x", b""),
        layer().with_file("etc/y/.wh.z", b""),
        layer().with_file("etc/y/.wh..wh..opq", b""),
    ] {
        for (folder, last) in [("etc", "etc/.wh..wh..opq"), ("", ".wh..wh..opq")] {
            let late = own.clone().with_file(last, b"");
            assert_mismatch_of(&[below(), late.clone()], folder);
            // It is late for the first entry, also when another one of the same path follows.
            assert_mismatch_of(&[below(), late.with_entries_of(&own)], folder);
        }
        let first = layer().with_file("etc/.wh..wh..opq", b"").with_entries_of(&own);
        assert_accepted(&[below(), first.clone()]);
        // What a layer below holds does not count.
        assert_accepted(&[below(), own, first]);
    }
    for beside in ["et", "etc-y", "etcy/z", "opt/etc/y"] {
        let own = layer().with_file(beside, b"").with_directory("etc");
        assert_accepted(&[below(), own.with_file("etc/.wh..wh..opq", b"")]);
    }
}

/// A layer with an opaque whiteout at the root hides the program too: one finding either way, so
/// the error is what is compared.
fn assert_mismatch_of(layers: &[ImageLayer], folder: &str) {
    let files = release(layers).build().expect("a fixture release");
    let image = files.get(support::IMAGE).expect("the image").to_vec();
    let read = read_image(&mut Cursor::new(&image), &manifest_of(&image), PROGRAM);
    assert!(matches!(read, Err(ImageError::Whiteout)), "{folder}: {read:?}");
}

/// The first digest of the archive of an image, that of its manifest in the index.
fn manifest_of(image: &[u8]) -> String {
    let text = String::from_utf8_lossy(image);
    let start = text.find("sha256:").expect("a digest");
    text[start..start + 71].to_owned()
}

/// A descriptor of the index, of a manifest that is not in the archive.
fn other_manifest(platform: &str) -> String {
    let digest = Sha256::of(b"another manifest").to_hex();
    let media_type = "application/vnd.oci.image.manifest.v1+json";
    format!(r#"{{"mediaType":"{media_type}","digest":"sha256:{digest}","size":9{platform}}}"#)
}

#[test]
fn dlv_3_8_case_7r_one_image_in_the_index() {
    let platform =
        |os: &str, architecture: &str| format!(r#","platform":{{"architecture":"{architecture}","os":"{os}"}}"#);
    let with = |other: &str, is_first: bool| {
        let (text, by) = if is_first {
            ("\"manifests\":[", format!("\"manifests\":[{other},"))
        } else {
            ("}]", format!("}},{other}]"))
        };
        release(&[]).with_image_document_text(LINUX, ImageDocument::Index, text, &by)
    };
    for is_first in [true, false] {
        for other in [
            platform("linux", "amd64"),
            platform("linux", "arm64"),
            platform("unknown", "amd64"),
            platform("linux", "unknown"),
            String::new(),
        ] {
            assert_release_mismatch(&with(&other_manifest(&other), is_first), &other);
        }
        let annotations = r#","annotations":{"vnd.docker.reference.type":"attestation-manifest"}"#;
        let attestation = other_manifest(&(platform("unknown", "unknown") + annotations));
        assert_eq!(findings_of(&with(&attestation, is_first)), Vec::<Finding>::new());
        let two = format!("{attestation},{attestation}");
        assert_eq!(findings_of(&with(&two, is_first)), Vec::<Finding>::new());
    }
    // The only manifest of the other images of these tests has no platform; here it has one.
    let own = platform("linux", "amd64") + ",\"digest\":";
    let named = release(&[]).with_image_document_text(LINUX, ImageDocument::Index, ",\"digest\":", &own);
    assert_eq!(findings_of(&named), Vec::<Finding>::new());
}

/// A block of a tar archive, a header of this type and path changed by `change`.
fn block(kind: u8, path: &str, size: u64, change: impl FnOnce(&mut [u8; 512])) -> Vec<u8> {
    let mut block = [0_u8; 512];
    block[..path.len()].copy_from_slice(path.as_bytes());
    block[100..108].copy_from_slice(b"0000755\0");
    block[124..136].copy_from_slice(format!("{size:011o}\0").as_bytes());
    block[148..156].fill(b' ');
    block[156] = kind;
    block[257..265].copy_from_slice(b"ustar\x0000");
    change(&mut block);
    let sum: u32 = block.iter().map(|byte| u32::from(*byte)).sum();
    block[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    block.to_vec()
}

/// A content with its padding.
fn padded(content: &[u8]) -> Vec<u8> {
    let mut content = content.to_vec();
    content.resize(content.len().next_multiple_of(512), 0);
    content
}

#[test]
fn dlv_3_9_case_7l_a_layer_with_more_than_one_reading() {
    let wrong = padded(b"another program");
    let program = |change: fn(&mut [u8; 512])| block(b'0', PROGRAM, 15, change);
    let same = |_: &mut [u8; 512]| {};
    let twice = b"32 path=usr/local/bin/accipiter\n10 path=x\n";
    let sparse = b"43 GNU.sparse.name=usr/local/bin/accipiter\n";
    let zero = b"usr/local/bin/accipiter\0x\0";
    let hidden = [program(same), wrong.clone()].concat();
    let cases = [
        (
            "a version",
            vec![program(|block| block[263..265].copy_from_slice(b"11")), wrong.clone()],
        ),
        (
            "two paths",
            vec![
                block(b'x', "x", 42, same),
                padded(twice),
                block(b'0', "y", 15, same),
                wrong.clone(),
            ],
        ),
        (
            "a sparse name",
            vec![
                block(b'x', "x", 43, same),
                padded(sparse),
                block(b'0', "y", 15, same),
                wrong.clone(),
            ],
        ),
        (
            "a zero byte",
            vec![
                block(b'L', "x", 26, same),
                padded(zero),
                block(b'0', "y", 15, same),
                wrong.clone(),
            ],
        ),
        ("a folder that is a file", vec![block(0, "usr/local/", 0, same)]),
        (
            "a folder with a size",
            vec![block(b'5', "x/", 1024, same), hidden.clone()],
        ),
        ("after the end", vec![vec![0; 512], hidden]),
    ];
    for (what, parts) in cases {
        let mut tar = parts.concat();
        tar.extend_from_slice(&[0; 1024]);
        assert_release_mismatch(&release(&[ImageLayer::from_tar(&tar)]), what);
    }
}

#[test]
fn dlv_3_9_case_7m_a_layer_of_the_usual_tools() {
    for tar in [
        &include_bytes!("../../ornis-archive/tests/data/gnu-tar-gnu.tar")[..],
        include_bytes!("../../ornis-archive/tests/data/gnu-tar-posix.tar"),
        include_bytes!("../../ornis-archive/tests/data/go-gnu.tar"),
        include_bytes!("../../ornis-archive/tests/data/go-pax.tar"),
        include_bytes!("../../ornis-archive/tests/data/python-gnu.tar"),
        include_bytes!("../../ornis-archive/tests/data/python-pax.tar"),
        include_bytes!("../../ornis-archive/tests/data/bsdtar-gnutar.tar"),
        include_bytes!("../../ornis-archive/tests/data/bsdtar-pax.tar"),
    ] {
        assert_accepted(&[ImageLayer::from_tar(tar)]);
    }
}

/// A layer of these blocks and its end.
fn tar(parts: &[Vec<u8>]) -> ImageLayer {
    let mut tar = parts.concat();
    tar.extend_from_slice(&[0; 1024]);
    ImageLayer::from_tar(&tar)
}

#[test]
fn dlv_3_9_a_global_header_named_as_the_program() {
    let same = |_: &mut [u8; 512]| {};
    let below = layer().with_file(PROGRAM, b"another program");
    for name in [PROGRAM, "usr", "usr/local/bin/.wh.accipiter", "pax_global_header"] {
        let top = tar(&[
            block(b'0', PROGRAM, RIGHT.len() as u64, same),
            padded(RIGHT),
            block(b'g', name, 12, same),
            padded(b"12 comment=\n"),
        ]);
        assert_mismatch(&[below.clone(), top]);
    }
}

#[test]
fn dlv_3_9_a_gnu_time_that_some_readers_take_for_a_folder() {
    let folder = b"\t1          1           /../usr/local/bin";
    let header = block(b'0', "accipiter", 15, |block| {
        block[257..265].copy_from_slice(b"ustar  \0");
        block[345..345 + folder.len()].copy_from_slice(folder);
    });
    assert_mismatch(&[tar(&[header, padded(b"another program")])]);
}

#[test]
fn dlv_3_9_an_attribute_that_moves_a_folder() {
    let record = b"57 SCHILY.xattr.trusted.overlay.redirect=/usr/local/evil\n";
    let same = |_: &mut [u8; 512]| {};
    let below = layer().with_file("usr/local/evil/accipiter", b"another program");
    let header = block(b'x', "x", record.len() as u64, same);
    let folder = block(b'5', "usr/local/bin", 0, same);
    assert_mismatch(&[below, tar(&[header, padded(record), folder])]);
}

/// A layer of this many entries, each in 30 folders.
fn deep(entries: usize, layer_number: usize) -> ImageLayer {
    let folders = "d/".repeat(30);
    (0..entries).fold(layer(), |layer, index| {
        let path = format!("{folders}{layer_number}-{index}");
        if index % 2 == 0 {
            layer.with_link(&path, "x")
        } else {
            layer.with_file(&path, b"")
        }
    })
}

#[test]
fn dlv_14_11_case_10c_the_layers_of_an_image_together() {
    let refused = |layers: &[ImageLayer]| assert_one(layers, Code::ArchiveLimit, Rule::DLV_14_11);
    // The first layer holds the program.
    let small: Vec<ImageLayer> = (0..127).map(|number| deep(1, number)).collect();
    refused(&small);
    assert_accepted(&small[..126]);
    refused(&[deep(40_000, 1), deep(40_000, 2), deep(40_000, 3)]);
    // A repeated layer counts each time.
    refused(&[deep(40_000, 1), deep(40_000, 1), deep(40_000, 1)]);
}

#[test]
fn dlv_14_11_case_10c_a_document_of_4_mib_and_one_byte() {
    use ImageDocument::{Configuration, Index, Manifest};
    let longest = 4 * 1024 * 1024;
    let blanks = |count: usize| format!("{}{{", " ".repeat(count));
    for document in [Index, Manifest, Configuration] {
        let with = |count| findings_of(&release(&[]).with_image_document_text(LINUX, document, "{", &blanks(count)));
        assert_eq!(with(longest - 2000), Vec::<Finding>::new());
        let findings = with(longest);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].code(), Code::ArchiveLimit);
    }
}

/// A gzip member without a content.
const EMPTY_MEMBER: [u8; 20] = [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// An image layout archive with one layer, given this many times, and the digest of its manifest.
fn repeated(media_type: &str, layer: &[u8], stream: &[u8], times: usize) -> (Vec<u8>, String) {
    let digest = |content: &[u8]| format!("sha256:{}", Sha256::of(content).to_hex());
    let descriptor = |kind: &str, content: &[u8]| {
        let (digest, size) = (digest(content), content.len());
        format!(r#"{{"mediaType":"application/vnd.oci.image.{kind}","digest":"{digest}","size":{size}}}"#)
    };
    let list = |one: String| vec![one; times].join(",");
    let diff_ids = list(format!("\"{}\"", digest(stream)));
    let rootfs = format!(r#"{{"type":"layers","diff_ids":[{diff_ids}]}}"#);
    let configuration = format!(r#"{{"architecture":"amd64","os":"linux","rootfs":{rootfs}}}"#);
    let layers = list(descriptor(media_type, layer));
    let config = descriptor("config.v1+json", configuration.as_bytes());
    let manifest = format!(r#"{{"schemaVersion":2,"config":{config},"layers":[{layers}]}}"#);
    let manifest_descriptor = descriptor("manifest.v1+json", manifest.as_bytes());
    let index = format!(r#"{{"schemaVersion":2,"manifests":[{manifest_descriptor}]}}"#);
    let mut archive = Vec::new();
    let mut add = |path: &str, content: &[u8]| {
        archive.extend_from_slice(&block(b'0', path, content.len() as u64, |_| {}));
        archive.extend_from_slice(content);
        archive.resize(archive.len().next_multiple_of(512), 0);
    };
    add("oci-layout", b"{}");
    add("index.json", index.as_bytes());
    for blob in [configuration.as_bytes(), manifest.as_bytes(), layer] {
        add(&format!("blobs/sha256/{}", Sha256::of(blob).to_hex()), blob);
    }
    archive.resize(archive.len() + 1024, 0);
    (archive, digest(manifest.as_bytes()))
}

#[test]
fn dlv_14_11_case_10c_the_compressed_bytes_of_a_repeated_layer() {
    // An empty member of gzip, over and over: 34 MiB that are nothing once decompressed.
    let members = EMPTY_MEMBER.repeat(34 * 1024 * 1024 / EMPTY_MEMBER.len());
    let (image, manifest) = repeated("layer.v1.tar+gzip", &members, b"", 127);
    let read = read_image(&mut Cursor::new(image), &manifest, "/usr/local/bin/accipiter");
    assert!(
        matches!(read, Err(ImageError::Archive(ArchiveError::Limit(Limit::TotalSize)))),
        "{read:?}"
    );
}

/// The checksum of gzip.
fn checksum(content: &[u8]) -> u32 {
    let bit = |sum: u32, _| sum >> 1 ^ (0xedb8_8320 * (sum & 1));
    let sum = content
        .iter()
        .fold(u32::MAX, |sum, byte| (0..8).fold(sum ^ u32::from(*byte), bit));
    !sum
}

/// A layer of one folder in this many gzip members, the last ones empty, and its stream.
fn in_members(count: usize) -> (Vec<u8>, Vec<u8>) {
    let stream = [block(b'5', "usr", 0, |_| {}), vec![0; 1024]].concat();
    let mut member = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];
    let length = stream.len() as u16;
    // One stored block.
    member.push(1);
    member.extend(length.to_le_bytes());
    member.extend((!length).to_le_bytes());
    member.extend_from_slice(&stream);
    member.extend(checksum(&stream).to_le_bytes());
    member.extend(u32::from(length).to_le_bytes());
    member.extend(EMPTY_MEMBER.repeat(count - 1));
    (member, stream)
}

/// Reads the image of a layer in this many gzip members, given this many times.
fn read_members(count: usize, times: usize) -> Result<(), ImageError> {
    let (layer, stream) = in_members(count);
    let (image, manifest) = repeated("layer.v1.tar+gzip", &layer, &stream, times);
    read_image(&mut Cursor::new(image), &manifest, "/x").map(|_| ())
}

#[test]
fn dlv_14_11_case_10c_the_gzip_members_of_the_layers_together() {
    for (count, times) in [(100_000, 1), (50_000, 2), (1, 127), (787, 127)] {
        let read = read_members(count, times);
        assert!(read.is_ok(), "{count} {times}: {read:?}");
    }
    for (count, times) in [(100_001, 1), (50_001, 2), (788, 127)] {
        let read = read_members(count, times);
        let is_refused = matches!(read, Err(ImageError::Archive(ArchiveError::Limit(Limit::GzipMembers))));
        assert!(is_refused, "{count} {times}: {read:?}");
    }
}

#[test]
fn dlv_14_11_a_repeated_layer_is_read_each_time_and_verified_once() {
    let layer = [block(b'5', "usr", 0, |_| {}), vec![0; 1024]].concat();
    let (image, manifest) = repeated("layer.v1.tar", &layer, &layer, 127);
    assert!(read_image(&mut Cursor::new(image), &manifest, "/x").is_ok());
    let (image, manifest) = repeated("layer.v1.tar", &layer, b"another stream", 2);
    let read = read_image(&mut Cursor::new(image), &manifest, "/x");
    assert!(matches!(read, Err(ImageError::DigestMismatch)), "{read:?}");
}
