use anyhow::{Context, Result};
use crate::crypto::cascade::{self, Field};
use zeroize::Zeroizing;
use gpui::{App, SharedString};
use rusqlite::params;

use crate::llm::chat_history::{AgentSessionRepository, MessageRepository, SessionRepository};
use crate::storage::connection::SqliteConnection;
use crate::storage::row_mapping::FromSqliteRow;
use crate::storage::traits::{Entity, Repository};
use crate::storage::{GlobalStorageState, now};

use super::types::{ApiMode, ProviderConfig, ProviderType, ReasoningEffort};

fn read_optional(stored: Option<String>, field: Field) -> Result<Option<String>> {
    stored
        .map(|value| cascade::read_setting(&value, field))
        .transpose()
        .context("Unlock the vault to open this provider or check its saved credentials.")
}

fn protect_optional(value: Option<&str>, field: Field) -> Result<Option<String>> {
    value
        .map(|s| cascade::seal_setting(s, field))
        .transpose()
        .context("Unlock the vault before saving provider credentials.")
}

struct ProviderConfigRow {
    id: i64,
    name: String,
    provider_type: String,
    api_key: Option<String>,
    api_base: Option<String>,
    api_version: Option<String>,
    extra_headers: Option<String>,
    proxy: Option<String>,
    reasoning_effort: Option<String>,
    api_mode: Option<String>,
    model: String,
    models: Option<String>,
    max_tokens: Option<i32>,
    temperature: Option<f64>,
    enabled: i32,
    is_default: i32,
    created_at: i64,
    updated_at: i64,
}

impl FromSqliteRow for ProviderConfigRow {
    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(ProviderConfigRow {
            id: row.get("id")?,
            name: row.get("name")?,
            provider_type: row.get("provider_type")?,
            api_key: row.get("api_key")?,
            api_base: row.get("api_base")?,
            api_version: row.get("api_version")?,
            extra_headers: row.get("extra_headers")?,
            proxy: row.get("proxy")?,
            reasoning_effort: row.get("reasoning_effort")?,
            api_mode: row.get("api_mode")?,
            model: row.get("model")?,
            models: row.get("models")?,
            max_tokens: row.get("max_tokens")?,
            temperature: row.get("temperature")?,
            enabled: row.get("enabled")?,
            is_default: row.get("is_default")?,
            created_at: row.get("created_at")?,
            updated_at: row.get("updated_at")?,
        })
    }
}

impl TryFrom<ProviderConfigRow> for ProviderConfig {
    type Error = anyhow::Error;

