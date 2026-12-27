// Marketplace metadata is separate from the app's translation catalogs.
// Only change labels, never extension IDs, paths or package contents.
pub(crate) fn title(value: String) -> String {
    match value.as_str() {
        "服务器日志" => "Server Logs",
        "服务器容器" => "Server Containers",
        "加解密" => "Encryption and Decryption",
        "文本对比" => "Text Diff",
        "Hosts 编辑器" => "Hosts Editor",
        "OTP 验证码" => "One-Time Passwords",
        "活动监视器" => "System Monitor",
        "接口调试" => "API Client",
        "开发者工具" => "Developer Tools",
        "扩展能力演示" => "Extension Showcase",
        "演示面板" => "Demo Panel",
        "库表速览" => "Table Overview",
        "字段速览" => "Column Overview",
        "终端工作台" => "Terminal Workspace",
        _ => return value,
    }
    .to_owned()
}

pub(crate) fn description(value: String) -> String {
    match value.as_str() {
        "Docker 容器管理：容器、镜像、卷、网络，以及日志、进程、挂载、统计与终端等单点视图。" => return "Manage Docker containers, images, volumes and networks. View logs, processes, mounts and statistics, or open a terminal.".into(),
        "TOTP · HOTP 本地一次性验证码" => return "Generate TOTP and HOTP codes locally.".into(),
        "macOS、Linux 与 Windows 系统 Hosts 文件编辑器" => return "Edit the hosts file on macOS, Linux or Windows.".into(),
        "列终端会话、读屏幕文本、往活动终端执行命令" => return "List sessions, read screen text and send commands to the active terminal.".into(),
        "库/表/字段/索引/外键元数据，以及 20 行数据预览" => return "Browse tables, columns, indexes and foreign keys with a 20-row preview.".into(),
        "库/表/字段元数据（类型、可空、主键、默认值）" => return "Inspect databases, tables, column types, nullability, primary keys and defaults.".into(),
        "当前服务器上的 Docker 容器与 Kubernetes Pod，面板内多页签切换" => return "Browse Docker containers and Kubernetes pods on the current server.".into(),
        "扩展工程调试工作台" => return "Debug extension projects".into(),
        "最小可运行的 Navop 插件" => return "A minimal Optinel plugin".into(),
        "本机资源曲线与进程管理，不经过 SSH。" => return "Monitor local resources and manage processes without SSH.".into(),
        "演示 host.params / navop.resource.* / navop.log 的用法。" => return "Example using host.params, navop.resource.* and navop.log.".into(),
        "独立文本对比工具" => return "Compare two texts".into(),
        "索引的字段定义表：类型、index/doc_values、分析器与嵌套路径，可搜索与只看可聚合字段。" => return "Search index fields, analyzers and nested paths. Filter by aggregation support.".into(),
        "编码摘要、AES 与国密 SM 本地加解密工具" => return "Encode, hash, encrypt and decrypt locally with AES and SM algorithms.".into(),
        "读取当前服务器的日志文件，支持过滤与跟随" => return "Read, filter and follow log files on the current server.".into(),
        "连接概览与 Broker $SYS 指标、订阅管理、消息浏览、发布台与主题树。" => return "View connections and broker $SYS metrics, manage subscriptions, explore topics and publish messages.".into(),
        "集群概览、消息查询、消息发送。" => return "View clusters, search messages and send messages.".into(),
        "面板 / DB 菜单 / 能力面的端到端演示" => return "Examples of panels, database menus and capabilities".into(),
        _ => {}
    }
    let has_han = |s: &str| s.chars().any(|c| ('一'..='鿿').contains(&c));
    if let Some((prefix, english)) = value.rsplit_once("。 ") {
        if has_han(prefix)
            && !has_han(english)
            && english.starts_with(|c: char| c.is_ascii_alphabetic())
        {
            return english.to_owned();
        }
    }
    // The Teleport entry publishes its English paragraph first.
    if let Some((english, _)) = value.split_once(". 静态复合扩展") {
        if !has_han(english) && !english.is_empty() {
            return format!("{english}.");
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_complete_bilingual_descriptions_only() {
        assert_eq!(description("介绍。 详情。 One. Two.".into()), "One. Two.");
        assert_eq!(
            description("Open a terminal. 静态复合扩展，说明。".into()),
            "Open a terminal."
        );
        for value in ["English only.", "单语。", "Example: 中文.txt", ""] {
            assert_eq!(description(value.into()), value);
        }
    }

    #[test]
    fn preserves_unknown_names() {
        assert_eq!(title("服务器日志".into()), "Server Logs");
        assert_eq!(title("Custom Plugin".into()), "Custom Plugin");
    }
}
