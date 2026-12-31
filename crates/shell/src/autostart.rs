//! In permanent mode nobody but us starts what is to start with Windows: the two lists in the registry, the two folders
//! and the apps of the Store. Once for every sign-in, one after the other, in a process that is gone afterwards.
//! What was switched off in the Task Manager stays off, and what runs already is not started twice.
use smooth_platform::util;
use std::time::Duration;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use winrust_common::startup::{self, Scope};
use winrust_common::{launch, proc, reg};

pub const FLAG: &str = "--start-programs";
const ONCE: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
/// So that they do not all fight for the disk at once.
const PAUSE: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, PartialEq)]
enum What {
    Line(String),
    File(String),
}

/// Us, in any of our forms. A line may name a path with short names, so the end of it counts.
fn own(line: &str) -> bool {
    let l = line.to_lowercase();
    ["smooth-desktop", "smooth-shell", "smooth-keys"].iter().any(|n| l.contains(n))
}
/// The program at the beginning of a line.
fn program(line: &str) -> Option<String> {
    let l = util::expand(line.trim());
    let exe = match l.strip_prefix('"') {
        Some(r) => r.split('"').next()?.to_string(),
        None => l[..l.to_lowercase().find(".exe")? + 4].to_string(),
    };
    Some(exe.to_lowercase()).filter(|e| e.ends_with(".exe"))
}
fn all() -> Vec<What> {
    let mut lines = vec![];
    for scope in [Scope::HklmRun, Scope::HklmRun32, Scope::HkcuRun] {
        let Some(key) = scope.run_path() else { continue };
        let off = startup::disabled_names(scope);
        lines.extend(startup::parse_run_values(&reg::values(&key)).into_iter().filter(|(n, _)| !off.contains(&n.to_lowercase())).map(|(_, c)| c));
    }
    let mut out: Vec<What> = startup::dedup_commands(lines).into_iter().map(What::Line).collect();
    for scope in [Scope::HklmStartupFolder, Scope::HkcuStartupFolder] {
        let Some(dir) = scope.folder_path() else { continue };
        let off = startup::disabled_names(scope);
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_lowercase();
            if name != "desktop.ini" && !off.contains(&name) && !e.path().is_dir() {
                out.push(What::File(e.path().to_string_lossy().into_owned()));
            }
        }
    }
    out.retain(|w| match w {
        What::Line(l) | What::File(l) => !own(l),
    });
    out
}

/// True the first time in this session.
fn first() -> bool {
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    let mut id = 0;
    if unsafe { ProcessIdToSessionId(std::process::id(), &mut id) }.is_err() {
        return false;
    }
    let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo\{id}");
    if util::reg_keys(HKEY_CURRENT_USER, &key).iter().any(|k| k == "SmoothPrograms") {
        return false;
    }
    // It is gone by itself after signing out.
    util::reg_volatile(HKEY_CURRENT_USER, &key, "SmoothPrograms").is_ok()
}

pub fn run() {
    if !first() {
        return;
    }
    // Explorer, should it come back in this session, is not to do it again.
    winrust_common::settings::mark_autostart_done();
    let processes = proc::list();
    // Only open process handles for names present in the startup queue.
    let running = |path: &str| {
        let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
        processes.iter().any(|(pid, exe)| exe.eq_ignore_ascii_case(name)
            && proc::exe_path(*pid).is_some_and(|p| p.to_lowercase() == path))
    };
    // The programs in the lists wait for each other where Windows has them do so: these come before all else.
    for (name, line) in startup::parse_run_values(&reg::values(&format!(r"HKCU\{ONCE}"))) {
        let after = name.trim_start_matches('*').starts_with('!');
        if own(&line) || !after && !reg::delete_value(&format!(r"HKCU\{ONCE}"), &name) {
            continue;
        }
        if start(&What::Line(line)) && after {
            reg::delete_value(&format!(r"HKCU\{ONCE}"), &name);
        }
        std::thread::sleep(PAUSE);
    }
    for w in all() {
        let there = match &w {
            What::Line(l) => program(l).is_some_and(|p| running(&p)),
            What::File(_) => false,
        };
        if !there && start(&w) {
            std::thread::sleep(PAUSE);
        }
    }
    let mut retries = Vec::new();
    for t in startup::apps::tasks().into_iter().filter(|t| t.enabled) {
        if running(&t.exe.to_lowercase()) {
            continue;
        }
        match &t.aumid {
            Some(id) => {
                if winrust_common::apps::activate_startup(id, &t.args).is_err() {
                    retries.push((std::time::Instant::now() + Duration::from_secs(3), id.clone(), t.args));
                }
            }
            None => {
                launch::executable_cmdline(std::path::Path::new(&t.exe), &t.args);
            }
        }
        std::thread::sleep(PAUSE);
    }
    // A slow Store host should not block unrelated startup entries.
    for (deadline, id, args) in retries {
        std::thread::sleep(deadline.saturating_duration_since(std::time::Instant::now()));
        let _ = winrust_common::apps::activate_startup(&id, &args);
    }
}
fn start(w: &What) -> bool {
    match w {
        // A program that is gone is passed over without a word, as Explorer does.
        What::Line(l) => program(l).is_none_or(|p| !p.contains('\\') || std::path::Path::new(&p).is_file()) && rtaskmgr_win32::run_line(l),
        What::File(f) => util::open(f),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_program_of_a_line() {
        for (line, exe) in [
            (r#""C:\Program Files\A B\a.exe" --hidden"#, Some(r"c:\program files\a b\a.exe")),
            (r"C:\Program Files\A B\a.exe -s", Some(r"c:\program files\a b\a.exe")),
            ("rundll32.exe x.dll,Run", Some("rundll32.exe")),
            (r#""C:\a.lnk""#, None),
            ("cmd /c start x", None),
        ] {
            assert_eq!(program(line).as_deref(), exe, "{line}");
        }
    }
    #[test]
    fn we_do_not_start_ourselves() {
        assert!(own(r#""C:\Program Files\Smooth Desktop\smooth-desktop.exe""#) && own(r"C:\X\Smooth-Shell.exe") && !own(r"C:\Program Files\Smoothie\s.exe"));
        assert!(all().iter().all(|w| matches!(w, What::Line(l) | What::File(l) if !own(l))));
    }
}
