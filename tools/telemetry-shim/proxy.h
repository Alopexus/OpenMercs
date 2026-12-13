/*
 * Shared surface between the generated thunks and the proxy core.
 *
 * Freestanding: no C runtime, no windows.h. The Win32 declarations here are
 * the whole external surface the proxy uses.
 */

#ifndef PROXY_H
#define PROXY_H

typedef int BOOL;
typedef unsigned char BYTE;
typedef unsigned short WORD;
typedef unsigned long DWORD;
typedef int LONG;
typedef void *LPVOID;
typedef void *HANDLE;
typedef void *HINSTANCE;
typedef const char *LPCSTR;

#define TRUE 1
#define FALSE 0
#define NULLPTR ((void *)0)

#define DLL_PROCESS_ATTACH 1
#define DLL_PROCESS_DETACH 0

#define MEM_COMMIT 0x1000
#define MEM_RESERVE 0x2000
#define PAGE_READWRITE 0x04
#define PAGE_EXECUTE_READWRITE 0x40

#define GENERIC_WRITE 0x40000000
#define CREATE_ALWAYS 2
#define FILE_ATTRIBUTE_NORMAL 0x80
#define INVALID_HANDLE ((HANDLE)-1)

__declspec(dllimport) HINSTANCE __stdcall GetModuleHandleA(LPCSTR name);
__declspec(dllimport) DWORD __stdcall GetModuleFileNameA(HINSTANCE module,
                                                         char *buffer,
                                                         DWORD size);
__declspec(dllimport) HINSTANCE __stdcall LoadLibraryA(LPCSTR name);
__declspec(dllimport) void *__stdcall GetProcAddress(HINSTANCE module,
                                                     LPCSTR name);
__declspec(dllimport) LPVOID __stdcall VirtualAlloc(LPVOID addr, DWORD size,
                                                    DWORD type, DWORD protect);
__declspec(dllimport) BOOL __stdcall VirtualProtect(LPVOID addr, DWORD size,
                                                    DWORD nu, DWORD *old);
__declspec(dllimport) HANDLE __stdcall CreateFileA(LPCSTR name, DWORD access,
                                                   DWORD share, LPVOID sa,
                                                   DWORD disp, DWORD flags,
                                                   HANDLE tmpl);
__declspec(dllimport) BOOL __stdcall WriteFile(HANDLE f, const void *buf,
                                               DWORD len, DWORD *written,
                                               LPVOID ov);
__declspec(dllimport) BOOL __stdcall CloseHandle(HANDLE h);
__declspec(dllimport) short __stdcall GetAsyncKeyState(int key);

/* The module this proxy stands in front of, without extension. */
#define REAL_MODULE_NAME "WAIL32R.DLL"

/* Generated in thunks.c. */
extern void *g_slots[];
extern const char *const g_names[];

/* Records our own instance so the real module can be found by absolute path
 * rather than by whatever the process working directory happens to be. */
void proxy_init(HINSTANCE self);

/* Called by a thunk whose slot is still empty. Always returns something
 * jumpable; on failure that is a stub which reports rather than faulting at a
 * null address. */
void *__cdecl proxy_resolve(int index);

/* Written beside the real module when resolution fails, so a deployment
 * problem is visible in the guest instead of silent. */
void proxy_report(const char *what);

#endif /* PROXY_H */
