use super::security::{
    PermissionError, PermissionKind, PermissionRisk, ValidatedPermission, invalid, is_identifier,
    path_has_escape, permission_error, valid,
};

const MAX_NET_PORT_RANGE_SPAN: u16 = 100;

pub(super) fn validate_permission(
    permission: &str,
) -> Result<ValidatedPermission, PermissionError> {
    if permission == "shell:exec" {
        // shellApp 的强制样板声明：单独存在时不授予任何能力（真正能执行什么
        // 由 `spawn:` 白名单决定，原生组件另需本权限作为 allow_process 开关），
        // 因此不再计入「敏感权限」确认清单，避免纯前端扩展被无谓弹窗。
        return Ok(valid(
            permission,
            PermissionKind::Shell,
            PermissionRisk::Normal,
        ));
    }
    if permission.starts_with("fs:") {
        return validate_fs_permission(permission);
    }
    if permission.starts_with("net:") {
        return validate_net_permission(permission);
    }
    if permission.starts_with("spawn:") {
        return validate_spawn_permission(permission);
    }
    if permission.starts_with("secrets:") {
        return validate_secret_permission(permission);
    }
    if permission.starts_with("db:") {
        return validate_db_permission(permission);
    }
    if permission.starts_with("ui:") {
        return validate_ui_permission(permission);
    }
    validate_host_permission(permission)
}

fn validate_fs_permission(permission: &str) -> Result<ValidatedPermission, PermissionError> {
    let Some(path) = permission
        .strip_prefix("fs:read:")
        .or_else(|| permission.strip_prefix("fs:write:"))
    else {
        return invalid(
            permission,
            "File permissions must use fs:read:<path> or fs:write:<path>",
        );
    };
    if path == "*" || path == "/" {
        return invalid(permission, "File permissions cannot use wildcards or drive roots");
    }
    if path_has_escape(path) {
        return invalid(permission, "File paths cannot traverse parent directories");
    }
    let allowed = path == "~"
        || path.starts_with("~/")
        || windows_env_path_prefix(path).is_some()
        || path.starts_with('/')
        || path == "${task.workspace}"
        || path == "${user_pick}"
        || path == "${pluginDir}"
        || path.starts_with("${pluginDir}/");
    if !allowed {
        return invalid(permission, "File paths must be absolute or start with ~/ or an allowed variable");
    }
    // shell 工具扩展会声明 ${pluginDir} 内读写自身数据；绝对路径写入
    //（如 /etc/hosts）本身就该在安装审批里以 High 呈现。
    let in_plugin_dir = path == "${pluginDir}" || path.starts_with("${pluginDir}/");
    let risk = if permission.starts_with("fs:write:") && !in_plugin_dir {
        PermissionRisk::High
    } else if path == "~" {
        PermissionRisk::High
    } else {
        PermissionRisk::Normal
    };
    Ok(valid(permission, PermissionKind::FileSystem, risk))
}

fn windows_env_path_prefix(path: &str) -> Option<&str> {
    let rest = path.strip_prefix('%')?;
    let end = rest.find('%')?;
    let name = &rest[..end];
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_')
    {
        return None;
    }
    let tail = &rest[end + 1..];
    if tail.starts_with('/') || tail.starts_with('\\') {
        Some(name)
    } else {
        None
    }
}

fn validate_net_permission(permission: &str) -> Result<ValidatedPermission, PermissionError> {
    if let Some(path) = permission.strip_prefix("net:unix:") {
        if path == "/" || path == "*" || path_has_escape(path) {
            return invalid(permission, "Unix socket paths cannot use a root directory, wildcards or parent traversal");
        }
        if !path.starts_with('/') && !path.starts_with("~/") {
            return invalid(permission, "Unix socket paths must be absolute or start with ~/");
        }
        return Ok(valid(
            permission,
            PermissionKind::Network,
            PermissionRisk::High,
        ));
    }
    let parts = permission.split(':').collect::<Vec<_>>();
    if parts.len() != 4 || !matches!(parts[1], "tcp" | "udp") {
        return invalid(permission, "Network permissions must use net:tcp:<host>:<port-range>");
    }
    let host = parts[2];
    let port_range = parts[3];
    if host.is_empty() || port_range == "*" {
        return invalid(permission, "The network host is required and the port cannot use wildcards");
    }
    let span = parse_port_range(port_range)
        .ok_or_else(|| permission_error(permission, "Invalid port range"))?;
    if span > MAX_NET_PORT_RANGE_SPAN {
        return invalid(permission, "The port range cannot span more than 100 ports");
    }
    let risk = if host == "*" {
        PermissionRisk::High
    } else {
        PermissionRisk::Normal
    };
    Ok(valid(permission, PermissionKind::Network, risk))
}

