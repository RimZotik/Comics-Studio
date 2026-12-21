#![windows_subsystem = "windows"]
mod activity;
mod agent;
mod continuation;
mod export;
mod jobs;
mod pages;
mod storage;
mod story;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};
use storage::*;
use tauri::Manager;
type R<T> = Result<T, String>;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn process(d: Value) -> R<Value> {
    let op = d["op"].as_str().ok_or("Нет операции")?;
    match op {
        "status" => return Ok(agent::status()),
        "list" => return list(),
        "pick" => {
            let files = rfd::FileDialog::new()
                .add_filter("Материалы", &["jpg", "jpeg", "png", "webp", "txt", "md"])
                .pick_files()
                .unwrap_or_default();
            return Ok(json!(files));
        }
        _ => {}
    }
    if op == "new" {
        let _creating = jobs::Job::start(&uid(), "")?;
        let mut b = Book::create(d["private"] == true)?;
        b.data["generateCover"] = json!(d["generateCover"] == true);
        b.save()?;
        activity::start(&b, &d)?;
        return Ok(b.data);
    }
    let id = d["id"].as_str().ok_or("Выберите комикс")?;
    let token = d["token"].as_str().unwrap_or("");
    if op == "cancel" {
        return Ok(json!(jobs::cancel(id, token)));
    }
    let job = if matches!(op, "get" | "media" | "folder" | "seen") {
        None
    } else {
        Some(jobs::Job::start(id, token)?)
    };
    let mut b = Book::open(id)?;
    match op {
        "get" => Ok(b.data),
        "accept_plan" | "keep_plan" => story::decide(&mut b, &d),
        "remove_page" | "restore_page" => pages::change(&mut b, &d),
        "seen" => activity::seen(&b, d["name"].as_str().ok_or("Нет страницы")?),
        "export" => export::save(&b, d["confirmed"] == true),
        "media" => {
            let name = d["name"].as_str().ok_or("Нет файла")?;
            if !name.ends_with(".png") {
                return Err("Не изображение".into());
            }
            let mut bytes = b.read(name)?;
            if d["small"] == true || d["concealed"] == true {
                let (w, h) = if d["concealed"] == true {
                    (9, 13)
                } else {
                    (340, 500)
                };
                let im = image::load_from_memory(&bytes)
                    .map_err(err)?
                    .thumbnail(w, h);
                let mut cur = std::io::Cursor::new(Vec::new());
                im.write_to(&mut cur, image::ImageFormat::Png)
                    .map_err(err)?;
                bytes = cur.into_inner()
            }
            Ok(json!(format!(
                "data:image/png;base64,{}",
                STANDARD.encode(bytes)
            )))
        }
        "folder" => {
            Command::new("explorer.exe")
                .arg(b.dir)
                .spawn()
                .map_err(err)?;
            Ok(Value::Null)
        }
        "toggle" | "delete" => {
            if d["confirmed"] != true || d["updated"] != b.data["updated"] {
                return Err("Подтвердите действие для актуальной версии.".into());
            }
            if op == "toggle" {
                activity::toggle(&mut b)
            } else {
                fs::remove_dir_all(&b.dir).map_err(err)?;
                Ok(Value::Null)
            }
        }
        "upload" | "send" | "approve" | "cover" | "rewrite" => {
            let previous = b.data["pages"].clone();
            activity::start(&b, &d)?;
            if d["generateCover"].is_boolean() && b.data["messages"].as_array().unwrap().is_empty()
            {
                b.data["generateCover"] = d["generateCover"].clone();
            }
            let mut payload = d.clone();
            let mut attached = vec![];
            let clips = d["clips"].as_array().map(Vec::as_slice).unwrap_or_default();
            if clips.len() + d["paths"].as_array().map_or(0, Vec::len) > 10 {
                return Err("До 10 файлов за раз".into());
            }
            if !clips.is_empty() && op != "send" {
                return Err("Вставляйте снимки в чат".into());
            }
            let mut incoming = vec![];
            if let Some(paths) = d["paths"].as_array() {
                for p in paths {
                    let path = Path::new(p.as_str().ok_or("Неверный путь")?);
                    if !path.is_absolute()
                        || !path.is_file()
                        || path.metadata().map_err(err)?.len() > 20 * 1024 * 1024
                    {
                        return Err("Требуется файл до 20 МБ".into());
                    }
                    let canon = path.canonicalize().map_err(err)?;
                    if canon.starts_with(root().canonicalize().map_err(err)?) {
                        return Err("Для другого комикса выберите образец стиля.".into());
                    }
                    let ext = path
                        .extension()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_lowercase();
                    let bytes = fs::read(path).map_err(err)?;
                    let (suffix, bytes) = match ext.as_str() {
                        "png" | "jpg" | "jpeg" | "webp" => ("png", agent::png(&bytes)?),
                        "txt" | "md" if op != "upload" && bytes.len() <= 250000 => {
                            std::str::from_utf8(&bytes).map_err(err)?;
                            ("txt", bytes)
                        }
                        _ => return Err("Нужны PNG, JPG, WebP или текст UTF-8 до 250 КБ".into()),
                    };
                    incoming.push((
                        path.file_name().unwrap().to_string_lossy().to_string(),
                        suffix,
                        bytes,
                    ));
                }
            }
            for (ix, clip) in clips.iter().enumerate() {
                let encoded = clip
                    .as_str()
                    .and_then(|s| s.split_once(','))
                    .map(|(_, data)| data)
                    .ok_or("Не удалось прочитать скриншот")?;
                if encoded.len() > 28_000_000 {
                    return Err("Скриншот больше 20 МБ".into());
                }
                let bytes = STANDARD.decode(encoded).map_err(err)?;
                if bytes.len() > 20 * 1024 * 1024 {
                    return Err("Скриншот больше 20 МБ".into());
                }
                incoming.push((format!("Снимок {}.png", ix + 1), "png", agent::png(&bytes)?));
            }
            for (title, suffix, bytes) in incoming {
                let name = format!("{}.{suffix}", uid());
                b.put(&name, &bytes)?;
                if op == "upload" {
                    b.data["cover"] = json!(name);

                    b.message("ai", "Обложка", "Обложка загружена.", json!([]));
                    let result = b.commit()?;
                    activity::complete(&b, &previous)?;
                    return Ok(result);
                }
                let a = json!({"name":title,"file":name});
                b.data["assets"].as_array_mut().unwrap().push(a.clone());
                attached.push(a);
            }
            if op == "send" {
                let text = d["text"].as_str().unwrap_or("");
                let last = b.data["messages"].as_array().unwrap().last();
                let retry = d["retry"].is_string()
                    && attached.is_empty()
                    && last.is_some_and(|m| {
                        m["role"] == "user" && m["text"] == text && m["request"] == d["retry"]
                    });
                if !retry {
                    if text.trim().is_empty() && attached.is_empty() {
                        return Err("Пустое сообщение".into());
                    }
                    b.message("user", "", text, json!(attached));
                }
                b.data["messages"]
                    .as_array_mut()
                    .unwrap()
                    .last_mut()
                    .unwrap()["request"] = d["token"].clone();
                b.commit()?;
                payload["saved"] = json!(true);
            }
            payload["attachments"] = json!(attached);
            let result = agent::handle(&mut b, &payload, &job.as_ref().unwrap().signal)?;
            activity::complete(&b, &previous)?;
            Ok(result)
        }
        _ => Err("Неизвестная операция".into()),
    }
}
#[tauri::command]
async fn studio(d: Value, app: tauri::AppHandle) -> R<Value> {
    if d["op"] == "reader" {
        if let Some(w) = app.get_webview_window("reader") {
            w.close().map_err(err)?;
        }
        let id = d["id"].as_str().filter(|x| valid(x)).ok_or("Нет комикса")?;
        let ix = d["index"].as_u64().unwrap_or(0);
        let url = format!(
            "index.html?reader={id}&i={ix}&grid={}&blur={}",
            d["grid"] == true,
            d["blur"] == true
        );
        tauri::WebviewWindowBuilder::new(&app, "reader", tauri::WebviewUrl::App(url.into()))
            .title("Comics Studio")
            .inner_size(1150., 850.)
            .min_inner_size(450., 400.)
            .transparent(true)
            .decorations(true)
            .resizable(true)
            .center()
            .build()
            .map_err(err)?;
        return Ok(Value::Null);
    }
    if matches!(d["op"].as_str(), Some("lock" | "delete" | "toggle")) {
        if let Some(w) = app.get_webview_window("reader") {
            w.close().map_err(err)?;
        }
        if d["op"] == "lock" {
            return Ok(Value::Null);
        }
    }
    tauri::async_runtime::spawn_blocking(move || process(d))
        .await
        .map_err(err)?
}
fn main() {
    init().expect("Library");
    tauri::Builder::default()
        .on_window_event(|w, e| {
            if w.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                    if jobs::busy() {
                        api.prevent_close();
                        let _ = w.minimize();
                        return;
                    }
                }
            }
            if w.label() == "main" && matches!(e, tauri::WindowEvent::Destroyed) {
                w.app_handle().exit(0)
            }
        })
        .invoke_handler(tauri::generate_handler![studio])
        .run(tauri::generate_context!())
        .expect("Comics Studio");
}

