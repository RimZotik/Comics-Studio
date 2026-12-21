use super::*;

// A request for scenes can span fewer sheets. Only explicit page counts are exact.
pub fn request(text: &str) -> Option<usize> {
    let lower = text.to_lowercase().replace('ё', "е");
    let words = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    let has = |prefix: &str| words.iter().any(|w| w.starts_with(prefix));
    if has("облож")
        || has("перерис")
        || has("исправ")
        || lower.contains("не рисуй")
        || lower.contains("не генерируй")
    {
        return None;
    }
    let extend = has("продолж") || has("дорис") || has("добав") || has("допол") || has("дальше");
    let draw = has("нарис") || has("сгенер") || has("сдела") || has("созда") || has("рисуй");
    let ordinal =
        regex::Regex::new(r"(?:с|после|начиная с)\s+\d+(?:-?[а-я]+)?\s+стр|стр\w*\s*№?\s*\d+")
            .unwrap()
            .is_match(&lower);
    let mut count = 0;
    let mut unit = false;
    for (i, w) in words.iter().enumerate() {
        if w.starts_with("страниц")
            || *w == "стр"
            || matches!(
                *w,
                "сцена" | "сцены" | "сцену" | "сцен" | "сценки" | "сценок" | "сценку"
            )
            || w.starts_with("кадр")
        {
            unit = true;
            if w.starts_with("стр") {
                count = words[..i]
                    .iter()
                    .rev()
                    .take(2)
                    .find_map(|x| match *x {
                        "одну" | "одна" => Some(1),
                        "две" => Some(2),
                        "три" => Some(3),
                        "четыре" => Some(4),
                        "пять" => Some(5),
                        "шесть" => Some(6),
                        "семь" => Some(7),
                        "восемь" => Some(8),
                        "девять" => Some(9),
                        "десять" => Some(10),
                        _ => x.parse::<usize>().ok(),
                    })
                    .unwrap_or(0);
            }
        }
    }
    if has("обсуд") || has("предлож") || words.contains(&"идею") || has("можно") && !unit
    {
        return None;
    }
    if ordinal && !has("еще") {
        count = 0;
    }
    (extend && (unit || has("продолж") || has("дальше") || has("дорис"))
        || draw && unit && (has("еще") || has("новы") || has("дополнитель") || count > 1))
        .then_some(count)
}

pub fn next_page(text: &str, done: usize) -> bool {
    let t = text.trim().to_lowercase();
    let pattern = regex::Regex::new(r"^(?:продолж\w*|дорисуй|нарисуй|сгенерируй|сделай|рисуй)\s+(?:с\s+)?(?:стр(?:аниц\w*)?\.?\s*№?\s*(\d+)|(\d+)(?:-?[а-я]{1,3})?\s+стр(?:аниц\w*)?)[.! ]*$").unwrap();
    pattern
        .captures(&t)
        .and_then(|c| c.get(1).or(c.get(2))?.as_str().parse::<usize>().ok())
        == Some(done + 1)
}

pub fn page_text(n: usize, page: &str) -> String {
    let clean = page.trim().trim_start_matches(['#', '*', ' ']);
    let lower = clean.to_lowercase();
    let mut body = page.trim();
    if lower.starts_with("страница ") || lower.starts_with("страница №") {
        let rest = clean["страница".len()..].trim_start_matches([' ', '№']);
        let tail = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        if rest.len() != tail.len() {
            body = tail.trim_start_matches([' ', '.', ':', '—', '-', '*', '\n']);
        }
    }
    format!("Страница {n}\n{body}")
}

