//! Encrypts the saved login with a random key from the Secret Service, which KWallet and GNOME
//! Keyring both provide. Without one, the login stays a plain file that only this user can read.

use super::SpotifyError;
use base64::{engine::general_purpose::STANDARD, Engine};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::HashMap;
use std::io;
use std::sync::mpsc;
use std::time::Duration;
use zbus::blocking::{connection, Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zeroize::Zeroizing;

const AAD: &[u8] = b"mystify-session-secret-service-v1";
const KEY_LEN: usize = 32;
const BUS: &str = "org.freedesktop.secrets";
const SERVICE: &str = "org.freedesktop.Secret.Service";
const COLLECTION: &str = "org.freedesktop.Secret.Collection";
const ITEM: &str = "org.freedesktop.Secret.Item";
const PROMPT: &str = "org.freedesktop.Secret.Prompt";
/// How long the password manager may take to answer a call.
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
/// How long the user has to unlock the password manager.
const UNLOCK_TIMEOUT: Duration = Duration::from_secs(120);

type Key = Zeroizing<[u8; KEY_LEN]>;
/// Session, parameters, value, and content type.
type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum PrivateFile<T> {
    Protected {
        secret_service_v1: String,
    },
    #[serde(skip_serializing)]
    Legacy(T),
}

/// Encrypts `value`, or returns `None` when there is no key to be had without asking the user.
pub(super) fn encode<T: Serialize>(value: &T) -> Result<Option<Vec<u8>>, SpotifyError> {
    let Ok(key) = with_keys(|store, keys| keys.for_writing(store)) else {
        return Ok(None);
    };
    let mut buffer = Zeroizing::new(serde_json::to_vec(value)?);
    let mut nonce = [0u8; NONCE_LEN];
    SystemRandom::new().fill(&mut nonce).map_err(|_| io::Error::other("failed to generate session nonce"))?;
    make_cipher(&key)?
        .seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(AAD), &mut *buffer)
        .map_err(|_| io::Error::other("failed to encrypt session"))?;
    let payload = [&nonce[..], &buffer[..]].concat();
    Ok(Some(serde_json::to_vec(&PrivateFile::<T>::Protected {
        secret_service_v1: STANDARD.encode(payload),
    })?))
}

/// The flag is set when the file is still plain text. May ask the user to unlock the password
/// manager, but only once per launch.
pub(super) fn decode<T: DeserializeOwned>(bytes: Vec<u8>) -> Result<(T, bool), SpotifyError> {
    let bytes = Zeroizing::new(bytes);
    let sealed = match serde_json::from_slice(&bytes)? {
        PrivateFile::Protected { secret_service_v1 } => secret_service_v1,
        PrivateFile::Legacy(value) => return Ok((value, true)),
    };
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let mut payload = Zeroizing::new(STANDARD.decode(sealed).map_err(|_| invalid())?);
    if payload.len() < NONCE_LEN + AES_256_GCM.tag_len() {
        return Err(invalid().into());
    }
    let key = with_keys(|store, keys| keys.for_reading(store))?;
    let mut nonce = [0u8; NONCE_LEN];
    nonce.copy_from_slice(&payload[..NONCE_LEN]);
    let plain = make_cipher(&key)?
        .open_in_place(Nonce::assume_unique_for_key(nonce), Aad::from(AAD), &mut payload[NONCE_LEN..])
        .map_err(|_| invalid())?;
    Ok((serde_json::from_slice(plain)?, false))
}

fn make_cipher(key: &Key) -> io::Result<LessSafeKey> {
    let unbound = UnboundKey::new(&AES_256_GCM, &key[..])
        .map_err(|_| io::Error::other("failed to initialize session cipher"))?;
    Ok(LessSafeKey::new(unbound))
}

fn generate_key() -> io::Result<Key> {
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    SystemRandom::new().fill(&mut *key).map_err(|_| io::Error::other("failed to generate session key"))?;
    Ok(key)
}

/// Where the key is kept.
trait KeyStore {
    /// `None` only when there is certainly no key. A locked store is an error, unless `ask` is
    /// set and the user unlocks it.
    fn find(&self, ask: bool) -> io::Result<Option<Key>>;
    fn create(&self, key: &Key) -> io::Result<()>;
}

