//! This path is deliberately separate from generic Keychain resolution.
//! A user-approved read can supply only one connection's primary identity.
use super::{CredentialEntry, CredentialReference, CredentialRepository, OnePasswordLink};
use crate::storage::{ConnectionType, SshParams, StoredConnection};
use anyhow::{Result, ensure, bail};
use optinel_1password::{Cancel, Mode, Resolved};

impl SshParams {
    pub fn uses_onepassword(&self) -> bool {
        self.credential_reference
            .as_ref()
            .is_some_and(CredentialReference::is_onepassword)
    }

    /// Restored sessions contain the link and empty authentication fields.
    pub fn waiting_for_onepassword(&self) -> bool {
        use crate::storage::SshAuthMethod;
        self.uses_onepassword()
            && match &self.auth_method {
                SshAuthMethod::Password { password } => password.is_empty(),
                SshAuthMethod::PrivateKeyContent { private_key, .. } => private_key.is_empty(),
                _ => true,
            }
    }
}

pub struct OnePasswordAccess {
    pub(super) link: OnePasswordLink,
    pub(super) values: Resolved,
}

impl OnePasswordLink {
    /// Execute only from a background worker after explicit approval.
    pub fn sign_in(self, cancel: &Cancel) -> Result<OnePasswordAccess> {
        let values = optinel_1password::resolve(&self.link, cancel)?;
        Ok(OnePasswordAccess { link: self, values })
    }
}

impl CredentialRepository {
    pub fn ensure_onepassword_available(&self) -> Result<()> {
        ensure!(
            crate::crypto::has_master_key(),
            "Unlock Optinel’s Keychain first."
        );
        ensure!(
            !self.onepassword_paused()?,
            "1Password is paused. Resume it in Keychain → 1Password."
        );
        Ok(())
    }

    pub fn authorize_onepassword(
        &self,
        reference: &CredentialReference,
    ) -> Result<OnePasswordLink> {
        self.ensure_onepassword_available()?;
        let link = self
            .onepassword_link(reference.credential_id)?
            .filter(|link| link.matches(reference))
            .ok_or_else(|| {
                anyhow::anyhow!("Choose a local 1Password link in the connection settings.")
            })?;
        let mode = link.link.mode();
        ensure!(
            reference.password == (mode != Mode::SshKey)
                && reference.private_key == (mode == Mode::SshKey)
                && reference.username == (mode == Mode::Login)
                && !reference.passphrase,
            "The sign-in fields changed. Select a matching 1Password link."
        );
        Ok(link)
    }

    pub fn check_onepassword_link(&self, selected: &OnePasswordLink) -> Result<()> {
        self.ensure_onepassword_available()?;
        ensure!(
            self.onepassword_link(selected.id)?.as_ref() == Some(selected),
            "The 1Password link changed during approval. Try again."
        );
        Ok(())
    }

    pub fn resolve_onepassword(
        &self,
        connection: &StoredConnection,
        access: OnePasswordAccess,
    ) -> Result<StoredConnection> {
        let mut resolved = connection.clone();
        resolved.params = match connection.connection_type {
            ConnectionType::SshSftp => serde_json::to_string(
                &self.resolve_onepassword_ssh(connection.to_ssh_params()?, access)?,
            )?,
            ConnectionType::Rdp | ConnectionType::Vnc => {
                ensure!(
                    access.link.link.mode() != Mode::SshKey,
                    "A desktop requires a password."
                );
                let params = connection.to_remote_desktop_params()?;
                serde_json::to_string(&self.resolve_desktop_login(params, Some(access))?)?
            }
            _ => bail!("This connection does not support 1Password."),
        };
        Ok(resolved)
    }

    pub fn resolve_onepassword_ssh(
        &self,
        params: SshParams,
        access: OnePasswordAccess,
    ) -> Result<SshParams> {
        let key = access.link.link.mode() == Mode::SshKey;
        let mut params = self.resolve_ssh_login(params, Some(access))?;
        if key {
            params.forward_agent = Some(false);
            params.agent_forward_key = None;
        }
        Ok(params)
    }

    pub(super) fn approved_entry(
        &self,
        reference: &CredentialReference,
        access: OnePasswordAccess,
    ) -> Result<CredentialEntry> {
        let current = self.authorize_onepassword(reference)?;
        ensure!(
            current == access.link && current.link.mode() == access.values.mode,
            "The 1Password link changed during approval. Try again."
        );
        let mut result = CredentialEntry::new(current.name);
        result.id = Some(current.id);
        result.username = access.values.username.as_deref().cloned();
        let secret = access.values.secret.as_str().to_owned();
        match access.values.mode {
            Mode::Login | Mode::Password => result.password = Some(secret),
            Mode::SshKey => result.private_key_content = Some(secret),
        }
        Ok(result)
    }
}
