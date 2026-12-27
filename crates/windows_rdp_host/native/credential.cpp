#include "host_internal.h"

#include <windows.h>

#include <cstring>
#include <limits>
#include <new>

namespace {

OptinelRdpResult validate_struct_size(
    uint32_t struct_size,
    uint32_t required_size) noexcept {
    if (struct_size < required_size) {
        return OPTINEL_RDP_RESULT_INVALID_ARGUMENT;
    }
    return OPTINEL_RDP_RESULT_OK;
}

OptinelRdpResult validate_abi_version(uint32_t abi_version) noexcept {
    if (abi_version != OPTINEL_RDP_ABI_VERSION) {
        return OPTINEL_RDP_RESULT_ABI_MISMATCH;
    }
    return OPTINEL_RDP_RESULT_OK;
}

OptinelRdpResult validate_borrowed_secret(
    OptinelRdpBorrowedSecret secret) noexcept {
    if (secret.len == UINT32_C(0)) {
        return OPTINEL_RDP_RESULT_OK;
    }
    if (secret.data == nullptr) {
        return OPTINEL_RDP_RESULT_INVALID_ARGUMENT;
    }

    const size_t code_unit_count = static_cast<size_t>(secret.len);
    if (code_unit_count >
        (std::numeric_limits<size_t>::max)() / sizeof(uint16_t)) {
        return OPTINEL_RDP_RESULT_INVALID_ARGUMENT;
    }
    return OPTINEL_RDP_RESULT_OK;
}

OptinelRdpResult validate_borrowed_utf16(
    OptinelRdpBorrowedUtf16 text) noexcept {
    if (text.len == UINT32_C(0)) {
        return OPTINEL_RDP_RESULT_OK;
    }
    if (text.data == nullptr) {
        return OPTINEL_RDP_RESULT_INVALID_ARGUMENT;
    }

    const size_t code_unit_count = static_cast<size_t>(text.len);
    if (code_unit_count >
        (std::numeric_limits<size_t>::max)() / sizeof(uint16_t)) {
        return OPTINEL_RDP_RESULT_INVALID_ARGUMENT;
    }
    return OPTINEL_RDP_RESULT_OK;
}

template <typename Field>
bool credential_field_available(
    uint32_t struct_size,
    size_t field_offset) noexcept {
    return static_cast<size_t>(struct_size) >= field_offset + sizeof(Field);
}

template <typename Field>
Field read_credential_field(
    const OptinelRdpCredentialBundle* credentials,
    size_t field_offset) noexcept {
    Field value{};
    std::memcpy(
        &value,
        reinterpret_cast<const uint8_t*>(credentials) + field_offset,
        sizeof(value));
    return value;
}

class SensitiveUtf16Buffer {
public:
    SensitiveUtf16Buffer() noexcept
        : data_(nullptr),
          byte_len_(0) {}

    ~SensitiveUtf16Buffer() noexcept {
        reset();
    }

    SensitiveUtf16Buffer(const SensitiveUtf16Buffer&) = delete;
    SensitiveUtf16Buffer& operator=(const SensitiveUtf16Buffer&) = delete;
    SensitiveUtf16Buffer(SensitiveUtf16Buffer&&) = delete;
    SensitiveUtf16Buffer& operator=(SensitiveUtf16Buffer&&) = delete;

    OptinelRdpResult copy_from(OptinelRdpBorrowedSecret secret) noexcept {
        reset();
        if (secret.len == UINT32_C(0)) {
            return OPTINEL_RDP_RESULT_OK;
        }
        if (secret.data == nullptr) {
            return OPTINEL_RDP_RESULT_INVALID_ARGUMENT;
        }

        const size_t code_unit_count = static_cast<size_t>(secret.len);
        if (code_unit_count >
            (std::numeric_limits<size_t>::max)() / sizeof(uint16_t)) {
            return OPTINEL_RDP_RESULT_INVALID_ARGUMENT;
        }
        const size_t byte_len = code_unit_count * sizeof(uint16_t);
        uint16_t* copied = new (std::nothrow) uint16_t[code_unit_count];
        if (copied == nullptr) {
            return OPTINEL_RDP_RESULT_ALLOCATION_FAILED;
        }

        std::memcpy(copied, secret.data, byte_len);
        data_ = copied;
        byte_len_ = byte_len;
        return OPTINEL_RDP_RESULT_OK;
    }

    OptinelRdpBorrowedSecret borrowed() const noexcept {
        return OptinelRdpBorrowedSecret {
            data_,
            static_cast<uint32_t>(byte_len_ / sizeof(uint16_t)),
        };
    }

private:
    void reset() noexcept {
        if (data_ == nullptr) {
            return;
        }
        SecureZeroMemory(data_, byte_len_);
        delete[] data_;
        data_ = nullptr;
        byte_len_ = 0;
    }

    uint16_t* data_;
    size_t byte_len_;
};

}  // namespace

