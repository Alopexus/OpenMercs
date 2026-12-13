/*
 * Guest-side telemetry shim for the Titanium reference runs.
 *
 * Stage 2: the instrument. Detours the per-Mech update, samples the simulation
 * clock and the player Mech's state, and writes the records defined in
 * docs/telemetry-record-format.md.
 *
 * Built freestanding: no C runtime, no static initialisers, no SSE. See
 * README.md for the build command and the reasoning.
 *
 * Every address below is a preferred address against mercsw.dll SHA-256
 * 0E3D7CCCB004EB7DC9FF8F6E9935AE1A9A71DEE3A69E52DBFD1CF42543662376. The module
 * base is resolved at run time and the delta recorded in the header; a nonzero
 * delta voids the run.
 */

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

/* Only these seven imports. All present on Windows 95 and later. */
__declspec(dllimport) HINSTANCE __stdcall GetModuleHandleA(LPCSTR name);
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

/* ------------------------------------------------------------------ */
/* Preferred addresses and object offsets                             */
/* ------------------------------------------------------------------ */

#define MODULE_PREFERRED_BASE 0x10000000u

#define A_PER_MECH_UPDATE 0x1003880Du /* detour target */
#define A_RAW_TICK_A 0x100A0B14u
#define A_RAW_TICK_B 0x100A0B18u
#define A_ADJ_TICKS 0x100A663Cu
#define A_FRAME_DELTA 0x100A6644u
#define A_CLOCK_MODE 0x100A6648u
#define A_MISSION_SECONDS 0x10200650u
#define A_GRAVITY 0x10090148u
#define A_PLAYER_IDENTITY 0x100AEA48u

#define O_HEAT_INPUT 0x0DC4u
#define O_HEAT_CURRENT 0x0DCCu
#define O_HEAT_DISSIPATION 0x0DD0u
/*
 * Not a boost mode, despite the name this field carried here and in
 * docs/behavior/boost-timer.md through four captures. It is the actor's
 * lifecycle state, stepped on a timer by the control update's eight-way
 * dispatch at 0x1003B41E: spawn writes 0, mode 0's case seeds the timer at
 * +0xDBC and writes 1, mode 1's case waits for it and writes 2. Every actor
 * reaches 2 six to eight seconds after it spawns. It looked like a boost state
 * only because 0x1003AB0E gates the charge drain on it being 2.
 */
#define O_LIFECYCLE_STATE 0x0DD4u
#define O_BOOST_CHARGE 0x0DF4u

/*
 * The reverse chain, end to end.
 *
 * Recovered from the control update at 0x1003A449 and the throttle-band helper
 * at 0x10028B00, and logged because a Mech visibly reverses in the original
 * while the recovered rules say it cannot. Every read below comes off a pointer
 * this function already holds, so the whole chain costs no new dereference.
 *
 *     movement = the hooked update's argument
 *     actor    = movement->[0]          (already `class_ptr` here)
 *     drive    = actor->[0x4C]          (already `detail_ptr` here)
 *
 * The chain the original walks, in order:
 *
 *     axis      = drive->[0x08]                          raw throttle input
 *     cmd       = axis * movement->[0xDE4] + 0.015625     -> movement->[0x48]
 *                 (or 0.03125 flat, from either shortcut latch)
 *     centred   = movement->[0x4C] - 0.015625            0x1003AFA8
 *     if centred < 1/2048:  centred = 0                  0x1003AFB4, ONE-SIDED
 *     target    = centred * movement->[0xDB8]            -> movement->[0x28]
 *     if actor->[0x84] == 2:                             0x1003AFF2
 *         target = target / 2.0 * -1.0                   0x1003B001, 0x1003B013
 *
 * `0x10087FDC`, the -1.0, has exactly one reference module-wide, so that is the
 * only negation there is. On the recovered rules a Mech never reaches it:
 * 0x10028BCE copies the reverse state into +0x84 only when actor->[0] == 4.
 *
 * A capture therefore names the link that carries the sign. See
 * docs/reference-runs/0005-the-reverse-capture.md.
 */
