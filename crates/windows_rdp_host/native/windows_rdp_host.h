#pragma once

#include <stddef.h>
#include <stdint.h>

#define OPTINEL_RDP_ABI_VERSION UINT32_C(1)
#define OPTINEL_RDP_CREATE_WITH_PARENT_ABI_VERSION UINT32_C(1)
#define OPTINEL_RDP_SESSION_DISPLAY_SETTINGS_ABI_VERSION UINT32_C(1)
#define OPTINEL_RDP_PRESENTATION_STATE_ABI_VERSION UINT32_C(1)

typedef struct NativeRdpHost NativeRdpHost;

typedef int32_t OptinelRdpResult;

#define OPTINEL_RDP_RESULT_OK INT32_C(0)
#define OPTINEL_RDP_RESULT_INVALID_ARGUMENT INT32_C(1)
#define OPTINEL_RDP_RESULT_ABI_MISMATCH INT32_C(2)
#define OPTINEL_RDP_RESULT_ALLOCATION_FAILED INT32_C(3)
#define OPTINEL_RDP_RESULT_INTERNAL_ERROR INT32_C(4)
#define OPTINEL_RDP_RESULT_UNAVAILABLE INT32_C(5)
#define OPTINEL_RDP_RESULT_WRONG_THREAD INT32_C(6)
#define OPTINEL_RDP_RESULT_CALLBACK_IN_FLIGHT INT32_C(7)
#define OPTINEL_RDP_RESULT_INVALID_STATE INT32_C(8)
/*
 * The native child window is live but the ActiveX drawing window has not been
 * positioned inside the host subtree yet. The connection may still complete;
 * callers should re-synchronize bounds after the next LoginComplete/Reconnected
 * event instead of treating this as a terminal failure.
 */
#define OPTINEL_RDP_RESULT_PRESENTATION_INCOMPLETE INT32_C(9)
#define OPTINEL_RDP_MAX_HOST_UTF16_CODE_UNITS UINT32_C(255)
#define OPTINEL_RDP_LAST_ERROR_LEGACY_SIZE UINT32_C(24)
#if INTPTR_MAX == INT64_MAX
#define OPTINEL_RDP_CREDENTIAL_LEGACY_SIZE UINT32_C(48)
#define OPTINEL_RDP_CONNECTION_LEGACY_SIZE UINT32_C(48)
#elif INTPTR_MAX == INT32_MAX
#define OPTINEL_RDP_CREDENTIAL_LEGACY_SIZE UINT32_C(28)
#define OPTINEL_RDP_CONNECTION_LEGACY_SIZE UINT32_C(36)
#else
#error Unsupported pointer width for the Windows RDP ABI
#endif

#define OPTINEL_RDP_CREATE_STAGE_NONE UINT32_C(0)
#define OPTINEL_RDP_CREATE_STAGE_OLE_INITIALIZE UINT32_C(1)
#define OPTINEL_RDP_CREATE_STAGE_ATL_AX_WIN_INIT UINT32_C(2)
#define OPTINEL_RDP_CREATE_STAGE_CREATE_WINDOW UINT32_C(3)
#define OPTINEL_RDP_CREATE_STAGE_CREATE_CONTROL UINT32_C(4)
#define OPTINEL_RDP_CREATE_STAGE_QUERY_CLIENT UINT32_C(5)
#define OPTINEL_RDP_CREATE_STAGE_QUERY_NON_SCRIPTABLE UINT32_C(6)
#define OPTINEL_RDP_CREATE_STAGE_SET_PARENT UINT32_C(7)
#define OPTINEL_RDP_CREATE_STAGE_EVENT_SUBSCRIPTION UINT32_C(8)
#define OPTINEL_RDP_CREATE_STAGE_EXCEPTION UINT32_C(9)

/*
 * Append-only native operation stages. Keep the creation-stage values above
 * stable because they are already part of the diagnostic ABI.
 */
#define OPTINEL_RDP_STAGE_CONNECT_GET_CONNECTED UINT32_C(10)
#define OPTINEL_RDP_STAGE_CONNECT_SET_SERVER UINT32_C(11)
#define OPTINEL_RDP_STAGE_CONNECT_GET_ADVANCED_SETTINGS UINT32_C(12)
#define OPTINEL_RDP_STAGE_CONNECT_SET_RDP_PORT UINT32_C(13)
#define OPTINEL_RDP_STAGE_CONNECT_POLICY UINT32_C(14)
#define OPTINEL_RDP_STAGE_CONNECT_SET_DESKTOP_WIDTH UINT32_C(15)
#define OPTINEL_RDP_STAGE_CONNECT_SET_DESKTOP_HEIGHT UINT32_C(16)
#define OPTINEL_RDP_STAGE_CONNECT_SET_COLOR_DEPTH UINT32_C(17)
#define OPTINEL_RDP_STAGE_CONNECT_INVOKE UINT32_C(18)
#define OPTINEL_RDP_STAGE_CONNECT_DISPLAY_DESKTOP_SCALE_FACTOR UINT32_C(19)
#define OPTINEL_RDP_STAGE_CONNECT_DISPLAY_DEVICE_SCALE_FACTOR UINT32_C(20)

/*
 * Versioned structs accept struct_size values greater than or equal to the
 * current layout. Implementations access only the known prefix, preserve an
 * output struct's caller-provided size, and leave unknown trailing fields
 * untouched.
 */
typedef struct OptinelRdpProbeOptions {
    uint32_t struct_size;
    uint32_t abi_version;
} OptinelRdpProbeOptions;

typedef struct OptinelRdpProbeResult {
    uint32_t struct_size;
    uint32_t abi_version;
    uint32_t available;
    uint32_t reserved;
} OptinelRdpProbeResult;

/*
 * Synchronous native diagnostics preserve the stable OptinelRdpResult together
 * with an optional raw signed HRESULT, a numeric native operation stage, and an
 * optional raw Win32 error code. No native text or connection secrets cross
 * this ABI. has_hresult and has_win32_code are exactly 0 or 1, and reserved is
 * always zero.
 *
 * The first OPTINEL_RDP_LAST_ERROR_LEGACY_SIZE bytes are the stable legacy
 * prefix. New implementations accept that prefix and write extension fields
 * only when the caller-provided struct_size includes them.
 */
