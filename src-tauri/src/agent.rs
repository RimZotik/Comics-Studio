use super::*;
use std::io::{BufRead, BufReader, Write};
use std::process::Stdio;
use std::time::{Duration, Instant};
fn cli() -> Command {
    static EXE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let exe = EXE.get_or_init(|| {
        let mut candidates = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .filter(|p| p.is_absolute())
            .map(|p| p.join("codex.exe"))
            .collect::<Vec<_>>();
        if let Some(f) = std::env::var_os("LOCALAPPDATA") {
            candidates.push(PathBuf::from(f).join("Microsoft/WindowsApps/codex.exe"));
        }
        if let Some(p) = candidates.into_iter().find(|p| p.is_file()) {
            return p;
        }
        if let Ok(o) =
            Command::new("C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe")
                .creation_flags(0x08000000)
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "(Get-AppxPackage OpenAI.Codex).InstallLocation",
                ])
                .output()
        {
            let p = PathBuf::from(String::from_utf8_lossy(&o.stdout).trim())
                .join("app/resources/codex.exe");
            if p.is_absolute() && p.is_file() {
                return p;
            }
        }
        PathBuf::from("codex.exe")
    });
    let mut c = Command::new(exe);
    c.creation_flags(0x08000000);
    c
}
pub fn status() -> Value {
    let ok = cli()
        .args(["login", "status"])
        .output()
        .is_ok_and(|o| o.status.success());
    json!(ok)
}
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn check_child(child: &mut std::process::Child, signal: &jobs::Signal) -> R<()> {
    if let Err(reason) = signal.check() {
        let _ = child.kill();
        let _ = child.wait();
        return Err(reason);
    }
    Ok(())
}

#[test]
fn cancels_only_own_child() {
    let job = jobs::Job::start("synthetic-child", "token").unwrap();
    let mut child = Command::new("powershell.exe")
        .creation_flags(0x08000000)
        .args(["-NoProfile", "-Command", "Start-Sleep -Seconds 20"])
        .spawn()
        .unwrap();
    assert!(jobs::cancel("synthetic-child", "token"));
    assert!(check_child(&mut child, &job.signal).is_err());
    assert!(child.try_wait().unwrap().is_some());
}

fn diagnosis(text: &str, failed: bool) -> String {
    let lower = text.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    if has(&[
        "rate_limit",
        "rate limit",
        "quota",
        "usage limit",
        "лимит",
        "429",
    ]) {
        return "Codex сообщил о лимите. Проверьте доступные запросы и повторите позже.".into();
    }
    if has(&[
        "401",
        "unauthorized",
        "not logged in",
        "sign in",
        "authentication",
        "авторизац",
    ]) {
        return "Codex требует входа. Проверьте аккаунт CLI и обновите статус.".into();
    }
    if has(&[
        "content_policy",
        "content policy",
        "safety",
        "moderation",
        "политик",
        "правил безопасности",
    ]) {
        return "Генератор отклонил запрос по правилам сервиса. Измените описание страницы или референсы.".into();
    }
    if has(&[
        "timed out",
        "timeout",
        "connection",
        "network",
        "stream disconnected",
    ]) {
        return "Связь с Codex прервалась. Проверьте сеть и повторите шаг.".into();
    }
    if failed {
        return "Codex завершил запрос с ошибкой. Проверьте соединение и вход в CLI.".into();
    }
    let reply = text.trim();
    if reply.is_empty() {
        return "Codex завершил работу без картинки и без объяснения.".into();
    }
    if has(&[".png", ".jpg", ".webp", ".jpeg"]) {
        return "Codex указал путь, но в папке этого сеанса нет доступного рисунка.".into();
    }
    format!("Рисунок не получен. Ответ Codex — {}", reply)
}

fn plan_schema() -> Value {
    json!({"type":"object","additionalProperties":false,
       "required":["action","text","pages","bible","lore"],
       "properties":{"action":{"type":"string","enum":["plan","extend","clarify"]},
        "lore":{"type":"string"},"text":{"type":"string"},"bible":{"type":"string"},
        "pages":{"type":"array","items":{"type":"string"},"maxItems":20}}})
}
fn validate_plan(v: &Value) -> R<()> {
    let list = v["pages"]
        .as_array()
        .ok_or("В ответе нет списка страниц. Сохранённый план не изменён.")?;
    if v["action"] == "clarify" || list.is_empty() {
        let reply = v["text"].as_str().unwrap_or("").trim();
        return Err(if reply.is_empty() {
            "Codex не составил раскадровку. Уточните идею или повторите согласование.".into()
        } else {
            format!("Раскадровка не получена. {}", reply)
        });
    }
    if list.len() > 20 {
        return Err(format!(
            "Получено {} страниц. Разделите историю на части до 20 страниц.",
            list.len()
        ));
    }
    if let Some(i) = list
        .iter()
        .position(|p| !p.as_str().is_some_and(|s| !s.trim().is_empty()))
    {
        return Err(format!(
            "У страницы {} отсутствует текстовое описание. План не изменён.",
            i + 1
        ));
    }
    Ok(())
}