#define O_RAW_CLASS 0x00u          /* actor; 1 is a Mech, 4 a tank */
#define O_ACTOR_FLAGS 0x14u        /* actor; i16, bit 0x1 gates the drive block */
#define O_REVERSE_MODE 0x84u       /* actor; the halve-and-negate tests this */
#define O_REVERSE_STATE 0x88u      /* actor; set to 2 for every class */
#define O_DRIVE_THROTTLE_AXIS 0x08u    /* drive; f32, the raw axis */
#define O_DRIVE_REVERSE_DIRECTION 0x30u /* drive; u8, the named REVERSE_DIRECTION */
#define O_DRIVE_SHORTCUT_FORWARD 0x46u  /* drive; u8 one-shot latch */
#define O_DRIVE_SHORTCUT_REVERSE 0x47u  /* drive; u8 one-shot latch */
#define O_SPEED_LAST_TICK 0x24u    /* movement; i32, the ramp's stamp */
#define O_SPEED_TARGET 0x28u       /* movement; f32 */
#define O_SPEED_CURRENT 0x2Cu      /* movement; f32, what the HUD signs on */
#define O_SPEED_DURATION 0x30u     /* movement; f32 ramp duration in ticks */
#define O_COMMANDED_TARGET 0x48u   /* movement; f32, centred on 0.015625 */
#define O_COMMANDED_CURRENT 0x4Cu  /* movement; f32 */
#define O_TOP_SPEED_SCALE 0x0DB8u  /* movement; f32 */
#define O_THROTTLE_AXIS_SCALE 0x0DE4u /* movement; f32 */

/*
 * Movement state, recovered from the per-Mech update.
 *
 * The velocity triple is confirmed by the jump-thrust expression, which the
 * update computes as ((gravity - jump_accel) * 3620 * vel_y) / 100000 and which
 * matches the accepted specification exactly, pinning the middle component.
 *
 * Two triples are logged because the update reads velocity from the first and
 * writes the integrated result to the second, and which one a reader should
 * treat as "the" velocity is not yet settled. Recording both lets a capture
 * decide it instead of a guess.
 */
#define O_JUMP_ACCELERATION 0x0E20u
#define O_VELOCITY_IN 0x0E28u  /* x, y, z at +0, +4, +8 */
#define O_VELOCITY_OUT 0x0E34u /* x, y, z at +0, +4, +8 */

/*
 * Position lives in the record reached through the object's first field — the
 * same record whose +0x04 carries the identity the player test compares. The
 * update reads it, integrates, and writes it back.
 */
#define O_LINKED_POSITION 0x50u /* x, y, z at +0x50, +0x54, +0x58 */

/*
 * Damage. The general dispatcher addresses a section as
 *
 *     section = *(u32 *)(object + 0x58) + (location - 1) * 0x28
 *
 * for location codes 1 through 8, and the rear-armor request is the `0x8000`
 * bit of the location argument selecting the second float rather than a
 * different record. Within a section: front armor, rear armor, internal
 * structure, then a status word whose `0x8000` marks damaged and `0x4000`
 * breached.
 */
#define O_SECTION_ARRAY 0x58u
#define SECTION_STRIDE 0x28u
#define SECTION_COUNT 8
#define S_ARMOR_FRONT 0x00u
#define S_ARMOR_REAR 0x04u
#define S_INTERNAL 0x08u

/*
 * Weapons. The slot array is at *(u32 *)(object + 0x54) with a 0x40 stride.
 * Slot +0x04 indexes the compiled weapon table, whose 0x68 stride and heat
 * field the update confirms by adding the table's +0x44 entry into the heat
 * accumulator on each shot. Slot +0x10 is the cadence accumulator the update
 * advances by the frame delta.
 *
 * Only the selected weapon is logged. The slot count is not established, so
 * walking the array would be unbounded, and the reference run's cadence segment
 * selects one weapon at a time by design.
 */
#define O_WEAPON_ARRAY 0x54u
#define WEAPON_STRIDE 0x40u
/*
 * The slot's index into the compiled weapon table. Version 3 omitted it, and
 * the first version 3 capture could measure a cadence but not say which table
 * record it belonged to, which left an otherwise exact static-to-dynamic
 * correspondence at "probable".
 */
#define W_TYPE 0x04u
#define W_RECYCLE 0x10u
#define O_SELECTED_WEAPON 0x0DE0u

/* The prologue we displace: PUSH EBP; MOV EBP,ESP; SUB ESP,0x1F4 */
#define PROLOGUE_BYTES 9