    fn try_from(row: ProviderConfigRow) -> Result<Self> {
        let provider_type = ProviderType::from_str(&row.provider_type)
            .ok_or_else(|| anyhow::anyhow!("Invalid provider type: {}", row.provider_type))?;

        let models = match row.models.as_deref() {
            Some(json) => serde_json::from_str::<Vec<String>>(json).unwrap_or_default(),
            None => Vec::new(),
        };
        let headers = read_optional(row.extra_headers, Field::ProviderHeaders)?.map(Zeroizing::new);
        let extra_headers = match headers.as_ref() {
            Some(json) => serde_json::from_str::<Vec<(String, String)>>(json).unwrap_or_default(),
            None => Vec::new(),
        };
        let reasoning_effort = row
            .reasoning_effort
            .as_deref()
            .and_then(ReasoningEffort::parse);
        // 老配置没有这一列值（NULL），按默认的 chat/completions 处理。
        let api_mode = row
            .api_mode
            .as_deref()
            .and_then(ApiMode::from_str)
            .unwrap_or_default();
        let proxy = read_optional(row.proxy, Field::ProviderProxy)?
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let mut models = models;
        if !row.model.is_empty() {
            if models.is_empty() {
                models.push(row.model.clone());
            } else if !models.iter().any(|m| m == &row.model) {
                models.insert(0, row.model.clone());
            }
        }

        Ok(ProviderConfig {
            id: row.id,
            name: row.name,
            provider_type,
            api_key: read_optional(row.api_key, Field::ProviderKey)?,
            api_base: row.api_base,
            api_version: row.api_version,
            extra_headers,
            proxy,
            reasoning_effort,
            api_mode,
            model: row.model,
            models,
            max_tokens: row.max_tokens,
            temperature: row.temperature.map(|t| t as f32),
            enabled: row.enabled != 0,
            is_default: row.is_default != 0,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

#[derive(Clone)]
pub struct ProviderRepository {
    conn: SqliteConnection,
}

impl ProviderRepository {
    pub fn new(conn: SqliteConnection) -> Self {
        Self { conn }
    }
}

impl Entity for ProviderConfig {
    fn id(&self) -> Option<i64> {
        Some(self.id)
    }

    fn created_at(&self) -> i64 {
        self.created_at
    }

    fn updated_at(&self) -> i64 {
        self.updated_at
    }
}

impl Repository for ProviderRepository {
    type Entity = ProviderConfig;

    fn entity_type(&self) -> SharedString {
        SharedString::from("ProviderConfig")
    }

    fn insert(&self, item: &mut Self::Entity) -> Result<i64> {
        let id = item.id;
        let name = item.name.clone();
        let provider_type = item.provider_type.as_str().to_string();
        let api_key = protect_optional(item.api_key.as_deref(), Field::ProviderKey)?;
        let api_base = item.api_base.clone();
        let api_version = item.api_version.clone();
        let extra_headers = if item.extra_headers.is_empty() {
            "[]".to_owned()
        } else {
            let headers = Zeroizing::new(serde_json::to_string(&item.extra_headers)?);
            cascade::seal_setting(&headers, Field::ProviderHeaders)
                .context("Unlock the vault before saving provider headers.")?
        };
        let proxy = item
            .proxy
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let proxy = protect_optional(proxy, Field::ProviderProxy)?;
        let reasoning_effort = item
            .reasoning_effort
            .map(|effort| effort.as_str().to_string());
        let api_mode = item.api_mode.as_str().to_string();
        let model = item.model.clone();
        let models = if item.models.is_empty() && !item.model.is_empty() {
            vec![item.model.clone()]
        } else {
            item.models.clone()
        };
        let models_json = serde_json::to_string(&models).unwrap_or_else(|_| "[]".to_string());
        let max_tokens = item.max_tokens;
        let temperature = item.temperature.map(|t| t as f64);
        let enabled = if item.enabled { 1i32 } else { 0i32 };
        let is_default = if item.is_default { 1i32 } else { 0i32 };
        let created_at = item.created_at;
        let updated_at = item.updated_at;

        self.conn.with_connection(|conn| {
            conn.execute(
                "INSERT INTO llm_providers (id, name, provider_type, api_key, api_base, api_version, extra_headers, proxy, reasoning_effort, api_mode, model, models, max_tokens, temperature, enabled, is_default, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
                params![id, name, provider_type, api_key, api_base, api_version, extra_headers, proxy, reasoning_effort, api_mode, model, models_json, max_tokens, temperature, enabled, is_default, created_at, updated_at],
            )?;
            Ok(())
        })?;

        Ok(0)
    }

    fn update(&self, item: &Self::Entity) -> Result<()> {
        let id = item.id;
        let name = item.name.clone();
        let provider_type = item.provider_type.as_str().to_string();
        let api_key = protect_optional(item.api_key.as_deref(), Field::ProviderKey)?;
        let api_base = item.api_base.clone();
        let api_version = item.api_version.clone();
        let extra_headers = if item.extra_headers.is_empty() {
            "[]".to_owned()
        } else {
            let headers = Zeroizing::new(serde_json::to_string(&item.extra_headers)?);
            cascade::seal_setting(&headers, Field::ProviderHeaders)
                .context("Unlock the vault before saving provider headers.")?
        };
        let proxy = item
            .proxy
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let proxy = protect_optional(proxy, Field::ProviderProxy)?;
        let reasoning_effort = item
            .reasoning_effort
            .map(|effort| effort.as_str().to_string());
        let api_mode = item.api_mode.as_str().to_string();
        let model = item.model.clone();
        let models = if item.models.is_empty() && !item.model.is_empty() {
            vec![item.model.clone()]
        } else {
            item.models.clone()
        };
        let models_json = serde_json::to_string(&models).unwrap_or_else(|_| "[]".to_string());
        let max_tokens = item.max_tokens;
        let temperature = item.temperature.map(|t| t as f64);
        let enabled = if item.enabled { 1i32 } else { 0i32 };
        let is_default = if item.is_default { 1i32 } else { 0i32 };
        let updated_at = now();

        self.conn.with_connection(|conn| {
            conn.execute(
                "UPDATE llm_providers SET name = ?1, provider_type = ?2, api_key = ?3, api_base = ?4, api_version = ?5, extra_headers = ?6, proxy = ?7, reasoning_effort = ?8, api_mode = ?9, model = ?10, models = ?11, max_tokens = ?12, temperature = ?13, enabled = ?14, is_default = ?15, updated_at = ?16 WHERE id = ?17",
                params![name, provider_type, api_key, api_base, api_version, extra_headers, proxy, reasoning_effort, api_mode, model, models_json, max_tokens, temperature, enabled, is_default, updated_at, id],
            )?;
            Ok(())
        })
    }

    fn delete(&self, id: i64) -> Result<()> {
        self.conn.with_connection(|conn| {
            conn.execute("DELETE FROM llm_providers WHERE id = ?1", params![id])?;
            Ok(())
        })
    }

    fn get(&self, id: i64) -> Result<Option<Self::Entity>> {
        self.conn.with_connection(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, provider_type, api_key, api_base, api_version, extra_headers, proxy, reasoning_effort, api_mode, model, models, max_tokens, temperature, enabled, is_default, created_at, updated_at FROM llm_providers WHERE id = ?1",
            )?;
            let mut rows = stmt.query(params![id])?;
            if let Some(row) = rows.next()? {
                let config_row = ProviderConfigRow::from_row(row)?;
                Ok(Some(config_row.try_into()?))
            } else {
                Ok(None)
            }
        })
    }

    fn list(&self) -> Result<Vec<Self::Entity>> {
        self.conn.with_connection(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, provider_type, api_key, api_base, api_version, extra_headers, proxy, reasoning_effort, api_mode, model, models, max_tokens, temperature, enabled, is_default, created_at, updated_at FROM llm_providers ORDER BY created_at DESC",
            )?;
            let rows = stmt.query_map([], |row| ProviderConfigRow::from_row(row))?;
            let mut results = Vec::new();
            for row in rows {
                results.push(row?.try_into()?);
            }
            Ok(results)
        })
    }