fn run(
    signal: &jobs::Signal,
    prompt: String,
    images: Vec<Vec<u8>>,
    image: bool,
    planning: bool,
) -> R<(String, Option<Vec<u8>>)> {
    signal.check()?;
    let tmp = Scratch(std::env::temp_dir().join(format!("ComicsStudio-{}", uid())));
    fs::create_dir(&tmp.0).map_err(err)?;
    let mut c = cli();
    c.current_dir(&tmp.0).args([
        "--ask-for-approval",
        "never",
        "--disable",
        "shell_tool",
        "--disable",
        "apps",
        "--disable",
        "plugins",
        "--disable",
        "memories",
        "--disable",
        "view_image",
        "-c",
        "web_search=\"disabled\"",
        "-c",
        "mcp_servers={}",
        "exec",
        "--no-subagents",
        "--ignore-user-config",
        "--ignore-rules",
        "--ephemeral",
        "--sandbox",
        "read-only",
        "--skip-git-repo-check",
        "--json",
    ]);
    if !image {
        c.args(["--disable", "image_generation"]);
    }
    if planning {
        let schema = tmp.0.join("plan.schema.json");
        fs::write(&schema, plan_schema().to_string()).map_err(err)?;
        c.arg("--output-schema").arg(schema);
    }
    for (i, img) in images.iter().enumerate() {
        let path = tmp.0.join(format!("ref{i}.png"));
        if matches!(image::guess_format(img), Ok(image::ImageFormat::Png)) {
            fs::write(&path, img).map_err(err)?;
        } else {
            fs::write(&path, png(img)?).map_err(err)?;
        }
        c.arg("-i").arg(path);
    }
    signal.check()?;
    let mut child = c
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Не найден codex.exe. Установите Codex CLI и войдите в аккаунт.")?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(prompt.as_bytes())
        .map_err(err)?;
    let stdout = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let (mut id, mut text, mut fault) = (String::new(), String::new(), false);
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            match v["type"].as_str() {
                Some("thread.started") => id = v["thread_id"].as_str().unwrap_or("").into(),
                Some("item.completed") if v["item"]["type"] == "agent_message" => {
                    text = v["item"]["text"].as_str().unwrap_or("").into()
                }
                Some("turn.failed") => {
                    fault = true;
                    text = v["error"]["message"].as_str().unwrap_or("").to_string();
                }
                Some("error") if text.is_empty() => {
                    text = v["message"].as_str().unwrap_or("").to_owned()
                }
                _ => (),
            }
        }
        (id, text, fault)
    });
    let start = Instant::now();
    let ok = loop {
        check_child(&mut child, signal)?;
        if let Some(s) = child.try_wait().map_err(err)? {
            break s.success();
        }
        if start.elapsed() > Duration::from_secs(600) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Codex не ответил за 10 минут. Черновик сохранён.".into());
        }
        std::thread::sleep(Duration::from_millis(150))
    };
    let (id, text, fault) = reader.join().map_err(|_| "Не удалось прочитать ответ")?;
    if (!ok || fault) && (!image || id.is_empty()) {
        return Err(diagnosis(&text, true));
    }
    if !image {
        return Ok((text, None));
    }
    let session = uuid::Uuid::parse_str(&id).map_err(|_|"CLI не передал идентификатор сеанса генерации. Результат нельзя безопасно связать с комиксом.")?;
    let home = std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("USERPROFILE").unwrap()).join(".codex"));
    let folder = home.join("generated_images").join(session.to_string());
    for attempt in 0..=8 {
        signal.check()?;
        match read_render(&folder) {
            Ok(Some(data)) => return Ok((String::new(), Some(data))),
            Err(error) if attempt == 8 => return Err(error),
            _ => {}
        }
        if attempt < 8 {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    Err(diagnosis(&text, !ok || fault))
}

// Never follow a path supplied in the model's answer or search other sessions.
fn read_render(folder: &Path) -> R<Option<Vec<u8>>> {
    use std::os::windows::fs::MetadataExt;
    let metadata = match fs::symlink_metadata(folder) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("Нет доступа к папке результатов текущего сеанса Codex.".into()),
    };
    if !metadata.is_dir() || metadata.file_attributes() & 0x400 != 0 {
        return Err("Недопустимая папка результата.".into());
    }
    let mut candidates = Vec::new();
    for file in fs::read_dir(folder).map_err(err)? {
        let path = file.map_err(err)?.path();
        let ext = path
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
            continue;
        }
        let m = fs::symlink_metadata(&path).map_err(err)?;
        if m.is_file() && m.file_attributes() & 0x400 == 0 {
            candidates.push((m.modified().ok(), path));
        }
    }
    candidates.sort();
    for (_, path) in candidates.iter().rev() {
        let bytes = fs::read(path).map_err(err)?;
        let Ok(img) = image::load_from_memory(&bytes) else {
            continue;
        };
        let result = if bytes.starts_with(b"\x89PNG") {
            bytes
        } else {
            let mut out = std::io::Cursor::new(Vec::new());
            img.write_to(&mut out, image::ImageFormat::Png)
                .map_err(err)?;
            out.into_inner()
        };
        fs::remove_file(path).map_err(err)?;
        let _ = fs::remove_dir(folder);
        return Ok(Some(result));
    }
    if !candidates.is_empty() {
        return Err("Файл генератора повреждён или записан не полностью. Ранее сохранённые страницы не изменены.".into());
    }
    Ok(None)
}
pub fn png(bytes: &[u8]) -> R<Vec<u8>> {
    let img = image::load_from_memory(bytes).map_err(err)?;
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png)
        .map_err(err)?;
    Ok(buf.into_inner())
}
fn context(b: &Book, d: &Value) -> R<(String, Vec<Vec<u8>>)> {
    let mut refs = vec![];
    let mut notes = String::new();
    if let Some(id) = d["style"].as_str().filter(|id| !id.is_empty()) {
        if root().join(format!("PRIVATE_{id}")).exists() {
            return Err("Скрытый комикс недоступен".into());
        }
        let other = Book::open(id)?;
        if other.private {
            return Err("Стиль скрытого комикса недоступен".into());
        }
        let file = other.data["cover"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| other.data["pages"][0].as_str())
            .ok_or("У образца ещё нет изображений")?;
        refs.push(other.read(file)?);
        notes.push_str("Первое изображение — только образец стиля, не переноси героев. ");
    }
    let page = d["index"].as_u64().unwrap_or(0) as usize;
    let mut names = vec![];
    for v in [
        &b.data["pages"][page],
        &b.data["cover"],
        &b.data["pages"][0],
    ] {
        if let Some(name) = v.as_str().filter(|n| !n.is_empty()) {
            if !names.contains(&name) {
                names.push(name)
            }
        }
    }
    for name in names {
        refs.push(b.read(name)?)
    }
    for asset in b.data["assets"].as_array().unwrap().iter().rev().take(10) {
        let name = asset["file"].as_str().ok_or("Не найден файл")?;
        let bytes = b.read(name)?;
        if name.ends_with(".txt") || name.ends_with(".md") {
            notes.push_str(
                &String::from_utf8_lossy(&bytes)
                    .chars()
                    .take(6000)
                    .collect::<String>(),
            )
        } else {
            refs.push(bytes)
        }
    }
    let history = story::history(&b.data);
    let ctx = format!(
        "{}\nИстория: {}\nПлан: {}\nОписание героев: {}\nВложения: {}\nЗапрос: {}",
        include_str!("../resources/director.md"),
        json!(history),
        story::describe(&b.data),
        b.data["bible"],
        notes,
        d["text"]
    );
    Ok((ctx, refs))
}
fn after_plan(data: &Value) -> &'static str {
    if data["generateCover"] == true && data["cover"].as_str().unwrap_or("").is_empty() {
        "cover"
    } else {
        "page"
    }
}
#[test]
fn cover_is_opt_in() {
    assert_eq!(after_plan(&json!({})), "page");
    assert_eq!(after_plan(&json!({"generateCover":false})), "page");
    assert_eq!(after_plan(&json!({"generateCover":true})), "cover");
    assert_eq!(
        after_plan(&json!({"generateCover":true,"cover":"existing"})),
        "page"
    );
}
pub fn handle(b: &mut Book, d: &Value, signal: &jobs::Signal) -> R<Value> {
    execute(b, d, signal, run)
}
fn execute(
    b: &mut Book,
    d: &Value,
    signal: &jobs::Signal,
    mut run: impl FnMut(&jobs::Signal, String, Vec<Vec<u8>>, bool, bool) -> R<(String, Option<Vec<u8>>)>,
) -> R<Value> {
    if let Some(expected) = d["expectedPages"].as_u64() {
        let count = b.data["pages"].as_array().map_or(0, Vec::len);
        let total = b.data["plan"].as_array().map_or(0, Vec::len);
        if d["updated"] != b.data["updated"]
            || count as u64 != expected
            || count >= total
            || !matches!(b.data["stage"].as_str(), Some("plan" | "cover" | "pages"))
        {
            return Err("Комикс изменился. Откройте его заново для продолжения.".into());
        }
    }
    let mut payload = d.clone();
    let count = b.data["pages"].as_array().unwrap().len();
    let text = d["text"].as_str().unwrap_or("");
    let selected = d["index"].as_u64().unwrap_or(0) as usize;
    let send = d["op"] == "send";
    let proposal = b.data["proposal"].is_array();
    let total = story::len(&b.data["plan"]);
    let planned = if proposal {
        story::len(&b.data["proposal"])
    } else {
        total
    };
    let explicit = if send && (planned > 0 || count > 0) {
        story::page(text)?
    } else {
        None
    };
    let edit =
        story::editing(text) && !story::discussion(text) && !continuation::next_page(text, count);
    if explicit.is_some_and(|i| i >= planned.max(count)) && edit && !story::replan(text) {
        return Err(format!("Готово {count}, в плане {planned}. Уточните номер или попросите продолжение со страницы {}.",count+1));
    }
    let next = send && (story::next(text) || continuation::next_page(text, count));
    let revise = explicit
        .filter(|&ix| ix >= count && ix < planned && (edit || story::slide_note(text)) && !next);
    let redraw = explicit.filter(|&ix| ix < count && edit && !story::discussion(text));
    let targeted = if d["op"] == "rewrite" && d["strokes"].is_array() {
        Some((selected, vec![]))
    } else if send && count > 0 && revise.is_none() && !next && !story::discussion(text) {
        pages::target(text, explicit.unwrap_or(selected))?
            .map(|(i, ids)| (explicit.unwrap_or(i), ids))
    } else {
        None
    };
    let replan = send
        && (story::replan(text) || story::new_story(text))
        && (planned > 0 || story::len(&b.data["removed"]) > 0)
        && revise.is_none()
        && redraw.is_none();
    let direct = next && total > count && (count > 0 || b.data["stage"] != "idea");
    let extension = if send && targeted.is_none() && revise.is_none() && redraw.is_none() && !direct
    {
        if next && (count > 0 || story::len(&b.data["removed"]) > 0) {
            Some(1)
        } else if replan {
            Some(continuation::request(text).unwrap_or(0))
        } else if count > 0 {
            continuation::request(text)
        } else {
            None
        }
    } else {
        None
    };
    let replace = replan
        || proposal
        || (total > count
            && extension.is_some()
            && !text.to_lowercase().contains("ещё")
            && !text.to_lowercase().contains("еще"));
    if proposal && (direct || d["op"] == "approve" || d["op"] == "page") {
        return Err("Сначала выберите новый или прежний план.".into());
    }
    if extension == Some(0)
        && total > count
        && !proposal
        && matches!(
            text.trim()
                .trim_end_matches(['.', '!'])
                .to_lowercase()
                .as_str(),
            "продолжи" | "продолжай" | "дальше" | "продолжить"
        )
    {
        b.data["stage"] = json!("pages");
        b.message(
            "ai",
            "Продолжение",
            &format!(
                "Уже готово {count}. Продолжаем со страницы {} по утверждённому плану.",
                count + 1
            ),
            json!([]),
        );
        return b.commit();
    }
    if extension.is_some() || direct || d["op"] == "approve" {
        payload["index"] = json!(count.saturating_sub(1));
    }
    if let Some(i) = redraw {
        payload["index"] = json!(i);
    }
    if let Some((i, _)) = &targeted {
        payload["index"] = json!(i);
    }
    let d = &payload;
    let (mut ctx, mut refs) = context(b, d)?;
    let mut patch = None;
    if let Some((i, ids)) = targeted {
        let (base, areas, mut images) = pages::prepare(b, i, &ids, d)?;
        let coords = areas
            .iter()
            .map(|r| format!("[{}, {}, {}, {}]", r.0, r.1, r.2, r.3))
            .collect::<Vec<_>>()
            .join(", ");
        let original_name = b.data["pages"][i].as_str().ok_or("Нет страницы")?;
        let geometry = pages::stored_sections(&b.data, original_name, &base);
        let guide = if ids.is_empty() {
            "Второе изображение содержит красные направляющие автора поверх оригинала. Сначала сопоставь их с исходником и объяснением: линии могут обозначать размер, границу, направление, силуэт или смещение. Например увеличенная окружность вокруг мяча задаёт его новый размер и положение, а не красный контур на рисунке. Определи точный смысл каждой пометки, сохрани все незатронутые элементы."
        } else {
            ""
        };
        ctx.push_str(&format!("\nЛокальная правка страницы {}. Первый образец — исходный лист {}x{}. {guide} Сохрани размер, сетку, поля и композицию. Меняй только области в пикселях [x,y,ширина,высота] от верхнего левого угла: {coords}. Остальное будет взято из оригинала. Каждый выбранный участок будет отрисован отдельно.",i+1,base.width(),base.height()));
        refs.retain(|v| v != &images[0]);
        images.append(&mut refs);
        refs = images;
        patch = Some((base, areas, geometry, ids.is_empty()));
    }
    let stage = b.data["stage"].as_str().unwrap_or("idea").to_string();
    let op = d["op"].as_str().unwrap_or("");
    let approve = op == "approve";
    let action = match op {
        _ if patch.is_some() || redraw.is_some() => "rewrite",
        _ if direct => "page",
        _ if revise.is_some() => "plan",
        "send" if story::lore_change(text) && stage == "plan" => "edit",
        _ if extension.is_some() => "edit",
        "cover" => "cover",
        "page" => "page",
        "rewrite" => "rewrite",
        "approve" => match stage.as_str() {
            "idea" => "plan",
            "plan" => after_plan(&b.data),
            "cover" | "pages" => "page",
            _ => return Err("Нет этапа для согласования".into()),
        },
        _ => match stage.as_str() {
            "idea" => "idea",
            "plan"
                if d["text"]
                    .as_str()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains("облож") =>
            {
                "edit"
            }
            "plan" => "plan",
            _ => "edit",
        },
    };
    let mut task = action.to_owned();
    let mut ix = d["index"].as_u64().unwrap_or(0) as usize;
    let text = d["text"].as_str().unwrap_or("");
    let mut instruction = text.to_string();
    if extension.is_some_and(|n| n > 20) {
        return Err("Добавляйте до 20 страниц за один запрос.".into());
    }
    let mut response = None;
    if matches!(action, "idea" | "plan" | "edit") {
        let directive=match action{
 "idea"=>"Обобщи идею в 3–5 предложениях, предложи название и конфликт. Никаких изображений. action=idea.",
 "plan"=>"Сделай раскадровку. По умолчанию 6 страниц, учитывай запрос до 20. pages — массив описаний страниц в порядке чтения. Для каждой страницы сам выбери число сцен и кадров по ритму истории. В каждой строке опиши раскладку, место, действие и реплики по кадрам с указанием говорящих, заверши страницу по правилам перехода. text — нумерованная раскадровка для автора. bible — неизменяемые признаки каждого героя и стиль. action=plan.",
 _=>"Обсуди или выполни явное поручение. action=cover для изменения обложки, rewrite для правки страницы, page для следующей страницы, rename для названия, plan для обновления сценария, extend для просьбы продолжить, дорисовать новые страницы или сцены (в pages только новые описания страниц, включи все запрошенные сцены). Для продолжения не отвечай просто идеей. chat для обсуждения. Без явного запроса ничего не рисуй."};
        let directive = if extension.is_some() {
            "Подготовь план продолжения, action=extend. В pages верни только новые страницы, по строке на страницу, без пересказа старых. Соблюдай точное число заказанных страниц. Если заказаны сцены, включи все сцены и сам разбей их по страницам. Для каждого кадра укажи персонажей, композицию и реплики. text — краткое описание. Рисовать будет приложение после подтверждения."
        } else {
            directive
        };
        let planning = action == "plan" || extension.is_some();
        let shape = if planning {
            "Верни JSON по схеме. В pages обязательно от 1 до 20 непустых строк, одна полная строка на лист. Не используй объекты или вложенные массивы. Если нужен ответ пользователя или задание невозможно, выбери clarify и объясни в text."
        } else {
            r#"Верни только JSON без Markdown: {"action":"...","title":"...","text":"...","pages":[],"bible":"...","lore":"","page":1}. Для plan и extend заполни pages строками страниц."#
        };
        let prompt = format!(
            "{ctx}\nТекущая страница {}, готово {count}. {directive}\n{shape}",
            ix + 1
        );
        let prompt = if replace && extension.is_some() {
            format!("{prompt}\nАвтор пересматривает продолжение. Оставь готовые {count} страниц. Пункты после них — отменяемый черновик. Предложи новый вариант с {}. При полной перераскадровке без заданного числа сохрани количество оставшихся пунктов: {}.",count+1,total.saturating_sub(count).max(1))
        } else {
            prompt
        };
        let prompt = if let Some(i) = revise {
            format!("{ctx}\nИсправь только пункт раскадровки страницы {}. Верни plan с единственной строкой pages для этой страницы. Сохрани незатронутые кадры. {shape}",i+1)
        } else if extension.is_some() {
            format!("{prompt}\nУже нарисовано {count} страниц. В плане {total}. Это продолжение, не пересказ. Первая НОВАЯ страница — {}. Верни только новые события после последней страницы, action=extend. Не повторяй старые номера или прежний план. При обычном продолжении без числа добавь одну страницу. При перераскадровке следуй указанию о количестве оставшихся пунктов.", if replace{count+1}else{count.max(total)+1})
        } else {
            prompt
        };
        let (raw, _) = run(signal, prompt, refs.clone(), false, planning)?;
        let v: Value = serde_json::from_str(
            raw.trim()
                .trim_start_matches("\x60\x60\x60json")
                .trim_end_matches("\x60\x60\x60")
                .trim(),
        )
        .map_err(|_| "Ответ не соответствует формату. Повторите запрос.")?;
        if planning || matches!(v["action"].as_str(), Some("plan" | "extend")) {
            validate_plan(&v)?;
        }
        story::remember(&mut b.data, &v, text);
        if let Some(ix) = revise {
            signal.check()?;
            let line = story::revise(&mut b.data, ix, &v)?;
            b.message("ai", "Раскадровка", &line, json!([]));
            return b.commit();
        }
        if extension.is_some()
            || ((count > 0 || proposal) && matches!(v["action"].as_str(), Some("extend" | "plan")))
        {
            signal.check()?;
            let summary = story::propose(
                &mut b.data,
                &v,
                extension.unwrap_or(0),
                replace || (total > count && extension.is_none()),
            )?;
            b.message("ai", "Продолжение", &summary, json!([]));
            return b.commit();
        }
        if action == "edit" {
            task = v["action"].as_str().unwrap_or("chat").to_owned();
            ix = v["page"]
                .as_u64()
                .unwrap_or(ix as u64 + 1)
                .saturating_sub(1) as usize
        }
        if task == "rewrite" {
            if let Some(i) = explicit {
                ix = i
            }
            if ix >= count {
                return Err("Страница ещё не нарисована. Уточните номер для правки плана.".into());
            }
            if d["index"] != ix {
                let mut chosen = d.clone();
                chosen["index"] = json!(ix);
                (ctx, refs) = context(b, &chosen)?;
            }
        }
        if task == "page" && explicit.is_some_and(|i| i != count) {
            return Err(format!(
                "Следующая страница — {}. Для правки укажите «Исправь страницу …».",
                count + 1
            ));
        }
        if task == "page" && count > 0 && d["index"] != count - 1 {
            let mut last = d.clone();
            last["index"] = json!(count - 1);
            (ctx, refs) = context(b, &last)?;
        }
        if task == "page" && proposal {
            return Err("Сначала подтвердите или отклоните предложенный план.".into());
        }
        instruction = v["text"].as_str().ok_or("Пустой ответ")?.to_owned();
        response = Some(v);
    }
    if !approve && !text.is_empty() && d["saved"] != true {
        b.message("user", "", text, d["attachments"].clone())
    }
    if matches!(task.as_str(), "cover" | "page" | "rewrite") {
        let cover = task == "cover";
        if task == "page" {
            if total <= count {
                return Err(format!("Нет плана для страницы {}. Напишите «Продолжи историю», чтобы добавить продолжение.",count+1));
            }
            ix = count
        }
        if task == "rewrite" && ix >= count {
            return Err("Нет такой страницы".into());
        }
        let what = if patch.is_some() {
            format!(
                "Исправь только указанные участки страницы {}. Никаких номеров или меток.",
                ix + 1
            )
        } else if task == "rewrite" {
            format!("Редактируй готовую страницу {} по её исходному рисунку и текущему запросу. Сохрани остальные детали, не возвращай прежние версии из плана.",ix+1)
        } else if cover {
            format!(
                "Обложка. Название «{}» напиши точно. Один выразительный мотив.",
                b.data["title"].as_str().unwrap_or("")
            )
        } else {
            format!("Страница {}. {}. Нарисуй все кадры этой страницы в одном изображении по раскадровке, раздели их полями. Только заданные русские реплики в облачках с хвостиками к говорящим. Без заголовка, служебных пометок и подписей говорящих.",ix+1,continuation::page_text(ix+1,b.data["plan"][ix].as_str().unwrap_or("")).split_once('\n').unwrap().1)
        };
        let prompt=format!("{ctx}\nИспользуй только встроенную image_generation. Сгенерируй один вертикальный PNG 2:3. {what} {instruction}. Во всех кадрах одинаковый дизайн персонажей по эталону с учётом исправлений. Последние уточнения автора и актуальный лор важнее несовместимых с ними деталей плана и эталона. Верни только путь.");
        let name = format!("{}.png", uid());
        let bytes = if let Some((mut base, areas, geometry, marked)) = patch {
            let (interpretation, _) = run(signal, format!("{ctx}\nПроанализируй только текущую локальную правку. Сопоставь исходную страницу с пометками и текстом автора. Объясни для каждой области {coords_hint} цель, геометрию, изменения и элементы, которые необходимо сохранить. Если смысл существенно неоднозначен, верни только УТОЧНИ: и конкретный вопрос. Иначе верни краткие инструкции художнику. Не создавай изображение.", coords_hint=areas.iter().map(|r|format!("{},{},{},{}",r.0,r.1,r.2,r.3)).collect::<Vec<_>>().join("; ")), refs.clone(), false, false)?;
            if interpretation.trim().is_empty()
                || interpretation.trim_start().starts_with("УТОЧНИ:")
            {
                return Err(format!("Нужно уточнить пометки. {interpretation}"));
            }
            let sketch = if marked {
                Some(image::load_from_memory(&refs[1]).map_err(err)?.to_rgba8())
            } else {
                None
            };
            let original = base.clone();
            for area in areas {
                signal.check()?;
                let pages::Rect(x, y, w, h) = area;
                let mut region_refs = vec![pages::crop(&original, area)?];
                if let Some(sketch) = &sketch {
                    region_refs.push(pages::crop(sketch, area)?);
                }
                region_refs.extend(refs.iter().cloned());
                let (reply,img)=run(signal,format!("{ctx}\nИнтерпретация редактора: {interpretation}\nТекущий прямоугольник исходника x={x}, y={y}, ширина={w}, высота={h}. Первое вложение — точный исходный кадр; если есть пометки, второе — этот же кадр с красными направляющими. Остальные изображения только контекст. Используй image_generation, верни только изображение этого прямоугольника, без остальных кадров, рамок страницы и красных линий. Сохрани его пропорции {w}:{h}, исходную композицию, стиль, границы, фон, персонажей, текст и детали, не затронутые явным запросом. Измени только элементы, указанные автором. Направляющие задают геометрию и смысл исправления. Верни путь PNG."),region_refs,true,false)?;
                let rendered = img.ok_or_else(|| format!("Кадр не получен. {reply}"))?;
                pages::replace_region(&mut base, &rendered, area)?;
            }
            pages::remember_sections(&mut b.data, &name, &geometry);
            pages::encode(&base)?
        } else {
            let (_, img) = run(signal, prompt, refs, true, false)?;
            img.ok_or("Нет изображения")?
        };
        signal.check()?;
        if response.is_none() {
            story::remember(&mut b.data, &Value::Null, text);
        }
        if !cover && b.data["sectionGeometry"][&name].is_null() {
            if let Ok(img) = image::load_from_memory(&bytes) {
                pages::remember_sections(&mut b.data, &name, &pages::sections(&img.to_rgba8()));
            }
        }
        b.put(&name, &bytes)?;
        if cover {
            b.data["cover"] = json!(name);
            if stage == "plan" && approve {
                b.data["stage"] = json!("cover")
            }
            b.message("ai", "Обложка", "Обложка готова.", json!([]))
        } else {
            if ix == count {
                b.data["pages"].as_array_mut().unwrap().push(json!(name))
            } else {
                b.data["pages"][ix] = json!(name)
            }
            b.data["stage"] = json!("pages");
            b.data["focus"] = json!(ix);
            b.data["continuation"] = json!(false);
            b.message(
                "ai",
                "Страница",
                &format!("Страница {} готова.", ix + 1),
                json!([]),
            )
        }
    } else if let Some(v) = response {
        if task == "idea" || task == "rename" {
            if let Some(t) = v["title"].as_str().filter(|s| !s.trim().is_empty()) {
                b.data["title"] = json!(t.chars().take(90).collect::<String>())
            }
        }
        if task == "plan" {
            validate_plan(&v)?;
            b.data["plan"] = v["pages"].clone();
            instruction = v["pages"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, p)| continuation::page_text(i + 1, p.as_str().unwrap()))
                .collect::<Vec<_>>()
                .join("\n");
            b.data["bible"] = v["bible"].clone();
            b.data["stage"] = json!("plan");
        }
        b.message(
            "ai",
            match task.as_str() {
                "idea" => "Идея",
                "plan" => "Раскадровка",
                _ => "Редактор",
            },
            &instruction,
            json!([]),
        )
    }
    signal.check()?;
    b.commit()
}

