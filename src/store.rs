//! Pastes on disk, one file each: four header lines (owner, title, created,
//! ends), then the text. The headers are also kept in memory; the text is not.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const MAX_PASTES: usize = 50;
const HEADER_LINES: usize = 4;

#[derive(Clone)]
pub struct Meta {
    pub owner: String,
    pub title: String,
    /// Seconds since 1970, as is `ends`.
    pub created: u64,
    pub ends: u64,
}

pub struct Store {
    dir: PathBuf,
    pastes: Mutex<HashMap<String, Meta>>,
}

impl Store {
    /// Reads the headers of all pastes, and removes what a crash left behind.
    pub fn open(dir: impl Into<PathBuf>) -> io::Result<Self> {
        let dir = dir.into();
        fs::create_dir_all(&dir)?;
        let mut pastes = HashMap::new();
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if name.ends_with(".tmp") {
                fs::remove_file(&path)?;
            } else if let Some(id) = name.strip_suffix(".paste") {
                match read_meta(&path) {
                    Ok(meta) => _ = pastes.insert(id.to_string(), meta),
                    Err(e) => eprintln!("skipping {}: {e}", path.display()),
                }
            }
        }
        Ok(Self {
            dir,
            pastes: Mutex::new(pastes),
        })
    }

    /// Saves a paste and returns its id, or `None` if the owner has too many.
    /// The owner and the title must not contain a line break.
    pub fn create(&self, meta: Meta, text: &str) -> io::Result<Option<String>> {
        let mut pastes = self.pastes.lock().unwrap();
        let is_active = |m: &&Meta| m.owner == meta.owner && m.ends > meta.created;
        if pastes.values().filter(is_active).count() >= MAX_PASTES {
            return Ok(None);
        }
        let id = random_id()?;
        if let Err(e) = self.write(&id, &meta, text) {
            _ = fs::remove_file(self.path(&id, "tmp"));
            _ = fs::remove_file(self.path(&id, "paste"));
            return Err(e);
        }
        pastes.insert(id.clone(), meta);
        Ok(Some(id))
    }

    /// Writes a temporary file and renames it, so that a crash at any point
    /// leaves the whole paste or none.
    fn write(&self, id: &str, meta: &Meta, text: &str) -> io::Result<()> {
        let tmp = self.path(id, "tmp");
        let mut file = File::create_new(&tmp)?;
        write!(
            file,
            "{}\n{}\n{}\n{}\n",
            meta.owner, meta.title, meta.created, meta.ends
        )?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&tmp, self.path(id, "paste"))?;
        File::open(&self.dir)?.sync_all()
    }

    pub fn read(&self, id: &str, now: u64) -> io::Result<Option<(Meta, String)>> {
        let pastes = self.pastes.lock().unwrap();
        let Some(meta) = pastes.get(id).filter(|m| m.ends > now) else {
            return Ok(None);
        };
        let file = fs::read_to_string(self.path(id, "paste"))?;
        let text = file
            .splitn(HEADER_LINES + 1, '\n')
            .last()
            .unwrap_or_default();
        Ok(Some((meta.clone(), text.to_string())))
    }

    /// The owner's pastes, newest first.
    pub fn list(&self, owner: &str, now: u64) -> Vec<(String, Meta)> {
        let pastes = self.pastes.lock().unwrap();
        let mut own: Vec<_> = pastes
            .iter()
            .filter(|(_, m)| m.owner == owner && m.ends > now)
            .map(|(id, m)| (id.clone(), m.clone()))
            .collect();
        own.sort_by_key(|(_, m)| std::cmp::Reverse(m.created));
        own
    }

    /// Deletes a paste; false if this owner has no such paste.
    pub fn delete(&self, id: &str, owner: &str, now: u64) -> io::Result<bool> {
        let mut pastes = self.pastes.lock().unwrap();
        if !pastes
            .get(id)
            .is_some_and(|m| m.owner == owner && m.ends > now)
        {
            return Ok(false);
        }
        fs::remove_file(self.path(id, "paste"))?;
        pastes.remove(id);
        Ok(true)
    }

    /// Removes the files of the pastes whose time is over.
    pub fn sweep(&self, now: u64) {
        self.pastes.lock().unwrap().retain(|id, meta| {
            if meta.ends > now {
                return true;
            }
            match fs::remove_file(self.path(id, "paste")) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => {
                    eprintln!("cannot remove paste {id}: {e}");
                    true // try again at the next sweep
                }
                _ => false,
            }
        });
    }

    fn path(&self, id: &str, extension: &str) -> PathBuf {
        self.dir.join(format!("{id}.{extension}"))
    }
}

fn read_meta(path: &Path) -> io::Result<Meta> {
    let mut lines = BufReader::new(File::open(path)?).lines();
    let mut next = || {
        lines
            .next()
            .unwrap_or(Err(io::ErrorKind::UnexpectedEof.into()))
    };
    let number = |line: String| line.parse().map_err(io::Error::other);
    Ok(Meta {
        owner: next()?,
        title: next()?,
        created: number(next()?)?,
        ends: number(next()?)?,
    })
}

/// 128 random bits as 32 hex digits.
fn random_id() -> io::Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    Ok(format!("{:032x}", u128::from_be_bytes(bytes)))
}
