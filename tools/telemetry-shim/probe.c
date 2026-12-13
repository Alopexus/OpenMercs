/*
 * Load probe. Not an instrument.
 *
 * Writes a marker file from its entry point so a load can be confirmed from
 * inside the guest, and records where mercsw.dll and the real audio module
 * actually landed. It carries the same explicit thunks as the instrument, so
 * a binding failure reproduces here without any hooking in the picture.
 */

#include "proxy.h"

#define PROBE_PATH "C:\\M2MPROBE.TXT"

static void hex8(char *out, DWORD value)
{
    static const char digits[] = "0123456789ABCDEF";
    int i;
    for (i = 7; i >= 0; i--) {
        out[i] = digits[value & 0xF];
        value >>= 4;
    }
}

static void write_marker(void)
{
    /* Fixed-length template; the addresses are patched in place so the probe
     * needs no string formatting and no runtime. */
    char text[] =
        "proxy entry point reached\r\n"
        "mercsw.dll base 0x........\r\n"
        "wail32r    base 0x........\r\n"
        "self       base 0x........\r\n";
    HANDLE file;
    DWORD written;

    /* Offsets into the template above: the first line is 27 bytes including
     * its terminator, each address line is 28, and the digits begin 18 bytes
     * into a line. An earlier revision had these two to four bytes short and
     * produced overlapping text. */
    hex8(&text[45], (DWORD)GetModuleHandleA("mercsw.dll"));
    hex8(&text[73], (DWORD)GetModuleHandleA(REAL_MODULE_NAME));
    hex8(&text[101], (DWORD)GetModuleHandleA("WAIL32.DLL"));

    file = CreateFileA(PROBE_PATH, GENERIC_WRITE, 0, NULLPTR, CREATE_ALWAYS,
                       FILE_ATTRIBUTE_NORMAL, NULLPTR);
    if (file == INVALID_HANDLE) {
        return;
    }
    WriteFile(file, text, sizeof(text) - 1, &written, NULLPTR);
    CloseHandle(file);
}

BOOL __stdcall DllEntry(HINSTANCE instance, DWORD reason, LPVOID reserved)
{
    (void)reserved;
    if (reason == DLL_PROCESS_ATTACH) {
        proxy_init(instance);
        write_marker();
    }
    return TRUE;
}
