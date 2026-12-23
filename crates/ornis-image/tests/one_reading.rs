//! What the check reads in an image is what runs (DLV-3.8, DLV-3.9), with the test cases 7e to 7m
//! of `spec/delivery/contract.md` and the images that the review of #225 found.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_findings::{Code, Finding, Rule};
use ornis_test_fixtures::{ImageDocument, ImageLayer, ImagePart};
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
fn dlv_3_8_case_7j_a_file_twice_in_the_archive_of_the_image() {
    for path in ["index.json", "./index.json", "oci-layout"] {
        assert_release_mismatch(&release(&[]).with_image_file(LINUX, path, b"{}"), path);
    }
    let twice = release(&[])
        .with_image_file(LINUX, "x", b"1")
        .with_image_file(LINUX, "x", b"1");
    assert_release_mismatch(&twice, "any file");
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
    let comment = b"13 comment=x\n";
    let attribute = b"40 SCHILY.xattr.security.capability=\x01\0\0\n";
    let same = |_: &mut [u8; 512]| {};
    let mut tar = [
        block(b'g', "/tmp/GlobalHead", 13, same),
        padded(comment),
        block(b'5', "./", 0, same),
        block(b'5', "./usr/", 0, same),
        block(b'x', "x", 40, same),
        padded(attribute),
        block(b'0', "./usr/x", 1, same),
        padded(b"x"),
    ]
    .concat();
    tar.resize(tar.len() + 10_240, 0);
    assert_accepted(&[ImageLayer::from_tar(&tar)]);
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
fn dlv_14_11_a_document_of_an_image_has_a_limit() {
    let long = format!("\"author\":\"{}\",\"config\":", "a".repeat(4 * 1024 * 1024));
    let release = release(&[]).with_image_document_text(LINUX, ImageDocument::Configuration, "\"config\":", &long);
    let findings = findings_of(&release);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].code(), Code::ArchiveLimit);
}
