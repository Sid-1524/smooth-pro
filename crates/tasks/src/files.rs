//! What was found out about program files the last time, so that nobody has to read them again: to check a signature the
//! whole file has to be read, and those of the programs that run on an ordinary PC are hundreds of megabytes together.
//! A file that has another size or another time of change is a new one.
use crate::{store, suspect::Sig};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{LazyLock, Mutex},
    time::UNIX_EPOCH,
};

/// Size and time of change.
type Stamp = (u64, u64);

#[derive(Default)]
struct Known {
    all: HashMap<String, (Stamp, Sig)>,
    fresh: bool,
}

const SIGS: [(Sig, char); 4] = [(Sig::Microsoft, 'm'), (Sig::Signed, 's'), (Sig::Unsigned, 'u'), (Sig::Invalid, 'i')];
/// More than this were not running lately.
const MOST: usize = 600;

static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(|| Mutex::new(Known { all: read(&std::fs::read_to_string(place()).unwrap_or_default()), fresh: false }));

fn place() -> PathBuf {
    store::dir().join("signatures.txt")
}

pub fn stamp(path: &str) -> Option<Stamp> {
    let m = std::fs::metadata(path).ok()?;
    let changed = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((m.len(), changed.as_nanos() as u64))
}

/// The signature of this very file, if it was checked before.
pub fn signature(path: &str) -> Option<Sig> {
    let known = KNOWN.lock().ok()?.all.get(path).copied();
    known.filter(|k| Some(k.0) == stamp(path)).map(|k| k.1)
}

/// `was`: what the file was like before it was checked. If it was changed meanwhile, nothing is known.
pub fn remember(path: &str, was: Option<Stamp>, sig: Sig) {
    let Some(now) = was.filter(|w| sig != Sig::Unknown && Some(*w) == stamp(path)) else { return };
    if let Ok(mut k) = KNOWN.lock() {
        if k.all.len() >= MOST {
            k.all.clear();
        }
        k.all.insert(path.into(), (now, sig));
        k.fresh = true;
    }
}

/// Writes down what is new.
pub fn save() {
    let Ok(mut k) = KNOWN.lock() else { return };
    if std::mem::take(&mut k.fresh) {
        let _ = std::fs::create_dir_all(store::dir());
        let _ = std::fs::write(place(), write(&k.all));
    }
}

fn write(all: &HashMap<String, (Stamp, Sig)>) -> String {
    let letter = |s: Sig| SIGS.iter().find(|x| x.0 == s).map(|x| x.1);
    all.iter().filter_map(|(p, ((size, time), s))| Some(format!("{}\t{size}\t{time}\t{p}\n", letter(*s)?))).collect()
}

fn read(text: &str) -> HashMap<String, (Stamp, Sig)> {
    let line = |l: &str| {
        let mut p = l.splitn(4, '\t');
        let letter = p.next().filter(|t| t.len() == 1)?;
        let sig = SIGS.iter().find(|x| letter.starts_with(x.1))?.0;
        let stamp = (p.next()?.parse().ok()?, p.next()?.parse().ok()?);
        Some((p.next()?.to_string(), (stamp, sig)))
    };
    text.lines().filter_map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_again_and_rubbish_is_left_out() {
        let all = HashMap::from([(r"C:\a b\c.exe".to_string(), ((12, 34), Sig::Signed)), (r"C:\d.exe".to_string(), ((5, 6), Sig::Invalid)), ("m".to_string(), ((1, 1), Sig::Microsoft))]);
        assert_eq!(read(&write(&all)), all);
        assert!(read("x\t1\t2\tC:\\a.exe\ns\tone\t2\tC:\\a.exe\ns\t1\n\n").is_empty());
    }

    #[test]
    fn a_changed_file_is_not_the_one_that_was_checked() {
        let f = std::env::temp_dir().join(format!("smooth-sig-{}.bin", std::process::id()));
        let p = f.to_string_lossy().into_owned();
        std::fs::write(&f, "one").unwrap();
        let was = stamp(&p);
        remember(&p, was, Sig::Signed);
        assert_eq!(signature(&p), Some(Sig::Signed));
        std::fs::write(&f, "another").unwrap();
        assert_eq!(signature(&p), None);
        remember(&p, was, Sig::Signed); // it was changed while it was read
        assert_eq!(signature(&p), None);
        std::fs::remove_file(&f).unwrap();
    }
}