struct Keys {
    key: Option<Key>,
    asked: bool,
}

impl Keys {
    const fn new() -> Self {
        Self { key: None, asked: false }
    }

    fn for_reading(&mut self, store: &impl KeyStore) -> io::Result<Key> {
        if let Some(key) = &self.key {
            return Ok(key.clone());
        }
        let ask = !std::mem::replace(&mut self.asked, true);
        let key = store.find(ask)?.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "session key not found"))?;
        Ok(self.key.insert(key).clone())
    }

    fn for_writing(&mut self, store: &impl KeyStore) -> io::Result<Key> {
        if let Some(key) = &self.key {
            return Ok(key.clone());
        }
        let key = match store.find(false)? {
            Some(key) => key,
            None => {
                let key = generate_key()?;
                store.create(&key)?;
                // The login is lost if the key did not really arrive.
                store
                    .find(false)?
                    .filter(|saved| **saved == *key)
                    .ok_or_else(|| io::Error::other("the session key was not saved"))?
            }
        };
        Ok(self.key.insert(key).clone())
    }
}

#[cfg(not(test))]
fn with_keys<R>(f: impl FnOnce(&SecretService, &mut Keys) -> R) -> R {
    static KEYS: std::sync::Mutex<Keys> = std::sync::Mutex::new(Keys::new());
    let store = SecretService { label: "Penguify login key", purpose: "session-key-v1" };
    f(&store, &mut KEYS.lock().unwrap_or_else(|e| e.into_inner()))
}

#[cfg_attr(test, allow(dead_code))]
struct SecretService {
    label: &'static str,
    purpose: &'static str,
}

fn dbus(error: impl Into<zbus::Error>) -> io::Error {
    io::Error::other(error.into())
}

fn locked() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "the password manager is locked")
}

fn some_path(path: OwnedObjectPath) -> Option<OwnedObjectPath> {
    (path.as_str() != "/").then_some(path)
}

fn proxy<'a>(bus: &'a Connection, path: &'a str, interface: &'a str) -> io::Result<Proxy<'a>> {
    Proxy::new(bus, BUS, path, interface).map_err(dbus)
}

impl SecretService {
    fn connect() -> io::Result<Connection> {
        connection::Builder::session()
            .and_then(|b| b.method_timeout(REPLY_TIMEOUT).build())
            .map_err(dbus)
    }

    fn attributes(&self) -> HashMap<&'static str, &'static str> {
        HashMap::from([("application", "mystify"), ("purpose", self.purpose)])
    }

    /// The collection for new secrets, if the user has set one up.
    fn collection(bus: &Connection) -> io::Result<OwnedObjectPath> {
        let path = proxy(bus, "/org/freedesktop/secrets", SERVICE)?
            .call("ReadAlias", &("default",))
            .map_err(dbus)?;
        some_path(path).ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, "there is no default keyring"))
    }

    fn is_locked(bus: &Connection, collection: &OwnedObjectPath) -> io::Result<bool> {
        proxy(bus, collection.as_str(), COLLECTION)?.get_property("Locked").map_err(dbus)
    }

    /// Unlocked and locked items.
    fn search(&self, bus: &Connection) -> io::Result<(Vec<OwnedObjectPath>, Vec<OwnedObjectPath>)> {
        proxy(bus, "/org/freedesktop/secrets", SERVICE)?
            .call("SearchItems", &(self.attributes(),))
            .map_err(dbus)
    }

    fn unlock(bus: &Connection, object: &OwnedObjectPath) -> io::Result<()> {
        let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) = proxy(bus, "/org/freedesktop/secrets", SERVICE)?
            .call("Unlock", &(vec![object],))
            .map_err(dbus)?;
        let Some(prompt) = some_path(prompt) else {
            return Ok(());
        };
        let prompt = Proxy::new(bus, BUS, prompt, PROMPT).map_err(dbus)?;
        let mut done = prompt.receive_signal("Completed").map_err(dbus)?;
        prompt.call::<_, _, ()>("Prompt", &("",)).map_err(dbus)?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let dismissed = done
                .next()
                .and_then(|m| m.body().deserialize::<(bool, OwnedValue)>().ok())
                .is_none_or(|(dismissed, _)| dismissed);
            let _ = tx.send(dismissed);
        });
        match rx.recv_timeout(UNLOCK_TIMEOUT) {
            Ok(false) => Ok(()),
            Ok(true) => Err(locked()),
            Err(_) => {
                let _ = prompt.call::<_, _, ()>("Dismiss", &());
                Err(locked())
            }
        }
    }

    fn session(bus: &Connection) -> io::Result<OwnedObjectPath> {
        let (_, session): (OwnedValue, OwnedObjectPath) = proxy(bus, "/org/freedesktop/secrets", SERVICE)?
            .call("OpenSession", &("plain", Value::from("")))
            .map_err(dbus)?;
        Ok(session)
    }

    fn read(bus: &Connection, item: &OwnedObjectPath) -> io::Result<Key> {
        let session = Self::session(bus)?;
        let (_, _, value, _): Secret = proxy(bus, item.as_str(), ITEM)?.call("GetSecret", &(session,)).map_err(dbus)?;
        let value = Zeroizing::new(value);
        let raw = Zeroizing::new(STANDARD.decode(&*value).unwrap_or_default());
        let key = <[u8; KEY_LEN]>::try_from(&raw[..])
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "the session key is damaged"))?;
        Ok(Zeroizing::new(key))
    }
}

