//! An installation whose backups have everything of it, and a backup helper that puts them back with the rules of the real one
//! (PRC-5.6), which its own tests prove.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use super::rotating::backups::{self, keys::Keys, read};
use super::rotating::{Held, Programs, host::SimulatedHost, host::faults::Faults};
use ornis_backup::{
    About, BackupError, BackupInstant, BackupWriter, FileKey, Method, Opener, Place, Recipient, RecoveryKey, Signer,
    Signers, read_backup,
};
use ornis_clock::{Clock, ManualClock};
use ornis_durable::{Disk, FileName, SimulatedDisk};
use ornis_findings::Version;
use ornis_identity::{ProviderCopy, SimulatedProvider};
use ornis_local_call::{CallError, Caller, Pieces};
use ornis_release_files::{Platform, Sha256};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The files of the state that are of the task or of the record.
const APART: [&str; 7] = [
    "hold.json",
    "lock",
    "record-head.json",
    "record.jsonl",
    "reserve",
    "run.lock",
    "task.json",
];
const EVIDENCE: [&str; 2] = ["backups.json", "stamps.jsonl"];

pub fn locked<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

type Files = BTreeMap<String, Vec<u8>>;

/// What the folder of the provider has: its people and clients, and how many keys signed before this one.
#[derive(Clone)]
pub struct ProviderFolder {
    copy: ProviderCopy,
    signing_key: u32,
}

/// What was before a restore.
struct Before {
    state: Files,
    configuration: Files,
    own_secrets: Files,
    held: Held,
}

/// What the helper keeps of the restore that goes on.
struct Restore {
    task: String,
    key: FileKey,
    manifest: Sha256,
    before: Option<Before>,
    modules_aside: BTreeMap<String, String>,
    provider_aside: Option<ProviderFolder>,
}

/// The folders of the modules, and what is on the way to them.
#[derive(Default)]
pub struct Things {
    /// The state of each module.
    pub modules: BTreeMap<String, String>,
    /// The exchange folder of each.
    exchange: BTreeMap<String, String>,
    /// Every export of the provider, which a backup names by its number.
    exports: Vec<ProviderFolder>,
    new_provider: Option<usize>,
    restore: Option<Restore>,
    checked: Option<(String, Arc<ornis_backup::Checked>)>,
    signers: Vec<Signer>,
}

/// The folders of the installation. Its copies are the same.
#[derive(Clone)]
pub struct Folders {
    pub things: Arc<Mutex<Things>>,
    pub state: SimulatedDisk,
    pub configuration: SimulatedDisk,
    pub own_exchange: SimulatedDisk,
    pub programs: Programs,
    pub provider: SimulatedProvider,
    pub host: SimulatedHost,
    /// The file that says that the provider is on.
    pub settings: PathBuf,
    /// Whether an installation is complete, whose evidence and keys stay.
    pub is_over: Arc<Mutex<bool>>,
}

fn files_of(disk: &SimulatedDisk) -> Files {
    let files = disk.files().expect("read").into_iter();
    files
        .map(|(name, _)| (name.as_str().to_owned(), read(disk, name.as_str()).expect("a file")))
        .collect()
}

/// Leave exactly `files` in `disk`, and those that `stay`; an error, as the helper answers it, when the disk refuses.
fn replace_files(disk: &SimulatedDisk, files: &Files, stay: &dyn Fn(&str) -> bool) -> Result<(), Value> {
    let refused = |_| json!({ "outcome": "failed", "reason": "system" });
    for (name, _) in disk.files().expect("read") {
        if !stay(name.as_str()) && !files.contains_key(name.as_str()) {
            disk.remove(&name).map_err(refused)?;
        }
    }
    for (name, bytes) in files.iter().filter(|(name, _)| !stay(name)) {
        let name = FileName::new(name).expect("a name");
        disk.write(&name, bytes).map_err(refused)?;
    }
    Ok(())
}