#[test]
fn workflow_with_stub_artist() {
    init().unwrap();
    let mut b = Book::create(true).unwrap();
    let name = format!("{}.png", uid());
    b.put(&name, b"previous").unwrap();
    b.data["pages"] = json!(vec![&name; 18]);
    b.data["stage"] = json!("pages");
    b.data["plan"] = json!(vec!["old"; 21]);
    let signal = jobs::Signal::default();
    let send = |text: &str| json!({"op":"send","index":1,"text":text,"saved":true});
    execute(
        &mut b,
        &send("На 20-м слайде измени погоду"),
        &signal,
        |_, prompt, _, image, planning| {
            assert!(!image && planning && prompt.contains("только пункт раскадровки страницы 20"));
            Ok((
                json!({"action":"plan","pages":["снег"],"lore":"На Марсе зима"}).to_string(),
                None,
            ))
        },
    )
    .unwrap();
    assert_eq!(b.data["plan"][19], "снег");
    assert_eq!(b.data["plan"][20], "old");
    execute(
        &mut b,
        &send("Новая идея для продолжения, составь новый план"),
        &signal,
        |_, prompt, _, image, planning| {
            assert!(!image && planning && prompt.contains("Первая НОВАЯ страница — 19"));
            Ok((
                json!({"action":"extend","pages":["прогулка","закат"]}).to_string(),
                None,
            ))
        },
    )
    .unwrap();
    let mut b = Book::open(b.data["id"].as_str().unwrap()).unwrap();
    assert_eq!(b.data["plan"][19], "снег");
    assert_eq!(b.data["proposal"][19], "закат");
    assert!(execute(
        &mut b,
        &send("Нарисуй следующую страницу"),
        &signal,
        |_, _, _, _, _| panic!()
    )
    .is_err());
    let confirm = json!({"op":"accept_plan","updated":b.data["updated"]});
    story::decide(&mut b, &confirm).unwrap();
    execute(
        &mut b,
        &send("Сгенерируй следующую страницу"),
        &signal,
        |_, prompt, refs, image, _| {
            assert!(
                image
                    && prompt.contains("Страница 19. прогулка")
                    && prompt.contains("На Марсе зима")
            );
            assert_eq!(refs[0], b"previous");
            Ok((String::new(), Some(b"next".to_vec())))
        },
    )
    .unwrap();
    assert_eq!(story::len(&b.data["pages"]), 19);
    let delete = json!({"op":"remove_page","confirmed":true,"updated":b.data["updated"],"index":18,"name":b.data["pages"][18]});
    pages::change(&mut b, &delete).unwrap();
    assert_eq!(b.data["plan"][18], "закат");
    execute(
        &mut b,
        &send("Сгенерируй следующую страницу"),
        &signal,
        |_, prompt, _, image, _| {
            assert!(image && prompt.contains("Страница 19. закат") && !prompt.contains("прогулка"));
            Ok((String::new(), Some(b"new".to_vec())))
        },
    )
    .unwrap();
    fs::remove_dir_all(root()).unwrap();
}
#[test]
#[ignore]
fn live_idea() {
    let mut b = Book {
        dir: std::env::temp_dir(),
        private: false,
        data: json!({"stage":"idea","pages":[],"assets":[],"messages":[],"id":uid()}),
    };
    b.dir = b.dir.join(uid());
    fs::create_dir(&b.dir).unwrap();
    let result = handle(
        &mut b,
        &json!({"op":"send","text":"Смотритель маяка на Луне находит письмо из будущего."}),
        &jobs::Signal::default(),
    );
    let _ = fs::remove_dir_all(&b.dir);
    assert!(result.unwrap()["messages"][1]["label"] == "Идея")
}