impl KeyStore for SecretService {
    fn find(&self, ask: bool) -> io::Result<Option<Key>> {
        let bus = Self::connect()?;
        let (mut open, mut closed) = self.search(&bus)?;
        if open.is_empty() {
            // Not every password manager lists what is in a locked collection.
            let locked_object = match closed.pop() {
                Some(item) => Some(item),
                None => {
                    let collection = Self::collection(&bus)?;
                    Self::is_locked(&bus, &collection)?.then_some(collection)
                }
            };
            if let Some(object) = locked_object {
                if !ask {
                    return Err(locked());
                }
                Self::unlock(&bus, &object)?;
                (open, closed) = self.search(&bus)?;
                if open.is_empty() && !closed.is_empty() {
                    return Err(locked());
                }
            }
        }
        open.first().map(|item| Self::read(&bus, item)).transpose()
    }

    fn create(&self, key: &Key) -> io::Result<()> {
        let bus = Self::connect()?;
        let collection = Self::collection(&bus)?;
        if Self::is_locked(&bus, &collection)? {
            return Err(locked());
        }
        let secret: Secret =
            (Self::session(&bus)?, Vec::new(), STANDARD.encode(&key[..]).into_bytes(), "text/plain".into());
        let properties = HashMap::from([
            ("org.freedesktop.Secret.Item.Label", Value::from(self.label)),
            ("org.freedesktop.Secret.Item.Attributes", Value::from(self.attributes())),
        ]);
        let (item, _): (OwnedObjectPath, OwnedObjectPath) = proxy(&bus, collection.as_str(), COLLECTION)?
            .call("CreateItem", &(properties, secret, true))
            .map_err(dbus)?;
        some_path(item).map(drop).ok_or_else(locked)
    }
}

