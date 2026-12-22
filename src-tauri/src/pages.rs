use super::*;
use image::{imageops, RgbaImage};
use regex::Regex;

pub fn change(b: &mut Book, d: &Value) -> R<Value> {
    if d["confirmed"] != true || d["updated"] != b.data["updated"] {
        return Err("Страница изменилась. Подтвердите заново.".into());
    }
    let data = &mut b.data;
    let count = data["pages"].as_array().unwrap().len();
    if !data["plan"].is_array() {
        data["plan"] = json!([]);
    }
    while data["plan"].as_array().unwrap().len() < count {
        data["plan"]
            .as_array_mut()
            .unwrap()
            .push(json!("Готовая страница"));
    }
    if !data["removed"].is_array() {
        data["removed"] = json!([]);
    }
    let (index, verb) = if d["op"] == "remove_page" {
        let i = d["index"].as_u64().ok_or("Нет страницы")? as usize;
        if i >= count || d["name"] != data["pages"][i] {
            return Err("Выбрана другая страница".into());
        }
        let image = data["pages"].as_array_mut().unwrap().remove(i);
        let plan = data["plan"].as_array_mut().unwrap().remove(i);
        data["removed"]
            .as_array_mut()
            .unwrap()
            .push(json!({"index":i,"image":image,"plan":plan}));
        (i, "удалена")
    } else {
        let last = data["removed"]
            .as_array_mut()
            .unwrap()
            .pop()
            .ok_or("Нет удалённых страниц")?;
        let i = last["index"].as_u64().ok_or("Неверный номер")? as usize;
        if i > count {
            return Err("Невозможно восстановить страницу".into());
        }
        data["pages"]
            .as_array_mut()
            .unwrap()
            .insert(i, last["image"].clone());
        data["plan"]
            .as_array_mut()
            .unwrap()
            .insert(i, last["plan"].clone());
        (i, "восстановлена")
    };
    data["proposal"] = Value::Null;
    data["continuation"] = json!(false);
    let n = data["pages"].as_array().unwrap().len();
    data["focus"] = json!(index.min(n.saturating_sub(1)));
    data["stage"] = json!(if data["plan"].as_array().unwrap().is_empty() {
        "idea"
    } else {
        "pages"
    });
    b.message(
        "ai",
        "Страница",
        &format!("Страница {} {verb}.", index + 1),
        json!([]),
    );
    let result = b.commit()?;
    activity::complete(b, &result["pages"])?;
    Ok(result)
}