#[test]
#[ignore]
fn live_story() {
    let dir = env!("CARGO_MANIFEST_DIR");
    let dir = PathBuf::from(dir)
        .parent()
        .unwrap()
        .join("work")
        .join("demobook");
    fs::create_dir_all(&dir).unwrap();
    let mut b = Book {
        dir,
        private: false,
        data: json!({"stage":"idea","title":"Маяк на орбите","generateCover":true,"assets":[],"messages":[{"role":"user","text":"Комикс на одну страницу. Смотритель маяка на луне получает письмо из будущего."},{"role":"ai","label":"Идея","text":"Маяк на орбите. Смотритель узнаёт свой почерк."}],"pages":[],"cover":"","id":uid()}),
    };
    handle(&mut b, &json!({"op":"approve"}), &jobs::Signal::default()).unwrap();
    assert_eq!(b.data["stage"], "plan");
    println!("plan ok");
    handle(&mut b, &json!({"op":"approve"}), &jobs::Signal::default()).unwrap();
    assert_eq!(b.data["stage"], "cover");
    println!("cover ok");
    handle(&mut b, &json!({"op":"approve"}), &jobs::Signal::default()).unwrap();
    assert_eq!(b.data["pages"].as_array().unwrap().len(), 1);
    println!("page ok");
}