/// Delete every file of `disk`.
pub fn empty_disk(disk: &SimulatedDisk) {
    replace_files(disk, &Files::new(), &|_| false).expect("empty");
}

pub fn all(pieces: &mut dyn Pieces) -> Result<Vec<u8>, Value> {
    let mut bytes = Vec::new();
    loop {
        let piece = pieces.give().map_err(|_| json!({ "reason": "system" }))?;
        if piece.is_empty() {
            return Ok(bytes);
        }
        bytes.extend(piece);
    }
}

fn refusal(error: &BackupError) -> Value {
    match error {
        BackupError::Key => json!({ "outcome": "refused", "reason": "key", "code": "ORN_BKP_KEY_WRONG" }),
        BackupError::Signature => {
            json!({ "outcome": "refused", "reason": "signature", "code": "ORN_BKP_SIGNATURE_INVALID" })
        }
        _ => json!({ "outcome": "failed", "reason": "format", "code": "ORN_BKP_INCOMPLETE" }),
    }
}

/// Every file of a backup, by its part and its path.
#[derive(Default)]
struct Read_(BTreeMap<(String, String), Vec<u8>>);

impl Place for Read_ {
    fn empty_folder(&mut self, _: &str, _: &str) -> Result<(), BackupError> {
        Ok(())
    }

    fn file(&mut self, part: &str, path: &str, content: &mut dyn Read) -> Result<(), BackupError> {
        let mut bytes = Vec::new();
        content.read_to_end(&mut bytes)?;
        self.0.insert((part.to_owned(), path.to_owned()), bytes);
        Ok(())
    }

    fn checked(&mut self) -> Result<(), BackupError> {
        Ok(())
    }
}

impl Read_ {
    fn of(&self, part: &str, prefix: &str) -> Files {
        let files = self.0.iter().filter(|((known, _), _)| known == part);
        files
            .filter_map(|((_, path), bytes)| Some((path.strip_prefix(prefix)?.to_owned(), bytes.clone())))
            .collect()
    }
}

