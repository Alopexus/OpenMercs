/* OpenMercs native Smacker process adapter, 2026. LGPL-2.1-or-later.
 * Corresponding source includes this file, build.rs and third_party/libsmacker.
 * Binary stdin: u32 length, original SMK bytes. stdout: OMV1 + LE metadata,
 * then each frame's palette (768), indices (w*h), seven sized PCM blocks.
 * No borrowed buffer survives smk_next. No runtime FFmpeg or game assets. */
#include "smacker.h"
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
#include <io.h>
#include <fcntl.h>
#else
#include <sys/resource.h>
#endif
static uint32_t le(const unsigned char *p) {
    return (uint32_t)p[0] | (uint32_t)p[1]<<8 | (uint32_t)p[2]<<16 | (uint32_t)p[3]<<24;
}
static void word(uint32_t n) {
    unsigned char b[4]={(unsigned char)n,(unsigned char)(n>>8),(unsigned char)(n>>16),(unsigned char)(n>>24)};
    if (fwrite(b,1,4,stdout)!=4) exit(3);
}
static void put(const void *p,size_t n) { if (n && (!p || fwrite(p,1,n,stdout)!=n)) exit(3); }
int main(void) {
    unsigned char length[4], *bytes, mask, channels[7],depth[7],scale;
    unsigned long w,h,frames,rates[7],i,t,n; double us;
    uint32_t size,count,flags,trees; uint64_t offset;
    smk decoder;
#ifdef _WIN32
    HANDLE job=CreateJobObjectW(NULL,NULL);
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION limits={0};
    SetErrorMode(SEM_FAILCRITICALERRORS|SEM_NOGPFAULTERRORBOX|SEM_NOOPENFILEERRORBOX);
    limits.BasicLimitInformation.LimitFlags=JOB_OBJECT_LIMIT_PROCESS_MEMORY|JOB_OBJECT_LIMIT_PROCESS_TIME;
    limits.ProcessMemoryLimit=256u*1024u*1024u;
    limits.BasicLimitInformation.PerProcessUserTimeLimit.QuadPart=30LL*10000000LL;
    if(!job || !SetInformationJobObject(job,JobObjectExtendedLimitInformation,&limits,sizeof(limits)) || !AssignProcessToJobObject(job,GetCurrentProcess())) return 9;
    _setmode(_fileno(stdin),_O_BINARY); _setmode(_fileno(stdout),_O_BINARY);
#else
    struct rlimit cpu={30,30};
#ifndef __APPLE__
    struct rlimit memory={256u*1024u*1024u,256u*1024u*1024u};
#ifdef __ANDROID__
    /* Android's allocator (Scudo) reserves address space far past 256 MiB,
     * so an RLIMIT_AS this low aborts the helper at its first allocation
     * (seen on Android 16, 2026-11-29); RLIMIT_DATA bounds the memory it
     * writes instead. */
    if(setrlimit(RLIMIT_DATA,&memory)) return 9;
#else
    if(setrlimit(RLIMIT_AS,&memory)) return 9;
#endif
#endif
    /* macOS refuses RLIMIT_AS and RLIMIT_DATA with EINVAL, soft or hard, so the
     * memory bound there is the size validation below, which caps every block. */
    if(setrlimit(RLIMIT_CPU,&cpu)) return 9;
#endif
    if(fread(length,1,4,stdin)!=4) return 1;
    size=le(length); if(size<104 || size>64u*1024u*1024u) return 1;
    bytes=malloc(size); if(!bytes || fread(bytes,1,size,stdin)!=size) return 1;
    if(memcmp(bytes,"SMK2",4) && memcmp(bytes,"SMK4",4)) return 1;
    w=le(bytes+4); h=le(bytes+8); count=le(bytes+12); flags=le(bytes+20); trees=le(bytes+52);
    if(!w || !h || w>2048 || h>2048 || w%4 || h%4 || !count || count>100000 || flags>1 || trees>8u*1024u*1024u) return 1;
    for(t=0;t<7;t++) if(le(bytes+24+t*4)>8u*1024u*1024u || (le(bytes+72+t*4)&0x0c000000u)) return 1;
    count+=(flags&1); offset=104u+(uint64_t)count*5u+trees;
    if(offset>size) return 1;
    for(i=0;i<count;i++) {
        uint64_t cursor=offset, end;
        unsigned char type=bytes[104+count*4+i];
        n=le(bytes+104+i*4)&~3u; if(n>16u*1024u*1024u) return 1;
        offset+=n; if(offset>size) return 1; end=offset;
        if(type&1) {uint32_t palette; if(cursor>=end) return 1; palette=bytes[cursor]*4u; if(!palette || palette>end-cursor) return 1; cursor+=palette;}
        for(t=0;t<7;t++) if(type&(2u<<t)) {
            uint32_t block, unpacked, format=le(bytes+72+t*4);
            if(end-cursor<4 || !(format&0x40000000u)) return 1;
            block=le(bytes+cursor);if(block<4 || block>end-cursor) return 1;
            if(format&0x80000000u) {if(block<8) return 1; unpacked=le(bytes+cursor+4);} else {unpacked=block-4;}
            if(unpacked>le(bytes+24+t*4)) return 1;
            cursor+=block;
        }
    }
    decoder=smk_open_memory(bytes,size); free(bytes); if(!decoder) return 2;
    if(smk_info_all(decoder,NULL,&frames,&us) || smk_info_video(decoder,&w,&h,&scale) || smk_info_audio(decoder,&mask,channels,depth,rates)) return 2;
    if(us<1000 || us>10000000 || frames>100000 || scale>2) return 2;
    put("OMV1",4); word(w);word(h);word(frames);word((uint32_t)us);word(scale);
    for(t=0;t<7;t++) {word((mask&(1u<<t))?rates[t]:0);word(channels[t]);word(depth[t]);}
    smk_enable_all(decoder,0xff);
    for(i=0;i<frames;i++) {
        int status=i?smk_next(decoder):smk_first(decoder);
        if(status!=SMK_MORE && status!=SMK_LAST) return 2;
        put(smk_get_palette(decoder),768);put(smk_get_video(decoder),w*h);
        for(t=0;t<7;t++) {
            n=(mask&(1u<<t))?smk_get_audio_size(decoder,(unsigned char)t):0;
            if(n>8u*1024u*1024u) return 2;
            word(n); if(n) put(smk_get_audio(decoder,(unsigned char)t),n);
        }
        fflush(stdout);
    }
    smk_close(decoder);return 0;
}
