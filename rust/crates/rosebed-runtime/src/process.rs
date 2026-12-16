//! Port of `src/core/process.zig`: samples this process's memory usage.
//!
//! The Zig original switches on `builtin.target.os.tag`; this port keeps every
//! branch behind the matching `#[cfg]`, including the fallback for platforms
//! with no implementation. The Win32, Mach and `sysctl` entry points have no
//! safe binding in `std` and this crate has no external dependencies, so those
//! branches declare them directly; every `unsafe` call site carries a SAFETY
//! comment explaining the invariants it relies on.

/// A snapshot of process memory usage, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    pub used: u64,
    pub allocated: u64,
    pub max: u64,
}

/// Used when a platform query fails. `max` is one rather than zero so callers
/// can always divide by it.
#[allow(dead_code)] // The Emscripten branch has no failure path.
const UNKNOWN: Usage = Usage {
    used: 0,
    allocated: 0,
    max: 1,
};

#[cfg(any(target_os = "linux", target_os = "android"))]
pub fn sample() -> Usage {
    sample_linux()
}

#[cfg(target_os = "windows")]
pub fn sample() -> Usage {
    sample_windows()
}

#[cfg(target_os = "freebsd")]
pub fn sample() -> Usage {
    sample_freebsd()
}

#[cfg(target_os = "emscripten")]
pub fn sample() -> Usage {
    sample_emscripten()
}

/// Zig's `isDarwin()` covers every Apple platform: macOS, iOS, tvOS, watchOS
/// and visionOS all report `target_vendor = "apple"`.
#[cfg(target_vendor = "apple")]
pub fn sample() -> Usage {
    sample_darwin()
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "android",
    target_os = "windows",
    target_os = "freebsd",
    target_os = "emscripten",
    target_vendor = "apple"
)))]
pub fn sample() -> Usage {
    UNKNOWN
}

// ---------------------------------------------------------------- Linux ----
//
// Zig treats Android as the Linux OS tag with the Android ABI, so Android
// shares this branch.

#[cfg(any(target_os = "linux", target_os = "android"))]
fn read_file<'a>(path: &str, buf: &'a mut [u8]) -> Option<&'a [u8]> {
    use std::io::Read;

    let mut file = std::fs::File::open(path).ok()?;
    let n = file.read(buf).ok()?;
    Some(&buf[..n])
}

/// `std.heap.pageSize()` has no `std` equivalent. On Linux the page size is
/// published in the auxiliary vector as `AT_PAGESZ`, so read it from
/// `/proc/self/auxv` and fall back to 4096 like the kernel's common default.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn page_size() -> u64 {
    if let Ok(auxv) = std::fs::read("/proc/self/auxv") {
        if let Some(size) = page_size_from_auxv(&auxv) {
            return size;
        }
    }
    4096
}

#[cfg(any(target_os = "linux", target_os = "android", test))]
fn page_size_from_auxv(auxv: &[u8]) -> Option<u64> {
    const AT_PAGESZ: usize = 6;

    let width = std::mem::size_of::<usize>();
    for pair in auxv.chunks_exact(width * 2) {
        let mut kind_bytes = [0u8; std::mem::size_of::<usize>()];
        let mut value_bytes = [0u8; std::mem::size_of::<usize>()];
        kind_bytes.copy_from_slice(&pair[..width]);
        value_bytes.copy_from_slice(&pair[width..]);
        let kind = usize::from_ne_bytes(kind_bytes);
        let value = usize::from_ne_bytes(value_bytes);
        if kind == AT_PAGESZ && value != 0 {
            return Some(value as u64);
        }
    }
    None
}

/// One decimal token, like Zig's `std.fmt.parseInt(u64, token, 10)`.
#[cfg(any(target_os = "linux", target_os = "android", test))]
fn parse_u64_token(token: &[u8]) -> Option<u64> {
    std::str::from_utf8(token).ok()?.parse().ok()
}

/// The first two fields of `/proc/self/statm`, in pages: total size and
/// resident set size.
#[cfg(any(target_os = "linux", target_os = "android", test))]
fn parse_statm(statm: &[u8]) -> Option<(u64, u64)> {
    let mut fields = statm
        .split(|b| *b == b' ' || *b == b'\n')
        .filter(|field| !field.is_empty());
    let size = parse_u64_token(fields.next()?)?;
    let resident = parse_u64_token(fields.next()?)?;
    Some((size, resident))
}

