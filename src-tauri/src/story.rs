use super::*;
use regex::Regex;

pub fn len(v: &Value) -> usize {
    v.as_array().map_or(0, Vec::len)
}
pub fn page(text: &str) -> R<Option<usize>> {
    let t = text.to_lowercase().replace('ё', "е");
    let re=Regex::new(r"\b(?:страница|страницы|странице|страницу|страницей|слайд[аеу]?|лист[аеу]?|стр\.?)\s*№?\s*(\d+)|\b(\d+)(?:-?(?:й|я|ю|ую|ой|ом|го|ый|м))?\s+(?:странице|страницу|страница|слайд[еу]?|лист[еу]?|стр\.)\b").unwrap();
    let mut found = None;
    let ordinal=Regex::new(r"\b(перв|втор|трет|четверт|пят|шест|седьм|восьм|девят|десят)(?:ой|ей|ом|ем|ьем|ю|ую|юю|ый|ий|ая|ья|ого|его|ьей)\s+(?:страниц\w*|слайд\w*|лист\w*)\b").unwrap();
    for cap in ordinal.captures_iter(&t) {
        let i = [
            "перв",
            "втор",
            "трет",
            "четверт",
            "пят",
            "шест",
            "седьм",
            "восьм",
            "девят",
            "десят",
        ]
        .iter()
        .position(|v| *v == &cap[1])
        .unwrap();
        if found.is_some_and(|p| p != i) {
            return Err("Уточните один номер страницы.".into());
        }
        found = Some(i);
    }
    for c in re.captures_iter(&t) {
        let n = c
            .get(1)
            .or(c.get(2))
            .unwrap()
            .as_str()
            .parse::<usize>()
            .map_err(err)?;
        if n == 0 || found.is_some_and(|p| p != n - 1) {
            return Err("Уточните один номер страницы, начиная с 1.".into());
        }
        found = Some(n - 1);
    }
    Ok(found)
}
pub fn slide_note(t: &str) -> bool {
    Regex::new(r"(?i)(?:слайд\w*|страниц\w*)\s*№?\s*\d+\s*[:—-]|(?:на|в)\s+(?:\d+(?:-?\w+)?\s+)?(?:слайде|странице)").unwrap().is_match(t) && !discussion(t)
}
pub fn discussion(t: &str) -> bool {
    Regex::new(r"(?i)\?|не\s+(?:рисуй|меняй|исправляй|генерируй)|обсуди|объясни|расскажи|почему|можно ли|как лучше").unwrap().is_match(t)
}
pub fn new_story(t: &str) -> bool {
    Regex::new(r"(?i)нов\w*\s+(?:иде[яюи]|страниц\w*)\s+(?:для|вместо|взамен|в замен)|(?:сделай|составь|покажи|напиши|подготовь)\s+(?:новую\s+)?раскадровку").unwrap().is_match(t)
}
pub fn editing(t: &str) -> bool {
    Regex::new(r"(?i)исправ|поправ|замен|вместо|измен|помен|передел|перерис|переген|убери|убрать|добавь|скоррект|перепиш|уточни|должн|пусть|сделай|правк").unwrap().is_match(t)
}
pub fn next(t: &str) -> bool {
    Regex::new(r"(?i)^\s*(?:(?:пожалуйста|давай)[ ,]+)?(?:сгенерир\w*|нарис\w*|дорис\w*|сдела\w*|рисуй|генерируй|созда\w*)\s+(?:следующ\w*|очередн\w*|дальше)(?:\s+(?:страниц\w*|слайд\w*|лист\w*))?[.! ]*$").unwrap().is_match(t)
}
pub fn replan(t: &str) -> bool {
    Regex::new(r"(?i)(?:заново|зано?го|нов\w*|замен\w*|взамен|в замен|вместо|передел\w*|перепиш\w*).{0,55}(?:раскадров|план|иде[яюи]|удален|продолж|новые страниц)|(?:раскадров|план|продолж).{0,35}(?:заново|вместо|взамен|замен|по нов)").unwrap().is_match(t)
}
pub fn history(data: &Value) -> Value {
    let ms = data["messages"].as_array().unwrap();
    let mut history = Vec::new();
    for (i, m) in ms.iter().enumerate() {
        if m["role"] == "user" {
            // Only completed turns can supply background. An abandoned request stays in the UI.
            let Some(reply) = ms.get(i + 1).filter(|v| v["role"] == "ai") else {
                continue;
            };
            if matches!(
                reply["label"].as_str(),
                Some("Страница" | "Раскадровка" | "Продолжение" | "Обложка")
            ) {
                continue;
            }
        }
        if matches!(
            m["label"].as_str(),
            Some("Страница" | "Раскадровка" | "Продолжение" | "Обложка")
        ) {
            continue;
        }
        history.push(json!([m["role"], m["label"], m["text"]]));
    }
    json!(&history[history.len().saturating_sub(36)..])
}
pub fn lore_change(text: &str) -> bool {
    let explicit=Regex::new(r"(?i)(?:новый лор|измени лор|по лору|теперь по лору|отныне|объяснение вместо|запомни|новое объяснение|измени канон)").unwrap().is_match(text);
    explicit
}
pub fn remember(data: &mut Value, v: &Value, text: &str) {
    let explicit = lore_change(text);
    let update = v["lore"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| explicit.then_some(text.trim()));
    if let Some(value) = update {
        if !data["lore"].is_array() {
            data["lore"] = json!([])
        }
        let log = data["lore"].as_array_mut().unwrap();
        if log.last() != Some(&json!(value)) {
            log.push(json!(value))
        }
    }
}
pub fn describe(data: &Value) -> String {
    let done = len(&data["pages"]);
    let mut plan = data["plan"].as_array().cloned().unwrap_or_default();
    if let Some(p) = data["proposal"].as_array() {
        plan = p.clone()
    }
    let numbered = plan
        .iter()
        .enumerate()
        .map(|(i, p)| continuation::page_text(i + 1, p.as_str().unwrap_or("")))
        .collect::<Vec<_>>();
    format!("Готовых рисунков {done}. Следующая страница {}. План содержит {} пунктов. Обложка отдельно. Удалённые листы исключены, используй только текущие номера. План для работы: {}. Обновления лора от старых к новым: {}.",done+1,numbered.len(),json!(numbered),data["lore"])
}
pub fn propose(data: &mut Value, v: &Value, exact: usize, replace: bool) -> R<String> {
    let done = len(&data["pages"]);
    if !replace || len(&data["plan"]) <= done {
        let msg = continuation::append(data, v, exact)?;
        data["proposal"] = Value::Null;
        return Ok(msg);
    }
    let mut tmp = json!({"pages":data["pages"],"plan":data["plan"]});
    tmp["plan"].as_array_mut().unwrap().truncate(done);
    let msg = continuation::append(&mut tmp, v, exact)?;
    data["proposal"] = tmp["plan"].take();
    Ok(format!(
        "Замена с {}-й страницы. До подтверждения действует прежний план.\n{msg}",
        done + 1
    ))
}
pub fn decide(b: &mut Book, d: &Value) -> R<Value> {
    if d["updated"] != b.data["updated"] || !b.data["proposal"].is_array() {
        return Err("Предложение изменилось. Откройте комикс заново.".into());
    }
    let accept = d["op"] == "accept_plan";
    if accept {
        b.data["plan"] = b.data["proposal"].clone();
        b.data["stage"] = json!(if len(&b.data["pages"]) == 0 {
            "plan"
        } else {
            "pages"
        });
        b.data["continuation"] = json!(len(&b.data["pages"]) > 0);
    }
    b.data["proposal"] = Value::Null;
    b.message(
        "ai",
        "Редактор",
        if accept {
            "Новый план принят."
        } else {
            "Оставлен прежний план."
        },
        json!([]),
    );
    let result = b.commit()?;
    activity::complete(b, &result["pages"])?;
    Ok(result)
}
#[test]
fn routes_and_history() {
    assert_eq!(page("На 3-м слайде измени цвет").unwrap(), Some(2));
    assert_eq!(page("На втором слайде измени цвет").unwrap(), Some(1));
    assert_eq!(page("Исправь страницу 12").unwrap(), Some(11));
    assert!(next("Сгенерируй следующую страницу"));
    assert!(slide_note("Слайд 3: солнце"));
    assert!(new_story("Составь раскадровку"));
    assert!(discussion("Как лучше изменить страницу 4?"));
    assert!(replan("составь заново раскадровку"));
    let mut data = json!({"messages":[{"role":"user","text":"old-failed"},{"role":"user","text":"new-request"},{"role":"ai","label":"Редактор","text":"ok"}]});
    assert!(!history(&data).to_string().contains("old-failed"));
    assert!(history(&data).to_string().contains("new-request"));
    remember(&mut data, &json!({}), "Новый лор: лето");
    remember(&mut data, &json!({"lore":"зима"}), "");
    assert_eq!(data["lore"][1], "зима");
}
#[test]
fn eighteen_ready() {
    let mut data = json!({"pages":vec!["p";18],"plan":vec!["old";21]});
    assert!(describe(&data).contains("Следующая страница 19"));
    let v = json!({"pages":["Страница 19. Новая"]});
    propose(&mut data, &v, 1, true).unwrap();
    assert_eq!(len(&data["plan"]), 21);
    assert_eq!(len(&data["proposal"]), 19);
    assert!(
        propose(&mut data, &json!({"pages":["Страница 1. Повтор"]}), 0, true)
            .unwrap_err()
            .contains("19")
    );
}
pub fn revise(data: &mut Value, ix: usize, v: &Value) -> R<String> {
    if len(&v["pages"]) != 1 || ix < len(&data["pages"]) {
        return Err("Нужен один исправленный пункт плана.".into());
    }
    let key = if data["proposal"].is_array() {
        "proposal"
    } else {
        "plan"
    };
    if ix >= len(&data[key]) {
        return Err("Нет такой страницы в плане.".into());
    }
    let raw = v["pages"][0].as_str().ok_or("Нет описания страницы")?;
    if let Some(head) = Regex::new(r"(?i)^\s*[*# ]*страница\s*№?\s*(\d+)")
        .unwrap()
        .captures(raw)
    {
        if head[1].parse::<usize>().ok() != Some(ix + 1) {
            return Err(format!(
                "Ответ для другой страницы. План сохранён, повторите правку страницы {}.",
                ix + 1
            ));
        }
    }
    let line = continuation::page_text(ix + 1, raw);
    if line.split_once('\n').unwrap().1.trim().is_empty() {
        return Err("Не получено описание страницы".into());
    }
    data[key][ix] = json!(line.split_once('\n').unwrap().1);
    Ok(line)
}
#[test]
fn one_slide() {
    let mut data = json!({"pages":["one"],"plan":["a","b","c"]});
    revise(&mut data, 1, &json!({"pages":["Страница 2. B"]})).unwrap();
    assert_eq!(data["plan"], json!(["a", "B", "c"]));
    assert!(revise(&mut data, 1, &json!({"pages":["Страница 3. C"]})).is_err());
    assert!(revise(&mut data, 0, &json!({"pages":["wrong"]})).is_err());
}