typedef struct OptinelRdpLastError {
    uint32_t struct_size;
    uint32_t abi_version;
    int32_t result;
    int32_t hresult;
    uint32_t has_hresult;
    uint32_t reserved;
    uint32_t stage;
    uint32_t win32_code;
    uint32_t has_win32_code;
} OptinelRdpLastError;

typedef struct OptinelRdpCreateOptions {
    uint32_t struct_size;
    uint32_t abi_version;
    uint32_t generation_low;
    uint32_t generation_high;
} OptinelRdpCreateOptions;

/*
 * host is borrowed UTF-16 data for optinel_rdp_connect only. It is not
 * NUL-terminated, so len is authoritative. The native implementation scans
 * exactly len code units, copies the endpoint into a temporary COM string, and
 * does not retain data after the call returns.
 */
typedef struct OptinelRdpBorrowedUtf16 {
    const uint16_t* data;
    uint32_t len;
} OptinelRdpBorrowedUtf16;

/*
 * Connection flags are a versioned bitmask. When the audio playback disabled
 * bit is clear, remote audio is redirected to the local computer. When it is
 * set, remote audio playback is disabled. Any unknown connection flag causes
 * optinel_rdp_connect to return OPTINEL_RDP_RESULT_INVALID_ARGUMENT.
 */
#define OPTINEL_RDP_CONNECTION_FLAG_AUDIO_PLAYBACK_DISABLED UINT32_C(1)
#define OPTINEL_RDP_CONNECTION_FLAGS_KNOWN \
    OPTINEL_RDP_CONNECTION_FLAG_AUDIO_PLAYBACK_DISABLED

/*
 * Append-only connection policy constants. Numeric enum values are part of
 * the C ABI and must remain synchronized with the Rust ffi module.
 */
#define OPTINEL_RDP_DISPLAY_MODE_DYNAMIC UINT32_C(0)
#define OPTINEL_RDP_DISPLAY_MODE_FIXED UINT32_C(1)
#define OPTINEL_RDP_DISPLAY_FLAG_SMART_SIZING (UINT32_C(1) << 0)
#define OPTINEL_RDP_DISPLAY_FLAG_USE_MULTIMON (UINT32_C(1) << 1)
#define OPTINEL_RDP_DISPLAY_FLAG_SPAN_MONITORS (UINT32_C(1) << 2)
#define OPTINEL_RDP_DISPLAY_FLAGS_KNOWN \
    (OPTINEL_RDP_DISPLAY_FLAG_SMART_SIZING | \
     OPTINEL_RDP_DISPLAY_FLAG_USE_MULTIMON | \
     OPTINEL_RDP_DISPLAY_FLAG_SPAN_MONITORS)

#define OPTINEL_RDP_RESOURCE_FLAG_CLIPBOARD (UINT32_C(1) << 0)
#define OPTINEL_RDP_RESOURCE_FLAG_DRIVES (UINT32_C(1) << 1)
#define OPTINEL_RDP_RESOURCE_FLAG_DYNAMIC_DRIVES (UINT32_C(1) << 2)
#define OPTINEL_RDP_RESOURCE_FLAG_DYNAMIC_DEVICES (UINT32_C(1) << 3)
#define OPTINEL_RDP_RESOURCE_FLAG_PRINTERS (UINT32_C(1) << 4)
#define OPTINEL_RDP_RESOURCE_FLAG_SERIAL_PORTS (UINT32_C(1) << 5)
#define OPTINEL_RDP_RESOURCE_FLAG_SMART_CARDS (UINT32_C(1) << 6)
#define OPTINEL_RDP_RESOURCE_FLAG_CAMERAS (UINT32_C(1) << 7)
#define OPTINEL_RDP_RESOURCE_FLAG_MICROPHONES (UINT32_C(1) << 8)
#define OPTINEL_RDP_RESOURCE_FLAG_POS_DEVICES (UINT32_C(1) << 9)
#define OPTINEL_RDP_RESOURCE_FLAGS_KNOWN \
    (OPTINEL_RDP_RESOURCE_FLAG_CLIPBOARD | \
     OPTINEL_RDP_RESOURCE_FLAG_DRIVES | \
     OPTINEL_RDP_RESOURCE_FLAG_DYNAMIC_DRIVES | \
     OPTINEL_RDP_RESOURCE_FLAG_DYNAMIC_DEVICES | \
     OPTINEL_RDP_RESOURCE_FLAG_PRINTERS | \
     OPTINEL_RDP_RESOURCE_FLAG_SERIAL_PORTS | \
     OPTINEL_RDP_RESOURCE_FLAG_SMART_CARDS | \
     OPTINEL_RDP_RESOURCE_FLAG_CAMERAS | \
     OPTINEL_RDP_RESOURCE_FLAG_MICROPHONES | \
     OPTINEL_RDP_RESOURCE_FLAG_POS_DEVICES)

#define OPTINEL_RDP_AUDIO_MODE_LOCAL UINT32_C(0)
#define OPTINEL_RDP_AUDIO_MODE_REMOTE UINT32_C(1)
#define OPTINEL_RDP_AUDIO_MODE_DISABLED UINT32_C(2)
#define OPTINEL_RDP_AUDIO_QUALITY_DYNAMIC UINT32_C(0)
#define OPTINEL_RDP_AUDIO_QUALITY_MEDIUM UINT32_C(1)
#define OPTINEL_RDP_AUDIO_QUALITY_HIGH UINT32_C(2)
#define OPTINEL_RDP_AUDIO_FLAG_CAPTURE (UINT32_C(1) << 0)
#define OPTINEL_RDP_AUDIO_FLAGS_KNOWN OPTINEL_RDP_AUDIO_FLAG_CAPTURE

#define OPTINEL_RDP_KEYBOARD_HOOK_LOCAL UINT32_C(0)
#define OPTINEL_RDP_KEYBOARD_HOOK_REMOTE UINT32_C(1)
#define OPTINEL_RDP_KEYBOARD_HOOK_FULLSCREEN UINT32_C(2)
#define OPTINEL_RDP_INPUT_FLAG_ENABLE_WINDOWS_KEY (UINT32_C(1) << 0)
#define OPTINEL_RDP_INPUT_FLAG_GRAB_FOCUS_ON_CONNECT (UINT32_C(1) << 1)
#define OPTINEL_RDP_INPUT_FLAGS_KNOWN \
    (OPTINEL_RDP_INPUT_FLAG_ENABLE_WINDOWS_KEY | \
     OPTINEL_RDP_INPUT_FLAG_GRAB_FOCUS_ON_CONNECT)