fn validate_spawn_permission(permission: &str) -> Result<ValidatedPermission, PermissionError> {
    let Some(path) = permission.strip_prefix("spawn:") else {
        return invalid(permission, "Process permissions must use spawn:<path>");
    };
    if path == "/" || path == "*" || path_has_escape(path) {
        return invalid(permission, "Spawn paths cannot use a root directory, wildcards or parent traversal");
    }
    let allowed = path.starts_with("./") || path.starts_with("/usr/bin/");
    if !allowed {
        return invalid(
            permission,
            "Spawn paths must be inside the extension directory or on the /usr/bin allowlist",
        );
    }
    Ok(valid(
        permission,
        PermissionKind::Spawn,
        PermissionRisk::Normal,
    ))
}

fn validate_secret_permission(permission: &str) -> Result<ValidatedPermission, PermissionError> {
    let Some(glob) = permission
        .strip_prefix("secrets:read:")
        .or_else(|| permission.strip_prefix("secrets:write:"))
    else {
        return invalid(
            permission,
            "Credential permissions must use secrets:read:<glob> or secrets:write:<glob>",
        );
    };
    if !is_valid_secret_glob(glob) {
        return invalid(permission, "Credential namespaces must use ext.key or ext.*");
    }
    Ok(valid(
        permission,
        PermissionKind::Secrets,
        PermissionRisk::Normal,
    ))
}

fn validate_db_permission(permission: &str) -> Result<ValidatedPermission, PermissionError> {
    if permission == "db:connections:list" {
        return Ok(valid(
            permission,
            PermissionKind::Database,
            PermissionRisk::Normal,
        ));
    }
    let parts = permission.split(':').collect::<Vec<_>>();
    if parts.len() != 3 || !matches!(parts[1], "read" | "write" | "schema" | "admin") {
        return invalid(
            permission,
            "Database permissions must use db:connections:list or db:<read|write|schema|admin>:<connection-id|*>",
        );
    }
    let scope = parts[2];
    if !is_valid_db_scope(scope) {
        return invalid(permission, "Database permission scopes cannot be empty or contain paths or parent traversal");
    }
    let risk = if matches!(parts[1], "write" | "schema" | "admin") {
        PermissionRisk::High
    } else {
        PermissionRisk::Normal
    };
    Ok(valid(permission, PermissionKind::Database, risk))
}

fn validate_ui_permission(permission: &str) -> Result<ValidatedPermission, PermissionError> {
    const UI_PERMISSIONS: &[&str] = &["ui:progress", "ui:notify", "ui:refresh_tree"];
    if UI_PERMISSIONS.contains(&permission) {
        return Ok(valid(
            permission,
            PermissionKind::Ui,
            PermissionRisk::Normal,
        ));
    }
    invalid(permission, "Unknown UI permission")
}

fn validate_host_permission(permission: &str) -> Result<ValidatedPermission, PermissionError> {
    const HOST_PERMISSIONS: &[&str] = &[
        "notifications:show",
        "host:ssh_tunnel",
        "host:open_browser",
        "host:clipboard:read",
        "host:clipboard:write",
    ];
    if HOST_PERMISSIONS.contains(&permission) {
        return Ok(valid(
            permission,
            PermissionKind::Host,
            PermissionRisk::Normal,
        ));
    }
    invalid(permission, "Unknown permission")
}

fn parse_port_range(port_range: &str) -> Option<u16> {
    let (start, end) = match port_range.split_once('-') {
        Some((start, end)) => (start.parse::<u16>().ok()?, end.parse::<u16>().ok()?),
        None => {
            let port = port_range.parse::<u16>().ok()?;
            (port, port)
        }
    };
    if start == 0 || end == 0 || end < start {
        return None;
    }
    Some(end - start + 1)
}

fn is_valid_secret_glob(glob: &str) -> bool {
    let Some((namespace, key)) = glob.split_once('.') else {
        return false;
    };
    is_identifier(namespace) && (key == "*" || is_identifier(key))
}

fn is_valid_db_scope(scope: &str) -> bool {
    !(scope.is_empty()
        || scope == "."
        || scope == ".."
        || scope.contains('/')
        || scope.contains('\\')
        || path_has_escape(scope))
}

#[cfg(test)]
mod tests {
    use super::{PermissionRisk, validate_permission};

    #[test]
    fn secret_permission_allows_termius_localkey_scope() {
        let permission = validate_permission("secrets:read:termius.localkey").unwrap();

        assert_eq!(permission.raw, "secrets:read:termius.localkey");
    }

    #[test]
    fn fs_write_outside_plugin_dir_is_high_risk() {
        let permission = validate_permission("fs:write:/etc/hosts").unwrap();
        assert_eq!(permission.risk, PermissionRisk::High);
    }

    #[test]
    fn fs_write_inside_plugin_dir_is_normal_risk() {
        let permission = validate_permission("fs:write:${pluginDir}/data").unwrap();
        assert_eq!(permission.risk, PermissionRisk::Normal);
    }

    #[test]
    fn fs_read_plugin_dir_is_allowed() {
        let permission = validate_permission("fs:read:${pluginDir}/assets").unwrap();
        assert_eq!(permission.risk, PermissionRisk::Normal);
    }
}