#[test]
#[ignore]
fn live_one_lighthouse() {
    let scratch = Scratch(std::env::temp_dir().join(format!("studio-check-{}", uid())));
    fs::create_dir(&scratch.0).unwrap();
    let mut b = Book {
        dir: scratch.0.clone(),
        private: false,
        data: json!({"stage":"idea","title":"Маяк","generateCover":false,"id":uid(),"cover":"","assets":[],"pages":[],"messages":[{"role":"user","text":"Одна страница, два кадра. Взрослый смотритель маяка в синей куртке повернул ручку прожектора. Сначала крупно кисть у ручки, локоть ниже рамки. Потом общий план, в котором видна та же рука с согнутым локтем. Без текста."},{"role":"ai","label":"Идея","text":"Маяк. Рука смотрителя на ручке прожектора, затем камера отдаляется и виден весь фонарь."}]}),
    };
    let signal = jobs::Signal::default();
    handle(&mut b, &json!({"op":"approve"}), &signal).unwrap();
    assert_eq!(b.data["plan"].as_array().unwrap().len(), 1);
    eprintln!("Synthetic plan accepted");
    let payload = json!({"op":"approve","expectedPages":0,"updated":b.data["updated"],"index":0});
    handle(&mut b, &payload, &signal).unwrap();
    let bytes = b.read(b.data["pages"][0].as_str().unwrap()).unwrap();
    let img = image::load_from_memory(&bytes).unwrap();
    eprintln!("Validated {}x{}", img.width(), img.height());
    assert!(img.height() > img.width());
}