fn number(s: &str) -> Option<usize> {
    match s {
        w if w.starts_with("перв") => Some(1),
        w if w.starts_with("втор") => Some(2),
        w if w.starts_with("трет") => Some(3),
        w if w.starts_with("четверт") => Some(4),
        w if w.starts_with("пят") => Some(5),
        w if w.starts_with("шест") => Some(6),
        _ => s.split(['-', 'й', 'я', 'ю']).next()?.parse().ok(),
    }
}
pub fn target(text: &str, selected: usize) -> R<Option<(usize, Vec<usize>)>> {
    let t = text.to_lowercase().replace('ё', "е");
    let page=Regex::new(r"(?x)\b(?:страниц\w*|стр)\.?\s*№?\s*(\d+)|\b(\d+|перв\w*|втор\w*|трет\w*|четверт\w*|пят\w*|шест\w*)(?:-?[а-я]{1,3})?\s+(?:страниц\w*|стр)\b").unwrap();
    let unit = Regex::new(r"\b(?:секци\w*|кадр(?:а|е|ы|ах|ов|у)?|панел\w*|фрагмент\w*)\b").unwrap();
    let Some(m) = unit.find(&t) else {
        return Ok(None);
    };
    let verb=Regex::new(r"измен|помен|поправ|исправ|переген|передел|перерис|замен|убер|добав|нарис|сдела|обнов|подправ|скоррект").unwrap();
    if !verb.is_match(&t) && !t.contains("секци") {
        return Ok(None);
    }
    let nums = Regex::new(
        r"\d+(?:-?[йяюе])?|перв[а-я]*|втор[а-я]*|трет[а-я]*|четверт[а-я]*|пят[а-я]*|шест[а-я]*",
    )
    .unwrap();
    let mut pages = page
        .captures_iter(&t)
        .filter_map(|c| number(c.get(1).or(c.get(2))?.as_str()));
    let ix = match pages.next() {
        Some(n) => n.checked_sub(1).ok_or("Нумерация с 1")?,
        None => selected,
    };
    if pages.any(|p| p != ix + 1) {
        return Err("Выберите секции одной страницы за раз".into());
    }
    let cleaned = page.replace_all(&t, " ");
    let mut ids = Vec::new();
    for u in unit.find_iter(&cleaned) {
        let after = cleaned[u.end()..].trim_start_matches([' ', '№', ':']);
        let before = cleaned[..u.start()].trim_end();
        let mut part = String::new();
        if nums.find(after).is_some_and(|v| v.start() == 0) {
            part = after
                .chars()
                .take_while(|c| c.is_ascii_digit() || " №,и-йяюе–".contains(*c))
                .collect();
            if part.is_empty() {
                part = after.split_whitespace().next().unwrap_or("").into();
            }
        } else if nums
            .find_iter(before)
            .last()
            .is_some_and(|v| v.end() == before.len())
        {
            part = before
                .split_whitespace()
                .rev()
                .take_while(|w| *w == "и" || nums.is_match(w))
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join(" ");
        }
        let mut end = 0;
        for v in nums.find_iter(&part) {
            if let Some(n) = number(v.as_str()) {
                if !(1..=64).contains(&n) {
                    return Err("Проверьте номера секций".into());
                }
                if matches!(part[end..v.start()].trim(), "-" | "–") {
                    if let Some(&start) = ids.last() {
                        ids.extend(start..=n);
                    }
                }
                ids.push(n);
                end = v.end();
            }
        }
    }
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        if t.contains("секци") || (m.as_str().starts_with("кадр") && t.contains("перерис"))
        {
            return Err("Укажите номера секций или отметьте нужные места маркером.".into());
        }
        return Ok(None);
    }
    Ok(Some((ix, ids)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect(pub u32, pub u32, pub u32, pub u32);
fn divide(img: &RgbaImage, r: Rect, depth: usize, out: &mut Vec<Rect>) {
    let Rect(x, y, w, h) = r;
    if depth < 8 {
        for horizontal in [true, false] {
            let (len, span) = if horizontal { (h, w) } else { (w, h) };
            let min = (len / 10).max(12);
            let mut start = None;
            for k in 0..len {
                let mut white = 0;
                let mut black = 0;
                for j in 0..span {
                    let p = if horizontal {
                        img.get_pixel(x + j, y + k)
                    } else {
                        img.get_pixel(x + k, y + j)
                    };
                    if p[3] < 12 || p.0[..3].iter().all(|&v| v >= 242) {
                        white += 1
                    }
                    if p.0[..3].iter().all(|&v| v <= 12) {
                        black += 1
                    }
                }
                if white * 100 >= span * 98 || black * 100 >= span * 98 {
                    start.get_or_insert(k);
                } else if let Some(a) = start.take() {
                    if a >= min && k + min <= len && k - a >= 2 {
                        let (first, second) = if horizontal {
                            (Rect(x, y, w, a), Rect(x, y + k, w, h - k))
                        } else {
                            (Rect(x, y, a, h), Rect(x + k, y, w - k, h))
                        };
                        divide(img, first, depth + 1, out);
                        divide(img, second, depth + 1, out);
                        return;
                    }
                }
            }
        }
    }
    out.push(r)
}
pub fn sections(img: &RgbaImage) -> Vec<Rect> {
    let mut v = vec![];
    divide(img, Rect(0, 0, img.width(), img.height()), 0, &mut v);
    v.sort_by_key(|r| (r.1, r.0));
    v
}
pub fn merge(mut base: RgbaImage, render: &[u8], areas: &[Rect]) -> R<Vec<u8>> {
    let next = image::load_from_memory(render).map_err(err)?.to_rgba8();
    let next = imageops::resize(
        &next,
        base.width(),
        base.height(),
        imageops::FilterType::Lanczos3,
    );
    for &Rect(x, y, w, h) in areas {
        imageops::replace(
            &mut base,
            &imageops::crop_imm(&next, x, y, w, h).to_image(),
            x as i64,
            y as i64,
        );
    }
    let mut buf = std::io::Cursor::new(Vec::new());
    base.write_to(&mut buf, image::ImageFormat::Png)
        .map_err(err)?;
    Ok(buf.into_inner())
}

pub fn stored_sections(data: &Value, name: &str, img: &RgbaImage) -> Vec<Rect> {
    let saved = data["sectionGeometry"][name].as_array().and_then(|items| {
        let rects: Option<Vec<Rect>> = items
            .iter()
            .map(|item| {
                let [x, y, w, h]: [u32; 4] = serde_json::from_value(item.clone()).ok()?;
                (w > 0
                    && h > 0
                    && x.checked_add(w)? <= img.width()
                    && y.checked_add(h)? <= img.height())
                .then_some(Rect(x, y, w, h))
            })
            .collect();
        rects.filter(|r| !r.is_empty())
    });
    saved.unwrap_or_else(|| sections(img))
}
pub fn remember_sections(data: &mut Value, name: &str, rects: &[Rect]) {
    if !data["sectionGeometry"].is_object() {
        data["sectionGeometry"] = json!({});
    }
    data["sectionGeometry"][name] = json!(rects
        .iter()
        .map(|r| [r.0, r.1, r.2, r.3])
        .collect::<Vec<_>>());
}
pub fn encode(image: &RgbaImage) -> R<Vec<u8>> {
    let mut buffer = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut buffer, image::ImageFormat::Png)
        .map_err(err)?;
    Ok(buffer.into_inner())
}
pub fn crop(image: &RgbaImage, Rect(x, y, w, h): Rect) -> R<Vec<u8>> {
    encode(&imageops::crop_imm(image, x, y, w, h).to_image())
}
pub fn replace_region(base: &mut RgbaImage, render: &[u8], Rect(x, y, w, h): Rect) -> R<()> {
    let img = image::load_from_memory(render).map_err(err)?.to_rgba8();
    let resized = imageops::resize(&img, w, h, imageops::FilterType::Lanczos3);
    imageops::replace(base, &resized, x as i64, y as i64);
    Ok(())
}
pub fn prepare(
    b: &Book,
    i: usize,
    ids: &[usize],
    d: &Value,
) -> R<(RgbaImage, Vec<Rect>, Vec<Vec<u8>>)> {
    let name = b.data["pages"][i].as_str().ok_or("Нет такой страницы")?;
    let original = b.read(name)?;
    let base = image::load_from_memory(&original).map_err(err)?.to_rgba8();
    let mut refs = vec![original];
    let panels = stored_sections(&b.data, name, &base);
    let mut areas = Vec::new();
    if !ids.is_empty() {
        if panels.len() < 2 {
            return Err("Не вижу надёжных границ секций. Укажите область красным маркером.".into());
        }
        for &n in ids {
            areas.push(
                *panels
                    .get(n - 1)
                    .ok_or("Не удалось определить эту секцию. Используйте маркер.")?,
            );
        }
    } else {
        if d["name"] != name {
            return Err("Страница изменилась. Откройте её заново.".into());
        }
        let (w, h) = base.dimensions();
        let mut sketch = base.clone();
        let strokes: Vec<Vec<[f32; 2]>> =
            serde_json::from_value(d["strokes"].clone()).map_err(err)?;
        let mut samples = 0;
        for stroke in strokes {
            let mut last = None;
            let (mut l, mut t, mut r, mut bot) = (w, h, 0, 0);
            for [u, v] in stroke {
                if !(0.0..=1.).contains(&u) || !(0.0..=1.).contains(&v) {
                    return Err("Некорректная пометка".into());
                }
                let (x, y) = ((u * (w - 1) as f32) as u32, (v * (h - 1) as f32) as u32);
                l = l.min(x);
                r = r.max(x);
                t = t.min(y);
                bot = bot.max(y);
                let (a, c) = last.unwrap_or((x, y));
                let steps = x.abs_diff(a).max(y.abs_diff(c)).max(1);
                samples += steps;
                if samples > 300000 {
                    return Err("Слишком много штрихов".into());
                }
                for j in 0..=steps {
                    let px = (a as f32 + (x as f32 - a as f32) * j as f32 / steps as f32) as u32;
                    let py = (c as f32 + (y as f32 - c as f32) * j as f32 / steps as f32) as u32;
                    let rad = (w / 360).clamp(1, 8);
                    for xx in px.saturating_sub(rad)..=(px + rad).min(w - 1) {
                        for yy in py.saturating_sub(rad)..=(py + rad).min(h - 1) {
                            sketch.put_pixel(xx, yy, image::Rgba([255, 0, 0, 255]));
                        }
                    }
                    if panels.len() > 1 {
                        for &rect in &panels {
                            let Rect(s, z, width, height) = rect;
                            if px >= s
                                && py >= z
                                && px < s + width
                                && py < z + height
                                && !areas.contains(&rect)
                            {
                                areas.push(rect);
                            }
                        }
                    }
                }
                last = Some((x, y));
            }
            if panels.len() == 1 && last.is_some() {
                let pad = (w / 50).max(4);
                let x = l.saturating_sub(pad);
                let y = t.saturating_sub(pad);
                areas.push(Rect(
                    x,
                    y,
                    (r + pad + 1).min(w) - x,
                    (bot + pad + 1).min(h) - y,
                ));
            }
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        sketch
            .write_to(&mut buf, image::ImageFormat::Png)
            .map_err(err)?;
        refs.push(buf.into_inner());
    }
    if areas.is_empty() {
        return Err("Пометьте нужное место внутри кадра".into());
    }
    Ok((base, areas, refs))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edit_commands() {
        assert_eq!(
            target("Перегенерируй секции 1 и 3 на странице 11", 0).unwrap(),
            Some((10, vec![1, 3]))
        );
        assert_eq!(
            target("На 11-й странице измени вторую секцию", 0).unwrap(),
            Some((10, vec![2]))
        );
        assert_eq!(
            target("измени кадры 1–3", 2).unwrap(),
            Some((2, vec![1, 2, 3]))
        );
        assert_eq!(target("Продолжи с 12 страницы", 1).unwrap(), None);
    }
    #[test]
    fn pixel_lock_and_undo() {
        init().unwrap();
        let mut b = Book::create(true).unwrap();
        let img = RgbaImage::from_fn(120, 160, |x, y| {
            if (58..62).contains(&x) || (78..82).contains(&y) {
                image::Rgba([255; 4])
            } else {
                image::Rgba([80, 90, 120, 255])
            }
        });
        let save = |im: &RgbaImage| {
            let mut buf = std::io::Cursor::new(vec![]);
            im.write_to(&mut buf, image::ImageFormat::Png).unwrap();
            buf.into_inner()
        };
        let name = format!("{}.png", uid());
        b.put(&name, &save(&img)).unwrap();
        b.data["pages"] = json!([name, "second"]);
        b.data["plan"] = json!(["one", "two", "next"]);
        let (_, areas, refs) = prepare(
            &b,
            0,
            &[],
            &json!({"name":name,"strokes":[[[0.6,0.2],[0.8,0.3]]]}),
        )
        .unwrap();
        assert_eq!(areas, vec![Rect(62, 0, 58, 78)]);
        assert_ne!(refs[0], refs[1]);
        let (base, areas, _) = prepare(&b, 0, &[2, 3], &json!({})).unwrap();
        let result = merge(base, &save(&RgbaImage::new(120, 160)), &areas).unwrap();
        let result = image::load_from_memory(&result).unwrap().to_rgba8();
        for (x, y, p) in img.enumerate_pixels() {
            assert_eq!(
                p != result.get_pixel(x, y),
                (x >= 62 && y < 78) || (x < 58 && y >= 82)
            );
        }
        let mut base = img.clone();
        let tile = RgbaImage::from_pixel(20, 30, image::Rgba([1, 2, 3, 255]));
        replace_region(&mut base, &save(&tile), Rect(62, 0, 58, 78)).unwrap();
        for (x, y, p) in img.enumerate_pixels() {
            assert_eq!(p != base.get_pixel(x, y), x >= 62 && y < 78);
        }
        let geometry = sections(&img);
        remember_sections(&mut b.data, &name, &geometry);
        assert_eq!(stored_sections(&b.data, &name, &base), geometry);
        let mut d = json!({"name":name,"index":0,"updated":b.data["updated"],"op":"remove_page"});
        assert!(change(&mut b, &d).is_err());
        d["confirmed"] = json!(true);
        change(&mut b, &d).unwrap();
        assert_eq!(b.data["plan"], json!(["two", "next"]));
        d["op"] = json!("restore_page");
        d["updated"] = b.data["updated"].clone();
        change(&mut b, &d).unwrap();
        assert_eq!(b.data["plan"], json!(["one", "two", "next"]));
        assert_eq!(b.data["pages"][0], name);
        fs::remove_dir_all(root()).unwrap();
    }
}
