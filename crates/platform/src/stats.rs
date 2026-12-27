//! Processor, memory, disks, network traffic. Read only while something shows them.
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Disk {
    pub letter: char,
    pub label: String,
    pub free: u64,
    pub total: u64,
    /// How much of the time the drive it is on was at work, 0–1.
    pub busy: f32,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stats {
    /// 0–1.
    pub cpu: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<Disk>,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
    /// Package / ACPI thermal zone, °C, when Windows exposes it.
    pub cpu_temp: Option<f32>,
    /// GPU die temperature °C, when a vendor counter is available.
    pub gpu_temp: Option<f32>,
    /// 0–1 GPU engine utilisation, when available.
    pub gpu_util: Option<f32>,
    /// Short adapter name for the widget, empty when unknown.
    pub gpu_name: String,
    /// Hottest fixed drive letter and °C, when SMART temperature is offered.
    pub disk_temp: Option<(char, f32)>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub exe: String,
    pub cpu: f32,
    pub memory: u64,
}

#[derive(Default)]
pub struct Sampler {
    cpu: (u64, u64),
    net: Option<(u64, u64, Instant)>,
    /// Idle time and clock of each drive, by its number.
    drives: HashMap<u32, (i64, i64)>,
    /// `(creation_time, kernel + user)` per PID for `top()`.
    per_process: HashMap<u32, (u64, u64)>,
    process_total: u64,
    top_at: Option<Instant>,
}

fn ft(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
fn cpu_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = Default::default();
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    // Kernel time includes idle time.
    (ft(i), ft(k) + ft(u))
}

impl Sampler {
    pub fn sample(&mut self, disks: bool, disk_activity: bool) -> Stats {
        let (idle, total) = cpu_times();
        let (di, dt) = (idle.saturating_sub(self.cpu.0), total.saturating_sub(self.cpu.1));
        let first = self.cpu.1 == 0;
        self.cpu = (idle, total);
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
        }
        let (rx, tx) = traffic();
        let now = Instant::now();
        let (mut down, mut up) = (0.0, 0.0);
        if let Some((r0, t0, at)) = self.net {
            let s = (now - at).as_secs_f64().max(0.001);
            (down, up) = (rx.saturating_sub(r0) as f64 / s, tx.saturating_sub(t0) as f64 / s);
        }
        self.net = Some((rx, tx, now));
        let mut list = if disks { self::disks() } else { vec![] };
        if disk_activity && !list.is_empty() {
            self.activity(&mut list);
        } else {
            self.drives.clear();
        }
        let (cpu_temp, gpu_temp, gpu_util, gpu_name, disk_temp) = thermals(&list);
        Stats {
            cpu: if first || dt == 0 { 0.0 } else { 1.0 - di as f32 / dt as f32 },
            mem_used: m.ullTotalPhys - m.ullAvailPhys,
            mem_total: m.ullTotalPhys,
            disks: list,
            down,
            up,
            cpu_temp,
            gpu_temp,
            gpu_util,
            gpu_name,
            disk_temp,
        }
    }

    /// Partitions of one drive share its activity, as in Task Manager.
    fn activity(&mut self, disks: &mut [Disk]) {
        let mut seen = std::collections::HashMap::new();
        for d in disks {
            let Some(n) = drive(d.letter) else { continue };
            let Some(now) = seen.get(&n).copied().or_else(|| drive_times(n)) else { continue };
            seen.insert(n, now);
            d.busy = self.drives.get(&n).map_or(0.0, |was| busy(*was, now));
        }
        self.drives = seen;
    }

    /// Drop cached per-process timings so reopening the widget starts fresh.
    pub fn clear_top(&mut self) {
        self.per_process.clear();
        self.process_total = 0;
        self.top_at = None;
    }

    /// The hungriest programs, processes of one program added together.
    pub fn top(&mut self, n: usize, by_memory: bool) -> Vec<Process> {
        let now = Instant::now();
        // When the widget was closed (e.g. with no stats island on the bar), old deltas are stale.
        if self.top_at.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_secs(5)) {
            self.clear_top();
        }
        let mut by_exe: HashMap<String, (f32, u64)> = HashMap::new();
        let mut seen = HashMap::with_capacity(self.per_process.len());
        let (_, total) = cpu_times();
        let dt = total.saturating_sub(self.process_total).max(1);
        let mut buf = [0u16; 1024];
        unsafe {
            let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return vec![] };
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(s, &mut e).is_ok();
            while more {
                let pid = e.th32ProcessID;
                if let Some(p) = (pid > 4).then(|| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()).flatten() {
                    let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
                    let _ = GetProcessMemoryInfo(p, &mut c as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
                    let (mut a, mut b, mut k, mut u) = Default::default();
                    let _ = GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u);
                    let mut len = buf.len() as u32;
                    let exe = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).map(|_| String::from_utf16_lossy(&buf[..len as usize])).unwrap_or_default();
                    let _ = CloseHandle(p);
                    let (created, used) = (ft(a), ft(k) + ft(u));
                    let cpu = process_cpu(self.per_process.get(&pid).copied(), created, used, dt);
                    seen.insert(pid, (created, used));
                    if !exe.is_empty() {
                        let entry = by_exe.entry(exe).or_insert((0.0, 0));
                        entry.0 += cpu;
                        entry.1 += c.PrivateUsage as u64;
                    }
                }
                more = Process32NextW(s, &mut e).is_ok();
            }
            let _ = CloseHandle(s);
        }
        self.per_process = seen;
        self.process_total = total;
        self.top_at = Some(now);
        let mut out: Vec<Process> = by_exe.into_iter().map(|(exe, (cpu, memory))| Process { exe, cpu, memory }).collect();
        if by_memory {
            out.sort_by_key(|p| std::cmp::Reverse(p.memory));
        } else {
            out.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.memory.cmp(&a.memory)));
        }
        out.truncate(n);
        out
    }
}

