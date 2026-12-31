//! Opening an installation to other devices changes one key of its file (NET-1.6).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_configuration::{Configuration, Devices, devices_written, with_devices};

fn changed(text: &str, devices: Option<Devices>) -> String {
    String::from_utf8(with_devices(text.as_bytes(), devices).expect("changed")).expect("text")
}

fn devices_of(text: &str) -> Devices {
    let configuration = Configuration::parse(text.as_bytes()).expect("valid");
    configuration.installation.devices
}

#[test]
fn net_1_6_only_the_key_of_the_devices_changes_whatever_its_form_and_it_goes_back_byte_for_byte() {
    for text in [
        "# Ours.\n[installation]\nname = 'office' # the name\n\n[backup]\ndaily_kept = 9\n",
        "installation.name = 'office'\nbackup.daily_kept = 9 # days\n",
        "language = 'es'\ninstallation = { name = 'office' } # one line\n",
        "[installation]\nname = 'office'",
    ] {
        assert!(!devices_written(text.as_bytes()).expect("read"));
        let opened = changed(text, Some(Devices::OtherDevices));
        assert_eq!(devices_of(&opened), Devices::OtherDevices, "{opened}");
        assert!(devices_written(opened.as_bytes()).expect("read"));
        assert_eq!(changed(&opened, Some(Devices::OtherDevices)), opened);
        assert_eq!(changed(&opened, None).trim_end(), text.trim_end());
    }
    for text in [
        "[installation]\nname = 'office'\ndevices   =   \"this_computer\"   # for now\nx = 1\n",
        "installation.devices = \"this_computer\" # for now\ninstallation.name = 'office'\n",
        "installation = { devices = \"this_computer\", name = 'office' }\n",
    ] {
        let text = &text.replace("x = 1\n", "");
        let opened = changed(text, Some(Devices::OtherDevices));
        assert_eq!(opened, text.replace("this_computer", "other_devices"));
        assert_eq!(&changed(&opened, Some(Devices::ThisComputer)), text);
    }
}

#[test]
fn net_1_6_a_file_without_an_installation_or_with_a_problem_is_not_changed() {
    let empty = "language = 'es'\n";
    assert_eq!(changed(empty, Some(Devices::OtherDevices)), empty);
    for wrong in ["installation.devices = 'all'\n", "nothing = 1\n", "a ="] {
        assert!(with_devices(wrong.as_bytes(), Some(Devices::OtherDevices)).is_err());
        assert!(devices_written(wrong.as_bytes()).is_err());
    }
}