#define OPTINEL_RDP_PERFORMANCE_PRESET_AUTO UINT32_C(0)
#define OPTINEL_RDP_PERFORMANCE_PRESET_MODEM UINT32_C(1)
#define OPTINEL_RDP_PERFORMANCE_PRESET_BROADBAND_LOW UINT32_C(2)
#define OPTINEL_RDP_PERFORMANCE_PRESET_SATELLITE UINT32_C(3)
#define OPTINEL_RDP_PERFORMANCE_PRESET_LAN UINT32_C(4)
#define OPTINEL_RDP_PERFORMANCE_FLAG_WALLPAPER (UINT32_C(1) << 0)
#define OPTINEL_RDP_PERFORMANCE_FLAG_FULL_WINDOW_DRAG (UINT32_C(1) << 1)
#define OPTINEL_RDP_PERFORMANCE_FLAG_MENU_ANIMATIONS (UINT32_C(1) << 2)
#define OPTINEL_RDP_PERFORMANCE_FLAG_THEMES (UINT32_C(1) << 3)
#define OPTINEL_RDP_PERFORMANCE_FLAG_CURSOR_SHADOW (UINT32_C(1) << 4)
#define OPTINEL_RDP_PERFORMANCE_FLAG_CURSOR_SETTINGS (UINT32_C(1) << 5)
#define OPTINEL_RDP_PERFORMANCE_FLAG_FONT_SMOOTHING (UINT32_C(1) << 6)
#define OPTINEL_RDP_PERFORMANCE_FLAG_DESKTOP_COMPOSITION (UINT32_C(1) << 7)
#define OPTINEL_RDP_PERFORMANCE_FLAG_BITMAP_CACHE (UINT32_C(1) << 8)
#define OPTINEL_RDP_PERFORMANCE_FLAGS_KNOWN \
    (OPTINEL_RDP_PERFORMANCE_FLAG_WALLPAPER | \
     OPTINEL_RDP_PERFORMANCE_FLAG_FULL_WINDOW_DRAG | \
     OPTINEL_RDP_PERFORMANCE_FLAG_MENU_ANIMATIONS | \
     OPTINEL_RDP_PERFORMANCE_FLAG_THEMES | \
     OPTINEL_RDP_PERFORMANCE_FLAG_CURSOR_SHADOW | \
     OPTINEL_RDP_PERFORMANCE_FLAG_CURSOR_SETTINGS | \
     OPTINEL_RDP_PERFORMANCE_FLAG_FONT_SMOOTHING | \
     OPTINEL_RDP_PERFORMANCE_FLAG_DESKTOP_COMPOSITION | \
     OPTINEL_RDP_PERFORMANCE_FLAG_BITMAP_CACHE)

#define OPTINEL_RDP_NETWORK_CONNECTION_MODEM UINT32_C(0)
#define OPTINEL_RDP_NETWORK_CONNECTION_BROADBAND_LOW UINT32_C(1)
#define OPTINEL_RDP_NETWORK_CONNECTION_SATELLITE UINT32_C(2)
#define OPTINEL_RDP_NETWORK_CONNECTION_BROADBAND_HIGH UINT32_C(3)
#define OPTINEL_RDP_NETWORK_CONNECTION_WAN UINT32_C(4)
#define OPTINEL_RDP_NETWORK_CONNECTION_LAN UINT32_C(5)
#define OPTINEL_RDP_NETWORK_CONNECTION_AUTODETECT UINT32_C(6)

#define OPTINEL_RDP_SECURITY_FLAG_ENABLE_CREDSSP (UINT32_C(1) << 0)
#define OPTINEL_RDP_SECURITY_FLAG_PUBLIC_MODE (UINT32_C(1) << 1)
#define OPTINEL_RDP_SECURITY_FLAG_ENCRYPTION_ENABLED (UINT32_C(1) << 2)
#define OPTINEL_RDP_SECURITY_FLAGS_KNOWN \
    (OPTINEL_RDP_SECURITY_FLAG_ENABLE_CREDSSP | \
     OPTINEL_RDP_SECURITY_FLAG_PUBLIC_MODE | \
     OPTINEL_RDP_SECURITY_FLAG_ENCRYPTION_ENABLED)
#define OPTINEL_RDP_AUTHENTICATION_LEVEL_CONNECT UINT32_C(0)
#define OPTINEL_RDP_AUTHENTICATION_LEVEL_WARN UINT32_C(1)
#define OPTINEL_RDP_AUTHENTICATION_LEVEL_REJECT UINT32_C(2)

#define OPTINEL_RDP_GATEWAY_MODE_NONE UINT32_C(0)
#define OPTINEL_RDP_GATEWAY_MODE_EXPLICIT UINT32_C(1)
#define OPTINEL_RDP_GATEWAY_MODE_AUTO_DETECT UINT32_C(2)
#define OPTINEL_RDP_GATEWAY_FLAG_BYPASS_LOCAL (UINT32_C(1) << 0)
#define OPTINEL_RDP_GATEWAY_FLAGS_KNOWN OPTINEL_RDP_GATEWAY_FLAG_BYPASS_LOCAL
#define OPTINEL_RDP_GATEWAY_CREDENTIAL_PASSWORD UINT32_C(0)
#define OPTINEL_RDP_GATEWAY_CREDENTIAL_SMART_CARD UINT32_C(1)
#define OPTINEL_RDP_GATEWAY_CREDENTIAL_ANY UINT32_C(4)
#define OPTINEL_RDP_MAX_GATEWAY_HOST_UTF16_CODE_UNITS UINT32_C(255)

#define OPTINEL_RDP_CONNECTION_POLICY_FLAG_ADMIN_SESSION (UINT32_C(1) << 0)
#define OPTINEL_RDP_CONNECTION_POLICY_FLAG_AUTO_RECONNECT (UINT32_C(1) << 1)
#define OPTINEL_RDP_CONNECTION_POLICY_FLAGS_KNOWN \
    (OPTINEL_RDP_CONNECTION_POLICY_FLAG_ADMIN_SESSION | \
     OPTINEL_RDP_CONNECTION_POLICY_FLAG_AUTO_RECONNECT)