fn process_cpu(old: Option<(u64, u64)>, created: u64, used: u64, dt: u64) -> f32 {
    match old {
        // Ignore a reused PID so a new process does not inherit an old one's CPU delta.
        Some((old_created, old_used)) if old_created == created && dt > 0 => used.saturating_sub(old_used) as f32 / dt as f32,
        _ => 0.0,
    }
}

fn traffic() -> (u64, u64) {
    unsafe {
        // Only the interface that leads to the internet; virtual ones would count twice.
        let mut i = 0u32;
        if GetBestInterface(u32::from_le_bytes([1, 1, 1, 1]), &mut i) != 0 {
            return (0, 0);
        }
        let mut row = MIB_IF_ROW2 { InterfaceIndex: i, ..Default::default() };
        if GetIfEntry2(&mut row).is_err() {
            return (0, 0);
        }
        (row.InOctets, row.OutOctets)
    }
}

/// The part of the time between two readings of (idle time, clock) that was not idle.
fn busy(was: (i64, i64), now: (i64, i64)) -> f32 {
    let (idle, time) = (now.0 - was.0, now.1 - was.1);
    if time <= 0 {
        return 0.0;
    }
    (1.0 - idle as f64 / time as f64).clamp(0.0, 1.0) as f32
}
/// Ask a drive something that needs no rights and does not wake it up.
fn ask<T: Default>(path: &str, code: u32) -> Option<T> {
    unsafe {
        let h = CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let (mut out, mut n) = (T::default(), 0u32);
        let done = DeviceIoControl(h, code, None, 0, Some(&mut out as *mut T as _), size_of::<T>() as u32, Some(&mut n), None);
        let _ = CloseHandle(h);
        done.ok().map(|_| out)
    }
}
/// The number of the drive a letter is on. A volume over several drives has none.
fn drive(letter: char) -> Option<u32> {
    ask::<STORAGE_DEVICE_NUMBER>(&format!(r"\\.\{letter}:"), IOCTL_STORAGE_GET_DEVICE_NUMBER).map(|d| d.DeviceNumber)
}
fn drive_times(n: u32) -> Option<(i64, i64)> {
    ask::<DISK_PERFORMANCE>(&format!(r"\\.\PhysicalDrive{n}"), IOCTL_DISK_PERFORMANCE).map(|p| (p.IdleTime, p.QueryTime))
}