/*
 * Operator marker key.
 *
 * The obvious candidates are missing from modern keyboards: Scroll Lock, Pause
 * and Num Lock are all absent from compact boards or buried on a function layer.
 * Caps Lock exists on every layout, and a search of the shipped `GAMEKEY.MAP`
 * finds it bound to nothing.
 *
 * **The backquote key was offered here as a second marker and it is not safe.**
 * `GAMEKEY.MAP` binds it to `REVERSE_DIRECTION`, alongside Backspace, so every
 * marker tap would also have toggled the reverse control -- silently, and in the
 * middle of the run it was being used to measure.
 *
 * **Reference run 0003 already found this**, and recorded it under *Not
 * measured*: "the backquote marker key is bound to REVERSE_DIRECTION and toggled
 * drive direction at each mark". It cost that session its throttle segment,
 * which is why the drive response was never measured. The finding was written
 * down and the instrument was never changed, so it lay in wait for two more
 * years of captures. Removed now rather than documented again, because a marker
 * key that is also a game binding has no safe use.
 *
 * Reference run 0005 is unaffected: it was flown on Caps Lock, and no marker
 * record falls within two records of a `REVERSE_DIRECTION` edge.
 *
 * Polling one key costs one call per frame against a frame of software
 * rasterisation, which is not a measurable perturbation.
 */
#define VK_CAPITAL 0x14 /* Caps Lock; bound to nothing in GAMEKEY.MAP */

/* ------------------------------------------------------------------ */
/* Record format, docs/telemetry-record-format.md                     */
/* ------------------------------------------------------------------ */

#define TELEMETRY_VERSION 6
#define RECORD_SIZE 256
/* About 7.1 MB. At the observed frame rate that is roughly ten minutes of
 * continuous logging; the overflow status bit reports if a run exceeds it. */
#define BUFFER_RECORDS 30000
#define OUTPUT_PATH "C:\\M2MTLM.BIN"

#define REASON_HEARTBEAT 0
#define REASON_BOOST_CHARGE 1
#define REASON_BOOST_CONTROL 2
#define REASON_HEAT 3
#define REASON_MISSION_SECOND 4
#define REASON_FRAME_DELTA 5
#define REASON_OPERATOR 6
#define REASON_DAMAGE 7
#define REASON_REVERSE 8
#define REASON_SPEED_SIGN 9

struct header {
    char magic[8];
    DWORD version;
    DWORD module_base;
    LONG base_delta;
    DWORD record_size;
    DWORD status;
    DWORD start_tick;
    float gravity;
};

struct record {
    DWORD raw_tick_a;
    DWORD raw_tick_b;
    LONG adjusted_ticks;
    LONG frame_delta;
    LONG mission_seconds;
    LONG boost_charge;
    LONG lifecycle_state;
    BYTE control_byte;
    BYTE reason;
    WORD reserved;
    float heat_current;
    float heat_input;
    float heat_dissipation;
    float pos_x;
    float pos_y;
    float pos_z;
    float vel_in_x;
    float vel_in_y;
    float vel_in_z;
    float vel_out_x;
    float vel_out_y;
    float vel_out_z;
    LONG selected_weapon;
    LONG weapon_type;
    LONG weapon_recycle;
    /* Per record, not merely in the header. The header is written at process
     * attach, before any mission loads, so it can only ever hold the compiled
     * default and cannot distinguish a 1.0 map from an unloaded one. */
    float gravity;
    float armor_front[SECTION_COUNT];
    float armor_rear[SECTION_COUNT];
    float internal[SECTION_COUNT];
    /* Version 6 appends rather than inserting, so every offset above is
     * unchanged and a version 5 decoder reads a version 6 record correctly up
     * to +0xC0. Versions 4 and 5 both inserted, and both cost a decoder edit. */
    LONG raw_class;
    LONG actor_flags;
    LONG reverse_mode;
    LONG reverse_state;
    BYTE reverse_direction;
    BYTE shortcut_forward;
    BYTE shortcut_reverse;
    BYTE reserved2;
    float throttle_axis;
    float throttle_axis_scale;
    float commanded_target;
    float commanded_current;
    LONG speed_last_tick;
    float speed_target;
    float speed_current;
    float speed_duration;
    float top_speed_scale;
    /* Run-level aggregates over the actors this instrument does not log,
     * repeated on every record because the header is written at attach. Take
     * the last record's value. See `census_non_player` below. */
    LONG ai_max_lifecycle_state;
    LONG ai_state2_samples;
};