/*
 * Append-only reconnect policy bounds shared by the Rust facade and the native
 * validation. max_reconnect_attempts is capped at 200 so the retry dialog and
 * the MSTSC property stay within LONG range; keep_alive_seconds and
 * timeout_seconds are validated by each side against the LONG conversion they
 * feed (milliseconds for the keep-alive interval, seconds for the overall
 * connection timeout).
 */
#define OPTINEL_RDP_MAX_RECONNECT_ATTEMPTS UINT32_C(200)

/*
 * The first OPTINEL_RDP_CONNECTION_LEGACY_SIZE bytes are the stable legacy
 * prefix. legacy_reserved occupies historical tail padding and is ignored.
 * Every following field is append-only. Implementations must read only fields
 * fully covered by struct_size and use the documented current defaults for
 * missing fields. Unknown trailing bytes are ignored.
 */
typedef struct OptinelRdpConnectionOptions {
    uint32_t struct_size;
    uint32_t abi_version;
    OptinelRdpBorrowedUtf16 host;
    uint32_t port;
    int32_t desktop_width;
    int32_t desktop_height;
    int32_t color_depth;
    uint32_t flags;
    uint32_t legacy_reserved;
    uint32_t display_mode;
    uint32_t display_flags;
    uint32_t desktop_scale_factor;
    uint32_t device_scale_factor;
    uint32_t resource_flags;
    uint32_t audio_mode;
    uint32_t audio_quality;
    uint32_t audio_flags;
    uint32_t keyboard_hook_mode;
    uint32_t input_flags;
    uint32_t performance_preset;
    uint32_t performance_flags;
    uint32_t network_connection_type;
    uint32_t security_flags;
    uint32_t authentication_level;
    uint32_t gateway_mode;
    uint32_t gateway_flags;
    uint32_t gateway_credential_source;
    OptinelRdpBorrowedUtf16 gateway_hostname;
    uint32_t keep_alive_seconds;
    uint32_t timeout_seconds;
    uint32_t connection_flags;
    uint32_t max_reconnect_attempts;
} OptinelRdpConnectionOptions;

/*
 * parent_hwnd is a caller-owned, non-null, non-owning native window handle
 * passed as a pointer-sized integer. The host creates and owns only its hidden
 * child window. The caller must keep the parent window valid on the host
 * owner/UI thread until the host has been successfully destroyed;
 * optinel_rdp_destroy never destroys or otherwise takes ownership of the parent
 * window.
 */
typedef struct OptinelRdpCreateWithParentOptions {
    uint32_t struct_size;
    uint32_t abi_version;
    uint32_t generation_low;
    uint32_t generation_high;
    uintptr_t parent_hwnd;
} OptinelRdpCreateWithParentOptions;

/*
 * Bounds are expressed in the parent window's client-area physical pixels.
 * x and y may be negative; width and height must be non-negative. Zero-sized
 * bounds are valid and keep the child from presenting content.
 */
typedef struct OptinelRdpBounds {
    int32_t x;
    int32_t y;
    int32_t width;
    int32_t height;
} OptinelRdpBounds;

/*
 * Session display settings are the post-login RDP framebuffer dimensions and
 * scale factors passed to IMsRdpClient9::UpdateSessionDisplaySettings. They are
 * distinct from OptinelRdpBounds, which only positions the native child window.
 * Width, height, and scale values must be non-zero. orientation is forwarded
 * verbatim; callers currently use zero for landscape.
 */
typedef struct OptinelRdpSessionDisplaySettings {
    uint32_t struct_size;
    uint32_t abi_version;
    uint32_t desktop_width;
    uint32_t desktop_height;
    uint32_t physical_width;
    uint32_t physical_height;
    uint32_t orientation;
    uint32_t desktop_scale_factor;
    uint32_t device_scale_factor;
} OptinelRdpSessionDisplaySettings;

/*
 * Synchronous presentation-readiness snapshot for the native child window.
 * Every flag is exactly 0 or 1. The query never fails for a live host: when the
 * ActiveX resources are unavailable every flag is reported as 0. Callers
 * combine this snapshot with their own connection phase (LoginComplete /
 * Reconnected), non-zero logical bounds, and owner-window visibility before
 * deciding that the native presentation is ready.
 */
typedef struct OptinelRdpPresentationState {
    uint32_t struct_size;
    uint32_t abi_version;
    uint32_t control_hwnd_valid;
    uint32_t host_rect_nonzero;
    uint32_t control_rect_nonzero;
    uint32_t control_visible;
    uint32_t control_is_host_descendant;
    uint32_t host_visible;
} OptinelRdpPresentationState;

#define OPTINEL_RDP_EVENT_CONNECTING UINT32_C(1)
#define OPTINEL_RDP_EVENT_CONNECTED UINT32_C(2)
#define OPTINEL_RDP_EVENT_LOGIN_COMPLETE UINT32_C(3)
#define OPTINEL_RDP_EVENT_RECONNECTING UINT32_C(4)
#define OPTINEL_RDP_EVENT_RECONNECTED UINT32_C(5)
#define OPTINEL_RDP_EVENT_NETWORK_STATUS_CHANGED UINT32_C(6)
#define OPTINEL_RDP_EVENT_REMOTE_DESKTOP_SIZE_CHANGED UINT32_C(7)
#define OPTINEL_RDP_EVENT_ENTER_FULLSCREEN UINT32_C(8)
#define OPTINEL_RDP_EVENT_LEAVE_FULLSCREEN UINT32_C(9)
#define OPTINEL_RDP_EVENT_AUTHENTICATION_WARNING_DISPLAYED UINT32_C(10)
#define OPTINEL_RDP_EVENT_AUTHENTICATION_WARNING_DISMISSED UINT32_C(11)
#define OPTINEL_RDP_EVENT_WARNING UINT32_C(12)
#define OPTINEL_RDP_EVENT_FATAL_ERROR UINT32_C(13)
#define OPTINEL_RDP_EVENT_LOGON_ERROR UINT32_C(14)
#define OPTINEL_RDP_EVENT_DISCONNECTED UINT32_C(15)
#define OPTINEL_RDP_EVENT_CLOSE_CONFIRMED UINT32_C(16)
#define OPTINEL_RDP_EVENT_FOCUS_RELEASED UINT32_C(17)
#define OPTINEL_RDP_MAX_EVENT_PAYLOAD_BYTES UINT32_C(65536)