/// Temperatures and GPU load. Every source is optional: a machine or driver that
/// does not offer one leaves that field empty, and the bar simply omits it.
fn thermals(disks: &[Disk]) -> (Option<f32>, Option<f32>, Option<f32>, String, Option<(char, f32)>) {
    let cpu_temp = cpu_temperature();
    let (gpu_util, gpu_temp, gpu_name) = gpu_stats();
    let disk_temp = disks.iter().filter_map(|d| drive_temperature(d.letter).map(|c| (d.letter, c))).max_by(|a, b| a.1.total_cmp(&b.1));
    (cpu_temp, gpu_temp, gpu_util, gpu_name, disk_temp)
}

/// CPU package temperature: PDH thermal zones first, then `NtPowerInformation` when present.
fn cpu_temperature() -> Option<f32> {
    if let Some(c) = pdh_max(r"\Thermal Zone Information(*)\Temperature").map(|k| k / 10.0 - 273.15).filter(|c| *c > 0.0 && *c < 150.0) {
        return Some(c);
    }
    #[repr(C)]
    struct ThermalInfo {
        thermal_constraint: u32,
        thermal_constraint_priority: u32,
        active_trip_point: u32,
        passive_trip_point: u32,
        critical_trip_point: u32,
        critical_trip_point2: u32,
        current: u32,
    }
    type NtPower = unsafe extern "system" fn(u32, *const core::ffi::c_void, u32, *mut core::ffi::c_void, u32) -> i32;
    // Information level 24 = ThermalInformation (undocumented but stable on Windows 10/11).
    const THERMAL: u32 = 24;
    unsafe {
        let ntdll = windows::Win32::System::LibraryLoader::GetModuleHandleW(windows::core::w!("ntdll.dll")).ok()?;
        let proc = windows::Win32::System::LibraryLoader::GetProcAddress(ntdll, windows::core::s!("NtPowerInformation"))?;
        let nt: NtPower = std::mem::transmute(proc);
        let mut info = ThermalInfo { thermal_constraint: 0, thermal_constraint_priority: 0, active_trip_point: 0, passive_trip_point: 0, critical_trip_point: 0, critical_trip_point2: 0, current: 0 };
        if nt(THERMAL, std::ptr::null(), 0, &mut info as *mut _ as _, size_of::<ThermalInfo>() as u32) < 0 {
            return None;
        }
        // Tenths of a kelvin on some builds, whole °C on others; both stay in a sensible band after normalisation.
        let raw = info.current;
        let c = if raw > 200 { raw as f32 / 10.0 - 273.15 } else { raw as f32 };
        (c > 0.0 && c < 150.0).then_some(c)
    }
}

/// Best-effort GPU load and temperature through PDH, loaded only when asked.
fn gpu_stats() -> (Option<f32>, Option<f32>, String) {
    let name = gpu_name();
    let util = pdh_max(r"\GPU Engine(*)\Utilization Percentage").map(|v| (v / 100.0).clamp(0.0, 1.0));
    // Vendor counters are sparse; leave temperature empty rather than guess from ACPI zones.
    let temp = pdh_max(r"\GPU Thermal(*)\Temperature").or_else(|| pdh_max(r"\GPU Temperature(*)\Temperature")).filter(|c| *c > 0.0 && *c < 150.0);
    (util, temp, name)
}