/*
 * RECORD_SIZE is written into the header and every decoder trusts it, so a
 * disagreement with the struct would only surface after a capture had been
 * flown. This is C89 with no C runtime, so the assertion is a negative-size
 * array: it costs nothing and it fails the build instead of the run.
 */
typedef char record_size_matches_the_struct
    [(sizeof(struct record) == RECORD_SIZE) ? 1 : -1];

#define STATUS_HOOKED 0x0001
#define STATUS_BUFFER_OK 0x0002
#define STATUS_BASE_OK 0x0004
#define STATUS_OVERFLOW 0x0008

/* ------------------------------------------------------------------ */
/* State                                                              */
/* ------------------------------------------------------------------ */

static DWORD g_base;
static LONG g_delta;
static DWORD g_status;
static struct record *g_buffer;
static DWORD g_count;
static struct header g_header;

/* Last logged sample, for change detection. */
static LONG g_last_charge;
static LONG g_last_mode;
static BYTE g_last_control;
static BYTE g_last_reverse_direction;
static LONG g_last_reverse_mode;
static LONG g_last_reverse_state;
static int g_last_speed_sign;
static LONG g_last_second;
static LONG g_last_delta;
static float g_last_heat;
static float g_last_damage;
static BOOL g_have_last;
static BOOL g_marker_down;

/*
 * The non-player census.
 *
 * That the control update runs for AI actors as well as for the player has
 * never been shown directly — its entry has no direct caller, so the
 * identification rests on the state machine sitting in the same function as the
 * control update's own throttle shortcuts. The handover's cheap check for it was
 * a debugger breakpoint on 0x1003B56C with more than one actor alive.
 *
 * This is that check for free. `0xDD4` is written only by that dispatch, and
 * only mode 1's case writes `2`. So a non-player object ever observed at `2` is
 * a direct demonstration that the dispatch ran for it.
 */
static LONG g_ai_max_state;
static LONG g_ai_state2_samples;

static BYTE g_trampoline[32];

/* Jumped through by the naked stub. A direct `jmp g_trampoline` is ambiguous
 * in MSVC inline assembly â€” an array name can assemble as an indirect jump
 * through its first dword rather than a jump to its address â€” and the stub has
 * already restored every register by that point, so there is no scratch
 * register left to compute the address into. An explicit pointer removes the
 * ambiguity. */
static void *g_trampoline_entry;

#define REBASE(addr) ((DWORD)((addr) + (DWORD)g_delta))
#define RD32(addr) (*(volatile DWORD *)REBASE(addr))
#define RDS32(addr) (*(volatile LONG *)REBASE(addr))
#define RDF32(addr) (*(volatile float *)REBASE(addr))

/*
 * Freestanding support symbols.
 *
 * With no C runtime these have to be supplied by hand. Two subtleties:
 *
 * The compiler recognises a byte-fill or byte-copy loop and rewrites it as a
 * call to memset or memcpy â€” including inside the definitions of memset and
 * memcpy themselves, which would recurse forever. The volatile pointers below
 * defeat that recognition.
 *
 * __fltused is a marker the runtime normally defines; the compiler emits a
 * reference to it from any translation unit that touches floating point, and
 * this one reads heat values.
 */
int _fltused = 0x9875;

/* Both are intrinsics by default and cannot otherwise be defined. */
#pragma function(memset, memcpy)

void *__cdecl memset(void *dst, int value, unsigned int count)
{
    volatile BYTE *p = (volatile BYTE *)dst;
    while (count--) {
        *p++ = (BYTE)value;
    }
    return dst;
}

void *__cdecl memcpy(void *dst, const void *src, unsigned int count)
{
    volatile BYTE *d = (volatile BYTE *)dst;
    const volatile BYTE *s = (const volatile BYTE *)src;
    while (count--) {
        *d++ = *s++;
    }
    return dst;
}

/* ------------------------------------------------------------------ */
/* Sampling                                                           */
/* ------------------------------------------------------------------ */

