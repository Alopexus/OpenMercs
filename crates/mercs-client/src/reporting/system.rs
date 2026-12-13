//! **What a report says about the machine and the moment** (ADR 0195):
//! the time (the player's own on Windows, with its offset from UTC, so a
//! file's name reads as the clock on the wall did; UTC elsewhere), the
//! system and its version, the processor and the memory, and a crash's
//! frames as module and offset. Windows is asked through its own calls,
//! declared here as the client's other few are; elsewhere the standard
//! library's names stand in.

use std::time::{SystemTime, UNIX_EPOCH};

/// A moment on a calendar, to the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    /// Minutes east of UTC, for a local time; `None` for UTC itself.
    pub offset: Option<i32>,
}

/// The days since 1970-01-01 of a calendar date (Howard Hinnant's
/// `days_from_civil`).
#[must_use]
#[cfg_attr(not(windows), allow(dead_code))]
pub fn days_of(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let month = i64::from(month);
    let doy = (153 * if month > 2 { month - 3 } else { month + 9 } + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

impl Civil {
    /// The calendar time of `unix` seconds since 1970 (the days'
    /// arithmetic is Howard Hinnant's `civil_from_days`).
    #[must_use]
    pub fn of_unix(unix: i64) -> Civil {
        let days = unix.div_euclid(86_400);
        let seconds = unix.rem_euclid(86_400);
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let year = yoe + era * 400 + i64::from(month <= 2);
        Civil {
            year,
            month,
            day,
            hour: (seconds / 3600) as u32,
            minute: (seconds / 60 % 60) as u32,
            second: (seconds % 60) as u32,
            offset: None,
        }
    }

    /// Seconds since 1970 of the calendar time, as if it were UTC.
    #[must_use]
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn as_unix(&self) -> i64 {
        days_of(self.year, self.month, self.day) * 86_400
            + i64::from(self.hour * 3600 + self.minute * 60 + self.second)
    }

    /// Now in UTC.
    #[must_use]
    pub fn utc_now() -> Civil {
        let unix = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(after) => i64::try_from(after.as_secs()).unwrap_or(i64::MAX),
            Err(before) => -i64::try_from(before.duration().as_secs()).unwrap_or(i64::MAX),
        };
        Civil::of_unix(unix)
    }

    /// **Now, on the player's clock**: Windows' local time, with its
    /// offset from UTC to the minute; UTC elsewhere.
    #[cfg(windows)]
    #[must_use]
    pub fn now() -> Civil {
        let utc = Civil::utc_now();
        let mut local = windows::SystemTime::default();
        // SAFETY: fills the structure it is handed.
        unsafe { windows::GetLocalTime(&mut local) };
        let mut now = Civil {
            year: i64::from(local.year),
            month: u32::from(local.month),
            day: u32::from(local.day),
            hour: u32::from(local.hour),
            minute: u32::from(local.minute),
            second: u32::from(local.second),
            offset: None,
        };
        if !(1..=12).contains(&now.month) || now.day == 0 {
            return utc;
        }
        let east = (now.as_unix() - utc.as_unix() + 30).div_euclid(60);
        now.offset = Some(i32::try_from(east).unwrap_or(0));
        now
    }

    #[cfg(not(windows))]
    #[must_use]
    pub fn now() -> Civil {
        Civil::utc_now()
    }

    /// For a file's name: `2026-11-12_01-23-45`, which sorts as time does.
    #[must_use]
    pub fn stamp(&self) -> String {
        format!(
            "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }

    /// For a reader: `2026-11-12 03:23:45 (UTC+11:00)`, or `... UTC`.
    #[must_use]
    pub fn readable(&self) -> String {
        let zone = match self.offset {
            None => " UTC".to_owned(),
            Some(east) => format!(
                " (UTC{}{:02}:{:02})",
                if east < 0 { '-' } else { '+' },
                east.unsigned_abs() / 60,
                east.unsigned_abs() % 60
            ),
        };
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}{zone}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }

    #[must_use]
    pub fn dos(&self) -> super::zip::DosTime {
        super::zip::DosTime::new(
            self.year,
            self.month,
            self.day,
            self.hour,
            self.minute,
            self.second,
        )
    }
}

/// **The system, in a line**: its name and version, the processor, the
/// threads and the memory, as far as each is known.
#[must_use]
pub fn summary() -> String {
    let mut parts = vec![format!("{} ({})", os(), std::env::consts::ARCH)];
    if let Some(cpu) = processor() {
        parts.push(cpu);
    }
    if let Ok(threads) = std::thread::available_parallelism() {
        parts.push(format!("{threads} logical processors"));
    }
    if let Some(bytes) = memory() {
        parts.push(format!(
            "{:.1} GiB of memory",
            bytes as f64 / f64::from(1u32 << 30)
        ));
    }
    parts.join(", ")
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;

    #[repr(C)]
    pub struct OsVersionInfo {
        pub size: u32,
        pub major: u32,
        pub minor: u32,
        pub build: u32,
        pub platform: u32,
        pub service_pack: [u16; 128],
    }

    #[repr(C)]
    pub struct MemoryStatus {
        pub length: u32,
        pub load: u32,
        pub total_physical: u64,
        pub available_physical: u64,
        pub total_page_file: u64,
        pub available_page_file: u64,
        pub total_virtual: u64,
        pub available_virtual: u64,
        pub available_extended_virtual: u64,
    }

    /// Windows' `SYSTEMTIME`.
    #[repr(C)]
    #[derive(Default)]
    pub struct SystemTime {
        pub year: u16,
        pub month: u16,
        pub day_of_week: u16,
        pub day: u16,
        pub hour: u16,
        pub minute: u16,
        pub second: u16,
        pub milliseconds: u16,
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        pub fn RtlGetVersion(info: *mut OsVersionInfo) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn GetLocalTime(time: *mut SystemTime);
        pub fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
        pub fn RtlCaptureStackBackTrace(
            skip: u32,
            capture: u32,
            frames: *mut *mut c_void,
            hash: *mut u32,
        ) -> u16;
        pub fn GetModuleHandleExW(flags: u32, address: *const u16, module: *mut *mut c_void)
        -> i32;
        pub fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, size: u32) -> u32;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        pub fn RegGetValueW(
            key: isize,
            subkey: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut c_void,
            size: *mut u32,
        ) -> i32;
    }

    pub const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
    pub const RRF_RT_REG_SZ: u32 = 0x0000_0002;
    pub const FROM_ADDRESS: u32 = 0x0000_0004;
    pub const UNCHANGED_REFCOUNT: u32 = 0x0000_0002;

    pub fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }
}

