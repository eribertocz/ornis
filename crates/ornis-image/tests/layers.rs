//! The tree that the layers of an image give together (DLV-3.7), with the test cases 7b, 7c and
//! 7d of `spec/delivery/contract.md` and attacks on the order of the layers and of their entries.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_findings::{Code, Finding, ReleaseFileName, Rule};
use ornis_image::image_findings;
use ornis_release_files::Sha256;
use ornis_release_sheet::{FileRole, ImageDetails, SheetReader};
use ornis_test_fixtures::{ImageLayer, Platform, Release};
use std::io::Cursor;

const LINUX: Platform = Platform::LinuxX64;
const IMAGE: &str = "accipiter-0.9.0-linux-x86-64.oci.tar";
const PROGRAM: &str = "usr/local/bin/accipiter";
/// The content of the right program, in the first layer and in the archive.
const RIGHT: &[u8] = b"the right program\n";
/// The folders of the path of the program.
const FOLDERS: [&str; 3] = ["usr", "usr/local", "usr/local/bin"];

fn layer() -> ImageLayer {
    ImageLayer::new()
}

/// The findings of an image with the right program in its first layer and these layers above.
fn findings(layers: &[ImageLayer]) -> Vec<Finding> {
    let release = Release::service().with_image(LINUX).with_image_program(LINUX, RIGHT);
    let release = layers
        .iter()
        .fold(release, |release, layer| release.with_image_layer(LINUX, layer.clone()));
    let files = release.build().expect("a fixture release");
    let reader = SheetReader::new().expect("the embedded schema compiles");
    let sheet = reader
        .read(files.get(&files.sheet_name()).expect("the sheet"))
        .expect("a valid sheet");
    let details: &ImageDetails = sheet
        .files()
        .iter()
        .find_map(|entry| match &entry.role {
            FileRole::Image(details) => Some(details),
            FileRole::Archive | FileRole::BillOfMaterials => None,
        })
        .expect("the entry of the image");
    let mut image = Cursor::new(files.get(IMAGE).expect("the image").to_vec());
    let name = ReleaseFileName::new(IMAGE).expect("a name");
    image_findings(&name, &mut image, details, Some(Sha256::of(RIGHT))).expect("a readable image")
}

fn assert_accepted(layers: &[ImageLayer]) {
    assert_eq!(findings(layers), Vec::new(), "{layers:?}");
}

fn assert_one(layers: &[ImageLayer], code: Code, rule: Rule) {
    let expected = Finding::new(code, rule, ReleaseFileName::new(IMAGE).expect("a name"));
    assert_eq!(findings(layers), [expected], "{layers:?}");
}

fn assert_mismatch(layers: &[ImageLayer]) {
    assert_one(layers, Code::ImageMismatch, Rule::DLV_2_5);
}

/// The whiteout of a path: `usr/local` is `usr/.wh.local`.
fn whiteout(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((folder, name)) => format!("{folder}/.wh.{name}"),
        None => format!(".wh.{path}"),
    }
}

#[test]
fn dlv_3_7_case_7b_a_link_may_be_absolute_or_go_up_beyond_the_root() {
    assert_accepted(&[layer().with_link("etc/localtime", "/usr/share/zoneinfo/UTC")]);
    assert_accepted(&[layer().with_link("x", "../../../etc/x")]);
    assert_accepted(&[layer().with_hard_link("etc/y", "/etc/x")]);
    assert_accepted(&[layer().with_hard_link("etc/y", "../../etc/x")]);
}

#[test]
fn dlv_3_7_case_7c_the_path_of_an_entry_keeps_the_limits_of_an_archive() {
    for path in ["../x", "/x", "usr/../../x", "usr/..", "..\\x", "C:x"] {
        assert_one(&[layer().with_file(path, b"x")], Code::ArchiveUnsafe, Rule::DLV_3_5);
        assert_one(&[layer().with_link(path, "x")], Code::ArchiveUnsafe, Rule::DLV_3_5);
        assert_one(&[layer().with_directory(path)], Code::ArchiveUnsafe, Rule::DLV_3_5);
    }
}

#[test]
fn dlv_3_7_a_path_over_the_limit_is_still_refused() {
    let layers = [layer().with_link("etc/x", "/x"), layer().with_file("../x", b"x")];
    assert_one(&layers, Code::ArchiveUnsafe, Rule::DLV_3_5);
}

#[test]
fn dlv_3_7_case_7d_a_layer_that_hides_a_folder_of_the_program() {
    for folder in FOLDERS {
        assert_mismatch(&[layer().with_link(folder, "/opt")]);
        assert_mismatch(&[layer().with_link(folder, "opt")]);
        assert_mismatch(&[layer().with_hard_link(folder, "opt")]);
        assert_mismatch(&[layer().with_file(folder, b"x")]);
        assert_mismatch(&[layer().with_file(&whiteout(folder), b"")]);
        assert_mismatch(&[layer().with_file(&format!("{folder}/.wh..wh..opq"), b"")]);
    }
    assert_mismatch(&[layer().with_file(".wh..wh..opq", b"")]);
}