/* Heat threshold bands, so a crossing is a change of band rather than a
 * change of value. Heat is continuous and would otherwise log every frame. */
static int heat_band(float heat)
{
    if (heat >= 100.0f) {
        return 4;
    }
    if (heat >= 80.0f) {
        return 3;
    }
    if (heat >= 65.0f) {
        return 2;
    }
    if (heat >= 40.0f) {
        return 1;
    }
    return 0;
}

/*
 * The sign of the signed speed, as the HUD reads it.
 *
 * `0x100696CB` shows the velocity magnitude and applies a minus sign and the
 * blue indicator when `movement->[0x2C]` falls below the threshold at
 * `0x100883B4`. So a reverse the operator can see is, by construction, this
 * field going negative — and a band on it makes the crossing a logged event
 * rather than something to be found afterwards in a per-frame dump.
 *
 * Exact zero is its own band. A Mech at a standstill sits there, and folding it
 * in with either side would make every start and stop look like a crossing.
 */
static int speed_sign(float speed)
{
    if (speed < 0.0f) {
        return -1;
    }
    if (speed > 0.0f) {
        return 1;
    }
    return 0;
}

/* Charge landmarks: zero, the 452-tick effect crossing, and full. */
static int charge_band(LONG charge)
{
    if (charge < 0) {
        return 0; /* sentinel */
    }
    if (charge == 0) {
        return 1;
    }
    if (charge < 452) {
        return 2;
    }
    if (charge < 1810) {
        return 3;
    }
    return 4;
}

/*
 * One aligned dword off a pointer the caller has already dereferenced. The
 * hooked function is the per-Mech update, so every object reaching it carries
 * this layout; the risk is the same one the player test already takes when it
 * reads the class pointer, and the build has no exception handler either way.
 */
static void census_non_player(void *object)
{
    LONG state = *(volatile LONG *)((DWORD)object + O_LIFECYCLE_STATE);
    if (state > g_ai_max_state) {
        g_ai_max_state = state;
    }
    if (state == 2) {
        g_ai_state2_samples++;
    }
}