#[test]
fn plans_and_messages() {
    assert!(validate_plan(&json!({"pages":["one","two"]})).is_ok());
    assert!(
        validate_plan(&json!({"pages":[],"action":"clarify","text":"Какой сезон?"}))
            .unwrap_err()
            .contains("сезон")
    );
    assert!(validate_plan(&json!({"pages":["  "]})).is_err());
    assert!(validate_plan(&json!({"pages":vec!["x";21]}))
        .unwrap_err()
        .contains("21"));
    assert!(diagnosis("rate_limit_exceeded", true).contains("лимит"));
    assert!(diagnosis("safety", false).contains("правилам"));
    assert!(diagnosis("Не удалось выполнить тест", false).contains("выполнить тест"));
}
#[test]
fn scoped_render_and_missing_file() {
    let root = Scratch(std::env::temp_dir().join(uid()));
    let folder = root.0.join(uid());
    fs::create_dir_all(&folder).unwrap();
    let other = root.0.join("other.png");
    fs::write(&other, include_bytes!("../../src/logo.png")).unwrap();
    assert!(read_render(&folder).unwrap().is_none());
    let file = folder.join("render.JPEG");
    image::load_from_memory(include_bytes!("../../src/logo.png"))
        .unwrap()
        .to_rgb8()
        .save(&file)
        .unwrap();
    assert!(read_render(&folder)
        .unwrap()
        .unwrap()
        .starts_with(b"\x89PNG"));
    assert!(other.exists());
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("bad.png"), b"invalid").unwrap();
    assert!(read_render(&folder).is_err());
}

