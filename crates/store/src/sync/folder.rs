//! A folder that something else brings to the other computers: OneDrive, Dropbox, or a drive in the network.
use super::*;
use std::io::{ErrorKind, Read, Write};

const NAME: &str = "Playvas Calendar";
pub struct Folder(pub PathBuf);
impl Folder {
    /// Below the folder that the user chose.
    pub fn new(chosen: &Path) -> Folder { Folder(chosen.join(NAME)) }
    /// The folder that is meant. On the second computer the one that the first has made is there to be chosen.
    pub fn meant(chosen: PathBuf) -> PathBuf { match chosen.parent() { Some(p) if chosen.file_name().is_some_and(|n| n.eq_ignore_ascii_case(NAME)) => p.into(), _ => chosen } }
    fn path(&self, name: &str) -> Reach<PathBuf> { (parse(name).is_some() || is_picture(name)).then(|| self.0.join(name)).ok_or_else(|| Fail::Away(format!("not a name: {name}"))) }
}
fn fail(e: std::io::Error) -> Fail { if matches!(e.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded) { Fail::Full } else { Fail::Away(e.to_string()) } }

impl Place for Folder {
    fn list(&self) -> Reach<Vec<String>> {
        // The chosen folder has to be there: a drive that is not connected must not look empty
        if !self.0.parent().is_some_and(Path::is_dir) { return Err(Fail::Away("the folder is not there".into())) }
        let all = match std::fs::read_dir(&self.0) { Ok(d) => d, Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()), Err(e) => return Err(fail(e)) };
        let mut out = Vec::new();
        for device in all {
            let device = device.map_err(fail)?;
            let Some(name) = device.file_name().to_str().filter(|n| is_device(n) || *n == PICTURES).map(String::from) else { continue };
            // One that cannot be read must not look empty: everything would be written again
            let files = match std::fs::read_dir(device.path()) { Ok(f) => f, Err(e) if e.kind() == ErrorKind::NotADirectory => continue, Err(e) => return Err(fail(e)) };
            for file in files {
                let file = file.map_err(fail)?;
                if file.file_type().is_ok_and(|t| t.is_dir()) { continue }
                let full = format!("{name}/{}", file.file_name().to_string_lossy());
                if parse(&full).is_some() || is_picture(&full) { out.push(full) }
            }
        }
        Ok(out)
    }
    fn get(&self, name: &str) -> Reach<Option<Vec<u8>>> {
        // One file that is locked or damaged does not keep the others from being read
        let path = self.path(name)?;
        let mut data = Vec::new();
        if let Err(e) = std::fs::File::open(&path).and_then(|f| f.take(LARGEST + 1).read_to_end(&mut data)) {
            if !self.0.is_dir() { return Err(fail(e)) }
            eprintln!("{name}: {e}");
            return Ok(None);
        }
        Ok((data.len() as u64 <= LARGEST).then_some(data))
    }
    fn put(&self, name: &str, data: &[u8]) -> Reach<()> {
        let path = self.path(name)?;
        if let Some(folder) = path.parent() { std::fs::create_dir_all(folder).map_err(fail)? }
        if path.exists() { return Err(Fail::Away("there is one with this name".into())) }
        // Under its own name only once it is complete
        let part = path.with_extension("part");
        let write = || { let mut f = std::fs::File::create(&part)?; f.write_all(data)?; f.sync_all()?; drop(f); std::fs::rename(&part, &path) };
        write().map_err(|e| { let _ = std::fs::remove_file(&part); fail(e) })
    }
    fn remove(&self, name: &str) -> Reach<()> { std::fs::remove_file(self.path(name)?).map_err(fail) }
}
