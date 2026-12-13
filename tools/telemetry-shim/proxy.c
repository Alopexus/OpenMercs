/*
 * Proxy core: loads the real module and resolves exports on demand.
 *
 * Export forwarding was tried first and failed on the guest. The image loaded
 * standalone but the game, which imports 42 named functions, could not bind.
 * Resolving explicitly removes the loader from that path entirely.
 *
 * Two deliberate choices:
 *
 * Resolution is lazy. Calling LoadLibrary from a DLL entry point runs while the
 * loader lock is held, which is exactly the situation the forwarding attempt
 * was already failing in. The first thunk call happens well after the load has
 * finished.
 *
 * The real module is loaded by absolute path, derived from this module's own
 * location. Nothing then depends on the process working directory, which the
 * game's own error message suggests it is particular about.
 */

#include "proxy.h"

static HINSTANCE g_self;
static HINSTANCE g_real;
static BOOL g_tried;

static DWORD str_len(const char *s)
{
    DWORD n = 0;
    while (s[n] != '\0') {
        n++;
    }
    return n;
}

static void str_append(char *dst, DWORD *at, const char *src, DWORD limit)
{
    DWORD i = 0;
    while (src[i] != '\0' && *at + 1 < limit) {
        dst[(*at)++] = src[i++];
    }
    dst[*at] = '\0';
}

void proxy_init(HINSTANCE self)
{
    g_self = self;
}

void proxy_report(const char *what)
{
    HANDLE file;
    DWORD written;
    char path[320];
    DWORD at;

    at = 0;
    str_append(path, &at, "C:\\M2MFAIL.TXT", sizeof(path));
    file = CreateFileA(path, GENERIC_WRITE, 0, NULLPTR, CREATE_ALWAYS,
                       FILE_ATTRIBUTE_NORMAL, NULLPTR);
    if (file == INVALID_HANDLE) {
        return;
    }
    WriteFile(file, what, str_len(what), &written, NULLPTR);
    WriteFile(file, "\r\n", 2, &written, NULLPTR);
    CloseHandle(file);
}

/* Returned when an export cannot be resolved. It cannot clean the caller's
 * stack — the byte count differs per export — so the process will not survive
 * long. That is deliberate: a wrong answer here would be worse than a crash,
 * and proxy_report leaves a file behind naming the export that failed. */
static __declspec(naked) void proxy_fail(void)
{
    __asm {
        xor eax, eax
        ret
    }
}

static HINSTANCE load_real(void)
{
    char path[320];
    DWORD len;
    DWORD cut;
    DWORD at;

    len = GetModuleFileNameA(g_self, path, sizeof(path) - 32);
    if (len == 0 || len >= sizeof(path) - 32) {
        proxy_report("GetModuleFileNameA failed");
        return NULLPTR;
    }
    cut = len;
    while (cut > 0 && path[cut - 1] != '\\' && path[cut - 1] != '/') {
        cut--;
    }
    at = cut;
    str_append(path, &at, REAL_MODULE_NAME, sizeof(path));

    g_real = LoadLibraryA(path);
    if (g_real == NULLPTR) {
        /* Fall back to the ordinary search order before giving up. */
        g_real = LoadLibraryA(REAL_MODULE_NAME);
    }
    if (g_real == NULLPTR) {
        proxy_report("could not load " REAL_MODULE_NAME);
    }
    return g_real;
}

void *__cdecl proxy_resolve(int index)
{
    void *fn;

    if (g_real == NULLPTR) {
        if (g_tried) {
            return (void *)proxy_fail;
        }
        g_tried = TRUE;
        if (load_real() == NULLPTR) {
            return (void *)proxy_fail;
        }
    }

    fn = GetProcAddress(g_real, g_names[index]);
    if (fn == NULLPTR) {
        proxy_report(g_names[index]);
        fn = (void *)proxy_fail;
    }
    g_slots[index] = fn;
    return fn;
}
