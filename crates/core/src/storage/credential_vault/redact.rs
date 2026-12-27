use super::onepassword::LOCAL_PREFIX;
use crate::storage::StoredConnection;
use serde::Serializer;
use serde_json::{Value, json};
use std::borrow::Cow;

/// Strip the fields filled by 1Password on every path out of a runtime copy,
/// including generic serde, the SQLite repository, sync and export. Keep the
/// credential reference so a reopened connection has to ask again.
pub(crate) fn without_onepassword(raw: &str) -> Cow<'_, str> {
    if !raw.contains(LOCAL_PREFIX) {
        return Cow::Borrowed(raw);
    }
    let Ok(mut data) = serde_json::from_str::<Value>(raw) else {
        // params_for_storage treats a borrowed value as unchanged.
        return Cow::Owned("{}".into());
    };
    let reference = &data["credential_reference"];
    if !reference["credential_cloud_id"]
        .as_str()
        .is_some_and(|id| id.starts_with(LOCAL_PREFIX))
    {
        return Cow::Borrowed(raw);
    }
    let login = reference["username"] == true;
    let key = reference["private_key"] == true;
    let ssh = data.get("auth_method").is_some();
    if login {
        data["username"] = if ssh { json!("") } else { Value::Null };
    }
    if ssh {
        data["auth_method"] = if key {
            json!({"PrivateKeyContent":{"private_key":"","passphrase":null}})
        } else {
            json!({"Password":{"password":""}})
        };
        if let Some(map) = data.as_object_mut() {
            map.remove("agent_forward_key");
        }
    }
    if data.get("password").is_some() {
        data["password"] = Value::Null;
    }
    Cow::Owned(data.to_string())
}

pub(crate) fn serialize_params<S: Serializer>(raw: &str, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(without_onepassword(raw).as_ref())
}

// The runtime params may contain all the fields of an unlocked login.
impl std::fmt::Debug for StoredConnection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredConnection")
            .field("id", &self.id)
            .field("connection_type", &self.connection_type)
            .field("workspace_id", &self.workspace_id)
            .field("credential_revision", &self.credential_revision)
            .finish_non_exhaustive()
    }
}
