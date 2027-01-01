//! Private local storage for review decisions. Record format v1 stays unchanged.
//! A history entry is written before the current record, so an interrupted save can be finished.
use super::schema::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub fn hash(value: &impl Serialize) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(value).unwrap()))
}
pub fn short(fingerprint: &str) -> &str {
    fingerprint.get(..12).unwrap_or(fingerprint)
}
pub fn now() -> Result<u64> {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).map_err(text)?;
    Ok(elapsed.as_secs())
}
/// Formats Unix seconds as UTC (days-to-civil conversion, Gregorian calendar).
pub fn utc(seconds: u64) -> String {
    let (days, s) = (seconds / 86_400, seconds % 86_400);
    let z = days + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        s / 3_600,
        s / 60 % 60,
        s % 60
    )
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    Accept,
    Correct,
    Blind,
    Ambiguous,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub source: String,
    pub decision: Decision,
    pub steps: Vec<Step>,
    pub note: String,
    pub checksum: String,
}
impl Review {
    pub fn checksum(&self) -> String {
        hash(&(&self.source, &self.decision, &self.steps, &self.note))
    }
    pub fn new(
        case: &(Input, Proposal),
        decision: Decision,
        answer: Option<Vec<Step>>,
        note: String,
    ) -> Result<Self> {
        let steps = match (&decision, answer) {
            (Decision::Accept, None) => case.1.steps.clone(),
            (Decision::Ambiguous, None) if !note.trim().is_empty() => vec![],
            (Decision::Correct | Decision::Blind, Some(s)) => {
                case.0.validate(&s)?;
                s
            }
            _ => {
                return Err(
                    "provide an answer file for correct/blind or a reason for ambiguous".into(),
                )
            }
        };
        let mut r = Self {
            source: hash(case),
            decision,
            steps,
            note,
            checksum: String::new(),
        };
        r.checksum = r.checksum();
        Ok(r)
    }
    pub fn valid(&self, case: &(Input, Proposal)) -> bool {
        self.source == hash(case)
            && self.checksum == self.checksum()
            && match self.decision {
                Decision::Accept => self.steps == case.1.steps,
                Decision::Blind | Decision::Correct => case.0.validate(&self.steps).is_ok(),
                Decision::Ambiguous => self.steps.is_empty() && !self.note.trim().is_empty(),
            }
    }
}

pub fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}
pub fn exists(path: &Path) -> Result<bool> {
    path.try_exists()
        .map_err(|e| format!("{}: {e}", path.display()))
}
pub fn write_new(path: &Path, data: impl AsRef<[u8]>) -> Result<()> {
    let mut file =
        fs::File::create_new(path).map_err(|e| format!("cannot create {}: {e}", path.display()))?;
    file.write_all(data.as_ref())
        .and_then(|_| file.sync_all())
        .map_err(text)
}
/// Readers see the whole old file or the whole new file. Replaces `path`, so callers check first.
fn publish(path: &Path, data: &str) -> Result<()> {
    let tmp = path.with_extension("tmp");
    write_new(&tmp, data)?;
    fs::rename(&tmp, path).map_err(text)?;
    #[cfg(unix)]
    if let Some(parent) = path.parent() {
        fs::File::open(parent)
            .and_then(|d| d.sync_all())
            .map_err(text)?;
    }
    Ok(())
}
/// Raw publication step. The CLI reaches it only through `Store`, which checks for a decision.
pub fn save(dir: &Path, id: &str, r: &Review) -> Result<()> {
    fs::create_dir_all(dir).map_err(text)?;
    publish(
        &dir.join(format!("{id}.json")),
        &serde_json::to_string_pretty(r).unwrap(),
    )
}