/*
 * Event payloads are an architecture-independent byte protocol, not copied C
 * structs. Every integer is little-endian and every known event accepts only
 * the exact payload forms listed below:
 *
 * - Connecting, Connected, LoginComplete, Reconnected, enter/leave fullscreen,
 *   authentication warning displayed/dismissed, CloseConfirmed, FocusReleased:
 *   code == 0 and payload_len == 0.
 * - Reconnecting: code == 0 and payload is attempt:u32 followed by an optional
 *   max_attempts:u32 (payload_len is 4 or 8).
 * - NetworkStatusChanged: code == 0 and payload is an optional quality:u32
 *   (payload_len is 0 or 4).
 * - RemoteDesktopSizeChanged: code == 0 and payload is width:u32, height:u32
 *   (payload_len is 8).
 * - Warning, FatalError, LogonError: code carries the raw native code and
 *   payload_len == 0.
 * - Disconnected: code carries the raw signed 32-bit disconnect code and
 *   payload is an optional extended_code:i32 (payload_len is 0 or 4).
 *
 * Within the same ABI version, unknown kinds and malformed known payloads must
 * be preserved as opaque raw events by consumers. Existing kind values and
 * payload schemas are immutable; additions or schema changes must use new kind
 * values. payload_len must not exceed OPTINEL_RDP_MAX_EVENT_PAYLOAD_BYTES.
 */
typedef struct OptinelRdpEvent {
    uint32_t struct_size;
    uint32_t abi_version;
    uint32_t kind;
    uint32_t reserved;
    uint32_t generation_low;
    uint32_t generation_high;
    int32_t code;
    uint32_t payload_len;
} OptinelRdpEvent;

typedef struct OptinelRdpEventCallbackOptions {
    uint32_t struct_size;
    uint32_t abi_version;
    uint32_t generation_low;
    uint32_t generation_high;
} OptinelRdpEventCallbackOptions;

typedef struct OptinelRdpBorrowedSecret {
    const uint16_t* data;
    uint32_t len;
} OptinelRdpBorrowedSecret;

typedef struct OptinelRdpCredentialBundle {
    uint32_t struct_size;
    uint32_t abi_version;
    OptinelRdpBorrowedSecret server_password;
    OptinelRdpBorrowedSecret gateway_password;
    uint32_t flags;
    OptinelRdpBorrowedUtf16 username;
    OptinelRdpBorrowedUtf16 domain;
    OptinelRdpBorrowedUtf16 gateway_username;
    OptinelRdpBorrowedUtf16 gateway_domain;
} OptinelRdpCredentialBundle;

/*
 * The callback payload is borrowed only for the duration of the callback.
 * Consumers must copy payload_len bytes before returning and must not free the
 * payload pointer.
 *
 * NativeRdpHost entrypoints and callbacks are owner thread/thread-affine and
 * must be serialized by the caller.
 * Callbacks must not synchronously call NativeRdpHost entrypoints; they may
 * only copy or queue data and schedule lifecycle work for a later owner-thread
 * turn.
 * Wrong-thread calls fail without changing the host, callback registration,
 * callback context, or caller-owned handle.
 * A failed callback registration does not retain callback or callback_context.
 * Successful unregistration guarantees no callback is in flight and neither
 * callback pointer is retained, so callback_context may be released afterward.
 *
 * If callback unregistration or destroy is called while a callback is in flight,
 * the operation fails without blocking and must preserve the callback,
 * callback_context, host, and caller-owned handle. The caller may retry from a
 * later owner-thread turn after the callback returns.
 */
/*
 * Identity and credential code units are borrowed only for the synchronous call.
 * A zero length accepts a null pointer; a non-zero length requires a non-null
 * pointer. The native host must not retain caller-owned pointers after apply
 * returns. Server and Gateway passwords remain separate fields and flags must
 * be zero.
 *
 * The first OPTINEL_RDP_CREDENTIAL_LEGACY_SIZE bytes are the stable legacy
 * password-only prefix. username, domain, gateway_username, and gateway_domain
 * are append-only fields; callers using the legacy prefix are accepted and
 * treated as supplying no identity.
 */
#ifdef __cplusplus
extern "C" {
#endif

typedef void (*OptinelRdpEventCallback)(
    void* context,
    const OptinelRdpEvent* event,
    const uint8_t* payload);

#ifdef __cplusplus
}
#endif

#ifdef __cplusplus
static_assert(sizeof(OptinelRdpResult) == 4);
static_assert(sizeof(OptinelRdpProbeOptions) == 8);
static_assert(alignof(OptinelRdpProbeOptions) == 4);
static_assert(offsetof(OptinelRdpProbeOptions, struct_size) == 0);
static_assert(offsetof(OptinelRdpProbeOptions, abi_version) == 4);
static_assert(sizeof(OptinelRdpProbeResult) == 16);
static_assert(alignof(OptinelRdpProbeResult) == 4);
static_assert(offsetof(OptinelRdpProbeResult, struct_size) == 0);
static_assert(offsetof(OptinelRdpProbeResult, abi_version) == 4);
static_assert(offsetof(OptinelRdpProbeResult, available) == 8);
static_assert(offsetof(OptinelRdpProbeResult, reserved) == 12);
static_assert(sizeof(OptinelRdpLastError) == 36);
static_assert(alignof(OptinelRdpLastError) == 4);
static_assert(offsetof(OptinelRdpLastError, struct_size) == 0);
static_assert(offsetof(OptinelRdpLastError, abi_version) == 4);
static_assert(offsetof(OptinelRdpLastError, result) == 8);
static_assert(offsetof(OptinelRdpLastError, hresult) == 12);
static_assert(offsetof(OptinelRdpLastError, has_hresult) == 16);
static_assert(offsetof(OptinelRdpLastError, reserved) == 20);
static_assert(offsetof(OptinelRdpLastError, stage) == 24);
static_assert(offsetof(OptinelRdpLastError, win32_code) == 28);
static_assert(offsetof(OptinelRdpLastError, has_win32_code) == 32);
static_assert(
    offsetof(OptinelRdpLastError, stage) ==
    OPTINEL_RDP_LAST_ERROR_LEGACY_SIZE);