impl Folders {
    pub fn things(&self) -> MutexGuard<'_, Things> {
        locked(&self.things)
    }

    pub fn is_over(&self) -> bool {
        *locked(&self.is_over)
    }

    fn provider_folder(&self) -> ProviderFolder {
        ProviderFolder {
            copy: self.provider.exported(),
            signing_key: self.host.signing_key(),
        }
    }

    fn put_provider(&self, folder: &ProviderFolder) {
        self.provider.import(&folder.copy);
        self.host.set_signing_key(folder.signing_key);
    }

    /// What a command that ended well did with the folders.
    pub fn after_command(&self, name: &str) {
        let Some(name) = name.strip_prefix("ornis-") else {
            return;
        };
        let mut things = self.things();
        if name == "provider-export" {
            things.exports.push(self.provider_folder());
            let number = things.exports.len() - 1;
            things.exchange.insert("provider".to_owned(), number.to_string());
        } else if name == "provider-import" {
            let number = things.exchange.get("provider").expect("an export").parse();
            things.new_provider = Some(number.expect("a number"));
        } else if let Some(module) = name.strip_suffix("-backup").filter(|name| !name.contains('-')) {
            let state = things.modules[module].clone();
            things.exchange.insert(module.to_owned(), state);
        } else if let Some(module) = name.strip_suffix("-restore") {
            assert_eq!(things.modules[module], "", "its places are empty (DLV-10.6)");
            let state = things.exchange[module].clone();
            things.modules.insert(module.to_owned(), state);
        }
    }

    /// Nothing was ever installed in the places of the modules, and the provider is off.
    pub fn clear(&self) {
        let mut things = self.things();
        things.modules.values_mut().for_each(String::clear);
        empty_disk(&self.programs.own_secrets);
        std::fs::remove_file(&self.settings).expect("removed");
    }

    /// The computer starts again: the memory of the helper and every exchange folder are empty.
    pub fn start_again(&self) {
        let mut things = self.things();
        things.checked = None;
        things.exchange.clear();
        replace_files(&self.own_exchange, &Files::new(), &|_| false).expect("empty");
    }

    /// Whether nothing of a restore is left.
    pub fn is_settled(&self) -> bool {
        self.things().restore.is_none()
    }

    /// The file of the disk of the helper that a restore leaves, as text.
    pub fn kept_key(&self) -> Option<String> {
        self.things()
            .restore
            .as_ref()
            .map(|restore| restore.key.expose().to_string())
    }

    fn backup(&self, (helper, clock): (&backups::Helper, &ManualClock), without: &Value) -> Vec<u8> {
        let has = |part: &str| {
            without
                .as_array()
                .is_none_or(|parts| !parts.iter().any(|known| *known == *part))
        };
        let version = || Version::parse("0.3.0").expect("a version");
        let about = About {
            installation: "tejidos".into(),
            instant: BackupInstant::of(clock.now()),
            row: version(),
            platform: Platform::LinuxX64,
        };
        let keys = locked(&helper.keys);
        let ((installation, signing), _) = keys.next();
        let recovery = Recipient::parse(&keys.recipient).expect("a recipient");
        let recipients = [&installation.recipient(), &recovery];
        let mut things = self.things();
        things.signers.push(signing.signer());
        let mut writer = BackupWriter::begin(Vec::new(), recipients, about).expect("begun");
        let mut part = |name: &str, method, files: Files| {
            if !has(name) {
                return;
            }
            writer.part(name, version(), method).expect("a part");
            for (path, bytes) in files {
                writer.file(&path, bytes.len() as u64, &mut &bytes[..]).expect("a file");
            }
        };
        let below = |prefix: &str, files: Files| -> Files {
            let files = files.into_iter();
            files.map(|(name, bytes)| (format!("{prefix}/{name}"), bytes)).collect()
        };
        let mut state = files_of(&self.state);
        state.retain(|name, _| !APART.contains(&name.as_str()));
        let mut own = below("configuration", files_of(&self.configuration));
        own.extend(below("state", state));
        part("ornis", Method::None, own);
        part("record", Method::None, files_of(&self.own_exchange));
        part("authority", Method::None, Files::new());
        let mut secrets = below("ornis", files_of(&self.programs.own_secrets));
        let client = locked(&self.programs.held).secrets["nucifraga"].clone();
        secrets.insert("nucifraga/client".into(), client.into_bytes());
        part("secrets", Method::None, secrets);
        let exported = things.exchange.get("provider").cloned();
        let exported = exported.map(|number| ("export".to_owned(), number.into_bytes()));
        part("provider", Method::Commands, exported.into_iter().collect());
        for (module, method) in &helper.modules {
            let state = things.exchange.get(module).cloned().unwrap_or_default();
            assert!(!state.is_empty() || !has(module), "a copy of {module}");
            part(module, *method, [("state".to_owned(), state.into_bytes())].into());
        }
        writer.finish(signing).expect("finished").1
    }

    fn check(&self, helper: &backups::Helper, (task, operation): (&str, &Value), bytes: &[u8]) -> Result<Value, Value> {
        let typed = operation["recovery"].as_str().map(RecoveryKey::parse).transpose();
        let typed = typed.map_err(|error| refusal(&error))?;
        let mut things = self.things();
        let begun = things.restore.as_ref().filter(|restore| restore.task == task);
        let file_key = begun.map(|restore| FileKey::parse(&restore.key.expose()).expect("a key"));
        let manifest = begun.map(|restore| restore.manifest);
        let keys = locked(&helper.keys);
        let openers = match (&file_key, &typed) {
            (Some(key), _) => vec![Opener::File(key)],
            (None, Some(key)) => vec![Opener::Recovery(key)],
            (None, None) => Keys::all(&keys).0.into_iter().map(Opener::Installation).collect(),
        };
        let code = operation["fingerprint"].as_str();
        let known: Vec<Signer> = things.signers.clone();
        let known: Vec<Signer> = known
            .into_iter()
            .filter(|signer| code.is_none_or(|code| signer.fingerprint().to_hex() == code))
            .collect();
        let checked = read_backup(bytes, &openers, Signers::Known(&known)).map_err(|error| refusal(&error))?;
        let (signed, found) = (checked.signed().clone(), checked.manifest().clone());
        if manifest.is_some_and(|manifest| manifest != Sha256::of(&signed.manifest)) {
            return Err(refusal(&BackupError::Signature));
        }
        if found.row.as_str() != "0.3.0" {
            let row = found.row.as_str();
            return Err(
                json!({ "outcome": "refused", "reason": "other-row", "code": "ORN_BKP_ROW_UNKNOWN", "item": row }),
            );
        }
        things.checked = Some((task.to_owned(), Arc::new(checked)));
        Ok(json!({
            "bytes": found.bytes(),
            "instant": found.instant.written(),
            "modules": [],
            "has_provider": found.part("provider").is_some_and(|part| !part.files.is_empty()),
            "is_over": self.is_over(),
            "signer": signed.signer.written(),
            "signature": signed.signature.iter().map(|byte| format!("{byte:02x}")).collect::<String>(),
            "fingerprint": signed.signer.fingerprint().to_hex(),
            "manifest": signed.manifest,
        }))
    }

    fn put(&self, helper: &backups::Helper, (task, lost): (&str, &Value), bytes: &[u8]) -> Result<Value, Value> {
        let not_checked = || json!({ "outcome": "refused", "reason": "not-checked" });
        let is_over = self.is_over();
        let mut things = self.things();
        let checked = things.checked.clone().filter(|(known, _)| known == task);
        let (_, checked) = checked.ok_or_else(not_checked)?;
        let restore = things.restore.as_mut().filter(|restore| restore.task == task);
        let restore = restore.ok_or_else(not_checked)?;
        let mut files = Read_::default();
        let key = FileKey::parse(&restore.key.expose()).expect("a key");
        let put = checked.put(bytes, &[Opener::File(&key)], &mut files);
        put.map_err(|error| refusal(&error))?;
        let lost: Vec<String> = serde_json::from_value(lost.clone()).expect("names");
        let stays = |name: &str| {
            let is_evidence = is_over && EVIDENCE.contains(&name) && !lost.iter().any(|lost| lost == name);
            APART.contains(&name) || is_evidence
        };
        if restore.before.is_none() {
            let mut state = files_of(&self.state);
            state.retain(|name, _| !APART.contains(&name.as_str()));
            restore.before = Some(Before {
                state,
                configuration: files_of(&self.configuration),
                own_secrets: files_of(&self.programs.own_secrets),
                held: locked(&self.programs.held).clone(),
            });
        }
        let own = files.of("secrets", "ornis/");
        replace_files(&self.programs.own_secrets, &own, &|_| false)?;
        let text = |bytes: &Vec<u8>| String::from_utf8(bytes.clone()).expect("a text");
        {
            let mut held = locked(&self.programs.held);
            held.forget_earlier();
            held.secrets
                .insert("ornis".into(), text(&own["provider-client-secret"]));
            let client = text(&files.of("secrets", "nucifraga/")["client"]);
            held.secrets.insert("nucifraga".into(), client);
        }
        let state = files.of("ornis", "state/");
        replace_files(&self.state, &state, &stays)?;
        replace_files(&self.own_exchange, &files.of("ornis", "configuration/"), &|_| false)?;
        replace_files(&self.own_exchange, &files.of("record", ""), &|name| {
            name == "ornis.toml"
        })?;
        things.exchange.clear();
        for (module, _) in &helper.modules {
            let state = text(&files.of(module, "")["state"]);
            things.exchange.insert(module.clone(), state);
        }
        if let Some(number) = files.of("provider", "").get("export") {
            things.exchange.insert("provider".into(), text(number));
        }
        let from_backup: Vec<&String> = lost.iter().filter(|name| state.contains_key(*name)).collect();
        Ok(if is_over {
            json!({ "from_backup": from_backup })
        } else {
            json!({})
        })
    }

    fn place(&self, helper: &backups::Helper, module: &str) -> Value {
        let mut things = self.things();
        if module == "provider" {
            let new = things.new_provider.take().expect("its new folder");
            let new = things.exports[new].clone();
            let now = self.provider_folder();
            things.restore.as_mut().expect("one").provider_aside.get_or_insert(now);
            self.put_provider(&new);
            return json!({});
        }
        let now = things.modules[module].clone();
        let aside = &mut things.restore.as_mut().expect("one").modules_aside;
        aside.entry(module.to_owned()).or_insert(now);
        let method = helper
            .modules
            .iter()
            .find(|(name, _)| name == module)
            .expect("a module")
            .1;
        let copy = things.exchange[module].clone();
        let new = if method == Method::StoppedCopy {
            copy
        } else {
            String::new()
        };
        things.modules.insert(module.to_owned(), new);
        json!({})
    }

    /// The files first: when one of them fails, what is kept stays, for the same request again.
    fn undo(&self, task: &str) -> Result<Value, Value> {
        let mut things = self.things();
        let of_the_task = things.restore.as_ref().filter(|restore| restore.task == task);
        if let Some(before) = of_the_task.and_then(|restore| restore.before.as_ref()) {
            replace_files(&self.state, &before.state, &|name| APART.contains(&name))?;
            replace_files(&self.configuration, &before.configuration, &|_| false)?;
            replace_files(&self.programs.own_secrets, &before.own_secrets, &|_| false)?;
        }
        let Some(restore) = things.restore.take_if(|restore| restore.task == task) else {
            return Ok(json!({}));
        };
        things.modules.extend(restore.modules_aside);
        if let Some(folder) = &restore.provider_aside {
            self.put_provider(folder);
        }
        if let Some(before) = restore.before {
            let mut held = locked(&self.programs.held);
            held.forget_earlier();
            held.secrets = before.held.secrets;
        }
        things.checked = None;
        Ok(json!({}))
    }

    fn answer(
        &self,
        (helper, clock): (&backups::Helper, &ManualClock),
        (task, operation): (&str, &Value),
        pieces: &mut dyn Pieces,
    ) -> Result<Value, Value> {
        let module = || operation["module"].as_str().expect("a module").to_owned();
        if let Some(answer) = locked(&helper.keys).answer(task, operation) {
            return answer;
        }
        match operation["kind"].as_str().expect("a kind") {
            "measure" => Ok(json!({ "bytes": 5000 })),
            "empty" => {
                self.things().exchange.remove(&module());
                Ok(json!({}))
            }
            "copy" => {
                let mut things = self.things();
                let state = things.modules[&module()].clone();
                things.exchange.insert(module(), state);
                Ok(json!({}))
            }
            "clear" => {
                let mut things = self.things();
                things.exchange.clear();
                things.checked = None;
                replace_files(&self.own_exchange, &Files::new(), &|_| false)?;
                Ok(json!({}))
            }
            "backup" => {
                let bytes = self.backup((helper, clock), &operation["without"]);
                for piece in bytes.chunks(100_000).chain([&[][..]]) {
                    pieces.take(piece).map_err(|_| json!({ "reason": "system" }))?;
                }
                let keys = locked(&helper.keys);
                let ((_, signing), _) = keys.next();
                Ok(json!({
                    "bytes": 5000,
                    "instant": BackupInstant::of(clock.now()).written(),
                    "fingerprint": signing.signer().fingerprint().to_hex(),
                    "recipient": keys.recipient,
                }))
            }
            "check" => {
                let bytes = all(pieces)?;
                let keys = locked(&helper.keys);
                let openers: Vec<_> = Keys::all(&keys).0.into_iter().map(Opener::Installation).collect();
                let known = self.things().signers.clone();
                let checked = read_backup(&bytes[..], &openers, &known).map_err(|error| refusal(&error))?;
                let places = [checked.opened_by(), 0];
                let instant = checked.manifest().instant.written();
                drop(openers);
                let mut keys = keys;
                keys.prove(&instant, places.map(Some));
                Ok(json!({ "bytes": 5000, "instant": instant, "modules": [] }))
            }
            "check-restore" => {
                let bytes = all(pieces)?;
                let mut told = self.check(helper, (task, operation), &bytes)?;
                let manifest = told.as_object_mut().expect("an object").remove("manifest");
                let manifest: Vec<u8> = serde_json::from_value(manifest.expect("one")).expect("bytes");
                for piece in manifest.chunks(1000).chain([&[][..]]) {
                    pieces.take(piece).map_err(|_| json!({ "reason": "system" }))?;
                }
                Ok(told)
            }
            "begin-restore" => {
                let mut things = self.things();
                if things.restore.as_ref().is_some_and(|restore| restore.task == task) {
                    return Ok(json!({}));
                }
                let checked = things.checked.clone().filter(|(known, _)| known == task);
                let (_, checked) = checked.ok_or_else(|| json!({ "outcome": "refused", "reason": "not-checked" }))?;
                let key = checked.file_key().expect("a key").expose();
                things.restore = Some(Restore {
                    task: task.to_owned(),
                    key: FileKey::parse(&key).expect("a key"),
                    manifest: Sha256::of(&checked.signed().manifest),
                    before: None,
                    modules_aside: BTreeMap::new(),
                    provider_aside: None,
                });
                Ok(json!({}))
            }
            "put-restored" => {
                let bytes = all(pieces)?;
                self.put(helper, (task, &operation["lost"]), &bytes)
            }
            "place-restored" => Ok(self.place(helper, &module())),
            "undo-restore" => self.undo(task),
            "settle-restore" => {
                self.things().restore.take_if(|restore| restore.task == task);
                Ok(json!({}))
            }
            other => unreachable!("{other}"),
        }
    }
}

