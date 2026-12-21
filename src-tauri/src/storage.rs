use super::*;
use std::ffi::c_void;
use std::ptr::null_mut;
#[repr(C)]
struct Blob {
    len: u32,
    data: *mut u8,
}
#[link(name = "crypt32")]
extern "system" {
    fn CryptProtectData(
        a: *const Blob,
        b: *mut c_void,
        c: *mut c_void,
        d: *mut c_void,
        e: *mut c_void,
        f: u32,
        g: *mut Blob,
    ) -> i32;
    fn CryptUnprotectData(
        a: *const Blob,
        b: *mut c_void,
        c: *mut c_void,
        d: *mut c_void,
        e: *mut c_void,
        f: u32,
        g: *mut Blob,
    ) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(data: *mut c_void) -> *mut c_void;
}
fn seal(bytes: &[u8], encrypt: bool) -> R<Vec<u8>> {
    let a = Blob {
        len: bytes.len().try_into().map_err(err)?,
        data: bytes.as_ptr() as _,
    };
    let mut out = Blob {
        len: 0,
        data: null_mut(),
    };
    unsafe {
        let f = if encrypt {
            CryptProtectData
        } else {
            CryptUnprotectData
        };
        if f(
            &a,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            1,
            &mut out,
        ) == 0
        {
            return Err("Windows не смогла обработать закрытые данные".into());
        }
        let result = std::slice::from_raw_parts(out.data, out.len as usize).to_vec();
        LocalFree(out.data.cast());
        Ok(result)
    }
}
pub fn uid() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}
pub fn valid(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|c| c.is_ascii_hexdigit())
}
#[cfg(test)]
thread_local! {static TEST_ROOT:PathBuf=std::env::temp_dir().join(format!("comics-test-{}",uid()));}
#[cfg(test)]
pub fn root() -> PathBuf {
    TEST_ROOT.with(|v| v.clone())
}
#[cfg(not(test))]
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("Library")
}
pub fn init() -> R<()> {
    fs::create_dir_all(root()).map_err(err)?;
    fs::write(root().join("AGENTS.md"),"Личные данные. Агентам запрещено индексировать и открывать папки PRIVATE_*, запрашивать их содержимое через интерфейс или другие инструменты.").map_err(err)
}
fn safe(p: &Path) -> R<()> {
    use std::os::windows::fs::MetadataExt;
    if fs::symlink_metadata(p).map_err(err)?.file_attributes() & 0x400 != 0 {
        return Err("Ссылки на внешние папки запрещены".into());
    }
    Ok(())
}
#[derive(Clone)]
pub struct Book {
    pub dir: PathBuf,
    pub private: bool,
    pub data: Value,
}
impl Book {
    pub fn create(private: bool) -> R<Self> {
        let id = uid();
        let dir = root().join(if private {
            format!("PRIVATE_{id}")
        } else {
            id.clone()
        });
        fs::create_dir(&dir).map_err(err)?;
        let b = Self {
            dir,
            private,
            data: json!({"id":id,"title":"Новый комикс","private":private,"messages":[],"pages":[],"cover":"","stage":"idea","updated":now(),"assets":[]}),
        };
        b.save()?;
        Ok(b)
    }
    pub fn open(id: &str) -> R<Self> {
        if !valid(id) {
            return Err("Неверный идентификатор".into());
        }
        let secret = root().join(format!("PRIVATE_{id}"));
        let private = secret.exists();
        let dir = if private { secret } else { root().join(id) };
        safe(&dir)?;
        let mut b = Self {
            dir,
            private,
            data: Value::Null,
        };
        b.data = serde_json::from_slice(&b.read("comic.json")?).map_err(err)?;
        if b.data["id"] != id
            || b.data["private"] != private
            || !b.data["messages"].as_array().is_some_and(|a| {
                a.iter().all(|m| {
                    m["text"].is_string()
                        && m["role"].is_string()
                        && (m["assets"].is_null() || m["assets"].is_array())
                })
            })
            || !b.data["assets"].is_array()
            || !b.data["pages"]
                .as_array()
                .is_some_and(|a| a.iter().all(|v| v.as_str().is_some_and(allowed)))
            || !b.data["title"].is_string()
        {
            return Err("Повреждены данные проекта".into());
        }
        Ok(b)
    }
    pub fn read(&self, name: &str) -> R<Vec<u8>> {
        if !allowed(name) {
            return Err("Недопустимый файл".into());
        }
        let p = self.dir.join(name);
        safe(&p)?;
        let v = fs::read(p).map_err(err)?;
        if self.private {
            seal(&v, false)
        } else {
            Ok(v)
        }
    }
    pub fn put(&self, name: &str, v: &[u8]) -> R<()> {
        if !allowed(name) {
            return Err("Недопустимый файл".into());
        }
        let temp = self.dir.join(format!(".{}.tmp", uid()));
        let bytes = if self.private {
            seal(v, true)?
        } else {
            v.to_vec()
        };
        fs::write(&temp, bytes).map_err(err)?;
        fs::rename(temp, self.dir.join(name)).map_err(err)
    }
    pub fn save(&self) -> R<()> {
        self.put(
            "comic.json",
            &serde_json::to_vec_pretty(&self.data).map_err(err)?,
        )
    }
    pub fn commit(&mut self) -> R<Value> {
        self.data["updated"] = json!(now());
        self.save()?;
        Ok(self.data.clone())
    }
    pub fn message(&mut self, role: &str, label: &str, text: &str, assets: Value) {
        self.data["messages"]
            .as_array_mut()
            .unwrap()
            .push(json!({"role":role,"label":label,"text":text,"assets":assets}))
    }
    pub fn toggle(&mut self) -> R<Value> {
        let id = self.data["id"].as_str().unwrap().to_string();
        let target = root().join(if self.private {
            id
        } else {
            format!("PRIVATE_{id}")
        });
        let temp = root().join(format!(".staging-{}", uid()));
        fs::create_dir(&temp).map_err(err)?;
        let mut next = Book {
            dir: temp.clone(),
            private: !self.private,
            data: self.data.clone(),
        };
        next.data["private"] = json!(next.private);
        let copy = || -> R<()> {
            for it in fs::read_dir(&self.dir).map_err(err)? {
                let name = it.map_err(err)?.file_name().to_string_lossy().to_string();
                if name == "comic.json" {
                    continue;
                }
                if !allowed(&name) {
                    return Err("Уберите посторонние файлы из папки перед сменой режима.".into());
                }
                next.put(&name, &self.read(&name)?)?;
            }
            next.save()?;
            fs::rename(&temp, &target).map_err(err)
        };
        if let Err(e) = copy() {
            let _ = fs::remove_dir_all(&temp);
            return Err(e);
        }
        if let Err(e) = fs::remove_dir_all(&self.dir) {
            return Err(format!(
                "Новая копия создана, но осталась старая папка. Проверьте Library. {e}"
            ));
        }
        Ok(next.data)
    }
}
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}
pub fn allowed(name: &str) -> bool {
    matches!(name, "comic.json" | "activity.json")
        || name.split_once('.').is_some_and(|(id, ext)| {
            valid(id) && matches!(ext, "png" | "jpg" | "webp" | "txt" | "md")
        })
}
pub fn list() -> R<Value> {
    let mut out = vec![];
    for it in fs::read_dir(root()).map_err(err)?.flatten() {
        let name = it.file_name().to_string_lossy().to_string();
        if let Some(id) = name.strip_prefix("PRIVATE_") {
            if valid(id) {
                let shell = Book {
                    dir: it.path(),
                    private: true,
                    data: Value::Null,
                };
                if safe(&shell.dir).is_ok() {
                    out.push(activity::card(
                        &shell,
                        json!({"title":"Скрытый","private":true,"id":id,"updated":0}),
                    ))
                }
            }
        } else if let Ok(b) = Book::open(&name) {
            let d = &b.data;
            out.push(activity::card(&b,json!({"id":name,"title":d["title"],"cover":d["cover"],"updated":d["updated"],"private":false})))
        }
    }
    out.sort_by_key(|x| std::cmp::Reverse(x["sent"].as_u64().unwrap_or(0)));
    Ok(json!(out))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn privacy() {
        let v = b"secret";
        let x = seal(v, true).unwrap();
        assert_ne!(x, v);
        assert_eq!(seal(&x, false).unwrap(), v)
    }
    #[test]
    fn paths() {
        assert!(!allowed("../comic.json"));
        assert!(!allowed("CON.png"));
        assert!(allowed(&format!("{}.png", uid())));
        assert!(!valid(".."))
    }
}
#[cfg(test)]
mod corrupt_data {
    use super::*;
    #[test]
    fn invalid_chat_is_not_rendered() {
        init().unwrap();
        let mut b = Book::create(false).unwrap();
        let id = b.data["id"].as_str().unwrap().to_owned();
        b.data["messages"] = json!([{"role":"ai","text":{"bad":true}}]);
        b.save().unwrap();
        assert!(Book::open(&id).is_err());
        assert_eq!(list().unwrap(), json!([]));
        fs::remove_dir_all(root()).unwrap()
    }
}
