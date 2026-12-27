//! License 错误类型

use std::fmt;

/// License 相关错误
#[derive(Debug, Clone)]
pub enum LicenseError {
    /// 未登录
    NotAuthenticated,
    /// 网络错误
    NetworkError(String),
    /// 服务端错误
    ServerError(String),
    /// 数据解析错误
    ParseError(String),
    /// 存储错误
    StorageError(String),
    /// License 已过期
    LicenseExpired,
    /// 功能未授权
    FeatureNotAuthorized(String),
    /// 离线 License 无效
    InvalidOfflineLicense(String),
    /// 离线 License 设备不匹配
    OfflineLicenseDeviceMismatch,
}

impl fmt::Display for LicenseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LicenseError::NotAuthenticated => write!(f, "Not signed in"),
            LicenseError::NetworkError(msg) => write!(f, "Network error: {}", msg),
            LicenseError::ServerError(msg) => write!(f, "Server error: {}", msg),
            LicenseError::ParseError(msg) => write!(f, "Could not parse data: {}", msg),
            LicenseError::StorageError(msg) => write!(f, "Storage error: {}", msg),
            LicenseError::LicenseExpired => write!(f, "License expired"),
            LicenseError::FeatureNotAuthorized(feature) => {
                write!(f, "Feature not licensed: {}", feature)
            }
            LicenseError::InvalidOfflineLicense(msg) => write!(f, "Invalid offline license: {}", msg),
            LicenseError::OfflineLicenseDeviceMismatch => write!(f, "Offline license belongs to another device"),
        }
    }
}

impl std::error::Error for LicenseError {}

impl From<std::io::Error> for LicenseError {
    fn from(err: std::io::Error) -> Self {
        LicenseError::StorageError(err.to_string())
    }
}

impl From<serde_json::Error> for LicenseError {
    fn from(err: serde_json::Error) -> Self {
        LicenseError::ParseError(err.to_string())
    }
}