#[test]
fn original_context_includes_all_pages_and_recent_messages() {
    let b = Book {
        dir: std::env::temp_dir(),
        private: false,
        data: json!({"assets":[],"pages":[],"plan":["page-start","page-middle","page-end"],"messages":[{"role":"ai","label":"Раскадровка","text":"old-storyboard"}]}),
    };
    let (ctx, refs) = context(&b, &json!({"op":"approve"})).unwrap();
    assert!(refs.is_empty());
    assert!(!ctx.contains("old-storyboard"));
    for part in [
        "page-start",
        "page-middle",
        "page-end",
        "Первое сообщение — только обобщённая идея",
        "Переход между страницами",
    ] {
        assert!(ctx.contains(part));
    }
}

#[test]
fn marker_runs_analysis_and_individual_crop() {
    init().unwrap();
    let mut b = Book::create(true).unwrap();
    let original = image::RgbaImage::from_fn(120, 160, |x, y| {
        if (58..62).contains(&x) || (78..82).contains(&y) {
            image::Rgba([255; 4])
        } else {
            image::Rgba([90, 100, 110, 255])
        }
    });
    let name = format!("{}.png", uid());
    b.put(&name, &pages::encode(&original).unwrap()).unwrap();
    b.data["pages"] = json!([name]);
    b.data["plan"] = json!(["test"]);
    b.data["stage"] = json!("pages");
    let mut calls = 0;
    let d = json!({"op":"rewrite","index":0,"name":name,"text":"Увеличь мяч до окружности","strokes":[[[0.6,0.2],[0.8,0.3]]]});
    execute(
        &mut b,
        &d,
        &jobs::Signal::default(),
        |_, prompt, refs, draw, _| {
            calls += 1;
            if calls == 1 {
                assert!(!draw && prompt.contains("Проанализируй"));
                assert_ne!(refs[0], refs[1]);
                Ok(("Увеличить мяч по направляющей".into(), None))
            } else {
                assert!(draw && prompt.contains("Увеличить мяч по направляющей"));
                let crop = image::load_from_memory(&refs[0]).unwrap().to_rgba8();
                assert_eq!(crop.dimensions(), (58, 78));
                Ok((
                    String::new(),
                    Some(
                        pages::encode(&image::RgbaImage::from_pixel(
                            58,
                            78,
                            image::Rgba([1, 2, 3, 255]),
                        ))
                        .unwrap(),
                    ),
                ))
            }
        },
    )
    .unwrap();
    assert_eq!(calls, 2);
    let new = b.data["pages"][0].as_str().unwrap();
    let edited = image::load_from_memory(&b.read(new).unwrap())
        .unwrap()
        .to_rgba8();
    for (x, y, p) in original.enumerate_pixels() {
        assert_eq!(p != edited.get_pixel(x, y), x >= 62 && y < 78);
    }
    assert_eq!(
        pages::stored_sections(&b.data, new, &edited),
        pages::sections(&original)
    );
    fs::remove_dir_all(root()).unwrap();
}