static void sample(void *object)
{
    struct record *slot;
    DWORD class_ptr;
    DWORD detail_ptr;
    LONG charge;
    LONG mode;
    LONG second;
    LONG delta;
    BYTE control;
    BYTE reverse_direction;
    LONG reverse_mode;
    LONG reverse_state;
    float speed_current;
    float heat;
    BYTE reason;
    BOOL marker;
    LONG selected;
    LONG wtype;
    LONG recycle;
    DWORD weapons;
    DWORD sections;
    float damage_sum;
    float armour[SECTION_COUNT];
    float rear[SECTION_COUNT];
    float inner[SECTION_COUNT];
    int i;

    if (g_buffer == NULLPTR || g_count >= BUFFER_RECORDS) {
        if (g_buffer != NULLPTR) {
            g_status |= STATUS_OVERFLOW;
        }
        return;
    }
    if (object == NULLPTR) {
        return;
    }

    /* The game identifies the player by comparing an identity reached through
     * the object's first field. There is no global player pointer. Both reads
     * are raw; a malformed object would fault, and the build has no exception
     * handler. Guard what can be guarded cheaply. */
    class_ptr = *(volatile DWORD *)object;
    if (class_ptr == 0) {
        return;
    }
    if (*(volatile LONG *)(class_ptr + 4) != RDS32(A_PLAYER_IDENTITY)) {
        census_non_player(object);
        return; /* not the player's Mech */
    }

    detail_ptr = *(volatile DWORD *)(class_ptr + 0x4C);
    control = 0;
    reverse_direction = 0;
    if (detail_ptr != 0) {
        control = *(volatile BYTE *)(detail_ptr + 0x1D);
        reverse_direction =
            *(volatile BYTE *)(detail_ptr + O_DRIVE_REVERSE_DIRECTION);
    }

    reverse_mode = *(volatile LONG *)(class_ptr + O_REVERSE_MODE);
    reverse_state = *(volatile LONG *)(class_ptr + O_REVERSE_STATE);
    speed_current = *(volatile float *)((DWORD)object + O_SPEED_CURRENT);

    charge = *(volatile LONG *)((DWORD)object + O_BOOST_CHARGE);
    mode = *(volatile LONG *)((DWORD)object + O_LIFECYCLE_STATE);
    heat = *(volatile float *)((DWORD)object + O_HEAT_CURRENT);
    second = RDS32(A_MISSION_SECONDS);
    delta = RDS32(A_FRAME_DELTA);

    /* Selected weapon and its cadence accumulator. A negative selection means
     * no weapon is chosen, and the array pointer is checked because a Mech
     * under construction can carry a null one. */
    selected = *(volatile LONG *)((DWORD)object + O_SELECTED_WEAPON);
    recycle = -1;
    wtype = -1;
    weapons = *(volatile DWORD *)((DWORD)object + O_WEAPON_ARRAY);
    if (weapons != 0 && selected >= 0) {
        recycle = *(volatile LONG *)(weapons + selected * WEAPON_STRIDE
                                     + W_RECYCLE);
        wtype = *(volatile LONG *)(weapons + selected * WEAPON_STRIDE + W_TYPE);
    }

    /* Damage. Locations are one-based, so section i sits at (i) * stride from
     * a base biased one stride low, exactly as the dispatcher computes it. */
    sections = *(volatile DWORD *)((DWORD)object + O_SECTION_ARRAY);
    damage_sum = 0.0f;
    for (i = 0; i < SECTION_COUNT; i++) {
        DWORD s;
        if (sections == 0) {
            armour[i] = rear[i] = inner[i] = 0.0f;
            continue;
        }
        s = sections + i * SECTION_STRIDE;
        armour[i] = *(volatile float *)(s + S_ARMOR_FRONT);
        rear[i] = *(volatile float *)(s + S_ARMOR_REAR);
        inner[i] = *(volatile float *)(s + S_INTERNAL);
        damage_sum += armour[i] + rear[i] + inner[i];
    }

    marker = (GetAsyncKeyState(VK_CAPITAL) & 0x8000) ? TRUE : FALSE;

    /* Change-triggered, with a heartbeat every mission second. Ordered so the
     * most specific reason wins when several apply at once. */
    if (!g_have_last) {
        reason = REASON_HEARTBEAT;
    } else if (marker && !g_marker_down) {
        reason = REASON_OPERATOR;
    } else if (reverse_direction != g_last_reverse_direction
               || reverse_mode != g_last_reverse_mode
               || reverse_state != g_last_reverse_state) {
        reason = REASON_REVERSE;
    } else if (speed_sign(speed_current) != g_last_speed_sign) {
        reason = REASON_SPEED_SIGN;
    } else if (control != g_last_control || mode != g_last_mode) {
        reason = REASON_BOOST_CONTROL;
    } else if (charge_band(charge) != charge_band(g_last_charge)) {
        reason = REASON_BOOST_CHARGE;
    } else if (heat_band(heat) != heat_band(g_last_heat)) {
        reason = REASON_HEAT;
    } else if (damage_sum != g_last_damage) {
        reason = REASON_DAMAGE;
    } else if (delta != g_last_delta) {
        reason = REASON_FRAME_DELTA;
    } else if (second != g_last_second) {
        reason = REASON_MISSION_SECOND;
    } else {
        g_marker_down = marker;
        return; /* nothing worth a record */
    }

    g_marker_down = marker;

    slot = &g_buffer[g_count];
    slot->raw_tick_a = RD32(A_RAW_TICK_A);
    slot->raw_tick_b = RD32(A_RAW_TICK_B);
    slot->adjusted_ticks = RDS32(A_ADJ_TICKS);
    slot->frame_delta = delta;
    slot->mission_seconds = second;
    slot->boost_charge = charge;
    slot->lifecycle_state = mode;
    slot->control_byte = control;
    slot->reason = reason;
    slot->reserved = 0;
    slot->heat_current = heat;
    slot->heat_input = *(volatile float *)((DWORD)object + O_HEAT_INPUT);
    slot->heat_dissipation =
        *(volatile float *)((DWORD)object + O_HEAT_DISSIPATION);
    slot->pos_x = *(volatile float *)(class_ptr + O_LINKED_POSITION);
    slot->pos_y = *(volatile float *)(class_ptr + O_LINKED_POSITION + 4);
    slot->pos_z = *(volatile float *)(class_ptr + O_LINKED_POSITION + 8);
    slot->vel_in_x = *(volatile float *)((DWORD)object + O_VELOCITY_IN);
    slot->vel_in_y = *(volatile float *)((DWORD)object + O_VELOCITY_IN + 4);
    slot->vel_in_z = *(volatile float *)((DWORD)object + O_VELOCITY_IN + 8);
    slot->vel_out_x = *(volatile float *)((DWORD)object + O_VELOCITY_OUT);
    slot->vel_out_y = *(volatile float *)((DWORD)object + O_VELOCITY_OUT + 4);
    slot->vel_out_z = *(volatile float *)((DWORD)object + O_VELOCITY_OUT + 8);
    slot->selected_weapon = selected;
    slot->weapon_type = wtype;
    slot->weapon_recycle = recycle;
    slot->gravity = RDF32(A_GRAVITY);
    for (i = 0; i < SECTION_COUNT; i++) {
        slot->armor_front[i] = armour[i];
        slot->armor_rear[i] = rear[i];
        slot->internal[i] = inner[i];
    }
    /* The reverse chain. `actor_flags` is read as the original reads it, as a
     * signed 16-bit field, because 0x1003A4BC is a MOVSX on a word. */
    slot->raw_class = *(volatile LONG *)(class_ptr + O_RAW_CLASS);
    slot->actor_flags = *(volatile short *)(class_ptr + O_ACTOR_FLAGS);
    slot->reverse_mode = reverse_mode;
    slot->reverse_state = reverse_state;
    slot->reverse_direction = reverse_direction;
    slot->shortcut_forward = 0;
    slot->shortcut_reverse = 0;
    slot->throttle_axis = 0.0f;
    if (detail_ptr != 0) {
        slot->shortcut_forward =
            *(volatile BYTE *)(detail_ptr + O_DRIVE_SHORTCUT_FORWARD);
        slot->shortcut_reverse =
            *(volatile BYTE *)(detail_ptr + O_DRIVE_SHORTCUT_REVERSE);
        slot->throttle_axis =
            *(volatile float *)(detail_ptr + O_DRIVE_THROTTLE_AXIS);
    }
    slot->reserved2 = 0;
    slot->throttle_axis_scale =
        *(volatile float *)((DWORD)object + O_THROTTLE_AXIS_SCALE);
    slot->commanded_target =
        *(volatile float *)((DWORD)object + O_COMMANDED_TARGET);
    slot->commanded_current =
        *(volatile float *)((DWORD)object + O_COMMANDED_CURRENT);
    slot->speed_last_tick = *(volatile LONG *)((DWORD)object + O_SPEED_LAST_TICK);
    slot->speed_target = *(volatile float *)((DWORD)object + O_SPEED_TARGET);
    slot->speed_current = speed_current;
    slot->speed_duration = *(volatile float *)((DWORD)object + O_SPEED_DURATION);
    slot->top_speed_scale =
        *(volatile float *)((DWORD)object + O_TOP_SPEED_SCALE);
    slot->ai_max_lifecycle_state = g_ai_max_state;
    slot->ai_state2_samples = g_ai_state2_samples;
    g_count++;

    g_last_charge = charge;
    g_last_mode = mode;
    g_last_control = control;
    g_last_second = second;
    g_last_delta = delta;
    g_last_heat = heat;
    g_last_damage = damage_sum;
    g_last_reverse_direction = reverse_direction;
    g_last_reverse_mode = reverse_mode;
    g_last_reverse_state = reverse_state;
    g_last_speed_sign = speed_sign(speed_current);
    g_have_last = TRUE;
}