fn gpu_name() -> String {
    use windows::Win32::Graphics::Dxgi::*;
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else { return String::new() };
        let mut best = String::new();
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let Ok(desc) = adapter.GetDesc1() else { continue };
            let name = String::from_utf16_lossy(desc.Description.split(|&c| c == 0).next().unwrap_or_default());
            if name.is_empty() || name.to_ascii_lowercase().contains("microsoft") {
                continue;
            }
            best = name;
            break;
        }
        best
    }
}

fn pdh_max(path: &str) -> Option<f32> {
    // PDH is optional: missing counters or a locked-down machine yield nothing.
    type Open = unsafe extern "system" fn(*mut isize, windows::core::PCWSTR) -> i32;
    type Add = unsafe extern "system" fn(isize, windows::core::PCWSTR, usize, *mut isize) -> i32;
    type Collect = unsafe extern "system" fn(isize) -> i32;
    type Get = unsafe extern "system" fn(isize, u32, *mut u32, *mut u32, *mut u8, *mut u32) -> i32;
    type Close = unsafe extern "system" fn(isize) -> i32;
    unsafe {
        let Ok(lib) = windows::Win32::System::LibraryLoader::LoadLibraryW(windows::core::w!("pdh.dll")) else { return None };
        let open: Open = std::mem::transmute(windows::Win32::System::LibraryLoader::GetProcAddress(lib, windows::core::s!("PdhOpenQueryW"))?);
        let add: Add = std::mem::transmute(windows::Win32::System::LibraryLoader::GetProcAddress(lib, windows::core::s!("PdhAddEnglishCounterW"))?);
        let collect: Collect = std::mem::transmute(windows::Win32::System::LibraryLoader::GetProcAddress(lib, windows::core::s!("PdhCollectQueryData"))?);
        let get: Get = std::mem::transmute(windows::Win32::System::LibraryLoader::GetProcAddress(lib, windows::core::s!("PdhGetFormattedCounterArrayW"))?);
        let close: Close = std::mem::transmute(windows::Win32::System::LibraryLoader::GetProcAddress(lib, windows::core::s!("PdhCloseQuery"))?);
        let mut query = 0isize;
        // Keep `pdh.dll` loaded for the life of the process; freeing on every sample is not worth it.
        let _ = lib;
        if open(&mut query, windows::core::PCWSTR::null()) != 0 {
            return None;
        }
        let mut counter = 0isize;
        let path_w: Vec<u16> = path.encode_utf16().chain([0]).collect();
        if add(query, windows::core::PCWSTR(path_w.as_ptr()), 0, &mut counter) != 0 {
            close(query);
            return None;
        }
        // Instantaneous counters need no wait; rate counters may read 0 until the next sample.
        let _ = collect(query);
        #[repr(C)]
        struct Item {
            name: *const u16,
            padding: u32,
            fmt: u32,
            value: f64,
        }
        let mut bytes = 0u32;
        let mut items = 0u32;
        let _ = get(counter, 0x400, &mut bytes, &mut items, std::ptr::null_mut(), &mut 0);
        if bytes == 0 || bytes > 1 << 20 {
            close(query);
            return None;
        }
        let mut buf = vec![0u8; bytes as usize];
        if get(counter, 0x400, &mut bytes, &mut items, buf.as_mut_ptr(), &mut 0) != 0 || items == 0 {
            close(query);
            return None;
        }
        let slice = std::slice::from_raw_parts(buf.as_ptr() as *const Item, items as usize);
        let max = slice.iter().map(|i| i.value as f32).filter(|v| v.is_finite()).fold(f32::NEG_INFINITY, f32::max);
        close(query);
        (max.is_finite() && max > f32::NEG_INFINITY).then_some(max)
    }
}