/// The system's name and version: `Windows 11 (10.0.26200)`.
#[cfg(windows)]
#[must_use]
pub fn os() -> String {
    let mut info = windows::OsVersionInfo {
        size: std::mem::size_of::<windows::OsVersionInfo>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
        service_pack: [0; 128],
    };
    // SAFETY: fills the structure whose size it is handed.
    let status = unsafe { windows::RtlGetVersion(&mut info) };
    if status != 0 {
        return "Windows".to_owned();
    }
    let name = match (info.major, info.build) {
        (10, build) if build >= 22_000 => "Windows 11",
        (10, _) => "Windows 10",
        _ => "Windows",
    };
    format!("{name} ({}.{}.{})", info.major, info.minor, info.build)
}

#[cfg(not(windows))]
#[must_use]
pub fn os() -> String {
    std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("PRETTY_NAME="))
                .map(|name| name.trim_matches('"').to_owned())
        })
        .unwrap_or_else(|| std::env::consts::OS.to_owned())
}

/// The processor's name, where the system says it.
#[cfg(windows)]
#[must_use]
pub fn processor() -> Option<String> {
    let key = windows::wide(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0");
    let value = windows::wide("ProcessorNameString");
    let mut buffer = [0u16; 256];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    // SAFETY: reads one string value into the buffer whose size it is
    // handed, and says how many bytes it wrote.
    let status = unsafe {
        windows::RegGetValueW(
            windows::HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            windows::RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return None;
    }
    let units = (size as usize / 2).min(buffer.len());
    let name = String::from_utf16_lossy(&buffer[..units]);
    let name = name.trim_matches(char::from(0)).trim();
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(not(windows))]
#[must_use]
pub fn processor() -> Option<String> {
    std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("model name"))
                .and_then(|rest| rest.split_once(':'))
                .map(|(_, name)| name.trim().to_owned())
        })
}

/// The physical memory, in bytes.
#[cfg(windows)]
#[must_use]
pub fn memory() -> Option<u64> {
    let mut status = windows::MemoryStatus {
        length: std::mem::size_of::<windows::MemoryStatus>() as u32,
        load: 0,
        total_physical: 0,
        available_physical: 0,
        total_page_file: 0,
        available_page_file: 0,
        total_virtual: 0,
        available_virtual: 0,
        available_extended_virtual: 0,
    };
    // SAFETY: fills the structure whose length it is handed.
    let ok = unsafe { windows::GlobalMemoryStatusEx(&mut status) };
    (ok != 0).then_some(status.total_physical)
}

