import pathlib
import tempfile
import tomllib
import unittest

import build
import glibc
import licence
import platforms

SHA256 = "a" * 64


class BuildTest(unittest.TestCase):
    def test_tec_5_4_ornis_sigstore_is_built_without_paths_and_without_build_identifier(self):
        command, environment = build.sigstore_build(platforms.platform("macos-arm64"), "out", "go1.27.5")
        self.assertIn("-trimpath", command)
        self.assertIn("-ldflags=-buildid=", command)
        self.assertEqual((environment["GOOS"], environment["GOARCH"], environment["CGO_ENABLED"]), ("darwin", "arm64", "0"))
        self.assertEqual(environment["GOTOOLCHAIN"], "go1.27.5")

    def test_tec_5_4_ornis_delivery_holds_the_sha256_of_its_ornis_sigstore(self):
        _, environment = build.delivery_build(platforms.platform("linux-x86-64"), SHA256, "/work/ornis", "/home/runner/.cargo")
        self.assertEqual(environment["ORNIS_SIGSTORE_SHA256"], SHA256)

    def test_cin_2_3_ornis_delivery_is_built_locked_with_the_paths_of_the_machine_remapped(self):
        command, environment = build.delivery_build(platforms.platform("linux-x86-64"), SHA256, "/work/ornis", "/home/runner/.cargo")
        self.assertIn("--locked", command)
        self.assertEqual(command[command.index("--target") + 1], "x86_64-unknown-linux-musl")
        flags = environment["CARGO_ENCODED_RUSTFLAGS"].split(build.FLAG_SEPARATOR)
        self.assertIn("--remap-path-prefix=/work/ornis=/ornis", flags)
        self.assertIn("--remap-path-prefix=/home/runner/.cargo=/cargo", flags)

    def test_prt_2_1_ornis_practical_test_is_built_with_ornis_delivery_for_every_platform(self):
        for platform in platforms.PLATFORMS:
            command, _ = build.delivery_build(platform, SHA256, "/r", "/c")
            packages = [command[index + 1] for index, word in enumerate(command) if word == "-p"]
            self.assertEqual(packages, ["ornis-delivery", "ornis-practical-test"])

    def test_dlv_2_3_linux_is_static_macos_targets_14_and_windows_links_its_c_runtime(self):
        _, linux = build.delivery_build(platforms.platform("linux-arm64"), SHA256, "/r", "/c")
        _, macos = build.delivery_build(platforms.platform("macos-x86-64"), SHA256, "/r", "/c")
        _, windows = build.delivery_build(platforms.platform("windows-x86-64"), SHA256, "/r", "/c")
        self.assertEqual(linux["CC_aarch64_unknown_linux_musl"], "musl-gcc")
        self.assertEqual(macos["MACOSX_DEPLOYMENT_TARGET"], "14.0")
        self.assertIn("-Ctarget-feature=+crt-static", windows["CARGO_ENCODED_RUSTFLAGS"])
        self.assertEqual(platforms.platform("windows-x86-64").program_suffix, ".exe")

    def test_tec_5_4_the_go_toolchain_is_the_one_go_mod_pins(self):
        self.assertEqual(build.go_toolchain("module x\n\ngo 1.27.5\n"), "go1.27.5")
        with self.assertRaises(ValueError):
            build.go_toolchain("module x\n")

    def test_glibc_a_linux_program_needing_glibc_2_35_fails(self):
        headers = "Version References:\n  required from libc.so.6:\n    0x01 0x00 03 GLIBC_2.34\n    0x02 0x00 04 GLIBC_2.35\n"
        self.assertEqual(glibc.glibc_problems("ornis-delivery", headers), ["ornis-delivery needs GLIBC_2.35, above 2.34"])

    def test_glibc_a_linux_program_needing_at_most_glibc_2_34_passes(self):
        headers = "    0x01 0x00 03 GLIBC_2.2.5\n    0x02 0x00 04 GLIBC_2.34\n"
        self.assertEqual(glibc.glibc_problems("ornis-delivery", headers), [])

    def test_glibc_a_static_linux_program_passes(self):
        self.assertEqual(glibc.glibc_problems("ornis-delivery", "Program Header:\n    LOAD off 0x0\n"), [])

    def test_glibc_a_macos_program_for_macos_14_passes_and_for_15_fails(self):
        self.assertEqual(glibc.macos_problems("ornis-delivery", "      cmd LC_BUILD_VERSION\n    minos 14.0\n"), [])
        self.assertEqual(glibc.macos_problems("ornis-delivery", "    minos 12.0\n"), [])
        self.assertEqual(len(glibc.macos_problems("ornis-delivery", "    minos 15.0\n")), 1)
        self.assertEqual(len(glibc.macos_problems("ornis-delivery", "")), 1)

    def test_glibc_each_platform_is_read_with_its_tool(self):
        seen = []

        class Completed:
            stdout = "    0x02 0x00 04 GLIBC_2.39\n"

        def run(command, **_):
            seen.append(command[0])
            return Completed()

        self.assertEqual(len(glibc.problems(platforms.platform("linux-x86-64"), ["a"], run)), 1)
        self.assertEqual(glibc.problems(platforms.platform("windows-x86-64"), ["a.exe"], run), [])
        self.assertEqual(seen, ["objdump"])


class LicenceTest(unittest.TestCase):
    def test_dlv_3_5_the_licence_is_read_from_cargo_toml_and_license(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / "Cargo.toml").write_text('[workspace.package]\nversion = "0.1.0"\n', encoding="utf-8")
            with self.assertRaises(licence.LicenceMissing):
                licence.licence(root)
            (root / "Cargo.toml").write_text('[workspace.package]\nlicense = "Apache-2.0"\n', encoding="utf-8")
            with self.assertRaises(licence.LicenceMissing):
                licence.licence(root)
            (root / "LICENSE").write_text("Invented licence text\n", encoding="utf-8")
            self.assertEqual(licence.licence(root), licence.Licence("Apache-2.0", root / "LICENSE"))


    def test_dlv_3_5_the_release_reads_the_apache_2_0_licence_of_the_repository(self):
        found = licence.licence()
        self.assertEqual(found, licence.Licence("Apache-2.0", licence.ROOT / "LICENSE"))
        text = found.text_path.read_text(encoding="utf-8")
        self.assertTrue(text.lstrip().startswith("Apache License"))
        self.assertIn("Version 2.0, January 2004", text)
        self.assertIn("END OF TERMS AND CONDITIONS", text)

    def test_dlv_4_5_every_crate_of_the_workspace_inherits_the_licence(self):
        manifest = tomllib.loads((licence.ROOT / "Cargo.toml").read_text(encoding="utf-8"))
        for member in manifest["workspace"]["members"]:
            crate = tomllib.loads((licence.ROOT / member / "Cargo.toml").read_text(encoding="utf-8"))
            with self.subTest(crate=member):
                self.assertEqual(crate["package"].get("license"), {"workspace": True})


if __name__ == "__main__":
    unittest.main()
