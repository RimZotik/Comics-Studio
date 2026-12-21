use super::*;
use std::io::Write;

// One JPEG image per page. Only the finished document leaves memory.
fn build(b: &Book) -> R<Vec<u8>> {
    let names = b.data["cover"]
        .as_str()
        .filter(|s| !s.is_empty())
        .into_iter()
        .chain(
            b.data["pages"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str),
        )
        .collect::<Vec<_>>();
    if names.is_empty() {
        return Err("Ещё нет изображений для экспорта".into());
    }
    let mut pdf = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = vec![0];
    let mut object = |body: String, data: Option<&[u8]>| {
        let n = offsets.len();
        offsets.push(pdf.len());
        writeln!(pdf, "{n} 0 obj\n<< {body} >>").unwrap();
        if let Some(bytes) = data {
            pdf.extend_from_slice(b"stream\n");
            pdf.extend_from_slice(bytes);
            pdf.extend_from_slice(b"\nendstream\n");
        }
        pdf.extend_from_slice(b"endobj\n");
    };
    object("/Type /Catalog /Pages 2 0 R".into(), None);
    let kids = (0..names.len())
        .map(|i| format!("{} 0 R", 3 + i * 3))
        .collect::<Vec<_>>()
        .join(" ");
    object(
        format!("/Type /Pages /Count {} /Kids [{kids}]", names.len()),
        None,
    );
    for (i, name) in names.iter().enumerate() {
        let img = image::load_from_memory(&b.read(name)?)
            .map_err(err)?
            .to_rgb8();
        let (w, h) = img.dimensions();
        let mut jpg = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 95)
            .encode_image(&img)
            .map_err(err)?;
        let pic = 4 + i * 3;
        let draw = format!("q {w} 0 0 {h} 0 0 cm /Im Do Q");
        object(format!("/Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /XObject << /Im {pic} 0 R >> >> /Contents {} 0 R",pic+1),None);
        object(format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {}",jpg.len()), Some(&jpg));
        object(format!("/Length {}", draw.len()), Some(draw.as_bytes()));
    }
    let start = pdf.len();
    let size = offsets.len();
    writeln!(pdf, "xref\n0 {size}\n0000000000 65535 f ").unwrap();
    for off in &offsets[1..] {
        writeln!(pdf, "{off:010} 00000 n ").unwrap();
    }
    writeln!(
        pdf,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF"
    )
    .unwrap();
    Ok(pdf)
}

pub fn save(b: &Book, confirmed: bool) -> R<Value> {
    if b.private && !confirmed {
        return Err("Подтвердите создание открытого PDF".into());
    }
    let Some(path) = rfd::FileDialog::new()
        .set_file_name("Comic.pdf")
        .add_filter("PDF", &["pdf"])
        .save_file()
    else {
        return Ok(Value::Null);
    };
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
        || path
            .parent()
            .ok_or("Недопустимый путь")?
            .canonicalize()
            .map_err(err)?
            .starts_with(root().canonicalize().map_err(err)?)
    {
        return Err("Выберите PDF вне библиотеки комиксов".into());
    }
    let pdf = build(b)?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "Файл уже существует. Выберите другое имя.".to_string()
            } else {
                err(e)
            }
        })?;
    if let Err(e) = file.write_all(&pdf).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(err(e));
    }
    Ok(json!(true))
}

#[test]
fn private_pdf() {
    init().unwrap();
    let mut b = Book::create(true).unwrap();
    assert!(build(&b).is_err());
    let name = format!("{}.png", uid());
    b.put(&name, include_bytes!("../../src/logo.png")).unwrap();
    b.data["cover"] = json!(name);
    b.data["pages"] = json!([name, name]);
    assert!(save(&b, false).is_err());
    let bytes = build(&b).unwrap();
    assert!(bytes.windows(8).any(|s| s == b"/Count 3"));
    if let Some(path) = std::env::var_os("COMICS_TEST_PDF") {
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)
            .unwrap()
            .write_all(&bytes)
            .unwrap();
    }
    fs::remove_dir_all(root()).unwrap();
}