static_assert(sizeof(OptinelRdpCreateOptions) == 16);
static_assert(alignof(OptinelRdpCreateOptions) == 4);
static_assert(offsetof(OptinelRdpCreateOptions, struct_size) == 0);
static_assert(offsetof(OptinelRdpCreateOptions, abi_version) == 4);
static_assert(offsetof(OptinelRdpCreateOptions, generation_low) == 8);
static_assert(offsetof(OptinelRdpCreateOptions, generation_high) == 12);
static_assert(offsetof(OptinelRdpBorrowedUtf16, data) == 0);
static_assert(offsetof(OptinelRdpConnectionOptions, struct_size) == 0);
static_assert(offsetof(OptinelRdpConnectionOptions, abi_version) == 4);
static_assert(offsetof(OptinelRdpConnectionOptions, host) == 8);
#if INTPTR_MAX == INT64_MAX
static_assert(sizeof(OptinelRdpBorrowedUtf16) == 16);
static_assert(alignof(OptinelRdpBorrowedUtf16) == 8);
static_assert(offsetof(OptinelRdpBorrowedUtf16, len) == 8);
static_assert(sizeof(OptinelRdpConnectionOptions) == 152);
static_assert(alignof(OptinelRdpConnectionOptions) == 8);
static_assert(offsetof(OptinelRdpConnectionOptions, port) == 24);
static_assert(offsetof(OptinelRdpConnectionOptions, desktop_width) == 28);
static_assert(offsetof(OptinelRdpConnectionOptions, desktop_height) == 32);
static_assert(offsetof(OptinelRdpConnectionOptions, color_depth) == 36);
static_assert(offsetof(OptinelRdpConnectionOptions, flags) == 40);
static_assert(offsetof(OptinelRdpConnectionOptions, legacy_reserved) == 44);
static_assert(offsetof(OptinelRdpConnectionOptions, display_mode) == 48);
static_assert(offsetof(OptinelRdpConnectionOptions, display_flags) == 52);
static_assert(
    offsetof(OptinelRdpConnectionOptions, desktop_scale_factor) == 56);
static_assert(
    offsetof(OptinelRdpConnectionOptions, device_scale_factor) == 60);
static_assert(offsetof(OptinelRdpConnectionOptions, resource_flags) == 64);
static_assert(offsetof(OptinelRdpConnectionOptions, audio_mode) == 68);
static_assert(offsetof(OptinelRdpConnectionOptions, audio_quality) == 72);
static_assert(offsetof(OptinelRdpConnectionOptions, audio_flags) == 76);
static_assert(offsetof(OptinelRdpConnectionOptions, keyboard_hook_mode) == 80);
static_assert(offsetof(OptinelRdpConnectionOptions, input_flags) == 84);
static_assert(
    offsetof(OptinelRdpConnectionOptions, performance_preset) == 88);
static_assert(
    offsetof(OptinelRdpConnectionOptions, performance_flags) == 92);
static_assert(
    offsetof(OptinelRdpConnectionOptions, network_connection_type) == 96);
static_assert(offsetof(OptinelRdpConnectionOptions, security_flags) == 100);
static_assert(
    offsetof(OptinelRdpConnectionOptions, authentication_level) == 104);
static_assert(offsetof(OptinelRdpConnectionOptions, gateway_mode) == 108);
static_assert(offsetof(OptinelRdpConnectionOptions, gateway_flags) == 112);
static_assert(
    offsetof(OptinelRdpConnectionOptions, gateway_credential_source) == 116);
static_assert(
    offsetof(OptinelRdpConnectionOptions, gateway_hostname) == 120);
static_assert(
    offsetof(OptinelRdpConnectionOptions, keep_alive_seconds) == 136);
static_assert(offsetof(OptinelRdpConnectionOptions, timeout_seconds) == 140);
static_assert(offsetof(OptinelRdpConnectionOptions, connection_flags) == 144);
static_assert(
    offsetof(OptinelRdpConnectionOptions, max_reconnect_attempts) == 148);
static_assert(
    offsetof(OptinelRdpConnectionOptions, display_mode) ==
    OPTINEL_RDP_CONNECTION_LEGACY_SIZE);
#elif INTPTR_MAX == INT32_MAX
static_assert(sizeof(OptinelRdpBorrowedUtf16) == 8);
static_assert(alignof(OptinelRdpBorrowedUtf16) == 4);
static_assert(offsetof(OptinelRdpBorrowedUtf16, len) == 4);
static_assert(sizeof(OptinelRdpConnectionOptions) == 136);
static_assert(alignof(OptinelRdpConnectionOptions) == 4);
static_assert(offsetof(OptinelRdpConnectionOptions, port) == 16);
static_assert(offsetof(OptinelRdpConnectionOptions, desktop_width) == 20);
static_assert(offsetof(OptinelRdpConnectionOptions, desktop_height) == 24);
static_assert(offsetof(OptinelRdpConnectionOptions, color_depth) == 28);
static_assert(offsetof(OptinelRdpConnectionOptions, flags) == 32);
static_assert(offsetof(OptinelRdpConnectionOptions, legacy_reserved) == 36);
static_assert(offsetof(OptinelRdpConnectionOptions, display_mode) == 40);
static_assert(offsetof(OptinelRdpConnectionOptions, display_flags) == 44);
static_assert(
    offsetof(OptinelRdpConnectionOptions, desktop_scale_factor) == 48);
static_assert(
    offsetof(OptinelRdpConnectionOptions, device_scale_factor) == 52);
static_assert(offsetof(OptinelRdpConnectionOptions, resource_flags) == 56);
static_assert(offsetof(OptinelRdpConnectionOptions, audio_mode) == 60);
static_assert(offsetof(OptinelRdpConnectionOptions, audio_quality) == 64);
static_assert(offsetof(OptinelRdpConnectionOptions, audio_flags) == 68);
static_assert(offsetof(OptinelRdpConnectionOptions, keyboard_hook_mode) == 72);
static_assert(offsetof(OptinelRdpConnectionOptions, input_flags) == 76);
static_assert(
    offsetof(OptinelRdpConnectionOptions, performance_preset) == 80);
static_assert(
    offsetof(OptinelRdpConnectionOptions, performance_flags) == 84);
static_assert(
    offsetof(OptinelRdpConnectionOptions, network_connection_type) == 88);
static_assert(offsetof(OptinelRdpConnectionOptions, security_flags) == 92);
static_assert(
    offsetof(OptinelRdpConnectionOptions, authentication_level) == 96);
static_assert(offsetof(OptinelRdpConnectionOptions, gateway_mode) == 100);
static_assert(offsetof(OptinelRdpConnectionOptions, gateway_flags) == 104);
static_assert(
    offsetof(OptinelRdpConnectionOptions, gateway_credential_source) == 108);
