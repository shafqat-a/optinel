/// 转发链路各环节统一使用的错误类型。
pub type X11Result<T> = Result<T, X11Error>;

#[derive(Debug, thiserror::Error, Eq, PartialEq)]
pub enum X11Error {
    #[error("Local DISPLAY not found. Check that an X server is installed and running.")]
    DisplayNotFound,
    #[error("Could not parse DISPLAY: {0}")]
    DisplayMalformed(String),
    #[error("Display number {0} does not map to a valid TCP port")]
    DisplayPortOverflow(u16),
    #[error("Could not read Xauthority file: {0}")]
    AuthorityUnreadable(String),
    #[error("Truncated Xauthority record")]
    AuthorityTruncated,
    #[error("Xauthority has no MIT-MAGIC-COOKIE-1 record for this DISPLAY")]
    AuthorityNoMatch,
    #[error("Invalid cookie data: {0}")]
    CookieMalformed(String),
    #[error("Unknown X11 authentication protocol: {0}")]
    UnknownAuthName(String),
    #[error("Invalid byte order marker in setup packet: {0:#04x}")]
    BadByteOrderMark(u8),
    #[error("Truncated setup packet")]
    SetupTruncated,
    #[error("Setup authentication data exceeds the {0}-byte limit")]
    SetupOversized(usize),
    #[error("The remote cookie failed verification")]
    CookieRejected,
    #[error("X11 setup health check timed out")]
    ProbeTimeout,
    #[error("X11 setup health check I/O failed: {0}")]
    ProbeIo(String),
    #[error("X11 setup health check rejected: {0}")]
    ProbeRejected(String),
}