/// The `MemTotal:` value from `/proc/meminfo`, in kibibytes.
#[cfg(any(target_os = "linux", target_os = "android", test))]
fn parse_meminfo_total_kib(meminfo: &[u8]) -> Option<u64> {
    for line in meminfo.split(|b| *b == b'\n') {
        if !line.starts_with(b"MemTotal:") {
            continue;
        }
        let mut parts = line
            .split(|b| *b == b' ' || *b == b'\t')
            .filter(|part| !part.is_empty());
        let _label = parts.next();
        return Some(parts.next().and_then(parse_u64_token).unwrap_or(0));
    }
    None
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn sample_linux() -> Usage {
    let page_size = page_size();

    let mut statm_buf = [0u8; 256];
    let Some(statm) = read_file("/proc/self/statm", &mut statm_buf) else {
        return UNKNOWN;
    };
    let Some((size, resident)) = parse_statm(statm) else {
        return UNKNOWN;
    };

    let mut meminfo_buf = [0u8; 256];
    let mut max: u64 = 1;
    if let Some(meminfo) = read_file("/proc/meminfo", &mut meminfo_buf) {
        if let Some(kib) = parse_meminfo_total_kib(meminfo) {
            max = kib * 1024;
        }
    }

    Usage {
        used: resident * page_size,
        allocated: size * page_size,
        max: max.max(1),
    }
}

// -------------------------------------------------------------- Windows ----

#[cfg(target_os = "windows")]
#[repr(C)]
#[derive(Default)]
#[allow(non_snake_case)]
struct ProcessMemoryCounters {
    cb: u32,
    PageFaultCount: u32,
    PeakWorkingSetSize: usize,
    WorkingSetSize: usize,
    QuotaPeakPagedPoolUsage: usize,
    QuotaPagedPoolUsage: usize,
    QuotaPeakNonPagedPoolUsage: usize,
    QuotaNonPagedPoolUsage: usize,
    PagefileUsage: usize,
    PeakPagefileUsage: usize,
}

#[cfg(target_os = "windows")]
#[repr(C)]
#[derive(Default)]
#[allow(non_snake_case)]
struct MemoryStatusEx {
    dwLength: u32,
    dwMemoryLoad: u32,
    ullTotalPhys: u64,
    ullAvailPhys: u64,
    ullTotalPageFile: u64,
    ullAvailPageFile: u64,
    ullTotalVirtual: u64,
    ullAvailVirtual: u64,
    ullAvailExtendedVirtual: u64,
}

#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "GetCurrentProcess"]
    fn get_current_process() -> *mut std::ffi::c_void;

    #[link_name = "K32GetProcessMemoryInfo"]
    fn k32_get_process_memory_info(
        process: *mut std::ffi::c_void,
        counters: *mut ProcessMemoryCounters,
        cb: u32,
    ) -> i32;

    #[link_name = "GlobalMemoryStatusEx"]
    fn global_memory_status_ex(buffer: *mut MemoryStatusEx) -> i32;
}

#[cfg(target_os = "windows")]
fn sample_windows() -> Usage {
    let cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;
    let mut counters = ProcessMemoryCounters::default();
    counters.cb = cb;
    // SAFETY: `counters` is a fully initialized PROCESS_MEMORY_COUNTERS whose
    // `cb` field is exactly its own size, and GetCurrentProcess returns a
    // pseudo-handle that is always valid for the calling process.
    if unsafe { k32_get_process_memory_info(get_current_process(), &mut counters, cb) } == 0 {
        return UNKNOWN;
    }

    let mut status = MemoryStatusEx::default();
    status.dwLength = std::mem::size_of::<MemoryStatusEx>() as u32;
    // SAFETY: `status` is a fully initialized MEMORYSTATUSEX whose `dwLength`
    // field is exactly its own size.
    let max: u64 = if unsafe { global_memory_status_ex(&mut status) } == 0 {
        0
    } else {
        status.ullTotalPhys
    };

    Usage {
        used: counters.WorkingSetSize as u64,
        allocated: counters.PagefileUsage.max(counters.WorkingSetSize) as u64,
        max: max.max(1),
    }
}

// --------------------------------------------------------------- Darwin ----

/// `TASK_VM_INFO` from `<mach/task_info.h>`.
#[cfg(target_vendor = "apple")]
const TASK_VM_INFO: u32 = 24;

/// The leading fields of `task_vm_info_data_t` that this port reads.
///
/// The kernel fills as many fields as fit and requires the count passed in to
/// cover its own `task_vm_info_data_t`, so the tail is opaque padding sized
/// generously beyond the real struct. The leading fields have kept their
/// offsets since the first revision.
#[cfg(target_vendor = "apple")]
#[repr(C)]
struct TaskVmInfo {
    virtual_size: u64,
    region_count: i32,
    page_size: i32,
    resident_size: u64,
    resident_size_peak: u64,
    tail: [u8; 512],
}

