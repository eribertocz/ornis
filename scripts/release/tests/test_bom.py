import json
import pathlib
import unittest
from unittest import mock

import assemble
import bom
import platforms

CARGO_BILL = {
    "components": [
        {"type": "library", "name": "ornis-findings", "version": "0.1.0", "purl": "pkg:cargo/ornis-findings@0.1.0?download_url=file://../ornis-findings"},
        {"type": "library", "name": "serde", "version": "1.0.228", "purl": "pkg:cargo/serde@1.0.228", "licenses": [{"expression": "MIT OR Apache-2.0"}]},
    ]
}
BUILD_INFORMATION = (
    "/build/ornis-sigstore: go1.27.5\n"
    "\tpath\tgithub.com/eribertocz/ornis/tools/ornis-sigstore\n"
    "\tmod\tgithub.com/eribertocz/ornis/tools/ornis-sigstore\t(devel)\t\n"
    "\tdep\tgithub.com/sigstore/sigstore-go\tv1.4.2\th1:abc=\n"
    "\tdep\tgo.opentelemetry.io/otel\tv1.48.0\th1:def=\n"
    "\tdep\tgithub.com/in-toto/attestation\tv1.2.0\th1:ghi=\n"
    "\tbuild\t-trimpath=true\n"
)
REPORT = (
    "github.com/eribertocz/ornis/tools/ornis-sigstore,Unknown,Unknown\n"
    "github.com/sigstore/sigstore-go,https://example.invalid/LICENSE,Apache-2.0\n"
    "go.opentelemetry.io/otel,https://example.invalid/LICENSE,Apache-2.0\n"
    "go.opentelemetry.io/otel,https://example.invalid/LICENSE,BSD-3-Clause\n"
    "github.com/in-toto/attestation/go/v1,Unknown,Unknown\n"
)


def invented_bill():
    return bom.bill("0.1.0", "1.100.1", CARGO_BILL, BUILD_INFORMATION, REPORT, "Apache-2.0")


