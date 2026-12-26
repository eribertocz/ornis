//! The files of a certificate through every cut and every failure (NET-3.6, NET-3.9, ARC-4.4).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_certificates::{Address, Expected, Files, InPlace, Invalid, KnownRoots, NotPlaced, Place, SecretFolder};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io::{Error, ErrorKind};
use support::{Authority, Requested, now};

const NAME: &str = "data.ornis.example.com";

/// A folder in memory whose changes, one for each file, stop at a chosen one: from there on nothing is written, as after
/// a cut, or only that one fails.
#[derive(Default)]
struct Folder {
    files: RefCell<BTreeMap<String, String>>,
    changes: Cell<usize>,
    cut_at: Cell<Option<usize>>,
    fail_at: Cell<Option<usize>>,
}

impl Folder {
    fn change(&self, change: impl FnOnce(&mut BTreeMap<String, String>)) -> Result<(), Error> {
        let at = self.changes.replace(self.changes.get() + 1);
        if self.cut_at.get().is_some_and(|cut| at >= cut) || self.fail_at.get() == Some(at) {
            return Err(Error::from(ErrorKind::Other));
        }
        change(&mut self.files.borrow_mut());
        Ok(())
    }

    fn work_again(&self) {
        (self.cut_at.set(None), self.fail_at.set(None)).0
    }
}

impl SecretFolder for Folder {
    type Error = Error;

    fn read(&self, name: &str) -> Result<Option<String>, Error> {
        Ok(self.files.borrow().get(name).cloned())
    }

    fn write(&self, files: &[(&str, &str)]) -> Result<(), Error> {
        files.iter().try_for_each(|(name, text)| {
            self.change(|files| {
                files.insert((*name).to_owned(), (*text).to_owned());
            })
        })
    }

    fn remove(&self, name: &str) -> Result<(), Error> {
        self.change(|files| {
            files.remove(name);
        })
    }
}

fn place(folder: &Folder) -> Place<'_, Folder> {
    let name = |name: &str| name.to_owned();
    let files = Files {
        certificate: name("certificate"),
        key: name("key"),
        authorities: Some(name("authorities")),
    };
    Place::new(folder, files)
}

fn address() -> Address {
    Address::parse("ornis.example.com").expect("an address")
}

fn there(folder: &Folder) -> Option<InPlace> {
    place(folder).in_place(&address(), NAME).expect("a folder that works")
}

fn names(folder: &Folder) -> Vec<String> {
    folder.files.borrow().keys().cloned().collect()
}

struct World {
    root: Authority,
    folder: Folder,
    /// The certificate that is in use.
    before: String,
}

/// A service with a certificate for every name, and another company certificate to load.
fn world() -> (World, (String, String)) {
    let root = Authority::root("Example root");
    let both = ["ornis.example.com", "*.ornis.example.com"];
    let (first, second) = (root.leaf(&both), root.leaf(&both));
    let folder = Folder::default();
    let world = World {
        root,
        folder,
        before: first.0.clone(),
    };
    world.put(&first).expect("it serves");
    (world, second)
}

impl World {
    fn roots(&self) -> KnownRoots {
        KnownRoots::new([self.root.der.clone()])
    }

    fn put(&self, (chain, key): &(String, String)) -> Result<(), NotPlaced<Error>> {
        let address = address();
        let every = Expected::EveryService(&address);
        let put = place(&self.folder).put((chain, key), every, &self.roots(), now());
        put.map(drop)
    }
}

#[test]
fn net_3_6_and_arc_4_4_a_cut_or_a_failure_at_every_file_leaves_a_pair_that_works() {
    for is_cut in [true, false] {
        for call in 0.. {
            assert!(call < 30, "it never ends");
            let (world, second) = world();
            let folder = &world.folder;
            let at = Some(folder.changes.get() + call);
            if is_cut { &folder.cut_at } else { &folder.fail_at }.set(at);
            let done = world.put(&second);
            folder.work_again();
            let found = there(folder).expect("a pair that works").chain;
            assert!(found == world.before || found == second.0, "{call}");
            assert_eq!(names(folder), ["authorities", "certificate", "key"], "{call}");
            if done.is_ok() {
                assert_eq!(found, second.0);
                break;
            }
            world.put(&second).expect("the same again");
            assert_eq!(there(folder).expect("a pair").chain, second.0);
        }
    }
}

