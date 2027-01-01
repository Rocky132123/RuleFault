//! Private copies of the review directory. Never overwrites a backup or a live decision.
use super::{schema::*, store::*};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: u8,
    pub created_at_unix: u64,
    pub dataset_sha256: String,
    pub decisions: usize,
    /// Relative path with forward slashes to SHA-256 of the file bytes.
    pub files: BTreeMap<String, String>,
    pub checksum: String,
}
impl Manifest {
    fn checksum(&self) -> String {
        hash(&(
            self.version,
            self.created_at_unix,
            &self.dataset_sha256,
            self.decisions,
            &self.files,
        ))
    }
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn files(root: &Path, dir: &Path, out: &mut BTreeMap<String, PathBuf>) -> Result<()> {
    for item in fs::read_dir(dir).map_err(text)? {
        let item = item.map_err(text)?;
        let (path, kind) = (item.path(), item.file_type().map_err(text)?);
        if kind.is_dir() {
            files(root, &path, out)?;
        } else if !kind.is_file() {
            return Err(format!("{} is not a regular file", path.display()));
        } else if item.file_name() != ".lock" {
            let parts: Vec<_> = path
                .strip_prefix(root)
                .map_err(text)?
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect();
            out.insert(parts.join("/"), path);
        }
    }
    Ok(())
}
fn list(root: &Path) -> Result<BTreeMap<String, PathBuf>> {
    let mut out = BTreeMap::new();
    files(root, root, &mut out)?;
    Ok(out)
}
fn copy(found: &BTreeMap<String, PathBuf>, to: &Path) -> Result<BTreeMap<String, String>> {
    let mut sums = BTreeMap::new();
    for (name, path) in found {
        let bytes = fs::read(path).map_err(text)?;
        let target = to.join(name);
        fs::create_dir_all(target.parent().unwrap()).map_err(text)?;
        write_new(&target, &bytes)?;
        sums.insert(name.clone(), digest(&bytes));
    }
    Ok(sums)
}

pub fn backup(store: &Store, dest: &Path) -> Result<Manifest> {
    if !exists(&store.dir)? {
        return Err("no review records to back up".into());
    }
    let parent = match dest.parent() {
        Some(p) if p.as_os_str().is_empty() => Path::new("."),
        Some(p) => p,
        None => return Err("choose a new folder for the backup".into()),
    };
    let parent = fs::canonicalize(parent)
        .map_err(|e| format!("backup parent folder {}: {e}", parent.display()))?;
    let holdout = fs::canonicalize(store.dir.parent().unwrap()).map_err(text)?;
    if parent.starts_with(&holdout) {
        return Err("choose a backup location outside the evaluation folder".into());
    }
    let _lock = store.lock()?;
    if let Some(p) = store.problems()?.first() {
        return Err(format!("resolve this before backing up. {p}"));
    }
    let decisions = store.progress()?.overall.completed();
    if decisions == 0 {
        return Err("no review records to back up".into());
    }
    let found = list(&store.dir)?;
    fs::create_dir(dest).map_err(|e| format!("cannot create {}: {e}", dest.display()))?;
    // Ignore everything in this folder, including this file, in any enclosing repository.
    write_new(&dest.join(".gitignore"), "*\n")?;
    let files = copy(&found, &dest.join("records"))?;
    let mut m = Manifest {
        version: 1,
        created_at_unix: now()?,
        dataset_sha256: store.dataset.clone(),
        decisions,
        files,
        checksum: String::new(),
    };
    m.checksum = m.checksum();
    // Written last. Without it the backup is incomplete.
    write_new(
        &dest.join("backup.json"),
        serde_json::to_string_pretty(&m).unwrap(),
    )?;
    verify_backup(dest)
}
pub fn verify_backup(dir: &Path) -> Result<Manifest> {
    if !exists(&dir.join("backup.json"))? {
        return Err(format!(
            "{} is not a complete backup, backup.json is missing",
            dir.display()
        ));
    }
    let m: Manifest = serde_json::from_str(&read(&dir.join("backup.json"))?)
        .map_err(|e| format!("backup.json: {e}"))?;
    if m.version != 1 || m.checksum != m.checksum() {
        return Err("backup.json was edited or has an unknown version".into());
    }
    let found = list(&dir.join("records"))?;
    if let Some(name) = m.files.keys().find(|n| !found.contains_key(*n)) {
        return Err(format!("backup is incomplete, {name} is missing"));
    }
    for (name, path) in &found {
        match m.files.get(name) {
            None => return Err(format!("backup contains unlisted file {name}")),
            Some(sum) if *sum != digest(&fs::read(path).map_err(text)?) => {
                return Err(format!("backup file {name} changed"))
            }
            _ => (),
        }
    }
    Ok(m)
}
/// Works only when no review folder exists, so it can never replace a decision.
pub fn restore(store: &Store, from: &Path) -> Result<Manifest> {
    let m = verify_backup(from)?;
    if m.dataset_sha256 != store.dataset {
        return Err("backup belongs to a different dataset".into());
    }
    if exists(&store.dir)? {
        return Err(format!(
            "{} exists. Nothing changed. Rename it to reviews-old yourself if you want to restore",
            store.dir.display()
        ));
    }
    let staging = store.dir.with_file_name("reviews-restoring");
    fs::create_dir(&staging).map_err(|e| format!("cannot create {}: {e}", staging.display()))?;
    copy(&list(&from.join("records"))?, &staging)?;
    let staged = Store::new(staging.clone(), store.cases);
    if let Some(p) = staged.problems()?.first() {
        return Err(format!(
            "restored copy failed validation and stays in {}. {p}",
            staging.display()
        ));
    }
    fs::rename(&staging, &store.dir).map_err(text)?;
    Ok(m)
}