/* ------------------------------------------------------------------ */
/* Detour                                                             */
/* ------------------------------------------------------------------ */

/* Naked, so the hooked function's calling convention is irrelevant: nothing
 * returns through this stub. It samples and jumps to the trampoline, which
 * replays the displaced prologue and rejoins the original body. */
static __declspec(naked) void hook_entry(void)
{
    __asm {
        pushad
        pushfd
        /* 8 registers + flags + return address = 0x24; arg 1 sits at 0x28. */
        mov eax, [esp + 0x28]
        push eax
        call sample
        add esp, 4
        popfd
        popad
        jmp dword ptr [g_trampoline_entry]
    }
}

static BOOL install_hook(void)
{
    BYTE *target;
    BYTE *tramp = g_trampoline;
    DWORD old;
    LONG rel;

    target = (BYTE *)REBASE(A_PER_MECH_UPDATE);
    g_trampoline_entry = tramp;

    /* Trampoline: the displaced prologue, then a jump back past it. */
    if (!VirtualProtect(tramp, sizeof(g_trampoline),
                        PAGE_EXECUTE_READWRITE, &old)) {
        return FALSE;
    }
    memcpy(tramp, target, PROLOGUE_BYTES);
    tramp[PROLOGUE_BYTES] = 0xE9;
    rel = (LONG)(target + PROLOGUE_BYTES)
        - (LONG)(tramp + PROLOGUE_BYTES + 5);
    *(LONG *)(tramp + PROLOGUE_BYTES + 1) = rel;

    /* Patch: a five-byte relative jump to the stub. */
    if (!VirtualProtect(target, PROLOGUE_BYTES, PAGE_EXECUTE_READWRITE, &old)) {
        return FALSE;
    }
    rel = (LONG)(BYTE *)hook_entry - (LONG)(target + 5);
    target[0] = 0xE9;
    *(LONG *)(target + 1) = rel;
    /* The remaining displaced bytes become one-byte no-ops so a disassembly
     * of the patched region stays coherent. */
    target[5] = 0x90;
    target[6] = 0x90;
    target[7] = 0x90;
    target[8] = 0x90;
    VirtualProtect(target, PROLOGUE_BYTES, old, &old);
    return TRUE;
}