#[test]
fn net_3_6_what_does_not_serve_changes_nothing_and_the_same_again_writes_nothing() {
    let (world, second) = world();
    let (files, changes) = (world.folder.files.borrow().clone(), world.folder.changes.get());
    let refused = world.put(&(second.0, "no key".to_owned()));
    assert!(matches!(refused, Err(NotPlaced::Invalid(Invalid::Unreadable))));
    let same = (files["certificate"].clone(), files["key"].clone());
    world.put(&same).expect("it serves");
    assert_eq!(
        (world.folder.files.borrow().clone(), world.folder.changes.get()),
        (files, changes)
    );
    // A certificate that is of another key, or for another name, is not there.
    let other = world.root.leaf(&[NAME]);
    world.folder.write(&[("key", &other.1)]).expect("written");
    assert_eq!(there(&world.folder), None);
}

/// Sign the request `pem` for `names`, as an authority would.
fn sign(root: &Authority, request: &str, names: &[&str]) -> String {
    root.sign(names, &Requested::of(request))
}

#[test]
fn net_3_9_case_6h_the_key_of_a_request_is_one_until_its_certificate_is_there() {
    let world = World {
        root: Authority::root("Example root"),
        folder: Folder::default(),
        before: String::new(),
    };
    let (folder, roots) = (&world.folder, world.roots());
    let request = |folder: &Folder| place(folder).request(NAME).expect("a request");
    let issued = |chain: &str| place(folder).issued(chain, NAME, &roots, now());
    let first = request(folder);
    assert!(!first.contains("PRIVATE"));
    // Of a stranger: another key, another name, and before there is any request.
    let stranger = world.root.leaf(&[NAME]).0;
    assert!(matches!(issued(&stranger), Err(NotPlaced::Invalid(Invalid::OtherKey))));
    let wrong = sign(&world.root, &first, &["id.ornis.example.com"]);
    assert!(matches!(
        issued(&wrong),
        Err(NotPlaced::Invalid(Invalid::NameMissing(_)))
    ));
    let unknown = sign(&Authority::root("Another"), &first, &[NAME]);
    assert!(matches!(issued(&unknown), Err(NotPlaced::Invalid(Invalid::Chain))));
    assert_eq!(there(folder), None);
    // Asked again, the request is of the same key.
    assert_eq!(Requested::of(&request(folder)), Requested::of(&first));
    issued(&sign(&world.root, &first, &[NAME])).expect("of the first request");
    assert_eq!(names(folder), ["authorities", "certificate", "key"]);
    // After a cut the same certificate is given once more, and changes nothing.
    let files = folder.files.borrow().clone();
    issued(&files["certificate"]).expect("the same");
    assert_eq!(*folder.files.borrow(), files);
    // The next one has another key.
    let old = there(folder).expect("a pair").expose_key().to_owned();
    issued(&sign(&world.root, &request(folder), &[NAME])).expect("of the second request");
    assert_ne!(there(folder).expect("a pair").expose_key(), old);
}

#[test]
fn net_3_9_and_arc_4_4_a_cut_at_every_file_of_a_renewal_ends_with_the_same_order() {
    for call in 0.. {
        assert!(call < 30, "it never ends");
        let (world, _) = world();
        let (folder, roots) = (&world.folder, world.roots());
        folder.cut_at.set(Some(folder.changes.get() + call));
        let renew = || {
            let request = place(folder).request(NAME).map_err(NotPlaced::Folder)?;
            place(folder).issued(&sign(&world.root, &request, &[NAME]), NAME, &roots, now())
        };
        let done = renew();
        folder.work_again();
        assert!(there(folder).is_some(), "{call}: a pair that works");
        if done.is_ok() {
            break;
        }
        let after = renew().expect("the same order goes on");
        assert_eq!(there(folder).expect("a pair").chain, after.chain, "{call}");
        assert_eq!(names(folder), ["authorities", "certificate", "key"], "{call}");
    }
}

#[test]
fn net_3_6_and_arc_4_4_a_loaded_certificate_is_undone_from_any_point_and_only_that_one() {
    let mark = |pair: &(String, String)| ornis_certificates::fingerprint(&pair.0).expect("a certificate");
    for (call, has_one) in (0..12).flat_map(|call| [(call, true), (call, false)]) {
        let (world, second) = world();
        let (folder, roots, address) = (&world.folder, world.roots(), address());
        if !has_one {
            folder.files.borrow_mut().clear();
        }
        let every = Expected::EveryService(&address);
        let before = there(folder).map(|there| there.chain);
        folder.cut_at.set(Some(folder.changes.get() + call));
        let load = || place(folder).load(("task", &second.0, &second.1), every, &roots, now());
        let _may_be_cut = load();
        folder.work_again();
        // Another task undoes nothing of this one.
        let of_this = there(folder).map(|there| there.chain);
        place(folder).unload("another", &mark(&second)).expect("nothing");
        assert_eq!(there(folder).map(|there| there.chain), of_this);
        // One that never took the place, and one that is not the one of the task, change nothing.
        let now_there = there(folder).map(|there| there.chain);
        place(folder).unload("task", "00").expect("nothing");
        assert_eq!(there(folder).map(|there| there.chain), now_there);
        for _ in 0..2 {
            place(folder).unload("task", &mark(&second)).expect("undone");
            assert_eq!(there(folder).map(|there| there.chain), before, "{call}");
        }
        place(folder)
            .load(("another", &second.0, &second.1), every, &roots, now())
            .expect("loaded again");
        assert_eq!(there(folder).map(|there| there.chain).as_ref(), Some(&second.0));
    }
}