static_assert(
    offsetof(OptinelRdpConnectionOptions, gateway_hostname) == 112);
static_assert(
    offsetof(OptinelRdpConnectionOptions, keep_alive_seconds) == 120);
static_assert(offsetof(OptinelRdpConnectionOptions, timeout_seconds) == 124);
static_assert(offsetof(OptinelRdpConnectionOptions, connection_flags) == 128);
static_assert(
    offsetof(OptinelRdpConnectionOptions, max_reconnect_attempts) == 132);
#else
#error Unsupported pointer width for the Windows RDP connection ABI
#endif
static_assert(sizeof(OptinelRdpCreateWithParentOptions) >= 20);
static_assert(alignof(OptinelRdpCreateWithParentOptions) == alignof(uintptr_t));
static_assert(offsetof(OptinelRdpCreateWithParentOptions, struct_size) == 0);
static_assert(offsetof(OptinelRdpCreateWithParentOptions, abi_version) == 4);
static_assert(offsetof(OptinelRdpCreateWithParentOptions, generation_low) == 8);
static_assert(offsetof(OptinelRdpCreateWithParentOptions, generation_high) == 12);
static_assert(offsetof(OptinelRdpCreateWithParentOptions, parent_hwnd) == 16);
#if INTPTR_MAX == INT64_MAX
static_assert(sizeof(OptinelRdpCreateWithParentOptions) == 24);
static_assert(alignof(OptinelRdpCreateWithParentOptions) == 8);
#elif INTPTR_MAX == INT32_MAX
static_assert(sizeof(OptinelRdpCreateWithParentOptions) == 20);
static_assert(alignof(OptinelRdpCreateWithParentOptions) == 4);
#else
#error Unsupported pointer width for the Windows RDP create-with-parent ABI
#endif
static_assert(sizeof(OptinelRdpBounds) == 16);
static_assert(alignof(OptinelRdpBounds) == 4);
static_assert(offsetof(OptinelRdpBounds, x) == 0);
static_assert(offsetof(OptinelRdpBounds, y) == 4);
static_assert(offsetof(OptinelRdpBounds, width) == 8);
static_assert(offsetof(OptinelRdpBounds, height) == 12);
static_assert(sizeof(OptinelRdpSessionDisplaySettings) == 36);
static_assert(alignof(OptinelRdpSessionDisplaySettings) == 4);
static_assert(offsetof(OptinelRdpSessionDisplaySettings, struct_size) == 0);
static_assert(offsetof(OptinelRdpSessionDisplaySettings, abi_version) == 4);
static_assert(offsetof(OptinelRdpSessionDisplaySettings, desktop_width) == 8);
static_assert(offsetof(OptinelRdpSessionDisplaySettings, desktop_height) == 12);
static_assert(offsetof(OptinelRdpSessionDisplaySettings, physical_width) == 16);
static_assert(offsetof(OptinelRdpSessionDisplaySettings, physical_height) == 20);
static_assert(offsetof(OptinelRdpSessionDisplaySettings, orientation) == 24);
static_assert(
    offsetof(OptinelRdpSessionDisplaySettings, desktop_scale_factor) == 28);
static_assert(
    offsetof(OptinelRdpSessionDisplaySettings, device_scale_factor) == 32);
static_assert(sizeof(OptinelRdpPresentationState) == 32);
static_assert(alignof(OptinelRdpPresentationState) == 4);
static_assert(offsetof(OptinelRdpPresentationState, struct_size) == 0);
static_assert(offsetof(OptinelRdpPresentationState, abi_version) == 4);
static_assert(offsetof(OptinelRdpPresentationState, control_hwnd_valid) == 8);
static_assert(offsetof(OptinelRdpPresentationState, host_rect_nonzero) == 12);
static_assert(offsetof(OptinelRdpPresentationState, control_rect_nonzero) == 16);
static_assert(offsetof(OptinelRdpPresentationState, control_visible) == 20);
static_assert(
    offsetof(OptinelRdpPresentationState, control_is_host_descendant) == 24);
static_assert(offsetof(OptinelRdpPresentationState, host_visible) == 28);
static_assert(sizeof(OptinelRdpEvent) == 32);
static_assert(alignof(OptinelRdpEvent) == 4);
static_assert(offsetof(OptinelRdpEvent, struct_size) == 0);
static_assert(offsetof(OptinelRdpEvent, abi_version) == 4);
static_assert(offsetof(OptinelRdpEvent, kind) == 8);
static_assert(offsetof(OptinelRdpEvent, reserved) == 12);
static_assert(offsetof(OptinelRdpEvent, generation_low) == 16);
static_assert(offsetof(OptinelRdpEvent, generation_high) == 20);
static_assert(offsetof(OptinelRdpEvent, code) == 24);
static_assert(offsetof(OptinelRdpEvent, payload_len) == 28);
static_assert(sizeof(OptinelRdpEventCallbackOptions) == 16);
static_assert(alignof(OptinelRdpEventCallbackOptions) == 4);
static_assert(offsetof(OptinelRdpEventCallbackOptions, struct_size) == 0);
static_assert(offsetof(OptinelRdpEventCallbackOptions, abi_version) == 4);
static_assert(offsetof(OptinelRdpEventCallbackOptions, generation_low) == 8);
static_assert(offsetof(OptinelRdpEventCallbackOptions, generation_high) == 12);
static_assert(offsetof(OptinelRdpBorrowedSecret, data) == 0);
static_assert(offsetof(OptinelRdpCredentialBundle, struct_size) == 0);
static_assert(offsetof(OptinelRdpCredentialBundle, abi_version) == 4);
static_assert(offsetof(OptinelRdpCredentialBundle, server_password) == 8);

#if INTPTR_MAX == INT64_MAX
static_assert(sizeof(OptinelRdpBorrowedSecret) == 16);
static_assert(alignof(OptinelRdpBorrowedSecret) == 8);
static_assert(offsetof(OptinelRdpBorrowedSecret, len) == 8);
static_assert(sizeof(OptinelRdpCredentialBundle) == 112);
static_assert(alignof(OptinelRdpCredentialBundle) == 8);
static_assert(offsetof(OptinelRdpCredentialBundle, gateway_password) == 24);
static_assert(offsetof(OptinelRdpCredentialBundle, flags) == 40);
static_assert(offsetof(OptinelRdpCredentialBundle, username) == 48);
static_assert(offsetof(OptinelRdpCredentialBundle, domain) == 64);
static_assert(offsetof(OptinelRdpCredentialBundle, gateway_username) == 80);
static_assert(offsetof(OptinelRdpCredentialBundle, gateway_domain) == 96);
static_assert(
    offsetof(OptinelRdpCredentialBundle, username) ==
    OPTINEL_RDP_CREDENTIAL_LEGACY_SIZE);
