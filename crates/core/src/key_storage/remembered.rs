//! Remembered unlock is bound to the current OS account. Only a random
//! wrapping key goes into the credential service. The on-disk record contains
//! a random public handle and an authenticated Cascade v1 ciphertext.
use super::atomic_write_file;
use rand::{RngCore, rngs::OsRng};
use std::{fs, path::Path};
use zeroize::Zeroizing;

const MAGIC: &[u8; 12] = b"OPTINELREM1:";
const ACCOUNT: &[u8; 12] = b"OPTINELACC1:";
const HEADER: usize = MAGIC.len() + 16;
type Key = Zeroizing<optinel_cascade::Key>;

enum Operation<'a> {
    Put(&'a Key),
    Get,
    Delete,
}

fn handle(data: &[u8]) -> Option<uuid::Uuid> {
    if data.len() <= HEADER + optinel_cascade::OVERHEAD || !(is_wrapped(data) || is_session(data)) {
        return None;
    }
    uuid::Uuid::from_slice(&data[MAGIC.len()..HEADER]).ok()
}

fn open(data: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let key = system_key(handle(data)?, Operation::Get).ok()??;
    optinel_cascade::open(&key, &data[HEADER..], &data[..HEADER]).ok()
}

pub(super) fn load(data: &[u8]) -> Option<String> {
    if !is_wrapped(data) {
        return None;
    }
    let mut secret = open(data)?;
    std::str::from_utf8(&secret).ok()?;
    String::from_utf8(std::mem::take(&mut *secret)).ok()
}

pub(super) fn is_wrapped(data: &[u8]) -> bool {
    data.starts_with(MAGIC)
}

pub(super) fn is_session(data: &[u8]) -> bool {
    data.starts_with(ACCOUNT)
}

pub(super) fn load_session(data: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    if !is_session(data) {
        return None;
    }
    open(data)
}

pub(super) fn save_session(path: &Path, session: &str) -> Result<(), String> {
    save_record(path, session, ACCOUNT)
}

pub(super) fn save(path: &Path, master: &str) -> Result<(), String> {
    save_record(path, master, MAGIC)
}

fn save_record(path: &Path, master: &str, domain: &[u8; 12]) -> Result<(), String> {
    if master.is_empty() {
        return Err("Cannot remember an empty master key.".into());
    }
    let previous = fs::read(path).ok();
    let mut key = Key::default();
    let mut header = [0; HEADER];
    header[..MAGIC.len()].copy_from_slice(domain);
    OsRng
        .try_fill_bytes(&mut *key)
        .and_then(|_| OsRng.try_fill_bytes(&mut header[MAGIC.len()..]))
        .map_err(|_| "Could not obtain system randomness.")?;
    let record = optinel_cascade::seal(&key, master.as_bytes(), &header)
        .map_err(|_| "Could not encrypt the remembered key.")?;
    let data = [header.as_slice(), &record].concat();
    let id = handle(&data).ok_or("Could not create the unlock record.")?;
    system_key(id, Operation::Put(&key))
        .map_err(|_| "Unlock the system credential store to remember this vault.")?;
    // Read back through the actual provider before replacing a working file.
    if !open(&data).is_some_and(|plain| plain.as_slice() == master.as_bytes()) {
        let _ = system_key(id, Operation::Delete);
        return Err("The system credential store could not verify the new unlock key.".into());
    }
    if let Err(error) = atomic_write_file(path, &data) {
        let _ = system_key(id, Operation::Delete);
        return Err(format!("Could not save the unlock record: {error}"));
    }
    if let Some(previous) = previous.filter(|data| data.starts_with(domain)) {
        remove_key(&previous);
    }
    Ok(())
}

/// A copied or edited handle alone must never authorize deleting a system key.
pub(super) fn retire(data: &[u8]) {
    if is_wrapped(data) {
        remove_key(data);
    }
}

pub(super) fn retire_session(data: &[u8]) {
    if is_session(data) {
        remove_key(data);
    }
}

fn remove_key(data: &[u8]) {
    if let Some(id) = handle(data)
        && (open(data).is_none() || system_key(id, Operation::Delete).is_err())
    {
        tracing::warn!("Could not retire the old unlock key in the system credential store");
    }
}

#[cfg(test)]
fn system_key(id: uuid::Uuid, operation: Operation<'_>) -> Result<Option<Key>, ()> {
    use std::{cell::RefCell, collections::BTreeMap};
    thread_local! {
        static KEYS: RefCell<BTreeMap<uuid::Uuid, Key>> = const { RefCell::new(BTreeMap::new()) };
    }
    KEYS.with_borrow_mut(|keys| match operation {
        Operation::Put(key) => {
            keys.insert(id, key.clone());
            Ok(None)
        }
        Operation::Get => Ok(keys.get(&id).cloned()),
        Operation::Delete => {
            keys.remove(&id);
            Ok(None)
        }
    })
}

#[cfg(all(not(test), target_os = "linux"))]
fn system_key(id: uuid::Uuid, operation: Operation<'_>) -> Result<Option<Key>, ()> {
    use std::time::Duration;
    use oo7::dbus::Service;
    // Use only an encrypted Secret Service session. Never use a file fallback
    // or pop up an unlock prompt in the middle of startup.
    let work = async {
        let service = Service::encrypted().await.map_err(|_| ())?;
        let collection = service.default_collection().await.map_err(|_| ())?;
        if collection.is_locked().await.map_err(|_| ())? {
            return Err(());
        }
        let id = id.to_string();
        let attrs = [
            ("application", super::keyring_service()),
            ("purpose", "optinel-cascade-device-v1"),
            ("handle", id.as_str()),
        ];
        let mut items = collection.search_items(&attrs).await.map_err(|_| ())?;
        if let Operation::Put(key) = operation {
            if !items.is_empty() {
                return Err(());
            }
            collection
                .create_item(
                    "Optinel • Local protection key",
                    &attrs,
                    &**key,
                    false,
                    None,
                )
                .await
                .map_err(|_| ())?;
            return Ok(None);
        }
        let item = items.pop().ok_or(())?;
        if !items.is_empty() || item.is_locked().await.map_err(|_| ())? {
            return Err(());
        }
        if matches!(operation, Operation::Delete) {
            item.delete(None).await.map_err(|_| ())?;
            return Ok(None);
        }
        let secret = item.secret().await.map_err(|_| ())?;
        Ok(Some(Key::new(
            secret.as_bytes().try_into().map_err(|_| ())?,
        )))
    };
    smol::block_on(smol::future::or(work, async {
        smol::Timer::after(Duration::from_secs(3)).await;
        Err(())
    }))
}

#[cfg(all(not(test), any(target_os = "macos", target_os = "windows")))]
fn system_key(id: uuid::Uuid, operation: Operation<'_>) -> Result<Option<Key>, ()> {
    let entry =
        keyring::Entry::new(super::keyring_service(), &format!("cascade-{id}")).map_err(|_| ())?;
    match operation {
        Operation::Put(key) => entry
            .set_secret(key.as_slice())
            .map(|_| None)
            .map_err(|_| ()),
        Operation::Get => {
            let stored = Zeroizing::new(entry.get_secret().map_err(|_| ())?);
            Ok(Some(Key::new(
                stored.as_slice().try_into().map_err(|_| ())?,
            )))
        }
        Operation::Delete => entry.delete_credential().map(|_| None).map_err(|_| ()),
    }
}

#[cfg(not(any(test, target_os = "linux", target_os = "macos", target_os = "windows")))]
fn system_key(_: uuid::Uuid, _: Operation<'_>) -> Result<Option<Key>, ()> {
    Err(())
}