/// What the current file for one scenario contains.
#[derive(Debug)]
pub enum Slot {
    Pending,
    Valid(Review),
    Stale(Review),
    Corrupt(String),
}
pub fn inspect(dir: &Path, case: &(Input, Proposal)) -> Result<Slot> {
    let path = dir.join(format!("{}.json", case.0.id));
    if !exists(&path)? {
        return Ok(Slot::Pending);
    }
    let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let r: Review = match serde_json::from_slice(&bytes) {
        Ok(r) => r,
        Err(e) => return Ok(Slot::Corrupt(format!("unreadable record, {e}"))),
    };
    Ok(if r.checksum != r.checksum() {
        Slot::Corrupt("record checksum does not match its contents".into())
    } else if r.source != hash(case) {
        Slot::Stale(r)
    } else if !r.valid(case) {
        Slot::Corrupt("record contents do not fit the scenario".into())
    } else {
        Slot::Valid(r)
    })
}
pub fn load(dir: &Path, case: &(Input, Proposal)) -> Result<Option<Review>> {
    match inspect(dir, case)? {
        Slot::Valid(r) => Ok(Some(r)),
        Slot::Pending | Slot::Stale(_) => Ok(None),
        Slot::Corrupt(why) => Err(format!("{}: {why}. Run validate for guidance", case.0.id)),
    }
}
pub fn manifest(cases: &Cases, dir: &Path, list: bool) -> Result<String> {
    let mut pending = 0;
    let mut excluded = 0;
    let mut records = vec![];
    for (id, case) in cases {
        let r = load(dir, case)?;
        match &r {
            None => {
                pending += 1;
                if list {
                    println!("{id}")
                }
            }
            Some(r) if r.decision == Decision::Ambiguous => excluded += 1,
            _ => (),
        }
        records.push((id, hash(case), r.map(|r| r.checksum)));
    }
    let scored = cases.len() - pending - excluded;
    let eligible = pending == 0 && scored > 0;
    let content = serde_json::json!({
        "version":1, "dataset_sha256":hash(cases), "review_sha256":hash(&records),
        "pending":pending, "adjudicated":scored, "ambiguous":excluded,
        "eligible":eligible, "records":records
    });
    Ok(serde_json::to_string_pretty(&content).unwrap())
}
pub fn require_complete(content: &str) -> Result<()> {
    let data: serde_json::Value = serde_json::from_str(content).map_err(text)?;
    if data["eligible"] != true {
        return Err("review incomplete or no scorable cases".into());
    }
    Ok(())
}
pub fn freeze(dir: &Path, content: &str) -> Result<()> {
    require_complete(content)?;
    write_new(&dir.join("frozen.json"), content)
}
pub fn verify(dir: &Path, content: &str) -> Result<()> {
    require_complete(content)?;
    if read(&dir.join("frozen.json"))?.replace("\r\n", "\n") != content {
        return Err("frozen dataset or reviews changed".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    /// First decision for a scenario.
    Save,
    /// Copy of a record that existed before history was introduced.
    Import,
    /// Intentional replacement.
    Revise,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub version: u8,
    pub id: String,
    pub sequence: u32,
    pub action: Action,
    /// Local system clock. Evidence of when the tool ran, never of who decided.
    pub recorded_at_unix: u64,
    pub dataset_sha256: String,
    pub previous_entry: Option<String>,
    pub previous_record: Option<String>,
    pub reason: Option<String>,
    pub record: Review,
    pub checksum: String,
}
impl Entry {
    fn checksum(&self) -> String {
        let mut unsigned = self.clone();
        unsigned.checksum.clear();
        hash(&unsigned)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Scenario or dataset changed after the decision.
    Stale,
    Corrupt,
    /// History is ahead of the current record.
    Interrupted,
    /// Unfinished temporary file.
    Leftover,
    /// The current record is valid but history never saw it.
    Diverged,
    History,
    Unexpected,
}
#[derive(Debug)]
pub struct Problem {
    pub id: String,
    pub kind: Kind,
    pub detail: String,
}
impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} {:?}: {}", self.id, self.kind, self.detail)
    }
}
#[derive(Debug, Default, PartialEq, Clone)]
pub struct Tally {
    pub total: usize,
    pub accepted: usize,
    pub corrected: usize,
    pub blind: usize,
    pub ambiguous: usize,
    pub pending: usize,
    pub stale: usize,
    pub corrupt: usize,
}
impl Tally {
    pub fn completed(&self) -> usize {
        self.accepted + self.corrected + self.blind + self.ambiguous
    }
    fn add(&mut self, slot: &Slot) {
        self.total += 1;
        *match slot {
            Slot::Pending => &mut self.pending,
            Slot::Stale(_) => &mut self.stale,
            Slot::Corrupt(_) => &mut self.corrupt,
            Slot::Valid(r) => match r.decision {
                Decision::Accept => &mut self.accepted,
                Decision::Correct => &mut self.corrected,
                Decision::Blind => &mut self.blind,
                Decision::Ambiguous => &mut self.ambiguous,
            },
        } += 1;
    }
}
#[derive(Debug, Default)]
pub struct Progress {
    pub overall: Tally,
    pub categories: BTreeMap<char, Tally>,
    pub next: Vec<String>,
}