/// What happens in the world when the helper is asked for an operation of this name.
pub type Happens = Option<(&'static str, Box<dyn FnOnce() + Send>)>;

/// The way to the helper.
pub struct Helping {
    pub happens: Arc<Mutex<Happens>>,
    pub folders: Folders,
    pub helper: Arc<backups::Helper>,
    pub clock: ManualClock,
    pub faults: Faults,
    /// What it was asked.
    pub asked: Arc<Mutex<Vec<Value>>>,
}

impl Caller for Helping {
    fn call(&self, _: &[u8]) -> Result<Vec<u8>, CallError> {
        unreachable!("the helper serves with a stream")
    }

    fn call_with(&self, message: &[u8], pieces: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        let message: Value = serde_json::from_slice(message).expect("JSON");
        locked(&self.asked).push(message.clone());
        let kind = &message["operation"]["kind"];
        if let Some((_, happens)) = locked(&self.happens).take_if(|(name, _)| *kind == *name) {
            happens();
        }
        let task = message["task"].as_str().expect("a task");
        let answer = || {
            let parts = (self.helper.as_ref(), &self.clock);
            let told = self.folders.answer(parts, (task, &message["operation"]), pieces);
            let (outcome, told) = told.map_or_else(|told| ("failed", told), |told| ("done", told));
            let mut answer = json!({ "version": 1, "outcome": outcome, "reason": null, "code": null, "item": null });
            for (key, value) in told.as_object().expect("an object") {
                answer[key] = value.clone();
            }
            if answer["outcome"] != "done" {
                locked(&self.asked).push(json!({ "operation": { "kind": answer.clone() } }));
            }
            Ok(answer.to_string().into_bytes())
        };
        self.faults.call(|| Err(CallError::Closed), answer)
    }
}