extern "C" OptinelRdpResult optinel_rdp_apply_credentials(
    NativeRdpHost* host,
    const OptinelRdpCredentialBundle* credentials) noexcept {
    try {
        if (host == nullptr) {
            return OPTINEL_RDP_RESULT_INVALID_ARGUMENT;
        }

        OptinelRdpResult result = ensure_owner_thread(host);
        if (result != OPTINEL_RDP_RESULT_OK) {
            return result;
        }
        clear_last_error(host);
        if (credentials == nullptr) {
            return record_last_error(host, OPTINEL_RDP_RESULT_INVALID_ARGUMENT);
        }

        result = validate_struct_size(
            credentials->struct_size,
            OPTINEL_RDP_CREDENTIAL_LEGACY_SIZE);
        if (result != OPTINEL_RDP_RESULT_OK) {
            return record_last_error(host, result);
        }

        result = validate_abi_version(credentials->abi_version);
        if (result != OPTINEL_RDP_RESULT_OK) {
            return record_last_error(host, result);
        }
        if (credentials->flags != UINT32_C(0)) {
            return record_last_error(host, OPTINEL_RDP_RESULT_INVALID_ARGUMENT);
        }
        if (host->callback_state != CallbackState::Open) {
            return record_last_error(host, OPTINEL_RDP_RESULT_INVALID_ARGUMENT);
        }

        result = validate_borrowed_secret(credentials->server_password);
        if (result != OPTINEL_RDP_RESULT_OK) {
            return record_last_error(host, result);
        }
        result = validate_borrowed_secret(credentials->gateway_password);
        if (result != OPTINEL_RDP_RESULT_OK) {
            return record_last_error(host, result);
        }

        OptinelRdpBorrowedUtf16 username{};
        if (credential_field_available<OptinelRdpBorrowedUtf16>(
                credentials->struct_size,
                offsetof(OptinelRdpCredentialBundle, username))) {
            username = read_credential_field<OptinelRdpBorrowedUtf16>(
                credentials,
                offsetof(OptinelRdpCredentialBundle, username));
            result = validate_borrowed_utf16(username);
            if (result != OPTINEL_RDP_RESULT_OK) {
                return record_last_error(host, result);
            }
        }

        OptinelRdpBorrowedUtf16 domain{};
        if (credential_field_available<OptinelRdpBorrowedUtf16>(
                credentials->struct_size,
                offsetof(OptinelRdpCredentialBundle, domain))) {
            domain = read_credential_field<OptinelRdpBorrowedUtf16>(
                credentials,
                offsetof(OptinelRdpCredentialBundle, domain));
            result = validate_borrowed_utf16(domain);
            if (result != OPTINEL_RDP_RESULT_OK) {
                return record_last_error(host, result);
            }
        }

        OptinelRdpBorrowedUtf16 gateway_username{};
        if (credential_field_available<OptinelRdpBorrowedUtf16>(
                credentials->struct_size,
                offsetof(OptinelRdpCredentialBundle, gateway_username))) {
            gateway_username = read_credential_field<OptinelRdpBorrowedUtf16>(
                credentials,
                offsetof(OptinelRdpCredentialBundle, gateway_username));
            result = validate_borrowed_utf16(gateway_username);
            if (result != OPTINEL_RDP_RESULT_OK) {
                return record_last_error(host, result);
            }
        }

        OptinelRdpBorrowedUtf16 gateway_domain{};
        if (credential_field_available<OptinelRdpBorrowedUtf16>(
                credentials->struct_size,
                offsetof(OptinelRdpCredentialBundle, gateway_domain))) {
            gateway_domain = read_credential_field<OptinelRdpBorrowedUtf16>(
                credentials,
                offsetof(OptinelRdpCredentialBundle, gateway_domain));
            result = validate_borrowed_utf16(gateway_domain);
            if (result != OPTINEL_RDP_RESULT_OK) {
                return record_last_error(host, result);
            }
        }

        SensitiveUtf16Buffer server_password;
        SensitiveUtf16Buffer gateway_password;
        result = server_password.copy_from(credentials->server_password);
        if (result != OPTINEL_RDP_RESULT_OK) {
            return record_last_error(host, result);
        }
        result = gateway_password.copy_from(credentials->gateway_password);
        if (result != OPTINEL_RDP_RESULT_OK) {
            return record_last_error(host, result);
        }

        if (host->active_x_resources != nullptr) {
            result = apply_active_x_credentials(
                host,
                host->active_x_resources,
                username,
                domain,
                server_password.borrowed(),
                gateway_username,
                gateway_domain,
                gateway_password.borrowed());
            if (result != OPTINEL_RDP_RESULT_OK) {
                return result;
            }
        }

        // Both temporary password buffers are wiped by RAII on success,
        // failure, or exception before this synchronous ABI call returns.
        return OPTINEL_RDP_RESULT_OK;
    } catch (...) {
        return record_last_error(host, OPTINEL_RDP_RESULT_INTERNAL_ERROR);
    }
}