#[cfg(target_vendor = "apple")]
unsafe extern "C" {
    fn task_info(
        target_task: u32,
        flavor: u32,
        task_info_out: *mut u32,
        task_info_out_cnt: *mut u32,
    ) -> i32;

    fn sysctlbyname(
        name: *const std::ffi::c_char,
        oldp: *mut std::ffi::c_void,
        oldlenp: *mut usize,
        newp: *mut std::ffi::c_void,
        newlen: usize,
    ) -> std::ffi::c_int;

    /// The mach port of the calling task (`mach_task_self()` is a macro over
    /// this global on modern SDKs).
    static mach_task_self_: u32;
}

#[cfg(target_vendor = "apple")]
fn sample_darwin() -> Usage {
    let mut info = TaskVmInfo {
        virtual_size: 0,
        region_count: 0,
        page_size: 0,
        resident_size: 0,
        resident_size_peak: 0,
        tail: [0; 512],
    };
    let mut count: u32 =
        (std::mem::size_of::<TaskVmInfo>() / std::mem::size_of::<u32>()) as u32;
    // SAFETY: `info` is a writable buffer larger than the kernel's
    // task_vm_info_data_t and `count` describes its length in natural_t units;
    // `mach_task_self_` is this process's own task port.
    if unsafe {
        task_info(
            mach_task_self_,
            TASK_VM_INFO,
            &mut info as *mut TaskVmInfo as *mut u32,
            &mut count,
        )
    } != 0
    {
        return UNKNOWN;
    }

    let mut max: u64 = 0;
    let mut max_len: usize = std::mem::size_of::<u64>();
    // SAFETY: `hw.memsize` is a u64 and `max_len` says so; the remaining
    // arguments are the documented read-only form of sysctlbyname.
    if unsafe {
        sysctlbyname(
            c"hw.memsize".as_ptr(),
            &mut max as *mut u64 as *mut std::ffi::c_void,
            &mut max_len,
            std::ptr::null_mut(),
            0,
        )
    } != 0
    {
        max = 0;
    }

    Usage {
        used: info.resident_size,
        allocated: info.virtual_size,
        max: max.max(1),
    }
}

// -------------------------------------------------------------- FreeBSD ----

/// The documented prefix of `struct kinfo_proc` up to `ki_rssize`.
#[cfg(target_os = "freebsd")]
#[repr(C)]
struct KinfoProcPrefix {
    ki_structsize: std::ffi::c_int,
    ki_layout: std::ffi::c_int,
    ki_pointers: [*mut std::ffi::c_void; 8],
    ki_ids: [i32; 6],
    ki_jobc: std::ffi::c_short,
    ki_spare_short1: std::ffi::c_short,
    ki_tdev_freebsd11: u32,
    ki_signals: [[u32; 4]; 4],
    ki_creds: [u32; 5],
    ki_ngroups: std::ffi::c_short,
    ki_spare_short2: std::ffi::c_short,
    ki_groups: [u32; 16],
    ki_size: usize,
    ki_rssize: isize,
}

#[cfg(target_os = "freebsd")]
impl Default for KinfoProcPrefix {
    fn default() -> Self {
        KinfoProcPrefix {
            ki_structsize: 0,
            ki_layout: 0,
            ki_pointers: [std::ptr::null_mut(); 8],
            ki_ids: [0; 6],
            ki_jobc: 0,
            ki_spare_short1: 0,
            ki_tdev_freebsd11: 0,
            ki_signals: [[0; 4]; 4],
            ki_creds: [0; 5],
            ki_ngroups: 0,
            ki_spare_short2: 0,
            ki_groups: [0; 16],
            ki_size: 0,
            ki_rssize: 0,
        }
    }
}

// The Zig original asserts this layout at comptime.
#[cfg(target_os = "freebsd")]
const _: () = assert!(
    std::mem::size_of::<usize>() != 8
        || std::mem::offset_of!(KinfoProcPrefix, ki_size) == 256
);

#[cfg(target_os = "freebsd")]
const CTL_KERN: std::ffi::c_int = 1;
#[cfg(target_os = "freebsd")]
const KERN_PROC: std::ffi::c_int = 14;
#[cfg(target_os = "freebsd")]
const KERN_PROC_PID: std::ffi::c_int = 1;

#[cfg(target_os = "freebsd")]
unsafe extern "C" {
    fn sysctl(
        name: *const std::ffi::c_int,
        namelen: u32,
        oldp: *mut std::ffi::c_void,
        oldlenp: *mut usize,
        newp: *mut std::ffi::c_void,
        newlen: usize,
    ) -> std::ffi::c_int;

    fn sysctlbyname(
        name: *const std::ffi::c_char,
        oldp: *mut std::ffi::c_void,
        oldlenp: *mut usize,
        newp: *mut std::ffi::c_void,
        newlen: usize,
    ) -> std::ffi::c_int;

    fn getpagesize() -> std::ffi::c_int;
}

