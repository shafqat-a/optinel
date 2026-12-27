//! 团队管理错误文案
//!
//! 团队管理接口（RPC `create_team_with_owner` / `add_team_member_by_email` /
//! `update_team_member_role` / `remove_team_member` 等）在权限不足或参数不合法
//! 时用 `RAISE EXCEPTION` 抛出英文原文，UI 需要把它们映射成人话。

use crate::cloud_sync::client::CloudApiError;

/// 登录态失效的统一文案
const NOT_LOGGED_IN_MESSAGE: &str = "Your session expired. Sign in again.";

/// Server messages mapped to user-facing English.
///
/// 原文来自线上函数体（`RAISE EXCEPTION '<原文>'`），必须逐字匹配；
/// 历史措辞（如 "website console"）也一并映射成桌面端能读懂的表述。
const TEAM_ADMIN_ERROR_MESSAGES: &[(&str, &str)] = &[
    (
        "User does not exist. Ask them to sign in first.",
        "No account uses this email address. Ask the person to sign in to Optinel first.",
    ),
    ("Only owners can add owners", "Only team owners can add other owners."),
    (
        "Only owners can manage owners",
        "Only team owners can manage other owners.",
    ),
    (
        "Only owners can assign owners",
        "Only team owners can assign the owner role.",
    ),
    (
        "Only owners can remove admins",
        "Only team owners can remove administrators.",
    ),
    (
        "Owners cannot be removed from the website console",
        "Change the owner's role before removing them from the team.",
    ),
    (
        "Owners cannot change their own role",
        "Transfer ownership before removing your own owner role.",
    ),
    ("Insufficient team permissions", "Your role does not allow this action."),
    ("Team membership required", "You are not a member of this team."),
    ("Authentication required", NOT_LOGGED_IN_MESSAGE),
    ("Invalid team role", "Invalid team role"),
    ("Email is required", "Enter an email address."),
];

/// Present team administration errors in plain English.
///
/// Keep the original server message if it has no matching translation.
pub fn team_admin_error_message(error: &CloudApiError) -> String {
    if matches!(error, CloudApiError::NotAuthenticated) {
        return NOT_LOGGED_IN_MESSAGE.to_string();
    }

    let raw = error_message(error);
    let message = raw.trim();
    if message.is_empty() {
        return error.to_string();
    }

    // 先按整串匹配，避免自由文本里恰好带出关键词时误判
    if let Some((_, translated)) = TEAM_ADMIN_ERROR_MESSAGES
        .iter()
        .find(|(raw_message, _)| message.eq_ignore_ascii_case(raw_message))
    {
        return (*translated).to_string();
    }

    // 兼容被上层包装过的文案，如 "添加团队成员失败: Only owners can add owners"
    let lowered = message.to_lowercase();
    if let Some((_, translated)) = TEAM_ADMIN_ERROR_MESSAGES.iter().find(|(raw_message, _)| {
        let needle = raw_message.to_lowercase();
        lowered.contains(&needle)
    }) {
        return (*translated).to_string();
    }

    message.to_string()
}

/// 取出错误里携带的服务端原文
fn error_message(error: &CloudApiError) -> String {
    match error {
        CloudApiError::NotAuthenticated => String::new(),
        CloudApiError::AuthenticationFailed(message)
        | CloudApiError::EmailConfirmationRequired(message)
        | CloudApiError::NetworkError(message)
        | CloudApiError::ServerError(message)
        | CloudApiError::ParseError(message)
        | CloudApiError::NotFound(message)
        | CloudApiError::Conflict(message)
        | CloudApiError::Unknown(message) => message.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn translated(raw: &str) -> String {
        team_admin_error_message(&CloudApiError::ServerError(raw.to_string()))
    }

    #[test]
    fn maps_every_server_side_message() {
        for (raw, expected) in TEAM_ADMIN_ERROR_MESSAGES {
            assert_eq!(*expected, translated(raw), "原文 {} 未正确映射", raw);
        }
    }

    #[test]
    fn maps_owner_permission_messages() {
        assert_eq!(
            "Only team owners can manage other owners.",
            translated("Only owners can manage owners")
        );
        assert_eq!(
            "Only team owners can assign the owner role.",
            translated("Only owners can assign owners")
        );
        assert_eq!(
            "Only team owners can remove administrators.",
            translated("Only owners can remove admins")
        );
    }

    #[test]
    fn maps_owner_removal_with_legacy_website_wording() {
        assert_eq!(
            "Change the owner's role before removing them from the team.",
            translated("Owners cannot be removed from the website console")
        );
    }

    #[test]
    fn maps_wrapped_server_message() {
        assert_eq!(
            "Only team owners can add other owners.",
            translated("添加团队成员失败: Only owners can add owners")
        );
    }

    #[test]
    fn maps_not_authenticated_variant() {
        assert_eq!(
            NOT_LOGGED_IN_MESSAGE,
            team_admin_error_message(&CloudApiError::NotAuthenticated)
        );
    }

    #[test]
    fn keeps_conflict_message_untouched() {
        let error = CloudApiError::Conflict("当前角色没有移除成员的权限".to_string());
        assert_eq!(
            "当前角色没有移除成员的权限",
            team_admin_error_message(&error)
        );
    }

    #[test]
    fn keeps_unknown_server_message() {
        assert_eq!(
            "some unexpected failure",
            translated("some unexpected failure")
        );
    }

    #[test]
    fn falls_back_to_display_when_message_is_empty() {
        let error = CloudApiError::ServerError("   ".to_string());
        assert_eq!(error.to_string(), team_admin_error_message(&error));
    }
}