#[cfg(test)]
mod integration {
    use super::*;
    #[test]
    fn lifecycle() {
        init().unwrap();
        let b = Book::create(false).unwrap();
        let id = b.data["id"].as_str().unwrap();
        let p = root().parent().unwrap().join(format!("{}.png", uid()));
        fs::write(&p, include_bytes!("../../src/logo.png")).unwrap();
        let call = |op: &str| json!({"op":op,"id":id});
        let mut d = call("upload");
        d["paths"] = json!([p]);
        let original = process(d).unwrap();
        fs::remove_file(p).unwrap();
        let mut media = call("media");
        media["name"] = original["cover"].clone();
        assert!(process(media.clone())
            .unwrap()
            .as_str()
            .unwrap()
            .starts_with("data:image/png"));
        let mut toggle = call("toggle");
        toggle["confirmed"] = json!(true);
        toggle["updated"] = original["updated"].clone();
        process(toggle.clone()).unwrap();
        let dir = Book::open(id).unwrap().dir;
        assert!(dir.join("comic.json").exists());
        assert_ne!(
            &fs::read(dir.join(original["cover"].as_str().unwrap())).unwrap()[..4],
            b"\x89PNG"
        );
        assert_eq!(list().unwrap()[0]["title"], "Скрытый");
        assert!(process(media).is_ok());
        assert!(process(call("delete")).is_err());
        process(toggle).unwrap();
        assert_eq!(list().unwrap()[0]["private"], false);
        let mut del = call("delete");
        del["confirmed"] = json!(true);
        del["updated"] = original["updated"].clone();
        process(del).unwrap();
        assert_eq!(list().unwrap(), json!([]));
        fs::remove_dir_all(root()).unwrap();
    }
}

