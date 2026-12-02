use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const MARKER: &[u8; 16] = b"JARBROWSER-ID-v1";
pub const ROOT: &str = r"C:\JarBrowser";

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Profile {
    pub id: Uuid,
    pub name: String,
    pub color: String,
    pub created_at: u64,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Registry {
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub deleted: Vec<Uuid>,
}

#[derive(Clone)]
pub struct Store {
    pub root: PathBuf,
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or("File has no parent directory")?;
    fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(".{}.tmp", Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub fn executable_id(path: &Path) -> Result<Option<Uuid>> {
    let mut f = File::open(path)?;
    if f.metadata()?.len() < 32 {
        return Ok(None);
    }
    f.seek(SeekFrom::End(-32))?;
    let mut tail = [0; 32];
    f.read_exact(&mut tail)?;
    if &tail[16..] == MARKER {
        Ok(Some(Uuid::from_slice(&tail[..16])?))
    } else {
        Ok(None)
    }
}

pub fn attach_identity(path: &Path, id: Uuid) -> Result<()> {
    let mut f = OpenOptions::new().append(true).open(path)?;
    f.write_all(id.as_bytes())?;
    f.write_all(MARKER)?;
    f.sync_all()?;
    Ok(())
}

impl Store {
    pub fn new(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(root.join("profiles"))?;
        fs::create_dir_all(root.join("locks"))?;
        Ok(Self { root })
    }

    pub fn registry_lock(&self) -> Result<File> {
        let f = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.root.join("registry.lock"))?;
        f.lock_exclusive()?;
        Ok(f)
    }

    pub fn profile_lock(&self, id: Uuid) -> Result<File> {
        let f = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.root.join("locks").join(format!("{id}.lock")))?;
        f.try_lock_exclusive().map_err(|_| "This browser is open. Close its window before opening again, deleting, resetting or backing up.")?;
        Ok(f)
    }

    pub fn registry(&self) -> Result<Registry> {
        let path = self.root.join("registry.json");
        if !path.exists() {
            return Ok(Registry::default());
        }
        let reg: Registry = serde_json::from_slice(&fs::read(path)?)?;
        for p in &reg.profiles {
            if !p.name.starts_with("Jar-")
                || !p
                    .name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                return Err("Invalid profile name in registry".into());
            }
        }
        Ok(reg)
    }

    fn save_registry(&self, r: &Registry) -> Result<()> {
        atomic_write(
            &self.root.join("registry.json"),
            &serde_json::to_vec_pretty(r)?,
        )
    }

    pub fn profile_dir(&self, id: Uuid) -> PathBuf {
        self.root.join("profiles").join(id.to_string())
    }

    pub fn profile(&self, id: Uuid) -> Result<Profile> {
        self.registry()?.profiles.into_iter().find(|p|p.id==id).ok_or_else(|| "This profile was deleted or its data is missing. Open JarBrowser.exe to create a new one.".into())
    }

    pub fn create(&self, source: &Path, dir: &Path) -> Result<Profile> {
        let _lock = self.registry_lock()?;
        let mut reg = self.registry()?;
        let id = Uuid::new_v4();
        let words = [
            "Azure", "Coral", "Mint", "Amber", "Violet", "Sky", "Rose", "Teal",
        ];
        let i = (id.as_bytes()[0] as usize) % words.len();
        let mut rgb = ((48 + id.as_bytes()[1] as u32 % 176) << 16)
            | ((48 + id.as_bytes()[2] as u32 % 176) << 8)
            | (48 + id.as_bytes()[3] as u32 % 176);
        while reg
            .profiles
            .iter()
            .any(|p| p.color == format!("#{rgb:06x}"))
        {
            rgb = (rgb + 0x13f735) & 0xffffff;
        }
        let p = Profile {
            id,
            name: format!("Jar-{}-{}", words[i], &id.simple().to_string()[..8]),
            color: format!("#{rgb:06x}"),
            created_at: now(),
        };
        fs::create_dir_all(self.profile_dir(id))?;
        if let Err(e) = self.export_inner(&p, source, dir) {
            let _ = fs::remove_dir_all(self.profile_dir(id));
            return Err(e);
        }
        reg.profiles.push(p.clone());
        if let Err(e) = self.save_registry(&reg) {
            let _ = fs::remove_file(dir.join(format!("{}.exe", p.name)));
            let _ = fs::remove_dir_all(self.profile_dir(id));
            return Err(e);
        }
        Ok(p)
    }

    pub fn export(&self, id: Uuid, source: &Path, dir: &Path) -> Result<PathBuf> {
        let _lock = self.registry_lock()?;
        self.export_inner(&self.profile(id)?, source, dir)
    }

    fn export_inner(&self, p: &Profile, source: &Path, dir: &Path) -> Result<PathBuf> {
        let target = dir.join(format!("{}.exe", p.name));
        if target.exists() {
            if executable_id(&target)? == Some(p.id) {
                return Ok(target);
            }
            return Err("A different file already has this name; choose another folder.".into());
        }
        let temp = dir.join(format!(".jar-{}.tmp", Uuid::new_v4()));
        let result = (|| -> Result<()> {
            fs::copy(source, &temp)?;
            if executable_id(&temp)?.is_some() {
                let f = OpenOptions::new().write(true).open(&temp)?;
                f.set_len(f.metadata()?.len() - 32)?;
            }
            #[cfg(all(windows, not(test)))]
            crate::app::recolor_executable(&temp, &p.color)?;
            attach_identity(&temp, p.id)?;
            fs::rename(&temp, &target)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result?;
        Ok(target)
    }

    pub fn reset(&self, id: Uuid) -> Result<()> {
        let _reg_lock = self.registry_lock()?;
        self.profile(id)?;
        let _profile_lock = self.profile_lock(id)?;
        let data = self.profile_dir(id).join("webview");
        if data.exists() {
            fs::remove_dir_all(data)?;
        }
        let last = self.profile_dir(id).join("last-url.txt");
        if last.exists() {
            fs::remove_file(last)?;
        }
        let sessions = self.profile_dir(id).join("sessions.bin");
        if sessions.exists() {
            fs::remove_file(sessions)?;
        }
        Ok(())
    }

    pub fn delete(&self, id: Uuid, exe_dir: &Path) -> Result<()> {
        let _reg_lock = self.registry_lock()?;
        let p = self.profile(id)?;
        let _profile_lock = self.profile_lock(id)?;
        let mut reg = self.registry()?;
        reg.profiles.retain(|p| p.id != id);
        reg.deleted.push(id);
        self.save_registry(&reg)?;
        let data = self.profile_dir(id);
        if data.exists() {
            fs::remove_dir_all(data)?;
        }
        let exe = exe_dir.join(format!("{}.exe", p.name));
        if exe.exists() && executable_id(&exe)? == Some(id) {
            fs::remove_file(exe)?;
        }
        Ok(())
    }

    pub fn backup(&self, dir: &Path) -> Result<PathBuf> {
        let _reg_lock = self.registry_lock()?;
        let reg = self.registry()?;
        let mut locks = Vec::new();
        for p in &reg.profiles {
            locks.push(self.profile_lock(p.id)?);
        }
        let target = dir.join(format!(
            "JarBrowser-backup-{}-{}.zip",
            now(),
            &Uuid::new_v4().simple().to_string()[..6]
        ));
        let result = (|| -> Result<()> {
            let mut zip = zip::ZipWriter::new(
                OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&target)?,
            );
            zip.start_file("registry.json", zip::write::SimpleFileOptions::default())?;
            zip.write_all(&serde_json::to_vec_pretty(&reg)?)?;
            fn add(zip: &mut zip::ZipWriter<File>, root: &Path, path: &Path) -> Result<()> {
                for entry in fs::read_dir(path)? {
                    let entry = entry?;
                    let ty = entry.file_type()?;
                    if ty.is_symlink() {
                        return Err("Backup refuses symlinks".into());
                    }
                    if ty.is_dir() {
                        add(zip, root, &entry.path())?;
                    }
                    if ty.is_file() {
                        let p = entry.path();
                        let name = p.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
                        zip.start_file(
                            name,
                            zip::write::SimpleFileOptions::default()
                                .compression_method(zip::CompressionMethod::Deflated),
                        )?;
                        std::io::copy(&mut File::open(p)?, zip)?;
                    }
                }
                Ok(())
            }
            add(&mut zip, &self.root, &self.root.join("profiles"))?;
            zip.finish()?.sync_all()?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&target);
        }
        result?;
        Ok(target)
    }
}

pub fn navigation_url(input: &str) -> Result<String> {
    let text = input.trim();
    if text.is_empty() {
        return Ok("https://www.google.com/".into());
    }
    let possible = if text.starts_with("http://") || text.starts_with("https://") {
        text.to_string()
    } else if !text.contains(char::is_whitespace)
        && (text.contains('.') || text.starts_with("localhost"))
        && !text.contains("://")
    {
        format!("https://{text}")
    } else {
        if text.contains("://")
            || text.starts_with("javascript:")
            || text.starts_with("data:")
            || text.starts_with("file:")
        {
            return Err("Only HTTP and HTTPS pages are allowed".into());
        }
        let mut u = url::Url::parse("https://www.google.com/search")?;
        u.query_pairs_mut().append_pair("q", text);
        return Ok(u.to_string());
    };
    let url = url::Url::parse(&possible)?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Enter a valid HTTP/HTTPS address without credentials".into());
    }
    Ok(url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Store, PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("jar-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let source = dir.join("JarBrowser.exe");
        fs::write(
            &source,
            [b'M', b'Z'].into_iter().chain([0; 128]).collect::<Vec<_>>(),
        )
        .unwrap();
        (Store::new(dir.join("data")).unwrap(), source, dir)
    }
    #[test]
    fn search_and_url() {
        assert_eq!(
            navigation_url("example.com").unwrap(),
            "https://example.com/"
        );
        assert!(navigation_url("hello world & rust")
            .unwrap()
            .contains("q=hello+world+%26+rust"));
        assert!(navigation_url("javascript:alert(1)").is_err());
        assert!(navigation_url("file:///C:/secret").is_err());
        assert!(navigation_url("https://a:b@example.com").is_err());
    }
    #[test]
    fn independent_profiles_and_moving_exe() {
        let (s, src, dir) = fixture();
        let a = s.create(&src, &dir).unwrap();
        let b = s.create(&src, &dir).unwrap();
        assert_ne!(a.id, b.id);
        assert_ne!(s.profile_dir(a.id), s.profile_dir(b.id));
        let moved = dir.join("renamed.exe");
        fs::rename(dir.join(format!("{}.exe", a.name)), &moved).unwrap();
        assert_eq!(executable_id(&moved).unwrap(), Some(a.id));
        let clone = s.create(&moved, &dir).unwrap();
        assert_eq!(
            fs::metadata(dir.join(format!("{}.exe", clone.name)))
                .unwrap()
                .len(),
            162
        );
        assert_eq!(executable_id(&src).unwrap(), None);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn running_profile_is_protected() {
        let (s, src, dir) = fixture();
        let p = s.create(&src, &dir).unwrap();
        let lock = s.profile_lock(p.id).unwrap();
        assert!(s.reset(p.id).is_err());
        assert!(s.delete(p.id, &dir).is_err());
        assert!(s.backup(&dir).is_err());
        drop(lock);
        s.delete(p.id, &dir).unwrap();
        assert!(s.profile(p.id).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn reset_keeps_vault_backup_contains_registry() {
        let (s, src, dir) = fixture();
        let p = s.create(&src, &dir).unwrap();
        let data = s.profile_dir(p.id);
        fs::create_dir(data.join("webview")).unwrap();
        fs::write(data.join("webview/cookies"), "session").unwrap();
        fs::write(data.join("vault.bin"), "encrypted").unwrap();
        s.reset(p.id).unwrap();
        assert!(data.join("vault.bin").exists());
        assert!(!data.join("webview").exists());
        let backup = s.backup(&dir).unwrap();
        let mut zip = zip::ZipArchive::new(File::open(backup).unwrap()).unwrap();
        assert!(zip.by_name("registry.json").is_ok());
        drop(zip);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn malformed_registry_does_not_overwrite() {
        let (s, src, dir) = fixture();
        fs::write(s.root.join("registry.json"), "invalid").unwrap();
        assert!(s.create(&src, &dir).is_err());
        assert_eq!(
            fs::read_to_string(s.root.join("registry.json")).unwrap(),
            "invalid"
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