#[test]
fn dlv_3_7_the_program_itself_is_a_regular_file() {
    assert_mismatch(&[layer().with_link(PROGRAM, "/usr/local/bin/other")]);
    assert_mismatch(&[layer().with_hard_link(PROGRAM, "usr/local/bin/other")]);
    assert_mismatch(&[layer().with_directory(PROGRAM)]);
    assert_mismatch(&[layer().with_file(&whiteout(PROGRAM), b"")]);
    assert_mismatch(&[layer().with_file(PROGRAM, b"another program")]);
}

#[test]
fn dlv_3_7_a_program_below_a_link_is_not_at_its_path() {
    for folder in FOLDERS {
        let hidden = layer().with_link(folder, "/opt");
        assert_mismatch(&[hidden.clone(), layer().with_file(PROGRAM, RIGHT)]);
        assert_mismatch(&[hidden.with_file(PROGRAM, RIGHT)]);
        assert_mismatch(&[layer().with_file(PROGRAM, RIGHT).with_link(folder, "/opt")]);
        let file = layer().with_file(folder, b"x");
        assert_mismatch(&[file, layer().with_file(PROGRAM, RIGHT)]);
    }
}

#[test]
fn dlv_3_7_a_directory_in_the_place_of_a_link_starts_empty() {
    for folder in FOLDERS {
        let link = layer().with_link(folder, "/opt");
        let directory = layer().with_directory(folder);
        assert_mismatch(&[link.clone(), directory.clone()]);
        assert_mismatch(&[link.clone().with_directory(folder)]);
        let below = layer().with_file(PROGRAM, RIGHT);
        assert_mismatch(&[link.clone(), below, directory.clone()]);
        assert_mismatch(&[link.clone().with_file(PROGRAM, RIGHT).with_directory(folder)]);
        assert_accepted(&[link.clone(), directory.with_file(PROGRAM, RIGHT)]);
        assert_accepted(&[link.with_directory(folder).with_file(PROGRAM, RIGHT)]);
    }
}

#[test]
fn dlv_3_7_a_whiteout_hides_only_the_layers_below() {
    for folder in FOLDERS {
        let name = whiteout(folder);
        assert_accepted(&[layer().with_file(&name, b"").with_file(PROGRAM, RIGHT)]);
        assert_accepted(&[layer().with_file(PROGRAM, RIGHT).with_file(&name, b"")]);
        assert_accepted(&[layer().with_file(&name, b""), layer().with_file(PROGRAM, RIGHT)]);
        assert_mismatch(&[layer().with_file(&name, b"").with_directory(folder)]);
    }
}

#[test]
fn dlv_3_7_a_whiteout_of_a_link_leaves_room_for_a_folder() {
    let link = layer().with_link("usr", "/opt");
    let removed = layer().with_file(".wh.usr", b"");
    assert_accepted(&[link, removed, layer().with_file(PROGRAM, RIGHT)]);
}

#[test]
fn dlv_3_7_what_does_not_touch_the_path_hides_nothing() {
    assert_accepted(&[layer()
        .with_directory("./")
        .with_directory("usr/")
        .with_directory("usr/local")]);
    assert_accepted(&[layer().with_link("usr/lib", "/lib").with_file("usr/.wh.share", b"")]);
    assert_accepted(&[layer().with_link("usr/local/bin/accipiter-other", "accipiter")]);
    assert_accepted(&[layer().with_file("usr/local/bin/accipiter.d/.wh..wh..opq", b"")]);
    assert_accepted(&[layer().with_file("local", b"x").with_link("bin", "usr/bin")]);
    assert_accepted(&[layer()]);
}

#[test]
fn dlv_3_7_repeated_names_give_the_last_entry() {
    let wrong_then_right = layer().with_file(PROGRAM, b"wrong").with_file(PROGRAM, RIGHT);
    assert_accepted(&[wrong_then_right]);
    let right_then_wrong = layer().with_file(PROGRAM, RIGHT).with_file(PROGRAM, b"wrong");
    assert_mismatch(&[right_then_wrong]);
}

#[test]
fn dlv_3_7_a_layer_repeated_in_the_image_applies_each_time() {
    let removed = layer().with_file(".wh.usr", b"");
    let program = layer().with_file(PROGRAM, RIGHT);
    assert_accepted(&[removed.clone(), program.clone()]);
    assert_mismatch(&[removed.clone(), program, removed]);
}

#[test]
fn dlv_3_7_a_path_is_separated_only_by_a_slash() {
    let written = layer()
        .with_file(".wh.usr", b"")
        .with_file("usr\\local\\bin\\accipiter", RIGHT);
    assert_mismatch(&[written]);
    assert_accepted(&[layer().with_link("usr\\local", "/opt")]);
    assert_accepted(&[layer().with_file("./usr//local/./bin/accipiter", RIGHT)]);
}
