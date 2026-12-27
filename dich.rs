include!("../goc/dich.rs"); // file app 2 (dịch SRT)

/// Đọc file dạng "sai=đúng", mỗi dòng một cặp
fn pairs(file: &str) -> Vec<(String, String)> {
    fs::read_to_string(file).unwrap_or_default().trim_start_matches('\u{feff}').lines()
        .filter_map(|l| l.split_once('='))
        .map(|(a, b)| (a.trim().to_string(), b.trim().to_string()))
        .filter(|(a, _)| !a.is_empty()).collect()
}

fn ask(client: &reqwest::blocking::Client, url: &str, prompt: String) -> Result<String, String> {
    let body = json!({"messages": [{"role": "user", "content": prompt}], "temperature": 0.2, "max_tokens": 512});
    let v: Value = client.post(url).json(&body).send()
        .and_then(|r| r.error_for_status()).and_then(|r| r.json()).map_err(|e| e.to_string())?;
    v["choices"][0]["message"]["content"].as_str().map(|s| s.trim().to_string())
        .ok_or_else(|| "phản hồi không có nội dung".into())
}

fn is_japanese(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}')
}

/// Bỏ dấu câu và khoảng trắng để so sánh
fn bare(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

fn secs(t: &str) -> f64 {
    t.trim().replace(',', ".").split(':').fold(0.0, |n, x| n * 60.0 + x.parse::<f64>().unwrap_or(0.0))
}

/// Ghi các câu đáng ngờ để người dùng chỉ cần xem lại những câu này
fn flag(cues: &[Cue], out: &std::path::Path) -> std::io::Result<()> {
    let mut report = String::new();
    for c in cues {
        let Some((a, b)) = c.time.split_once("-->") else { continue };
        let d = secs(b) - secs(a);
        let mut why = Vec::new();
        if d < 0.4 { why.push("quá ngắn"); }
        if d > 8.0 { why.push("quá dài"); }
        if c.vi.chars().any(is_japanese) { why.push("còn chữ Nhật"); }
        if d >= 0.4 && c.vi.chars().count() as f64 / d > 25.0 { why.push("phải đọc quá nhanh"); }
        if !why.is_empty() {
            report.push_str(&format!("{} | {} | {}\r\n  {}\r\n  {}\r\n", c.index, c.time, why.join(", "), c.text, c.vi));
        }
    }
    fs::write(out.with_extension("kiemtra.txt"), report)
}

/// Chế độ học ngoại ngữ: bỏ các câu gốc chủ yếu là tiếng Nhật để giữ nguyên tiếng phim
pub fn lesson(source: &std::path::Path, vi: &std::path::Path, out: &std::path::Path) -> anyhow::Result<()> {
    let keep: std::collections::HashSet<String> = parse_srt(&fs::read_to_string(source)?).iter()
        .filter(|c| {
            let ja = c.text.chars().filter(|x| is_japanese(*x)).count();
            ja <= c.text.chars().filter(|x| x.is_ascii_alphabetic()).count()
        })
        .map(|c| c.time.to_string()).collect();
    let srt: String = parse_srt(&fs::read_to_string(vi)?).iter()
        .filter(|c| keep.contains(&c.time.to_string()))
        .map(|c| format!("{}\n{}\n{}\n\n", c.index, c.time, c.text)).collect();
    anyhow::ensure!(!srt.is_empty(), "Không có câu nào cần thuyết minh, hãy tắt chế độ học ngoại ngữ");
    fs::write(out, srt)?;
    Ok(())
}

/// Dịch câu i, kèm 2 câu trước và các thuật ngữ có trong câu
fn in_context(client: &reqwest::blocking::Client, url: &str, cues: &[Cue], i: usize,
              glossary: &[(String, String)]) -> Result<String, String> {
    let text = &cues[i].text;
    // Cả câu trùng một thuật ngữ thì dùng luôn nghĩa đã định
    if let Some((_, v)) = glossary.iter().find(|(k, _)| bare(k) == bare(text)) {
        return Ok(v.clone());
    }
    let context = cues[i.saturating_sub(2)..i]
        .iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join("\n");
    let terms: String = glossary.iter().filter(|(k, _)| text.contains(k.as_str()))
        .map(|(k, v)| format!("{k} translates to {v}\n")).collect();
    let hint = if terms.is_empty() { terms } else { format!("Refer to these translations:\n{terms}\n") };
    let prompt = format!("{context}\n\n{hint}Based on the context above, translate the following segment into Vietnamese. It will be read aloud as a voice-over, so keep it short and natural. Do not translate the context and do not add explanations.\n\n{text}");
    let vi = if i == 0 && hint.is_empty() { translate(client, url, text)? } else { ask(client, url, prompt)? };
    // Sót chữ Nhật hoặc còn nguyên tiếng Anh thì dịch lại riêng câu này
    let japanese_left = vi.chars().any(is_japanese);
    let english_left = vi.split_whitespace().count() > 4 && vi.is_ascii();
    if japanese_left || english_left {
        return translate(client, url, text);
    }
    // Câu rất ngắn mà bản dịch dài bất thường: thường là dính ngữ cảnh
    if i > 0 && text.chars().count() <= 15 && vi.chars().count() > text.chars().count() * 3 + 10 {
        return translate(client, url, text);
    }
    // Model lỡ dịch cả ngữ cảnh thì dịch lại chỉ riêng câu này
    if vi.chars().count() > text.chars().count() * 5 + 40 {
        return translate(client, url, text);
    }
    Ok(vi)
}

pub fn run(input: &std::path::Path, out: &std::path::Path, port: u16, cancel: &AtomicBool,
           progress: &dyn Fn(f32, String)) -> anyhow::Result<()> {
    let mut cues = parse_srt(&fs::read_to_string(input)?);
    anyhow::ensure!(!cues.is_empty(), "SRT gốc không có câu nào");
    // Sửa các từ tách lời hay nghe nhầm trước khi dịch
    for (wrong, right) in pairs("sualoi.txt") {
        for c in &mut cues { c.text = c.text.replace(&wrong, &right); }
    }
    let url = format!("http://127.0.0.1:{port}/v1/chat/completions");
    let (next, failed) = (AtomicUsize::new(0), AtomicBool::new(false));
    let (tx, rx) = channel();
    let glossary: Vec<(String, String)> = fs::read_to_string("thuatngu.txt").unwrap_or_default()
        .trim_start_matches('\u{feff}').lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .filter(|(k, v)| !k.is_empty() && !v.is_empty()).collect();
    // Lưu từng câu đã dịch, lỗi hoặc tắt máy thì lần sau dịch tiếp
    let partial = out.with_extension("dangdich.json");
    let mut saved: serde_json::Map<String, Value> = fs::read_to_string(&partial).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let keys: Vec<String> = cues.iter().enumerate().map(|(i, c)| format!("{i}|{}", c.text)).collect();
    let old: Vec<(usize, String)> = keys.iter().enumerate()
        .filter_map(|(i, k)| Some((i, saved.get(k)?.as_str()?.to_string()))).collect();
    let skip: Vec<bool> = keys.iter().map(|k| saved.contains_key(k)).collect();
    let results = thread::scope(|scope| -> anyhow::Result<Vec<(usize, String)>> {
        for _ in 0..PARALLEL {
            let (tx, cues, url, next, failed) = (tx.clone(), &cues, &url, &next, &failed);
            let glossary = &glossary;
            let skip = &skip;
            scope.spawn(move || {
                let client = reqwest::blocking::Client::builder()
                    .timeout(Duration::from_secs(180)).build().unwrap_or_default();
                while !cancel.load(Ordering::Relaxed) && !failed.load(Ordering::Relaxed) {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= cues.len() { break; }
                    if skip[i] { continue; }
                    let mut r = in_context(&client, url, cues, i, glossary);
                    for _ in 0..2 {
                        if r.is_err() {
                            thread::sleep(Duration::from_secs(1));
                            r = in_context(&client, url, cues, i, glossary);
                        }
                    }
                    if r.is_err() { failed.store(true, Ordering::Relaxed); }
                    let _ = tx.send((i, r));
                }
            });
        }
        drop(tx);
        let mut done = old;
        let mut error = None;
        for (i, r) in rx {
            match r {
                Ok(vi) => {
                    saved.insert(keys[i].clone(), Value::String(vi.clone()));
                    fs::write(&partial, serde_json::to_string(&saved)?)?;
                    done.push((i, vi));
                    progress(done.len() as f32 / cues.len() as f32, format!("Đã dịch {}/{}", done.len(), cues.len()));
                }
                Err(e) => error = Some(e),
            }
        }
        if let Some(e) = error { anyhow::bail!("Lỗi dịch: {e}"); }
        Ok(done)
    })?;
    anyhow::ensure!(!cancel.load(Ordering::Relaxed), "Đã hủy");
    let readings = pairs("doc.txt");
    for (i, vi) in results {
        // bỏ xuống dòng để không làm hỏng cấu trúc SRT
        cues[i].vi = vi.split_whitespace().collect::<Vec<_>>().join(" ");
        // Giọng Việt không đọc được chữ Nhật: thay bằng cách đọc
        for (word, reading) in &readings { cues[i].vi = cues[i].vi.replace(word, reading); }
    }
    let srt: String = cues.iter()
        .map(|c| format!("{}\n{}\n{}\n\n", c.index, c.time, c.vi)).collect();
    fs::write(out, srt)?;
    flag(&cues, out)?;
    let _ = fs::remove_file(&partial);
    Ok(())
}
