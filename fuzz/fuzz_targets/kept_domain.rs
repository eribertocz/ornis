//! The files of an own domain (PRC-7.13), on any bytes: `orders.json` and `acme-account.json`. What is read is written
//! again as the same, and no key is shown.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis::domain::{KeptAccount, ORDERS_FILE, Orders, Trouble};
use ornis_configuration::HttpsAddress;
use ornis_durable::{Disk, FileName, SimulatedDisk};
use ornis_module::own_secret::ACME_ACCOUNT;
use std::time::{Duration, SystemTime};

fuzz_target!(|data: &[u8]| {
    let disk = SimulatedDisk::new();
    for file in [ORDERS_FILE, ACME_ACCOUNT] {
        disk.write(&FileName::new(file).expect("a name"), data)
            .expect("written");
    }
    if let Ok(mut orders) = Orders::read(&disk) {
        orders.keep(&disk).expect("kept");
        assert_eq!(Orders::read(&disk).expect("read again"), orders);
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        for (_, entry) in orders.all_mut() {
            let _may = entry.may_ask(now);
            entry.failed(now, Trouble::DnsAbsent);
            assert!(!entry.may_ask(now));
            let limit = entry.limit(now).unwrap_or(now);
            assert!(entry.may_ask(limit.max(now + Duration::from_secs(24 * 60 * 60))));
        }
    }
    let directory = HttpsAddress::parse("https://authority.example/directory").expect("an address");
    if let Ok(Some(account)) = KeptAccount::read(&disk, &directory) {
        account.keep(&disk).expect("kept");
        assert_eq!(KeptAccount::read(&disk, &directory).expect("read again"), Some(account));
    }
});
