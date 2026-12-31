use crate::cache::TimedCache;
use once_cell::sync::Lazy;
use rayon::prelude::*;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledTask {
    pub name: String,
    pub status: String,
    pub next_run: String,
    pub last_run: String,
    pub last_result: String,
    pub author: String,
    pub task_to_run: String,
    pub schedule_type: String,
}

static TASKS_CACHE: Lazy<TimedCache<Vec<ScheduledTask>>> =
    Lazy::new(|| TimedCache::new(Duration::from_secs(30)));

fn extract_xml_tag(xml: &str, tag: &str) -> String {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    if let Some(s) = xml.find(&open) {
        let rest = &xml[s + open.len()..];
        if let Some(e) = rest.find(&close) {
            return rest[..e].trim().to_string();
        }
    }
    String::new()
}

fn decode_task_xml(bytes: &[u8]) -> String {
    // Windows Task Scheduler XML files are typically UTF-16LE with BOM (FF FE)
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else {
        String::from_utf8_lossy(bytes).to_string()
    }
}

fn collect_task_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_task_files(&p, out);
        } else {
            out.push(p);
        }
    }
}

/// Native parallel XML reader over `C:\Windows\System32\Tasks` (~20 ms vs ~2500 ms schtasks /V).
fn read_tasks_native() -> Result<Vec<ScheduledTask>, String> {
    let root = PathBuf::from(r"C:\Windows\System32\Tasks");
    if !root.exists() {
        return list_tasks_cli(500);
    }
    let mut files = Vec::with_capacity(512);
    collect_task_files(&root, &mut files);
    if files.is_empty() {
        return list_tasks_cli(500);
    }

    let mut tasks: Vec<ScheduledTask> = files
        .into_par_iter()
        .filter_map(|p| {
            let rel = p.strip_prefix(&root).ok()?;
            let name = format!("\\{}", rel.to_string_lossy());
            let bytes = std::fs::read(&p).ok()?;
            let xml = decode_task_xml(&bytes);
            if !xml.contains("<Task") {
                return None;
            }
            let enabled_str = extract_xml_tag(&xml, "Enabled");
            let status = if enabled_str.eq_ignore_ascii_case("false") {
                "Disabled"
            } else {
                "Ready"
            };
            let author = extract_xml_tag(&xml, "Author");
            let cmd = extract_xml_tag(&xml, "Command");
            let args = extract_xml_tag(&xml, "Arguments");
            let task_to_run = if args.is_empty() {
                cmd
            } else {
                format!("{cmd} {args}")
            };
            let sched = if xml.contains("LogonTrigger") {
                "At logon"
            } else if xml.contains("BootTrigger") {
                "At startup"
            } else if xml.contains("CalendarTrigger") {
                "Scheduled"
            } else if xml.contains("TimeTrigger") {
                "One time"
            } else if xml.contains("EventTrigger") {
                "On event"
            } else {
                "Custom"
            };
            Some(ScheduledTask {
                name,
                status: status.into(),
                next_run: "-".into(),
                last_run: "-".into(),
                last_result: "0".into(),
                author: if author.is_empty() { "-".into() } else { author },
                task_to_run: if task_to_run.is_empty() {
                    "COM handler".into()
                } else {
                    task_to_run
                },
                schedule_type: sched.into(),
            })
        })
        .collect();

    tasks.sort_unstable_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(tasks)
}

fn list_tasks_cli(limit: usize) -> Result<Vec<ScheduledTask>, String> {
    let output = crate::shellutil::run_hidden("schtasks", &["/Query", "/FO", "CSV", "/V"])?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).to_string());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let Some(header) = lines.next() else {
        return Ok(vec![]);
    };
    let cols = split_csv(header);
    let idx = |name: &str| {
        cols.iter()
            .position(|c| c.eq_ignore_ascii_case(name))
            .unwrap_or(usize::MAX)
    };
    let i_name = idx("TaskName");
    let i_status = idx("Status");
    let i_next = idx("Next Run Time");
    let i_last = idx("Last Run Time");
    let i_result = idx("Last Result");
    let i_author = idx("Author");
    let i_run = idx("Task To Run");
    let i_sched = idx("Schedule Type");

    let mut out = Vec::new();
    for line in lines {
        let parts = split_csv(line);
        let get = |i: usize| parts.get(i).cloned().unwrap_or_default();
        let name = get(i_name);
        if name.is_empty() || name == "TaskName" {
            continue;
        }
        out.push(ScheduledTask {
            name,
            status: get(i_status),
            next_run: get(i_next),
            last_run: get(i_last),
            last_result: get(i_result),
            author: get(i_author),
            task_to_run: get(i_run),
            schedule_type: get(i_sched),
        });
        if out.len() >= limit {
            break;
        }
    }
    Ok(out)
}

fn split_csv(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in line.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => out.push(std::mem::take(&mut cur)),
            _ => cur.push(ch),
        }
    }
    out.push(cur);
    out
}

pub fn list_tasks(limit: usize) -> Result<Vec<ScheduledTask>, String> {
    let mut all = TASKS_CACHE.get_or_try_compute(read_tasks_native)?;
    if all.len() > limit {
        all.truncate(limit);
    }
    Ok(all)
}

pub fn run_task(name: &str) -> Result<String, String> {
    let status = crate::shellutil::status_hidden("schtasks", &["/Run", "/TN", name])?;
    if status.success() {
        TASKS_CACHE.invalidate();
        Ok(format!("Started task {name}"))
    } else {
        Err(format!("Failed to run task {name}"))
    }
}

pub fn end_task(name: &str) -> Result<String, String> {
    let status = crate::shellutil::status_hidden("schtasks", &["/End", "/TN", name])?;
    if status.success() {
        TASKS_CACHE.invalidate();
        Ok(format!("Ended task {name}"))
    } else {
        Err(format!("Failed to end task {name}"))
    }
}

pub fn change_task(name: &str, enable: bool) -> Result<String, String> {
    let flag = if enable { "/ENABLE" } else { "/DISABLE" };
    let status = crate::shellutil::status_hidden("schtasks", &["/Change", "/TN", name, flag])?;
    if status.success() {
        TASKS_CACHE.invalidate();
        Ok(format!(
            "{} task {name}",
            if enable { "Enabled" } else { "Disabled" }
        ))
    } else {
        Err(format!("Failed to change task {name}"))
    }
}