#[test]
fn exp_3_3_the_same_certificate_loaded_twice_is_undone_to_itself() {
    let mark = |pair: &(String, String)| ornis_certificates::fingerprint(&pair.0).expect("a certificate");
    let (world, second) = world();
    let (folder, roots, address) = (&world.folder, world.roots(), address());
    let load = |task: &str| {
        let every = Expected::EveryService(&address);
        place(folder).load((task, &second.0, &second.1), every, &roots, now())
    };
    let chain = || there(folder).expect("a pair").chain;
    load("first").expect("loaded");
    load("second").expect("loaded again");
    place(folder).unload("second", &mark(&second)).expect("undone");
    assert_eq!(chain(), second.0, "it was there before the second task");
    // The first one ended: it undoes nothing any longer.
    place(folder).unload("first", &mark(&second)).expect("nothing");
    assert_eq!(chain(), second.0);
}

#[test]
fn net_3_6_and_arc_4_4_after_a_cut_the_authorities_are_those_of_the_certificate_that_is_there() {
    let both = ["ornis.example.com", "*.ornis.example.com"];
    for call in 0.. {
        assert!(call < 30, "it never ends");
        let (first, second) = (Authority::root("First root"), Authority::root("Second root"));
        let roots = KnownRoots::new([first.der.clone(), second.der.clone()]);
        let (folder, address) = (Folder::default(), address());
        let put = |root: &Authority| {
            let (chain, key) = root.leaf(&both);
            let every = Expected::EveryService(&address);
            place(&folder)
                .put((&chain, &key), every, &roots, now())
                .map(|put| put.chain)
        };
        let old = put(&first).expect("it serves");
        folder.cut_at.set(Some(folder.changes.get() + call));
        let done = put(&second);
        folder.work_again();
        // The next start of the updater does only this: nobody puts the certificate again.
        place(&folder).settle().expect("settled");
        let of = if there(&folder).expect("a pair").chain == old {
            &first
        } else {
            &second
        };
        assert_eq!(folder.files.borrow()["authorities"], of.pem, "{call}");
        assert_eq!(names(&folder), ["authorities", "certificate", "key"], "{call}");
        if done.is_ok() {
            break;
        }
    }
}

#[test]
fn net_3_6_and_arc_4_4_the_first_certificate_of_a_service_never_comes_without_its_authorities() {
    let both = ["ornis.example.com", "*.ornis.example.com"];
    for call in 0.. {
        assert!(call < 30, "it never ends");
        let root = Authority::root("The root");
        let (folder, address) = (Folder::default(), address());
        folder.cut_at.set(Some(call));
        let (chain, key) = root.leaf(&both);
        let every = Expected::EveryService(&address);
        let done = place(&folder).put((&chain, &key), every, &KnownRoots::new([root.der.clone()]), now());
        folder.work_again();
        place(&folder).settle().expect("settled");
        let left = names(&folder);
        assert!(
            left.is_empty() || left == ["authorities", "certificate", "key"],
            "{call}: {left:?}"
        );
        if done.is_ok() {
            break;
        }
    }
}

#[test]
fn exp_3_3_a_certificate_that_comes_back_has_its_own_authorities_also_after_a_cut() {
    let both = ["ornis.example.com", "*.ornis.example.com"];
    for call in 0.. {
        assert!(call < 30, "it never ends");
        let (first, second) = (Authority::root("First root"), Authority::root("Second root"));
        let roots = KnownRoots::new([first.der.clone(), second.der.clone()]);
        let (folder, address) = (Folder::default(), address());
        let load = |task: &str, root: &Authority| {
            let (chain, key) = root.leaf(&both);
            let every = Expected::EveryService(&address);
            let loaded = place(&folder).load((task, &chain, &key), every, &roots, now());
            loaded.expect("it serves").chain
        };
        let old = load("one", &first);
        let new = ornis_certificates::fingerprint(&load("two", &second)).expect("a certificate");
        folder.cut_at.set(Some(folder.changes.get() + call));
        let done = place(&folder).unload("two", &new);
        folder.work_again();
        let of = if there(&folder).expect("a pair").chain == old {
            &first
        } else {
            &second
        };
        assert_eq!(folder.files.borrow()["authorities"], of.pem, "{call}");
        if done.is_ok() {
            break;
        }
    }
}