pub fn append(data: &mut Value, v: &Value, exact: usize) -> R<String> {
    let extra = v["pages"]
        .as_array()
        .filter(|a| {
            !a.is_empty()
                && a.len() <= 20
                && a.iter()
                    .all(|p| p.as_str().is_some_and(|s| !s.trim().is_empty()))
        })
        .ok_or("Не получился план продолжения. Уточните запрос или повторите.")?;
    let original = data["plan"].as_array().cloned().unwrap_or_default();
    let done = data["pages"].as_array().unwrap().len();
    let start = done.max(original.len());
    let prefix =
        regex::Regex::new(r"(?i)^\s*(?:\*\*)?(?:страница\s*№?\s*(\d+)|(\d+)[.)]\s)").unwrap();
    let mut skip = 0;
    for (i, p) in extra.iter().enumerate() {
        let text = p.as_str().unwrap().trim();
        if let Some(cap) = prefix.captures(text) {
            let num = cap
                .get(1)
                .or(cap.get(2))
                .unwrap()
                .as_str()
                .parse::<usize>()
                .unwrap_or_default();
            if num <= start && i == skip {
                skip += 1;
                continue;
            }
            if num != start + 1 + i - skip {
                return Err(format!(
                    "Нарушена нумерация. Ожидается страница {}. План сохранён.",
                    start + 1 + i - skip
                ));
            }
        }
        if i == skip
            && original
                .iter()
                .any(|old| old.as_str().is_some_and(|s| s.trim() == text))
        {
            skip += 1;
        }
    }
    let extra = &extra[skip..];
    if extra.is_empty() {
        return Err(format!(
            "Агент повторил план. Готово страниц: {done}. Следующая для рисунка — {}. План сохранён.",
            done + 1
        ));
    }
    if exact > 0 && extra.len() != exact {
        return Err(format!(
            "Вместо {exact} страниц получено {}. План не изменён. Повторите запрос.",
            extra.len()
        ));
    }
    if !data["plan"].is_array() {
        data["plan"] = json!([]);
    }
    let plan = data["plan"].as_array_mut().unwrap();
    while plan.len() < done {
        plan.push(json!("Готовая страница"));
    }
    let first = plan.len() + 1;
    let lines = extra
        .iter()
        .enumerate()
        .map(|(i, p)| page_text(first + i, p.as_str().unwrap()))
        .collect::<Vec<_>>()
        .join("\n");
    plan.extend_from_slice(extra);
    let remaining = plan.len() - done;
    data["stage"] = json!("pages");
    data["continuation"] = json!(true);
    Ok(format!("План продолжения\n{lines}\n\nК отрисовке по порядку с учётом прежнего плана — {remaining}."))
}

#[test]
fn detects_requests_and_extends_without_overwriting() {
    assert_eq!(request("Сгенерируй ещё шесть сцен"), Some(0));
    assert_eq!(request("Дорисуй 4 новые страницы"), Some(4));
    assert_eq!(request("Добавь ещё три страницы"), Some(3));
    assert_eq!(request("Исправь страницу 3"), None);
    let mut data = json!({"pages":["one"],"plan":["a","b"],"bible":"same"});
    let v = json!({"pages":["c","d"]});
    assert!(append(&mut data, &v, 3).is_err());
    assert_eq!(data["plan"], json!(["a", "b"]));
    assert!(append(&mut data, &v, 2).unwrap().contains("Страница 3\nc"));
    assert_eq!(data["plan"], json!(["a", "b", "c", "d"]));
    assert_eq!(data["bible"], "same");
}

#[test]
fn page_has_one_heading() {
    assert_eq!(
        page_text(14, "**Страница 14**. Кадр 1"),
        "Страница 14\nКадр 1"
    );
    assert_eq!(page_text(3, "• Туман"), "Страница 3\n• Туман");
}

#[test]
fn after_eleven() {
    assert!(next_page("Продолжи с 12-й страницы", 11));
    assert!(next_page("Нарисуй страницу 12", 11));
    assert!(next_page("Нарисуй 12-ю страницу", 11));
    assert!(!next_page("Измени страницу 12", 11));
    assert_eq!(request("продолжи с 12-й страницы"), Some(0));
    let mut book = json!({"pages":vec!["p";11],"plan":vec!["old";6]});
    let v = json!({"pages":["Страница 1. Снова","Страница 2. Снова"]});
    assert!(append(&mut book, &v, 0).is_err());
    let v = json!({"pages":["Страница 12. Новая","Страница 13. Финал"]});
    assert!(append(&mut book, &v, 2).unwrap().contains("Страница 12"));
    assert_eq!(book["plan"].as_array().unwrap().len(), 13);
    assert_eq!(book["pages"].as_array().unwrap().len(), 11);
}