#[cfg(test)]
mod submission {
    use super::*;
    #[test]
    fn saves_attachment_only_before_failed_context() {
        init().unwrap();
        let b = Book::create(true).unwrap();
        let clip = format!(
            "data:image/png;base64,{}",
            STANDARD.encode(include_bytes!("../../src/logo.png"))
        );
        let mut d = json!({"id":b.data["id"], "op":"send","token":"fake","style":"invalid","clips":vec![clip.clone();11]});
        assert!(process(d.clone()).unwrap_err().contains("10"));
        d["clips"] = json!(vec![clip; 10]);
        assert!(process(d).is_err());
        let retry = json!({"id":b.data["id"],"op":"send","token":"second","retry":"fake","style":"invalid"});
        assert!(process(retry).is_err());
        let saved = Book::open(b.data["id"].as_str().unwrap()).unwrap();
        assert_eq!(saved.data["messages"].as_array().unwrap().len(), 1);
        assert_eq!(saved.data["messages"][0]["request"], "second");
        assert_eq!(
            saved.data["messages"][0]["assets"]
                .as_array()
                .unwrap()
                .len(),
            10
        );
        assert_eq!(saved.data["assets"].as_array().unwrap().len(), 10);
        let file = saved.data["assets"][0]["file"].as_str().unwrap();
        assert!(saved.read(file).unwrap().starts_with(b"\x89PNG"));
        assert!(!fs::read(saved.dir.join(file))
            .unwrap()
            .starts_with(b"\x89PNG"));
        fs::remove_dir_all(root()).unwrap();
    }
}