#elif INTPTR_MAX == INT32_MAX
static_assert(sizeof(OptinelRdpBorrowedSecret) == 8);
static_assert(alignof(OptinelRdpBorrowedSecret) == 4);
static_assert(offsetof(OptinelRdpBorrowedSecret, len) == 4);
static_assert(sizeof(OptinelRdpCredentialBundle) == 60);
static_assert(alignof(OptinelRdpCredentialBundle) == 4);
static_assert(offsetof(OptinelRdpCredentialBundle, gateway_password) == 16);
static_assert(offsetof(OptinelRdpCredentialBundle, flags) == 24);
static_assert(offsetof(OptinelRdpCredentialBundle, username) == 28);
static_assert(offsetof(OptinelRdpCredentialBundle, domain) == 36);
static_assert(offsetof(OptinelRdpCredentialBundle, gateway_username) == 44);
static_assert(offsetof(OptinelRdpCredentialBundle, gateway_domain) == 52);
static_assert(
    offsetof(OptinelRdpCredentialBundle, username) ==
    OPTINEL_RDP_CREDENTIAL_LEGACY_SIZE);
#else
#error Unsupported pointer width for the Windows RDP credential ABI
#endif

#define OPTINEL_RDP_NOEXCEPT noexcept
extern "C" {
#else
#define OPTINEL_RDP_NOEXCEPT
#endif

OptinelRdpResult optinel_rdp_probe(
    const OptinelRdpProbeOptions* options,
    OptinelRdpProbeResult* out_result) OPTINEL_RDP_NOEXCEPT;

OptinelRdpResult optinel_rdp_create(
    const OptinelRdpCreateOptions* options,
    NativeRdpHost** out_host) OPTINEL_RDP_NOEXCEPT;

OptinelRdpResult optinel_rdp_create_with_parent(
    const OptinelRdpCreateWithParentOptions* options,
    NativeRdpHost** out_host) OPTINEL_RDP_NOEXCEPT;

/*
 * Enhanced create entrypoint. out_error is initialized on every call whose
 * output layout is valid, including failures that occur before a host can be
 * returned. The legacy entrypoint remains available for ABI compatibility.
 */
OptinelRdpResult optinel_rdp_create_with_parent_v2(
    const OptinelRdpCreateWithParentOptions* options,
    NativeRdpHost** out_host,
    OptinelRdpLastError* out_error) OPTINEL_RDP_NOEXCEPT;

/*
 * Returns the most recent owner-thread synchronous operation diagnostic.
 * Reading does not clear the slot. A successful operation leaves result == OK
 * and has_hresult == 0. Wrong-thread calls do not overwrite the slot.
 */
OptinelRdpResult optinel_rdp_get_last_error(
    NativeRdpHost* host,
    OptinelRdpLastError* out_error) OPTINEL_RDP_NOEXCEPT;

OptinelRdpResult optinel_rdp_set_bounds(
    NativeRdpHost* host,
    const OptinelRdpBounds* bounds) OPTINEL_RDP_NOEXCEPT;

OptinelRdpResult optinel_rdp_update_session_display_settings(
    NativeRdpHost* host,
    const OptinelRdpSessionDisplaySettings* settings) OPTINEL_RDP_NOEXCEPT;

/*
 * Returns a presentation-readiness snapshot for the native ActiveX child.
 * out_state is initialized on every call whose output layout is valid,
 * including when the native resources are unavailable (all flags are zero).
 */
OptinelRdpResult optinel_rdp_get_presentation_state(
    NativeRdpHost* host,
    OptinelRdpPresentationState* out_state) OPTINEL_RDP_NOEXCEPT;

/*
 * visible must be exactly 0 or 1. Showing uses non-activating Win32 semantics.
 * Hiding first attempts to return keyboard focus to the caller-owned parent when
 * focus is currently inside the ActiveX child subtree.
 */
OptinelRdpResult optinel_rdp_set_visible(
    NativeRdpHost* host,
    uint32_t visible) OPTINEL_RDP_NOEXCEPT;

OptinelRdpResult optinel_rdp_focus(
    NativeRdpHost* host) OPTINEL_RDP_NOEXCEPT;

OptinelRdpResult optinel_rdp_register_event_callback(
    NativeRdpHost* host,
    const OptinelRdpEventCallbackOptions* options,
    OptinelRdpEventCallback callback,
    void* callback_context) OPTINEL_RDP_NOEXCEPT;

OptinelRdpResult optinel_rdp_unregister_event_callback(
    NativeRdpHost* host) OPTINEL_RDP_NOEXCEPT;

OptinelRdpResult optinel_rdp_apply_credentials(
    NativeRdpHost* host,
    const OptinelRdpCredentialBundle* credentials) OPTINEL_RDP_NOEXCEPT;

OptinelRdpResult optinel_rdp_connect(
    NativeRdpHost* host,
    const OptinelRdpConnectionOptions* options) OPTINEL_RDP_NOEXCEPT;

OptinelRdpResult optinel_rdp_get_connection_state(
    NativeRdpHost* host,
    uint32_t* out_state) OPTINEL_RDP_NOEXCEPT;

OptinelRdpResult optinel_rdp_request_close(
    NativeRdpHost* host,
    uint32_t* out_status) OPTINEL_RDP_NOEXCEPT;

OptinelRdpResult optinel_rdp_disconnect(
    NativeRdpHost* host) OPTINEL_RDP_NOEXCEPT;

/*
 * For a non-null owned host, destroy may release the native object only after
 * clearing the caller's handle. Any non-OK return, or any return that leaves
 * the caller's handle non-null, retains ownership for the caller, must not
 * release the native object, and is safe to retry.
 */
OptinelRdpResult optinel_rdp_destroy(NativeRdpHost** host) OPTINEL_RDP_NOEXCEPT;

#ifdef __cplusplus
}
#endif

#undef OPTINEL_RDP_NOEXCEPT