/* ------------------------------------------------------------------ */
/* Lifecycle                                                          */
/* ------------------------------------------------------------------ */

static void flush(void)
{
    HANDLE file;
    DWORD written;

    if (g_buffer == NULLPTR || g_count == 0) {
        return;
    }
    file = CreateFileA(OUTPUT_PATH, GENERIC_WRITE, 0, NULLPTR, CREATE_ALWAYS,
                       FILE_ATTRIBUTE_NORMAL, NULLPTR);
    if (file == INVALID_HANDLE) {
        return;
    }
    g_header.status = g_status;
    WriteFile(file, &g_header, sizeof(g_header), &written, NULLPTR);
    WriteFile(file, g_buffer, g_count * RECORD_SIZE, &written, NULLPTR);
    CloseHandle(file);
}

static void startup(void)
{
    HINSTANCE module;

    memset(&g_header, 0, sizeof(g_header));
    g_header.magic[0] = 'M';
    g_header.magic[1] = '2';
    g_header.magic[2] = 'M';
    g_header.magic[3] = 'T';
    g_header.magic[4] = 'L';
    g_header.magic[5] = 'M';
    g_header.version = TELEMETRY_VERSION;
    g_header.record_size = RECORD_SIZE;

    module = GetModuleHandleA("mercsw.dll");
    if (module == NULLPTR) {
        return; /* status stays zero; the run is void and says so */
    }
    g_base = (DWORD)module;
    g_delta = (LONG)(g_base - MODULE_PREFERRED_BASE);
    g_header.module_base = g_base;
    g_header.base_delta = g_delta;
    /* The module is resolved, not assumed. On the reference guest it does not
     * get its preferred base — it was observed at 0x011F0000, a delta of
     * -0x0EE10000 — so a nonzero delta is the normal case and every read goes
     * through REBASE. What matters is that the base was found at all. */
    g_status |= STATUS_BASE_OK;

    g_buffer = (struct record *)VirtualAlloc(
        NULLPTR, BUFFER_RECORDS * RECORD_SIZE, MEM_COMMIT | MEM_RESERVE,
        PAGE_READWRITE);
    if (g_buffer != NULLPTR) {
        g_status |= STATUS_BUFFER_OK;
    }

    g_header.start_tick = RD32(A_RAW_TICK_A);
    g_header.gravity = RDF32(A_GRAVITY);

    if (install_hook()) {
        g_status |= STATUS_HOOKED;
    }
    g_header.status = g_status;
}

BOOL __stdcall DllEntry(HINSTANCE instance, DWORD reason, LPVOID reserved)
{
    (void)instance;
    (void)reserved;
    if (reason == DLL_PROCESS_ATTACH) {
        startup();
    } else if (reason == DLL_PROCESS_DETACH) {
        flush();
    }
    return TRUE;
}