/// Held while files are checked and written. Unlocks explicitly because closing the file is not
/// enough while a child process that is starting still holds an inherited copy.
pub struct Lock(pub fs::File);
impl Drop for Lock {
    fn drop(&mut self) {
        // If this fails the system still releases the lock when the last handle closes.
        let _ = self.0.unlock();
    }
}

pub struct Store<'a> {
    pub dir: PathBuf,
    pub cases: &'a Cases,
    pub dataset: String,
}
impl<'a> Store<'a> {
    pub fn new(dir: PathBuf, cases: &'a Cases) -> Self {
        Self {
            dir,
            cases,
            dataset: hash(cases),
        }
    }
    pub fn case(&self, id: &str) -> Result<&'a (Input, Proposal)> {
        self.cases
            .get(id)
            .ok_or_else(|| format!("unknown ID {id:?}"))
    }
    pub fn frozen(&self) -> Result<bool> {
        exists(&self.dir.join("frozen.json"))
    }
    /// Fails at once if another process holds the lock. The system releases it after a crash.
    pub fn lock(&self) -> Result<Lock> {
        let file = fs::File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join(".lock"))
            .map_err(text)?;
        file.try_lock().map_err(|e| match e {
            fs::TryLockError::WouldBlock => {
                "another review command is running. Nothing changed, try again".into()
            }
            fs::TryLockError::Error(e) => format!("cannot lock review storage: {e}"),
        })?;
        Ok(Lock(file))
    }
    fn history_dir(&self, id: &str) -> PathBuf {
        self.dir.join("history").join(id)
    }
    /// Reads and checks the whole chain. Any gap, edit or broken link is an error.
    pub fn history(&self, id: &str) -> Result<Vec<Entry>> {
        self.case(id)?;
        let dir = self.history_dir(id);
        if !exists(&dir)? {
            return Ok(vec![]);
        }
        let mut names = vec![];
        for item in fs::read_dir(&dir).map_err(text)? {
            let path = item.map_err(text)?.path();
            if path.extension().is_none_or(|e| e != "tmp") {
                names.push(path);
            }
        }
        names.sort();
        let mut chain: Vec<Entry> = vec![];
        for (i, path) in names.iter().enumerate() {
            let e: Entry = serde_json::from_str(&read(path)?)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            let last = chain.last();
            if *path != dir.join(format!("{:06}.json", i + 1))
                || e.version != 1
                || e.id != id
                || e.sequence as usize != i + 1
                || e.checksum != e.checksum()
                || e.record.checksum != e.record.checksum()
                || e.previous_entry != last.map(|p| p.checksum.clone())
                || e.previous_record != last.map(|p| p.record.checksum.clone())
            {
                return Err(format!(
                    "{} is missing a predecessor or was edited",
                    path.display()
                ));
            }
            chain.push(e);
        }
        Ok(chain)
    }
    /// First half of a save. Split out so tests can stop between the two writes.
    pub fn append(
        &self,
        id: &str,
        action: Action,
        reason: Option<String>,
        record: &Review,
    ) -> Result<()> {
        let chain = self.history(id)?;
        let last = chain.last();
        let mut entry = Entry {
            version: 1,
            id: id.into(),
            sequence: chain.len() as u32 + 1,
            action,
            recorded_at_unix: now()?,
            dataset_sha256: self.dataset.clone(),
            previous_entry: last.map(|e| e.checksum.clone()),
            previous_record: last.map(|e| e.record.checksum.clone()),
            reason,
            record: record.clone(),
            checksum: String::new(),
        };
        entry.checksum = entry.checksum();
        let dir = self.history_dir(id);
        fs::create_dir_all(&dir).map_err(text)?;
        let path = dir.join(format!("{:06}.json", entry.sequence));
        publish(&path, &serde_json::to_string_pretty(&entry).unwrap())
    }
    fn leftovers(&self, id: &str) -> Result<Vec<PathBuf>> {
        let mut found = vec![];
        let tmp = self.dir.join(format!("{id}.tmp"));
        if exists(&tmp)? {
            found.push(tmp);
        }
        let dir = self.history_dir(id);
        if exists(&dir)? {
            for item in fs::read_dir(dir).map_err(text)? {
                let path = item.map_err(text)?.path();
                if path.extension().is_some_and(|e| e == "tmp") {
                    found.push(path);
                }
            }
        }
        Ok(found)
    }
    pub fn diagnose(&self, id: &str) -> Result<Vec<Problem>> {
        let mut found = vec![];
        let mut add = |kind, detail: String| {
            found.push(Problem {
                id: id.into(),
                kind,
                detail,
            })
        };
        for path in self.leftovers(id)? {
            add(
                Kind::Leftover,
                format!("unfinished write {}", path.display()),
            );
        }
        let slot = inspect(&self.dir, self.case(id)?)?;
        let current = match &slot {
            Slot::Valid(r) => Some(r),
            Slot::Stale(r) => {
                add(
                    Kind::Stale,
                    "scenario or proposal changed after this decision".into(),
                );
                Some(r)
            }
            Slot::Corrupt(why) => {
                add(Kind::Corrupt, why.clone());
                None
            }
            Slot::Pending => None,
        };
        match self.history(id) {
            Err(e) => add(Kind::History, e),
            Ok(chain) => {
                if let Some(head) = chain.last() {
                    match current.map(|r| &r.checksum) {
                        Some(now) if *now == head.record.checksum => {
                            if head.dataset_sha256 != self.dataset && matches!(slot, Slot::Valid(_))
                            {
                                add(
                                    Kind::Stale,
                                    "decision was recorded against a different dataset".into(),
                                );
                            }
                        }
                        Some(now) if Some(now) == head.previous_record.as_ref() => add(
                            Kind::Interrupted,
                            "a recorded revision never became current".into(),
                        ),
                        Some(_) => add(
                            Kind::Diverged,
                            "current record was written outside this tool".into(),
                        ),
                        None if matches!(slot, Slot::Pending) => add(
                            Kind::Interrupted,
                            "history has a decision but the current record is missing".into(),
                        ),
                        None => (),
                    }
                }
            }
        }
        Ok(found)
    }
    /// Checks every scenario and reports files that do not belong here. Changes nothing.
    pub fn problems(&self) -> Result<Vec<Problem>> {
        let mut found = vec![];
        for id in self.cases.keys() {
            found.extend(self.diagnose(id)?);
        }
        let mut unexpected = |path: PathBuf| {
            found.push(Problem {
                id: "storage".into(),
                kind: Kind::Unexpected,
                detail: format!("unrecognized {}", path.display()),
            })
        };
        if exists(&self.dir)? {
            for item in fs::read_dir(&self.dir).map_err(text)? {
                let item = item.map_err(text)?;
                let name = item.file_name().to_string_lossy().into_owned();
                let stem = name
                    .strip_suffix(".json")
                    .or_else(|| name.strip_suffix(".tmp"));
                let known = [".lock", "history", "quarantine", "frozen.json"]
                    .contains(&name.as_str())
                    || stem.is_some_and(|s| self.cases.contains_key(s));
                if !known {
                    unexpected(item.path());
                }
            }
            let history = self.dir.join("history");
            if exists(&history)? {
                for item in fs::read_dir(history).map_err(text)? {
                    let item = item.map_err(text)?;
                    if !self
                        .cases
                        .contains_key(item.file_name().to_string_lossy().as_ref())
                    {
                        unexpected(item.path());
                    }
                }
            }
        }
        Ok(found)
    }
    pub fn progress(&self) -> Result<Progress> {
        let mut p = Progress::default();
        for (id, case) in self.cases {
            let slot = inspect(&self.dir, case)?;
            p.overall.add(&slot);
            p.categories.entry(case.0.category).or_default().add(&slot);
            if matches!(slot, Slot::Pending) && p.next.len() < 5 {
                p.next.push(id.clone());
            }
        }
        Ok(p)
    }
    fn writable(&self) -> Result<()> {
        if self.frozen()? {
            return Err("frozen, create a new dataset version".into());
        }
        Ok(())
    }
    /// The current decision, or an error if anything except staleness needs attention.
    pub fn current(&self, id: &str) -> Result<Option<Review>> {
        for p in self.diagnose(id)? {
            if p.kind != Kind::Stale {
                return Err(format!(
                    "{p}. Nothing changed. Run recover {id} for guidance"
                ));
            }
        }
        Ok(match inspect(&self.dir, self.case(id)?)? {
            Slot::Valid(r) | Slot::Stale(r) => Some(r),
            _ => None,
        })
    }
    /// Records a first decision. Never replaces one.
    pub fn create(&self, id: &str, new: &Review) -> Result<()> {
        self.case(id)?;
        self.writable()?;
        fs::create_dir_all(&self.dir).map_err(text)?;
        let _lock = self.lock()?;
        self.writable()?;
        if let Some(old) = self.current(id)? {
            return Err(format!(
                "{id} already has a {:?} decision ({}). Nothing changed. Run revise {id} to inspect or replace it",
                old.decision,
                short(&old.checksum)
            ));
        }
        self.append(id, Action::Save, None, new)?;
        save(&self.dir, id, new)
    }
    /// Replaces the decision the caller has seen, identified by its fingerprint.
    pub fn revise(&self, id: &str, seen: &str, new: &Review) -> Result<()> {
        self.case(id)?;
        let reason = new.note.trim();
        if reason.chars().count() < 10 || reason.split_whitespace().count() < 2 {
            return Err("explain the revision in at least two words and ten characters".into());
        }
        if !exists(&self.dir)? {
            return Err(format!("{id} has no decision to revise"));
        }
        let _lock = self.lock()?;
        self.writable()?;
        let old = self
            .current(id)?
            .ok_or_else(|| format!("{id} has no decision to revise"))?;
        if seen.len() < 12 || !old.checksum.starts_with(seen) {
            return Err(format!(
                "fingerprint does not match the current decision. Nothing changed. Run revise {id} to see it"
            ));
        }
        if old.checksum == new.checksum {
            return Err("the revision is identical to the current decision".into());
        }
        let chain = self.history(id)?;
        let assisted = |r: &Review| matches!(r.decision, Decision::Accept | Decision::Correct);
        if new.decision == Decision::Blind
            && (assisted(&old) || chain.iter().any(|e| assisted(&e.record)))
        {
            return Err("an assisted decision cannot become blind. Use correct".into());
        }
        if chain.is_empty() {
            self.append(id, Action::Import, None, &old)?;
        }
        self.append(id, Action::Revise, Some(reason.into()), new)?;
        save(&self.dir, id, new)
    }
    /// Republishes the newest history entry. Moves damaged files aside and deletes nothing.
    /// Returns the planned steps. Changes files only when `apply` is true.
    pub fn recover(&self, id: &str, apply: bool) -> Result<Vec<String>> {
        self.case(id)?;
        if !exists(&self.dir)? {
            return Ok(vec![]);
        }
        let _lock = self.lock()?;
        let problems = self.diagnose(id)?;
        if problems.iter().all(|p| p.kind == Kind::Stale) {
            return Ok(vec![]);
        }
        self.writable()?;
        let chain = self.history(id).map_err(|e| {
            format!("{e}. History is damaged, so restore a verified backup. Nothing changed")
        })?;
        let republish = problems
            .iter()
            .any(|p| !matches!(p.kind, Kind::Stale | Kind::Leftover));
        if republish && chain.is_empty() {
            return Err(format!(
                "{id} has no history to recover from. Keep the damaged file and restore a verified backup. Nothing changed"
            ));
        }
        let mut aside = self.leftovers(id)?;
        let path = self.dir.join(format!("{id}.json"));
        if republish && exists(&path)? {
            aside.push(path);
        }
        let mut plan: Vec<String> = aside
            .iter()
            .map(|p| format!("move {} to quarantine", p.display()))
            .collect();
        let head = chain.last().filter(|_| republish);
        if let Some(e) = head {
            plan.push(format!(
                "publish history entry {} ({:?}, {})",
                e.sequence,
                e.record.decision,
                short(&e.record.checksum)
            ));
        }
        if apply {
            let quarantine = self.dir.join("quarantine");
            fs::create_dir_all(&quarantine).map_err(text)?;
            for path in aside {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                let mut n = 1;
                let target = loop {
                    let t = quarantine.join(format!("{id}-{n:03}-{name}"));
                    if !exists(&t)? {
                        break t;
                    }
                    n += 1;
                };
                fs::rename(path, target).map_err(text)?;
            }
            if let Some(e) = head {
                save(&self.dir, id, &e.record)?;
            }
        }
        Ok(plan)
    }
}