#[cfg(test)]
use tests::with_keys;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::login::{read_session, rotate_session, write_session, StoredSession};
    use std::cell::{Cell, RefCell};
    use std::{fs, path::Path};

    #[derive(Clone, Copy, PartialEq)]
    enum State {
        Missing,
        Open,
        /// Opens when the user is asked.
        Locked,
        Refused,
        /// Takes a key, but does not keep it.
        Forgetful,
    }

    pub(super) struct FakeStore {
        state: Cell<State>,
        key: RefCell<Option<Key>>,
        prompts: Cell<u32>,
    }

    impl KeyStore for FakeStore {
        fn find(&self, ask: bool) -> io::Result<Option<Key>> {
            match self.state.get() {
                State::Missing => return Err(io::ErrorKind::Unsupported.into()),
                State::Locked | State::Refused if ask => {
                    self.prompts.set(self.prompts.get() + 1);
                    if self.state.get() == State::Refused {
                        return Err(locked());
                    }
                    self.state.set(State::Open);
                }
                State::Locked | State::Refused => return Err(locked()),
                State::Open | State::Forgetful => {}
            }
            Ok(self.key.borrow().clone())
        }
        fn create(&self, key: &Key) -> io::Result<()> {
            match self.state.get() {
                State::Open => *self.key.borrow_mut() = Some(key.clone()),
                State::Forgetful => {}
                _ => return Err(locked()),
            }
            Ok(())
        }
    }

    thread_local! {
        static STORE: FakeStore = const {
            FakeStore { state: Cell::new(State::Missing), key: RefCell::new(None), prompts: Cell::new(0) }
        };
        static KEYS: RefCell<Keys> = const { RefCell::new(Keys::new()) };
    }

    pub(super) fn with_keys<R>(f: impl FnOnce(&FakeStore, &mut Keys) -> R) -> R {
        STORE.with(|store| KEYS.with(|keys| f(store, &mut keys.borrow_mut())))
    }

    /// Starts the app anew with the password manager in `state`.
    fn relaunch(state: State) {
        STORE.with(|s| s.state.set(state));
        KEYS.with(|k| *k.borrow_mut() = Keys::new());
    }

    fn prompts() -> u32 {
        STORE.with(|s| s.prompts.get())
    }

    fn example() -> StoredSession {
        StoredSession {
            access_token: "fake-access-token".into(),
            refresh_token: "fake-refresh-token".into(),
            expires_at_ms: 123,
            scope: Some("streaming".into()),
            username: Some("test-listener".into()),
        }
    }

    fn assert_protected(path: &Path, expected: &StoredSession) {
        let json = fs::read_to_string(path).unwrap();
        for secret in [&expected.access_token, &expected.refresh_token, "test-listener"] {
            assert!(!json.contains(secret));
        }
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value.as_object().unwrap().len(), 1);
        assert!(value["secret_service_v1"].is_string());
        let loaded = read_session(path).unwrap();
        assert_eq!(loaded.access_token, expected.access_token);
        assert_eq!(loaded.refresh_token, expected.refresh_token);
        assert_eq!(loaded.expires_at_ms, expected.expires_at_ms);
        assert_eq!(loaded.scope, expected.scope);
        assert_eq!(loaded.username, expected.username);
        assert_eq!(fs::read_to_string(path).unwrap(), json);
    }

    #[test]
    fn saves_and_reopens_a_protected_session() {
        use std::os::unix::fs::PermissionsExt;
        relaunch(State::Open);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mystify/session.json");
        write_session(&path, &example()).unwrap();
        relaunch(State::Open);
        assert_protected(&path, &example());
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(!path.with_extension("json.tmp").exists());
        assert_eq!(prompts(), 0);
    }

    #[test]
    fn migrates_plaintext_once() {
        relaunch(State::Open);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        fs::write(&path, serde_json::to_vec_pretty(&example()).unwrap()).unwrap();
        assert_eq!(read_session(&path).unwrap().refresh_token, example().refresh_token);
        assert_protected(&path, &example());
    }

    #[test]
    fn plaintext_still_works_without_a_usable_password_manager() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        for state in [State::Missing, State::Locked, State::Refused, State::Forgetful] {
            relaunch(state);
            write_session(&path, &example()).unwrap();
            let plain = fs::read_to_string(&path).unwrap();
            assert!(plain.contains(&example().refresh_token));
            assert_eq!(read_session(&path).unwrap().refresh_token, example().refresh_token);
            assert_eq!(fs::read_to_string(&path).unwrap(), plain);
        }
        assert_eq!(prompts(), 0, "nobody should be asked for a password just to encrypt");
    }

    #[test]
    fn failed_migration_keeps_the_login_usable() {
        relaunch(State::Open);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        let legacy = serde_json::to_vec(&example()).unwrap();
        fs::write(&path, &legacy).unwrap();
        let tmp = path.with_extension("json.tmp");
        fs::create_dir(&tmp).unwrap();
        assert!(read_session(&path).is_some());
        assert_eq!(fs::read(&path).unwrap(), legacy);
        fs::remove_dir(tmp).unwrap();
        assert!(read_session(&path).is_some());
        assert_protected(&path, &example());
    }

    #[test]
    fn unlocking_is_asked_once_and_a_refusal_keeps_the_file() {
        relaunch(State::Open);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        write_session(&path, &example()).unwrap();
        let sealed = fs::read(&path).unwrap();

        relaunch(State::Refused);
        assert!(read_session(&path).is_none());
        assert!(read_session(&path).is_none());
        assert_eq!(prompts(), 1);
        assert_eq!(fs::read(&path).unwrap(), sealed);
        // Unlocked elsewhere in the meantime.
        STORE.with(|s| s.state.set(State::Open));
        assert!(read_session(&path).is_some());

        relaunch(State::Locked);
        assert!(read_session(&path).is_some());
        assert_eq!(prompts(), 2);
        assert_eq!(fs::read(&path).unwrap(), sealed);
    }

    #[test]
    fn a_missing_or_wrong_key_never_overwrites_the_file() {
        relaunch(State::Open);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        write_session(&path, &example()).unwrap();
        let sealed = fs::read(&path).unwrap();
        for key in [None, Some(Zeroizing::new([3u8; KEY_LEN]))] {
            relaunch(State::Open);
            STORE.with(|s| *s.key.borrow_mut() = key.clone());
            assert!(read_session(&path).is_none());
            assert!(STORE.with(|s| *s.key.borrow() == key));
            assert_eq!(fs::read(&path).unwrap(), sealed);
        }
    }

    #[test]
    fn invalid_files_are_never_rewritten_as_new_sessions() {
        relaunch(State::Open);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        let mut parsed: serde_json::Value = serde_json::from_slice(&encode(&example()).unwrap().unwrap()).unwrap();
        let mut raw = STANDARD.decode(parsed["secret_service_v1"].as_str().unwrap()).unwrap();
        *raw.last_mut().unwrap() ^= 0x55;
        parsed["secret_service_v1"] = STANDARD.encode(&raw).into();
        let tampered = parsed.to_string();
        for invalid in [
            r#"{"secret_service_v1":"!!!"}"#,
            r#"{"secret_service_v1":"YWJj"}"#,
            tampered.as_str(),
            r#"{"access_token":"fake","refresh_token":"","expires_at_ms":0}"#,
            "{",
        ] {
            fs::write(&path, invalid).unwrap();
            assert!(read_session(&path).is_none());
            assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
        }
    }

    #[test]
    fn rotation_stays_encrypted_and_ignores_stale_replies() {
        relaunch(State::Open);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.json");
        let old = example();
        write_session(&path, &old).unwrap();
        let new = StoredSession {
            refresh_token: "rotated-refresh".into(),
            access_token: "rotated-access".into(),
            expires_at_ms: 456,
            ..example()
        };
        // The key is known by now, so locking the password manager changes nothing.
        STORE.with(|s| s.state.set(State::Refused));
        rotate_session(&path, &old.refresh_token, &new.refresh_token, &new.access_token, new.expires_at_ms).unwrap();
        rotate_session(&path, &old.refresh_token, "stale", "stale", 789).unwrap();
        assert_protected(&path, &new);
        fs::remove_file(&path).unwrap();
        rotate_session(&path, &new.refresh_token, "late", "late", 999).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn two_encryptions_produce_different_ciphertexts() {
        relaunch(State::Open);
        assert_ne!(encode(&example()).unwrap().unwrap(), encode(&example()).unwrap().unwrap());
    }

    #[test]
    #[ignore = "touches the real password manager, which has to be unlocked"]
    fn real_secret_service_roundtrip() {
        let store = SecretService { label: "Mystify test key", purpose: "session-key-v1-test" };
        let delete = || {
            let bus = SecretService::connect().unwrap();
            for item in store.search(&bus).unwrap().0 {
                let _: OwnedObjectPath = proxy(&bus, item.as_str(), ITEM).unwrap().call("Delete", &()).unwrap();
            }
        };
        delete();
        assert!(store.find(false).unwrap().is_none());
        let key = Keys::new().for_writing(&store).unwrap();
        let again = Keys::new().for_reading(&store).unwrap();
        delete();
        assert!(*again == *key);
        assert!(store.find(false).unwrap().is_none());
    }

    #[test]
    #[ignore = "asks to unlock the real password manager, which has to be locked"]
    fn real_secret_service_unlocks() {
        let store = SecretService { label: "Mystify test key", purpose: "session-key-v1-test" };
        assert_eq!(store.find(false).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        store.find(true).unwrap();
        store.find(false).unwrap();
    }
}
