/* Small bindings to the OpenSSL 3 EVP API. All crypto is performed by EVP. */
#include <limits.h>
#include <openssl/core_names.h>
#include <openssl/crypto.h>
#include <openssl/evp.h>
#include <openssl/params.h>

#if !defined(OPENSSL_VERSION_MAJOR) || OPENSSL_VERSION_MAJOR < 3
#error "Optinel Cascade requires OpenSSL 3 or later."
#endif

enum { KEY_BYTES = 32, TAG_BYTES = 32 };

struct optinel_part {
    const unsigned char *bytes;
    size_t len;
};

/* Each call uses a new context, a fixed 256-bit result and no XOF mode. */
int optinel_kmac256(const unsigned char *key, const unsigned char *custom,
                    size_t custom_len, const struct optinel_part *parts,
                    size_t count, unsigned char *out) {
    size_t len = TAG_BYTES, written = 0;
    int xof = 0;
    OSSL_PARAM params[] = {
        OSSL_PARAM_construct_size_t(OSSL_MAC_PARAM_SIZE, &len),
        OSSL_PARAM_construct_int(OSSL_MAC_PARAM_XOF, &xof),
        OSSL_PARAM_construct_end(),
        OSSL_PARAM_construct_end(),
    };
    if (custom_len != 0) {
        /* EVP_MAC_init reads the supplied customization string. */
        params[2] = OSSL_PARAM_construct_octet_string(
            OSSL_MAC_PARAM_CUSTOM, (void *)custom, custom_len);
    }
    EVP_MAC *mac = EVP_MAC_fetch(NULL, OSSL_MAC_NAME_KMAC256, NULL);
    if (mac == NULL) return 0;
    EVP_MAC_CTX *ctx = EVP_MAC_CTX_new(mac);
    EVP_MAC_free(mac);
    if (ctx == NULL) return 0;

    int ok = EVP_MAC_init(ctx, key, KEY_BYTES, params);
    for (size_t i = 0; ok == 1 && i < count; ++i) {
        if (parts[i].len != 0)
            ok = EVP_MAC_update(ctx, parts[i].bytes, parts[i].len);
    }
    if (ok == 1) ok = EVP_MAC_final(ctx, out, &written, TAG_BYTES);
    EVP_MAC_CTX_free(ctx);
    return ok == 1 && written == TAG_BYTES;
}

/* CTR has identical encrypt/decrypt operations. Use disjoint buffers.
 * EVP uses int for each update, so split large inputs without resetting the IV. */
int optinel_aes256ctr(const unsigned char *key, const unsigned char *iv,
                      const unsigned char *in, unsigned char *out, size_t len) {
    EVP_CIPHER_CTX *ctx = EVP_CIPHER_CTX_new();
    if (ctx == NULL) return 0;
    int ok = EVP_EncryptInit_ex2(ctx, EVP_aes_256_ctr(), key, iv, NULL) == 1
          && EVP_CIPHER_CTX_get_block_size(ctx) == 1
          && EVP_CIPHER_CTX_set_padding(ctx, 0) == 1;
    const size_t limit = INT_MAX - EVP_MAX_BLOCK_LENGTH;
    while (ok && len != 0) {
        int n = (int)(len > limit ? limit : len);
        int written = 0;
        ok = EVP_EncryptUpdate(ctx, out, &written, in, n) == 1 && written == n;
        in += n;
        out += n;
        len -= (size_t)n;
    }
    unsigned char tail[EVP_MAX_BLOCK_LENGTH];
    int extra = 0;
    ok = ok && EVP_EncryptFinal_ex(ctx, tail, &extra) == 1 && extra == 0;
    OPENSSL_cleanse(tail, sizeof(tail));
    EVP_CIPHER_CTX_free(ctx);
    return ok;
}