    fn count(&self) -> Result<i64> {
        self.conn.with_connection(|conn| {
            let count: i64 =
                conn.query_row("SELECT COUNT(*) FROM llm_providers", [], |row| row.get(0))?;
            Ok(count)
        })
    }

    fn exists(&self, id: i64) -> Result<bool> {
        self.conn.with_connection(|conn| {
            let exists: i64 = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM llm_providers WHERE id = ?1)",
                params![id],
                |row| row.get(0),
            )?;
            Ok(exists == 1)
        })
    }
}

pub fn init(cx: &mut App) {
    let storage_state = cx.global::<GlobalStorageState>();
    let storage = storage_state.storage.clone();

    let conn = storage.connection();
    let provider_repo = ProviderRepository::new(conn.clone());
    let session_repo = SessionRepository::new(conn.clone());
    let message_repo = MessageRepository::new(conn.clone());
    let agent_usage_repo = crate::llm::usage_history::AgentUsageRepository::new(conn.clone());
    let composer_draft_repo =
        crate::llm::composer_draft::ComposerDraftRepository::new(conn.clone());
    let agent_session_repo = AgentSessionRepository::new(conn);

    storage.register(provider_repo);
    storage.register(session_repo);
    storage.register(message_repo);
    storage.register(agent_session_repo);
    storage.register(agent_usage_repo);
    storage.register(composer_draft_repo);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::migration::run_migrations;

    #[test]
    fn provider_config_row_with_empty_model_keeps_models_untouched() {
        let row = ProviderConfigRow {
            id: 1,
            name: "my-openai".into(),
            provider_type: ProviderType::OpenAI.as_str().to_string(),
            api_key: None,
            api_base: None,
            api_version: None,
            extra_headers: None,
            proxy: None,
            reasoning_effort: None,
            api_mode: None,
            model: String::new(),
            models: Some(serde_json::to_string(&["qwen-max", "deepseek-v3"]).unwrap()),
            max_tokens: None,
            temperature: None,
            enabled: 1,
            is_default: 0,
            created_at: 0,
            updated_at: 0,
        };
        let config = ProviderConfig::try_from(row).unwrap();
        assert!(config.model.is_empty());
        assert_eq!(config.models, vec!["qwen-max", "deepseek-v3"]);
    }

    #[test]
    fn provider_config_row_with_empty_model_and_no_models_stays_empty() {
        let row = ProviderConfigRow {
            id: 1,
            name: "my-openai".into(),
            provider_type: ProviderType::OpenAI.as_str().to_string(),
            api_key: None,
            api_base: None,
            api_version: None,
            extra_headers: None,
            proxy: None,
            reasoning_effort: None,
            api_mode: None,
            model: String::new(),
            models: None,
            max_tokens: None,
            temperature: None,
            enabled: 1,
            is_default: 0,
            created_at: 0,
            updated_at: 0,
        };
        let config = ProviderConfig::try_from(row).unwrap();
        assert!(config.model.is_empty());
        assert!(config.models.is_empty());
    }

    #[test]
    fn provider_config_row_round_trips_extra_headers() {
        let headers = vec![
            ("x-opencode-session".to_string(), "ses_test".to_string()),
            ("User-Agent".to_string(), "custom-agent".to_string()),
        ];
        let row = ProviderConfigRow {
            id: 1,
            name: "opencode-go".into(),
            provider_type: ProviderType::OpenAICompatible.as_str().to_string(),
            api_key: Some("sk-test".into()),
            api_base: Some("https://opencode.ai/inference/go/openai/v1".into()),
            api_version: None,
            extra_headers: Some(serde_json::to_string(&headers).unwrap()),
            proxy: None,
            reasoning_effort: None,
            api_mode: None,
            model: "deepseek-v4.1-flash".into(),
            models: None,
            max_tokens: None,
            temperature: None,
            enabled: 1,
            is_default: 0,
            created_at: 0,
            updated_at: 0,
        };

        let config = ProviderConfig::try_from(row).unwrap();
        assert_eq!(headers, config.extra_headers);
    }

    #[test]
    fn malformed_stored_extra_headers_fall_back_to_empty() {
        let row = ProviderConfigRow {
            id: 1,
            name: "custom".into(),
            provider_type: ProviderType::OpenAICompatible.as_str().to_string(),
            api_key: Some("sk-test".into()),
            api_base: Some("https://llm.example.com/v1".into()),
            api_version: None,
            extra_headers: Some("not-json".into()),
            proxy: None,
            reasoning_effort: None,
            api_mode: None,
            model: "custom-model".into(),
            models: None,
            max_tokens: None,
            temperature: None,
            enabled: 1,
            is_default: 0,
            created_at: 0,
            updated_at: 0,
        };

        let config = ProviderConfig::try_from(row).unwrap();
        assert!(config.extra_headers.is_empty());
    }

    #[test]
    fn provider_secrets_require_an_unlocked_vault_and_rotate_together() {
        use crate::crypto;
        let _guard = crypto::crypto_test_lock()
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        crypto::clear_in_memory_master_key_for_tests();
        let temp = tempfile::tempdir().unwrap();
        let db = SqliteConnection::open_with_pool_size(temp.path().join("profiles.db"), 1).unwrap();
        db.with_connection(run_migrations).unwrap();
        let repository = ProviderRepository::new(db.clone());
        let mut config = ProviderConfig {
            id: 721,
            name: "unit test".to_owned(),
            provider_type: ProviderType::OpenAI,
            api_key: Some("demo-provider-key".to_owned()),
            extra_headers: vec![("X-Test".to_owned(), "header-secret".to_owned())],
            proxy: Some("http://test:demo-proxy@localhost:8123".to_owned()),
            ..Default::default()
        };
        assert!(repository.insert(&mut config).is_err());
        assert_eq!(repository.count().unwrap(), 0);
        crypto::set_master_key_for_session("first-local-key").unwrap();
        repository.insert(&mut config).unwrap();
        let stored = || {
            db.with_connection(|conn| {
                Ok(conn.query_row(
                    "SELECT api_key, extra_headers, proxy FROM llm_providers WHERE id = 721",
                    [],
                    |row| Ok([row.get::<_, String>(0)?, row.get(1)?, row.get(2)?]),
                )?)
            })
            .unwrap()
        };
        assert!(stored().iter().all(|s| s.starts_with("ENC:C1:")));
        let first = stored();
        let fetched = repository.get(721).unwrap().unwrap();
        assert_eq!(fetched.api_key, config.api_key);
        assert_eq!(fetched.extra_headers, config.extra_headers);
        assert_eq!(fetched.proxy, config.proxy);
        crypto::clear_in_memory_master_key_for_tests();
        assert!(repository.get(721).is_err());
        assert!(repository.update(&config).is_err());
        assert_eq!(first, stored());
        crate::storage::re_encrypt_secrets(&db, "first-local-key", "next-local-key").unwrap();
        crypto::set_master_key_for_session("next-local-key").unwrap();
        assert_ne!(first, stored());
        assert_eq!(
            repository.get(721).unwrap().unwrap().api_key,
            config.api_key
        );
        db.with_connection(|c| {
            c.execute("UPDATE llm_providers SET api_key = proxy WHERE id=721", [])?;
            Ok(())
        })
        .unwrap();
        assert!(repository.get(721).is_err());
        assert!(crate::storage::re_encrypt_secrets(&db, "next-local-key", "three").is_err());
        crypto::clear_in_memory_master_key_for_tests();
    }

    #[test]
    fn provider_repository_round_trips_extra_headers_after_migration() {
        let _guard = crate::crypto::crypto_test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::crypto::set_master_key_for_session("example-profile-key").unwrap();
        let temp = tempfile::tempdir().expect("temp dir");
        let connection = SqliteConnection::open_with_pool_size(temp.path().join("providers.db"), 1)
            .expect("open sqlite");
        connection
            .with_connection(run_migrations)
            .expect("run migrations");
        let repository = ProviderRepository::new(connection);
        let headers = vec![
            ("x-opencode-session".to_string(), "ses_test".to_string()),
            ("User-Agent".to_string(), "opencode-optinel".to_string()),
        ];
        let mut config = ProviderConfig {
            id: 42,
            name: "opencode-go".to_string(),
            provider_type: ProviderType::OpenAICompatible,
            api_key: Some("sk-test".to_string()),
            api_base: Some("https://opencode.ai/inference/go/openai/v1".to_string()),
            extra_headers: headers.clone(),
            model: "deepseek-v4.1-flash".to_string(),
            models: vec!["deepseek-v4.1-flash".to_string()],
            enabled: true,
            created_at: 1,
            updated_at: 1,
            ..Default::default()
        };

        repository.insert(&mut config).expect("insert provider");
        let stored = repository
            .get(config.id)
            .expect("load provider")
            .expect("provider exists");

        assert_eq!(headers, stored.extra_headers);
    }

    #[test]
    fn provider_repository_round_trips_reasoning_effort_after_migration() {
        let _guard = crate::crypto::crypto_test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::crypto::set_master_key_for_session("example-profile-key").unwrap();
        let temp = tempfile::tempdir().expect("temp dir");
        let connection = SqliteConnection::open_with_pool_size(temp.path().join("providers.db"), 1)
            .expect("open sqlite");
        connection
            .with_connection(run_migrations)
            .expect("run migrations");
        let repository = ProviderRepository::new(connection);
        let mut config = ProviderConfig {
            id: 43,
            name: "reasoning".to_string(),
            provider_type: ProviderType::OpenAICompatible,
            api_key: Some("sk-test".to_string()),
            model: "gpt-5.5".to_string(),
            models: vec!["gpt-5.5".to_string()],
            reasoning_effort: Some(ReasoningEffort::High),
            enabled: true,
            created_at: 1,
            updated_at: 1,
            ..Default::default()
        };

        repository.insert(&mut config).expect("insert provider");
        let stored = repository
            .get(config.id)
            .expect("load provider")
            .expect("provider exists");
        assert_eq!(Some(ReasoningEffort::High), stored.reasoning_effort);

        config.reasoning_effort = None;
        repository.update(&config).expect("update provider");
        let stored = repository
            .get(config.id)
            .expect("load provider")
            .expect("provider exists");
        assert_eq!(None, stored.reasoning_effort, "「自动」应存成 NULL");
    }

    #[test]
    fn provider_repository_round_trips_api_mode_after_migration() {
        let _guard = crate::crypto::crypto_test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::crypto::set_master_key_for_session("example-profile-key").unwrap();
        let temp = tempfile::tempdir().expect("temp dir");
        let connection = SqliteConnection::open_with_pool_size(temp.path().join("providers.db"), 1)
            .expect("open sqlite");
        connection
            .with_connection(run_migrations)
            .expect("run migrations");
        let repository = ProviderRepository::new(connection);
        let mut config = ProviderConfig {
            id: 45,
            name: "responses".to_string(),
            provider_type: ProviderType::OpenAICompatible,
            api_key: Some("sk-test".to_string()),
            api_base: Some("https://ark.cn-beijing.volces.com/api/v3".to_string()),
            model: "doubao-seed-2-0".to_string(),
            models: vec!["doubao-seed-2-0".to_string()],
            api_mode: ApiMode::Responses,
            enabled: true,
            created_at: 1,
            updated_at: 1,
            ..Default::default()
        };

        repository.insert(&mut config).expect("insert provider");
        let stored = repository
            .get(config.id)
            .expect("load provider")
            .expect("provider exists");
        assert_eq!(ApiMode::Responses, stored.api_mode);

        config.api_mode = ApiMode::ChatCompletions;
        repository.update(&config).expect("update provider");
        let stored = repository
            .get(config.id)
            .expect("load provider")
            .expect("provider exists");
        assert_eq!(ApiMode::ChatCompletions, stored.api_mode);
    }

    #[test]
    fn provider_repository_round_trips_provider_level_proxy() {
        let _guard = crate::crypto::crypto_test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::crypto::set_master_key_for_session("example-profile-key").unwrap();
        let temp = tempfile::tempdir().expect("temp dir");
        let connection = SqliteConnection::open_with_pool_size(temp.path().join("providers.db"), 1)
            .expect("open sqlite");
        connection
            .with_connection(run_migrations)
            .expect("run migrations");
        let repository = ProviderRepository::new(connection);
        let mut config = ProviderConfig {
            id: 44,
            name: "proxied".to_string(),
            provider_type: ProviderType::Anthropic,
            api_key: Some("sk-ant".to_string()),
            extra_headers: vec![("X-Tenant-ID".to_string(), "tenant-a".to_string())],
            model: "claude-sonnet-4-5".to_string(),
            models: vec!["claude-sonnet-4-5".to_string()],
            enabled: true,
            created_at: 1,
            updated_at: 1,
            ..Default::default()
        };

        repository.insert(&mut config).expect("insert provider");
        let stored = repository
            .get(config.id)
            .expect("load provider")
            .expect("provider exists");
        assert_eq!(None, stored.proxy, "未配置代理时存成 NULL");
        assert_eq!(
            vec![("X-Tenant-ID".to_string(), "tenant-a".to_string())],
            stored.extra_headers
        );

        config.proxy = Some("socks5://127.0.0.1:7890".to_string());
        repository.update(&config).expect("update provider");
        let stored = repository
            .get(config.id)
            .expect("load provider")
            .expect("provider exists");
        assert_eq!(Some("socks5://127.0.0.1:7890".to_string()), stored.proxy);

        config.proxy = Some("   ".to_string());
        repository.update(&config).expect("update provider");
        let stored = repository
            .get(config.id)
            .expect("load provider")
            .expect("provider exists");
        assert_eq!(None, stored.proxy, "空白代理地址按「跟随全局」处理");
    }
}