/// NVMe / disk temperature via `IOCTL_STORAGE_QUERY_PROPERTY`, when the driver fills it in.
fn drive_temperature(letter: char) -> Option<f32> {
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Query {
        property_id: u32,
        query_type: u32,
        _extra: [u8; 1],
    }
    #[repr(C)]
    struct Info {
        index: u16,
        temperature: i16,
        over_threshold: u8,
        under_threshold: u8,
        _reserved: u16,
        over_threshold_value: i16,
        under_threshold_value: i16,
    }
    #[repr(C)]
    struct Descriptor {
        version: u32,
        size: u32,
        critical: i16,
        warning: i16,
        info_count: u16,
        _reserved0: u8,
        _reserved1: [u8; 3],
        _reserved2: u32,
        // Followed by `Info` entries; we read the first through a byte buffer.
    }
    const PROPERTY: u32 = 16; // StorageDeviceTemperatureProperty
    const IOCTL: u32 = 0x002D_0340; // IOCTL_STORAGE_QUERY_PROPERTY
    unsafe {
        let h = CreateFileW(&HSTRING::from(format!(r"\\.\{letter}:")), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let mut q = Query { property_id: PROPERTY, query_type: 0, _extra: [0] };
        let mut buf = [0u8; 512];
        let mut n = 0u32;
        let done = DeviceIoControl(h, IOCTL, Some(&mut q as *mut _ as _), size_of::<Query>() as u32, Some(buf.as_mut_ptr() as _), buf.len() as u32, Some(&mut n), None);
        let _ = CloseHandle(h);
        done.ok()?;
        if (n as usize) < size_of::<Descriptor>() + size_of::<Info>() {
            return None;
        }
        let desc = &*(buf.as_ptr() as *const Descriptor);
        if desc.info_count == 0 {
            return None;
        }
        let info = &*(buf.as_ptr().add(size_of::<Descriptor>()) as *const Info);
        let c = info.temperature as f32;
        (c > 0.0 && c < 120.0).then_some(c)
    }
}

/// The letters of the disks that are built in, or behave like it.
pub(crate) fn fixed() -> Vec<char> {
    const FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    let letters = (0..26u32).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i as u8) as char);
    letters.filter(|l| unsafe { GetDriveTypeW(&HSTRING::from(format!("{l}:\\"))) == FIXED }).collect()
}
pub fn disks() -> Vec<Disk> {
    fixed()
        .into_iter()
        .filter_map(|letter| unsafe {
            let root = HSTRING::from(format!("{letter}:\\"));
            let (mut free, mut total) = (0u64, 0u64);
            GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
            let mut b = [0u16; 64];
            let _ = GetVolumeInformationW(&root, Some(&mut b), None, None, None, None);
            (total > 0).then(|| Disk { letter, label: crate::util::text(&b), free, total, busy: 0.0 })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activity_is_the_time_not_idle() {
        assert_eq!(busy((0, 0), (75, 100)), 0.25);
        assert_eq!(busy((50, 100), (50, 200)), 1.0);
        // The two clocks are not read at the very same moment.
        assert_eq!(busy((0, 0), (101, 100)), 0.0);
        assert_eq!(busy((10, 100), (10, 100)), 0.0);
        // After a drive was taken out and another has its number.
        assert_eq!(busy((500, 900), (1, 2)), 0.0);
    }
    #[test]
    fn process_cpu_ignores_reused_pids_and_clears_state() {
        assert_eq!(process_cpu(None, 10, 50, 100), 0.0);
        assert_eq!(process_cpu(Some((10, 20)), 10, 45, 100), 0.25);
        assert_eq!(process_cpu(Some((10, 20)), 99, 45, 100), 0.0);
        let mut s = Sampler { process_total: 123, top_at: Some(Instant::now()), ..Default::default() };
        s.per_process.insert(42, (10, 20));
        s.clear_top();
        assert!(s.per_process.is_empty());
        assert_eq!(s.process_total, 0);
        assert!(s.top_at.is_none());
    }
    #[test]
    fn sample_skips_disks_and_clears_drive_history_when_unused() {
        let mut s = Sampler::default();
        s.drives.insert(0, (10, 20));
        let out = s.sample(false, false);
        assert!(out.disks.is_empty());
        assert!(s.drives.is_empty());
    }
}
