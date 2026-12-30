//! What every test of a rotation asks of an installation: a rotation, and whether every key is new or as before.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "people.rs"]
mod people;
#[path = "rotating.rs"]
pub mod rotating;

use ornis::identity::Authorized;
use ornis::rotation::{Allowed, NewRecoveryKey, NotRotated, Order, Rotated};
use ornis_access::{ConfirmedAction, FreshSignIn};
use ornis_clock::Clock;
use ornis_identity::Secret;
use ornis_task::TaskError;
use rotating::{Running, World};

/// Who asks for a rotation, after a fresh sign-in.
pub fn authorized(action: ConfirmedAction) -> Authorized {
    let (world, running) = people::World::with(&["ana"], &[]);
    let now = world.clock.now();
    let sign_in = FreshSignIn {
        issuer: people::ISSUER.to_owned(),
        subject: "ana".to_owned(),
        instant: Some(now),
        methods: Some(vec!["phr".to_owned()]),
    };
    let confirmed = running
        .people
        .confirm((action, None), &people::subject("ana"), &sign_in, now);
    let confirmed = confirmed.expect("confirmed");
    let authorized = running.people.authorize(&confirmed, action).expect("authorized");
    assert!(
        running.people.authorize(&confirmed, action).is_err(),
        "it is good for one use (ACS-3.5)"
    );
    authorized
}

/// The order of a person that has the recovery key.
pub fn order(world: &World, with_root: bool) -> Order {
    Order {
        recovery: Some(world.typed()),
        with_root,
        permission: None,
    }
}

impl Running {
    pub fn rotate(&self, order: Order) -> Result<Rotated, NotRotated> {
        let authorized = authorized(ConfirmedAction::RotateKeys);
        self.rotations
            .rotate((&self.engine, &self.rotations), authorized, order)
    }

    /// Ask for a new recovery key.
    pub fn new_key(&self, allowed: Allowed) -> Result<NewRecoveryKey, ornis::rotation::NotAllowed> {
        self.rotations
            .new_recovery_key(authorized(ConfirmedAction::RotateKeys), allowed)
    }

    /// Type the group of `new` that was asked.
    pub fn confirm(&self, new: &NewRecoveryKey) -> Result<Rotated, NotRotated> {
        let group = new.groups.groups().nth(new.asked - 1).expect("a group").to_lowercase();
        self.rotations
            .confirm_recovery_key((&self.engine, &self.rotations), new, &group)
    }
}

/// Bring `ornis` to a rest after a fault: whoever only lost an answer goes on as every minute, and after a cut the computer
/// starts again.
pub fn settle(world: &World, running: Running, is_cut: bool, context: &str) -> Running {
    world.faults.start_again();
    if !is_cut {
        let gone_on = running.engine.go_on_waiting(&running.rotations);
        assert!(gone_on.is_ok(), "{context}: {gone_on:?}");
        if !running.engine.has_a_task() {
            running.rotations.backups.start_paused();
            return running;
        }
    }
    // What only a start settles.
    drop(running);
    world.computer.state.start_again();
    if is_cut {
        world.computer.restart_the_computer();
    }
    let running = world.start();
    let settled = running.engine.recover(&running.rotations);
    assert!(settled.is_ok(), "{context}: {settled:?}");
    running.rotations.forget_new_recovery_key();
    running.rotations.backups.start_paused();
    running
}

/// Whether every key is new. Any mix fails the test, and so does a service that does not know its keys.
pub fn is_new(world: &World, context: &str) -> bool {
    let held = world.held();
    assert!(!held.keeps_earlier(), "{context}: {held:?}");
    let is_new = held.authority.intermediate > 0;
    let authority = (held.authority.root, held.authority.intermediate);
    assert_eq!(held.trusted, held.authority.root, "{context}");
    assert!(
        held.leaves.values().all(|leaf| *leaf == authority),
        "{context}: {held:?}"
    );
    assert!(held.authority.sealed_to.is_some(), "{context}");
    for (client, owner) in [("nucifraga", "nucifraga"), ("ornis-administration", "ornis")] {
        let secret = Secret::new(held.secrets[owner].clone());
        assert_eq!(world.provider.secrets(client), [secret.expose()], "{context}: {client}");
        assert_eq!(
            secret.expose() != "an-invented-first-secret",
            is_new,
            "{context}: {client}"
        );
    }
    assert_eq!(world.host.signing_key() > 0, is_new, "{context}");
    assert_eq!(world.sessions() == 0, is_new, "{context}");
    assert_eq!(world.helper_keys().has_waiting(), is_new, "{context}");
    is_open(world, context);
    is_new
}

/// Everybody reaches the provider, and the modules run.
pub fn is_open(world: &World, context: &str) {
    assert_eq!(world.host.setting("HOST").as_deref(), Some("0.0.0.0"), "{context}");
    assert_eq!(
        (world.host.key(), world.host.setting("STATIC_API_KEY_FILE")),
        (None, None),
        "{context}"
    );
    assert!(world.host.is_ready(), "{context}");
    assert_eq!(world.computer.stopped(), Vec::<String>::new(), "{context}");
    for name in ["hold.json", "task.json"] {
        assert!(
            rotating::backups::read(&world.computer.state, name).is_none(),
            "{context}: {name}"
        );
    }
}

/// Whether `error` is of a task that is over, with everything as before.
pub fn is_undone(error: &NotRotated) -> bool {
    matches!(error, NotRotated::Refused(_) | NotRotated::Task(TaskError::Undone(_)))
}
