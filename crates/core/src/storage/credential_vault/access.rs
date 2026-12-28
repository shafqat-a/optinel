//! This path is deliberately separate from generic Keychain resolution.
//! A user-approved read can supply only one connection's primary identity.
use super::{CredentialEntry, CredentialReference, CredentialRepository, ManagerLink};
use crate::storage::{ConnectionType, SshParams, StoredConnection};
use anyhow::{Result, ensure, bail};
use optinel_passwords::{Cancel, Mode, Provider, Resolved};

impl SshParams {
    pub fn uses_password_manager(&self) -> bool {
        self.credential_reference
            .as_ref()
            .is_some_and(CredentialReference::is_manager_link)
    }

    /// Restored sessions contain the link and empty authentication fields.
    pub fn waiting_for_password_manager(&self) -> bool {
        use crate::storage::SshAuthMethod;
        self.uses_password_manager()
            && match &self.auth_method {
                SshAuthMethod::Password { password } => password.is_empty(),
                SshAuthMethod::PrivateKeyContent { private_key, .. } => private_key.is_empty(),
                _ => true,
            }
    }
}

pub struct ManagerAccess {
    pub(super) link: ManagerLink,
    pub(super) values: Resolved,
}

impl ManagerLink {
    /// Execute only from a background worker after explicit approval.
    pub fn sign_in(self, cancel: &Cancel) -> Result<ManagerAccess> {
        let values = optinel_passwords::resolve(&self.link, cancel)?;
        Ok(ManagerAccess { link: self, values })
    }
}

impl CredentialRepository {
    pub fn ensure_manager_available(&self, provider: Provider) -> Result<()> {
        ensure!(
            crate::crypto::has_master_key(),
            "Unlock Optinel’s Keychain first."
        );
        ensure!(
            !self.manager_paused(provider)?,
            "{0} is paused. Resume it in Keychain → {0}.",
            provider.name()
        );
        Ok(())
    }

    pub fn authorize_manager_login(&self, reference: &CredentialReference) -> Result<ManagerLink> {
        let provider = reference
            .password_manager()
            .ok_or_else(|| anyhow::anyhow!("Choose a password manager link in Keychain."))?;
        self.ensure_manager_available(provider)?;
        let link = self
            .manager_link(reference.credential_id)?
            .filter(|link| link.matches(reference))
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Choose a local {} link in the connection settings.",
                    provider.name()
                )
            })?;
        let mode = link.link.mode();
        ensure!(
            reference.password == (mode != Mode::SshKey)
                && reference.private_key == (mode == Mode::SshKey)
                && reference.username == (mode == Mode::Login)
                && !reference.passphrase,
            "The sign-in fields changed. Select a matching {} link.",
            provider.name()
        );
        Ok(link)
    }

    pub fn check_manager_link(&self, selected: &ManagerLink) -> Result<()> {
        self.ensure_manager_available(selected.link.provider())?;
        ensure!(
            self.manager_link(selected.id)?.as_ref() == Some(selected),
            "The {} link changed during approval. Try again.",
            selected.link.provider().name()
        );
        Ok(())
    }

    pub fn resolve_managed(
        &self,
        connection: &StoredConnection,
        access: ManagerAccess,
    ) -> Result<StoredConnection> {
        let mut resolved = connection.clone();
        resolved.params = match connection.connection_type {
            ConnectionType::SshSftp => serde_json::to_string(
                &self.resolve_managed_ssh(connection.to_ssh_params()?, access)?,
            )?,
            ConnectionType::Rdp | ConnectionType::Vnc => {
                ensure!(
                    access.link.link.mode() != Mode::SshKey,
                    "A desktop requires a password."
                );
                let params = connection.to_remote_desktop_params()?;
                serde_json::to_string(&self.resolve_desktop_login(params, Some(access))?)?
            }
            _ => bail!("This connection does not support password manager links."),
        };
        Ok(resolved)
    }

    pub fn resolve_managed_ssh(
        &self,
        params: SshParams,
        access: ManagerAccess,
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
        access: ManagerAccess,
    ) -> Result<CredentialEntry> {
        let current = self.authorize_manager_login(reference)?;
        ensure!(
            current == access.link && current.link.mode() == access.values.mode,
            "The {} link changed during approval. Try again.",
            current.link.provider().name()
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