#[cfg(target_os = "freebsd")]
fn sample_freebsd() -> Usage {
    let mut buf: [KinfoProcPrefix; 8] = std::array::from_fn(|_| KinfoProcPrefix::default());
    let mut len: usize = std::mem::size_of_val(&buf);
    let mib = [
        CTL_KERN,
        KERN_PROC,
        KERN_PROC_PID,
        std::process::id() as std::ffi::c_int,
    ];
    // SAFETY: `mib` is a valid four-element MIB for the current process and
    // `buf`/`len` describe a writable buffer; no new value is supplied.
    let rc = unsafe {
        sysctl(
            mib.as_ptr(),
            mib.len() as u32,
            buf.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc != 0 {
        return UNKNOWN;
    }
    if len < std::mem::size_of::<KinfoProcPrefix>() || buf[0].ki_structsize as usize != len {
        return UNKNOWN;
    }

    let mut max: std::ffi::c_ulong = 0;
    let mut max_len: usize = std::mem::size_of::<std::ffi::c_ulong>();
    // SAFETY: `hw.physmem` is a c_ulong and `max_len` says so; the remaining
    // arguments are the documented read-only form of sysctlbyname.
    if unsafe {
        sysctlbyname(
            c"hw.physmem".as_ptr(),
            &mut max as *mut std::ffi::c_ulong as *mut std::ffi::c_void,
            &mut max_len,
            std::ptr::null_mut(),
            0,
        )
    } != 0
    {
        max = 0;
    }

    // SAFETY: getpagesize takes no arguments and cannot fail.
    let page_size = unsafe { getpagesize() } as u64;
    let resident: u64 = buf[0].ki_rssize.max(0) as u64;
    Usage {
        used: resident * page_size,
        allocated: buf[0].ki_size as u64,
        max: (max as u64).max(1),
    }
}

// ----------------------------------------------------------- Emscripten ----

#[cfg(target_os = "emscripten")]
#[repr(C)]
#[derive(Default)]
struct Mallinfo {
    arena: usize,
    ordblks: usize,
    smblks: usize,
    hblks: usize,
    hblkhd: usize,
    usmblks: usize,
    fsmblks: usize,
    uordblks: usize,
    fordblks: usize,
    keepcost: usize,
}

#[cfg(target_os = "emscripten")]
unsafe extern "C" {
    fn mallinfo() -> Mallinfo;
    fn emscripten_get_heap_size() -> usize;
    fn emscripten_get_heap_max() -> usize;
}

#[cfg(target_os = "emscripten")]
fn sample_emscripten() -> Usage {
    // SAFETY: all three are argument-free queries provided by Emscripten's
    // libc and heap runtime.
    let info = unsafe { mallinfo() };
    let heap = unsafe { emscripten_get_heap_size() };
    let heap_max = unsafe { emscripten_get_heap_max() };
    Usage {
        used: info.uordblks as u64,
        allocated: heap as u64,
        max: (heap_max as u64).max(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sample_never_reports_a_zero_total_so_callers_can_divide_by_it() {
        let usage = sample();
        assert!(usage.max >= 1);
        assert!(usage.allocated >= usage.used);
    }

    #[test]
    fn statm_parsing_takes_the_first_two_fields() {
        assert_eq!(parse_statm(b"1234 567 89 0 0 0 0\n"), Some((1234, 567)));
        assert_eq!(parse_statm(b""), None);
        assert_eq!(parse_statm(b"1234\n"), None);
        assert_eq!(parse_statm(b"junk 567\n"), None);
    }

    #[test]
    fn meminfo_parsing_reads_mem_total_in_kibibytes() {
        assert_eq!(
            parse_meminfo_total_kib(b"MemFree: 123 kB\nMemTotal:   16384 kB\n"),
            Some(16384)
        );
        assert_eq!(parse_meminfo_total_kib(b"MemFree: 123 kB\n"), None);
        assert_eq!(parse_meminfo_total_kib(b"MemTotal: nope kB\n"), Some(0));
    }

    #[test]
    fn auxv_parsing_finds_the_page_size_entry() {
        let width = std::mem::size_of::<usize>();
        let entries: [(usize, usize); 3] = [(16, 0), (6, 4096), (0, 0)];
        let mut auxv = vec![0u8; width * 2 * entries.len()];
        for (i, (kind, value)) in entries.iter().enumerate() {
            let at = i * width * 2;
            auxv[at..at + width].copy_from_slice(&kind.to_ne_bytes());
            auxv[at + width..at + width * 2].copy_from_slice(&value.to_ne_bytes());
        }
        assert_eq!(page_size_from_auxv(&auxv), Some(4096));
        assert_eq!(page_size_from_auxv(&[]), None);
    }
}
