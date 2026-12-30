//! What the prototype measures: the time since the process started, the memory, and the log of the values.

use std::{
    fs,
    io::Write,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use tauri::{AppHandle, Manager};

static ASKED: AtomicBool = AtomicBool::new(false);

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Launch {
    since_start_ms: f64,
    /// The first question of this process: only then is the time a launch time.
    first: bool,
}

#[derive(serde::Serialize)]
pub struct Memory {
    /// The app's processes: the proportional set size on Linux and Android (without the web view's own process on
    /// Android), the private working set on Windows (what Task Manager shows).
    kb: u64,
    processes: usize,
}

/// The start time of a process from the text of `/proc/<pid>/stat`, in clock ticks since the machine started.
#[cfg(any(target_os = "linux", test))]
fn start_ticks(stat: &str) -> Option<u64> {
    // The process name is in parentheses and may hold spaces; the fields after it start at the third one
    stat.rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(19)?
        .parse()
        .ok()
}

#[cfg(target_os = "linux")]
fn since_start_ms() -> Option<f64> {
    let ticks = start_ticks(&fs::read_to_string("/proc/self/stat").ok()?)?;
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: both calls only read the clock into the given struct and a system constant
    let (ok, per_second) = unsafe {
        (
            libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut now) == 0,
            libc::sysconf(libc::_SC_CLK_TCK),
        )
    };
    if !ok || per_second <= 0 {
        return None;
    }
    let now = now.tv_sec as f64 * 1000.0 + now.tv_nsec as f64 / 1e6;
    Some(now - ticks as f64 * 1000.0 / per_second as f64)
}

#[cfg(windows)]
fn since_start_ms() -> Option<f64> {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::{
            SystemInformation::GetSystemTimeAsFileTime,
            Threading::{GetCurrentProcess, GetProcessTimes},
        },
    };
    // In units of 100 ns
    let units = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    // SAFETY: the calls only write into the given structs
    unsafe {
        let mut times: [FILETIME; 4] = std::mem::zeroed();
        let [created, exited, kernel, user] = &mut times;
        if GetProcessTimes(GetCurrentProcess(), created, exited, kernel, user) == 0 {
            return None;
        }
        let mut now: FILETIME = std::mem::zeroed();
        GetSystemTimeAsFileTime(&mut now);
        Some(units(now).saturating_sub(units(times[0])) as f64 / 10_000.0)
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
fn since_start_ms() -> Option<f64> {
    // Android asks the Kotlin side
    None
}

#[tauri::command]
pub fn perf_launch() -> Launch {
    Launch {
        since_start_ms: since_start_ms().unwrap_or(0.0),
        first: !ASKED.swap(true, Ordering::SeqCst),
    }
}

/// The `Pss:` line of `/proc/<pid>/smaps_rollup`, in kB.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn memory_kb(pid: u32) -> Option<u64> {
    fs::read_to_string(format!("/proc/{pid}/smaps_rollup"))
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("Pss:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

#[cfg(windows)]
fn memory_kb(pid: u32) -> Option<u64> {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::{
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2},
            Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    };
    // SAFETY: the counters are as large as they are said to be, and the handle is closed
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut counters: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
        let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let ok = K32GetProcessMemoryInfo(process, (&raw mut counters).cast(), size);
        CloseHandle(process);
        (ok != 0).then_some(counters.PrivateWorkingSetSize as u64 / 1024)
    }
}

/// The id and the parent's id of every process.
#[cfg(target_os = "linux")]
fn parents() -> Vec<(u32, u32)> {
    fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let pid: u32 = entry.ok()?.file_name().to_str()?.parse().ok()?;
            let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
            let parent = stat
                .rsplit_once(')')?
                .1
                .split_whitespace()
                .nth(1)?
                .parse()
                .ok()?;
            Some((pid, parent))
        })
        .collect()
}

#[cfg(windows)]
fn parents() -> Vec<(u32, u32)> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
    };
    let mut found = Vec::new();
    // SAFETY: the entry's size is set and the snapshot is closed
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return found;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry);
        while more != 0 {
            found.push((entry.th32ProcessID, entry.th32ParentProcessID));
            more = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
    }
    found
}

/// This process and everything it started (the web view's processes on the desktop).
#[cfg(any(target_os = "linux", windows))]
fn processes() -> Vec<u32> {
    let parents = parents();
    let mut found = vec![std::process::id()];
    let mut next = 0;
    while next < found.len() {
        let parent = found[next];
        found.extend(parents.iter().filter(|p| p.1 == parent).map(|p| p.0));
        next += 1;
    }
    found
}

#[cfg(not(any(target_os = "linux", windows)))]
fn processes() -> Vec<u32> {
    vec![std::process::id()]
}

#[tauri::command(async)]
pub fn perf_memory() -> Memory {
    let processes = processes();
    #[cfg(any(target_os = "linux", target_os = "android", windows))]
    let kb = processes.iter().filter_map(|&pid| memory_kb(pid)).sum();
    #[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
    let kb = 0;
    Memory {
        kb,
        processes: processes.len(),
    }
}

fn log_path(app: &AppHandle) -> Result<PathBuf, String> {
    // On Android in the app's own folder on the shared storage, where adb can read it
    #[cfg(target_os = "android")]
    let dir = app.path().document_dir();
    #[cfg(not(target_os = "android"))]
    let dir = app.path().app_data_dir();
    let dir = dir.map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("measure.jsonl"))
}

/// Add one JSON object to the log, with the time.
pub fn append(app: &AppHandle, line: &str) -> Result<(), String> {
    let mut entry: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(line).map_err(|e| e.to_string())?;
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    entry.insert("at".into(), at.into());
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path(app)?)
        .map_err(|e| e.to_string())?;
    let text = serde_json::Value::Object(entry);
    writeln!(file, "{text}").map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn measure_log(app: AppHandle, line: String) -> Result<(), String> {
    append(&app, &line)
}

#[tauri::command(async)]
pub fn measure_read(app: AppHandle) -> Result<String, String> {
    Ok(fs::read_to_string(log_path(&app)?).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_start_time_past_a_name_with_spaces() {
        let stat = "12 (a b) c) S 1 12 12 0 -1 4194304 100 0 0 0 1 2 0 0 20 0 5 0 987654 1000 200";
        assert_eq!(start_ticks(stat), Some(987654));
    }
}