#[cfg(not(windows))]
#[must_use]
pub fn memory() -> Option<u64> {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("MemTotal:"))
                .and_then(|rest| rest.trim().strip_suffix("kB"))
                .and_then(|kib| kib.trim().parse::<u64>().ok())
                .map(|kib| kib * 1024)
        })
}

/// **This thread's frames as module and offset** (`mercs-client.exe+0x1a2b3c`),
/// which the build's symbols name later where the exe was shipped without
/// them. Windows alone; empty elsewhere.
#[cfg(windows)]
#[must_use]
pub fn frames() -> Vec<String> {
    let mut frames = [std::ptr::null_mut::<std::ffi::c_void>(); 62];
    // SAFETY: writes at most the array's length of return addresses.
    let count = unsafe {
        windows::RtlCaptureStackBackTrace(
            1,
            frames.len() as u32,
            frames.as_mut_ptr(),
            std::ptr::null_mut(),
        )
    };
    frames[..usize::from(count)]
        .iter()
        .map(|&address| {
            let mut module = std::ptr::null_mut();
            // SAFETY: looks up the module holding an address without
            // taking a reference on it; the module is this process's.
            let found = unsafe {
                windows::GetModuleHandleExW(
                    windows::FROM_ADDRESS | windows::UNCHANGED_REFCOUNT,
                    address.cast(),
                    &mut module,
                )
            };
            if found == 0 || module.is_null() {
                return format!("{address:p}");
            }
            let mut name = [0u16; 260];
            // SAFETY: writes at most the buffer's length of the module's path.
            let length = unsafe {
                windows::GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32)
            };
            let path = String::from_utf16_lossy(&name[..(length as usize).min(name.len())]);
            let leaf = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_owned();
            format!("{leaf}+{:#x}", address as usize - module as usize)
        })
        .collect()
}

#[cfg(not(windows))]
#[must_use]
pub fn frames() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_times_are_right_either_side_of_leap_days() {
        assert_eq!(Civil::of_unix(0).stamp(), "1970-01-01_00-00-00");
        assert_eq!(Civil::of_unix(951_782_400).stamp(), "2000-02-29_00-00-00");
        assert_eq!(Civil::of_unix(951_868_800).stamp(), "2000-03-01_00-00-00");
        assert_eq!(
            Civil::of_unix(1_700_000_000).readable(),
            "2023-11-14 22:13:20 UTC"
        );
        assert_eq!(Civil::of_unix(1_798_761_599).stamp(), "2026-12-31_23-59-59");
        assert_eq!(Civil::of_unix(-1).stamp(), "1969-12-31_23-59-59");
        for unix in [
            0,
            951_782_400,
            951_868_800,
            1_700_000_000,
            1_798_761_599,
            -1,
            -86_401,
        ] {
            assert_eq!(Civil::of_unix(unix).as_unix(), unix);
        }
        let local = Civil {
            offset: Some(11 * 60),
            ..Civil::of_unix(1_700_000_000)
        };
        assert_eq!(local.readable(), "2023-11-14 22:13:20 (UTC+11:00)");
        let west = Civil {
            offset: Some(-(3 * 60 + 30)),
            ..local
        };
        assert!(west.readable().ends_with("(UTC-03:30)"));
    }

    #[test]
    fn now_is_the_clocks_and_its_offset_is_a_zones() {
        let now = Civil::now();
        let utc = Civil::utc_now();
        let east = i64::from(now.offset.unwrap_or(0));
        assert!(east.abs() <= 14 * 60, "{now:?}");
        assert!(
            (now.as_unix() - east * 60 - utc.as_unix()).abs() <= 2,
            "{now:?} against {utc:?}"
        );
        #[cfg(windows)]
        assert!(now.offset.is_some());
    }

    #[test]
    fn the_summary_names_the_system() {
        let summary = summary();
        assert!(summary.contains(std::env::consts::ARCH), "{summary}");
        #[cfg(windows)]
        {
            assert!(summary.starts_with("Windows"), "{summary}");
            assert!(summary.contains("GiB of memory"), "{summary}");
            let frames = frames();
            assert!(
                frames.iter().any(|frame| frame.contains(".exe+0x")),
                "{frames:?}"
            );
        }
    }
}