class BillOfMaterialsTest(unittest.TestCase):
    def test_dlv_4_5_the_bill_is_cyclonedx_1_5_and_describes_both_programs(self):
        document = invented_bill()
        self.assertEqual((document["bomFormat"], document["specVersion"]), ("CycloneDX", "1.5"))
        names = [component["name"] for component in document["components"]]
        self.assertEqual(names[:2], ["ornis-delivery", "ornis-sigstore"])
        self.assertEqual(document["metadata"]["component"], {"type": "application", "name": "ornis", "version": "0.1.0"})

    def test_dlv_14_16_the_bill_of_0_2_y_describes_ornis_practical_test_too(self):
        document = bom.bill("0.2.0", "1.100.1", CARGO_BILL, BUILD_INFORMATION, REPORT, "Apache-2.0")
        names = [component["name"] for component in document["components"]]
        self.assertEqual(names[:3], ["ornis-delivery", "ornis-sigstore", "ornis-practical-test"])
        self.assertEqual(document["components"][2]["type"], "application")

    def test_dlv_4_5_the_crates_of_several_programs_are_listed_once(self):
        other = {"components": [CARGO_BILL["components"][1], {"type": "library", "name": "hyper", "version": "1.13.1", "purl": "pkg:cargo/hyper@1.13.1", "licenses": [{"expression": "MIT"}]}]}
        merged = bom.merge_bills([CARGO_BILL, other])
        self.assertEqual([crate["name"] for crate in merged["components"]], ["ornis-findings", "serde", "hyper"])

    def test_dlv_4_5_every_component_has_a_name_a_version_and_an_spdx_licence(self):
        for component in invented_bill()["components"]:
            self.assertTrue(component["name"] and component["version"])
            self.assertTrue(all("expression" in choice or "id" in choice.get("license", {}) for choice in component["licenses"]))

    def test_dlv_4_5_the_crates_of_the_workspace_carry_the_licence_of_the_repository(self):
        crates = {component["name"]: component for component in invented_bill()["components"]}
        self.assertEqual(crates["ornis-findings"]["licenses"], [{"expression": "Apache-2.0"}])
        self.assertNotIn("purl", crates["ornis-findings"])
        self.assertEqual(crates["serde"]["purl"], "pkg:cargo/serde@1.0.228")

    def test_dlv_4_5_go_modules_carry_every_licence_of_their_packages(self):
        modules = {component["name"]: component for component in invented_bill()["components"]}
        self.assertEqual(modules["go.opentelemetry.io/otel"]["licenses"], [{"expression": "Apache-2.0 AND BSD-3-Clause"}])
        self.assertEqual(modules["github.com/in-toto/attestation"]["licenses"], [{"expression": "Apache-2.0"}])
        self.assertEqual(modules["github.com/sigstore/sigstore-go"]["purl"], "pkg:golang/github.com/sigstore/sigstore-go@v1.4.2")
        self.assertEqual(modules["stdlib"]["version"], "1.27.5")
        self.assertEqual(modules["std"]["version"], "1.100.1")

    def test_dlv_4_5_a_component_without_a_licence_stops_the_release(self):
        with self.assertRaises(bom.LicenceUnknown):
            bom.bill("0.1.0", "1.100.1", {"components": [{"name": "acme", "version": "1.0.0", "purl": "pkg:cargo/acme@1.0.0"}]}, BUILD_INFORMATION, REPORT, "Apache-2.0")
        with self.assertRaises(bom.LicenceUnknown):
            bom.bill("0.1.0", "1.100.1", CARGO_BILL, BUILD_INFORMATION, "", "Apache-2.0")

    def test_dlv_4_5_a_replaced_go_module_is_described_by_its_replacement(self):
        information = BUILD_INFORMATION.replace("\tdep\tgo.opentelemetry.io/otel\tv1.48.0\th1:def=\n", "\tdep\tgo.opentelemetry.io/otel\tv1.48.0\n\t=>\tgo.opentelemetry.io/otel\tv1.49.0\th1:xyz=\n")
        self.assertIn(("go.opentelemetry.io/otel", "v1.49.0"), bom.go_modules(information)[1])

    def test_cin_2_3_the_bill_holds_no_time_and_no_serial_number(self):
        text = bom.bill_text(invented_bill())
        self.assertEqual(text, bom.bill_text(invented_bill()))
        self.assertNotIn("serialNumber", text)
        self.assertNotIn("timestamp", json.loads(text)["metadata"])
        self.assertTrue(text.endswith("}\n"))


class GoInputsTest(unittest.TestCase):
    def go_inputs(self, platform):
        seen = []

        def output_of(command, cwd=assemble.ROOT, environment=None):
            seen.append((command, cwd, environment or {}))
            return "/toolchain/go\n\n" if command[:2] == ["go", "env"] else ""

        with mock.patch.object(assemble, "output_of", output_of):
            assemble.go_inputs(platforms.platform(platform), pathlib.Path(f"builds/{platform}/ornis-sigstore"))
        return seen

    def test_dlv_4_5_the_go_build_information_is_read_from_the_program_given_relative_to_the_repository(self):
        version_command, directory, _ = self.go_inputs("linux-x86-64")[0]
        self.assertEqual(version_command[:3], ["go", "version", "-m"])
        self.assertEqual(pathlib.Path(version_command[3]), assemble.ROOT / "builds" / "linux-x86-64" / "ornis-sigstore")
        self.assertNotEqual(directory, assemble.ROOT)

    def test_dlv_4_5_go_licenses_is_built_for_the_machine_and_reads_the_packages_of_the_platform(self):
        seen = self.go_inputs("macos-arm64")
        install = next(entry for entry in seen if entry[0][:2] == ["go", "install"])
        self.assertEqual(install[0][2], assemble.GO_LICENSES)
        self.assertNotIn("GOOS", install[2])
        self.assertNotIn("GOARCH", install[2])
        report = next(entry for entry in seen if entry[0][1:] == ["report", "."])
        self.assertEqual(pathlib.Path(report[0][0]).parent, pathlib.Path(install[2]["GOBIN"]))
        self.assertEqual((report[2]["GOOS"], report[2]["GOARCH"], report[2]["GOROOT"]), ("darwin", "arm64", "/toolchain/go"))

if __name__ == "__main__":
    unittest.main()
