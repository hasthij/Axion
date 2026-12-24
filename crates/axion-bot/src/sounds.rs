//! The user's own sound files, copied into Axion's data folder.

use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const EXTENSIONS: [&str; 7] = ["mp3", "ogg", "wav", "flac", "m4a", "aac", "opus"];
const MAX_SIZE: u64 = 25 * 1024 * 1024;

pub struct Library {
    dir: PathBuf,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct OwnSound {
    /// File name inside the library folder.
    pub id: String,
    pub name: String,
}

fn allowed(p: &Path) -> bool {
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    EXTENSIONS.contains(&ext.as_str())
}

impl Library {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn list(&self) -> Result<Vec<OwnSound>> {
        if !self.dir.exists() {
            return Ok(vec![]);
        }
        let mut out = vec![];
        for e in fs::read_dir(&self.dir).context("open sounds folder")? {
            let path = e?.path();
            if let (true, Some(id), Some(name)) =
                (allowed(&path), path.file_name().and_then(|n| n.to_str()), path.file_stem().and_then(|n| n.to_str()))
            {
                out.push(OwnSound { id: id.into(), name: name.into() });
            }
        }
        out.sort_by_cached_key(|s| s.name.to_lowercase());
        Ok(out)
    }

    /// Copies a file in. An existing sound with the same name gets a number added.
    pub fn add(&self, file: &Path) -> Result<()> {
        let name = file.file_name().and_then(|n| n.to_str()).context("that file name can't be used")?;
        if !allowed(file) {
            bail!("{name}: use {}", EXTENSIONS.join(", "));
        }
        if fs::metadata(file).with_context(|| format!("open {name}"))?.len() > MAX_SIZE {
            bail!("{name} is over 25 MB");
        }
        fs::create_dir_all(&self.dir).context("create sounds folder")?;
        let (stem, ext) = name.rsplit_once('.').context("that file has no type")?;
        let free = (1..)
            .map(|n| self.dir.join(if n == 1 { name.to_owned() } else { format!("{stem} {n}.{ext}") }))
            .find(|p| !p.exists())
            .context("no free name")?;
        fs::copy(file, free).with_context(|| format!("copy {name}"))?;
        Ok(())
    }

    /// Path of a sound, refusing anything that isn't a plain file name in the library.
    fn path(&self, id: &str) -> Result<PathBuf> {
        let plain = !id.contains(['/', '\\', ':']) && Path::new(id).file_name().is_some_and(|n| n == id);
        let path = self.dir.join(id);
        if !plain || !allowed(&path) || !path.is_file() {
            bail!("That sound file is gone.");
        }
        Ok(path)
    }

    pub fn read(&self, id: &str) -> Result<Vec<u8>> {
        fs::read(self.path(id)?).context("read sound file")
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        fs::remove_file(self.path(id)?).context("delete sound file")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("axion-sounds-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn adds_lists_and_removes() {
        let d = temp("add");
        let src = d.join("Horn.mp3");
        fs::write(&src, b"x").unwrap();
        let lib = Library::new(d.join("lib"));
        assert!(lib.list().unwrap().is_empty());
        lib.add(&src).unwrap();
        lib.add(&src).unwrap();
        let ids: Vec<_> = lib.list().unwrap().into_iter().map(|s| s.id).collect();
        assert_eq!(ids, ["Horn.mp3", "Horn 2.mp3"]);
        assert_eq!(lib.read("Horn.mp3").unwrap(), b"x");
        lib.remove("Horn.mp3").unwrap();
        assert_eq!(lib.list().unwrap().len(), 1);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn refuses_paths_and_other_file_types() {
        let d = temp("escape");
        fs::write(d.join("secret.mp3"), b"x").unwrap();
        fs::write(d.join("run.exe"), b"x").unwrap();
        let lib = Library::new(d.join("lib"));
        fs::create_dir_all(d.join("lib")).unwrap();
        for bad in ["../secret.mp3", "..\\secret.mp3", "C:secret.mp3", "", ".."] {
            assert!(lib.read(bad).is_err(), "{bad:?}");
            assert!(lib.remove(bad).is_err(), "{bad:?}");
        }
        assert!(lib.add(&d.join("run.exe")).is_err());
        assert!(d.join("secret.mp3").exists());
        fs::remove_dir_all(d).unwrap();
    }
}
