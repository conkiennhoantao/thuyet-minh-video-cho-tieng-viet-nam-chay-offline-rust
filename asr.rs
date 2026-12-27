include!("../goc/asr.rs"); // file app 1 (MP3/MP4 -> SRT)

type Line = (f64, f64, String);

fn seconds(t: &str) -> f64 {
    t.trim().replace(',', ".").split(':').fold(0.0, |n, x| n * 60.0 + x.parse::<f64>().unwrap_or(0.0))
}

/// Nối 2 mảnh chữ: chữ La-tinh thì thêm dấu cách, chữ Nhật thì không
fn join(a: &mut String, b: &str) {
    if a.ends_with(|c: char| c.is_ascii()) && b.starts_with(|c: char| c.is_ascii() && !".,?!:;)]".contains(c)) {
        a.push(' ');
    }
    a.push_str(b);
}

/// Cắt riêng đoạn a..b rồi tách lời, không nhận được thì trả về rỗng
fn listen(job: &mut Job, dir: &Path, name: &str, video: &Path, a: f64, b: f64, japanese: bool,
          cancel: &AtomicBool) -> Result<Vec<Line>> {
    if cancel.load(Ordering::Relaxed) { bail!("Đã hủy"); }
    job.audio = dir.join(format!("{name}.wav"));
    job.output = dir.join(format!("{name}.srt"));
    let ok = hidden_command("ffmpeg").args(["-y", "-v", "error", "-ss", &a.to_string(), "-t", &(b - a).to_string(), "-i"])
        .arg(video).args(["-map", "0:a:0", "-ac", "1", "-ar", "16000"]).arg(&job.audio)
        .status()?.success();
    if ok && transcribe_job(job, cancel, |_, _| {}).is_ok() {
        return load(&job.output, a, japanese);
    }
    Ok(Vec::new())
}

fn load(path: &Path, offset: f64, japanese: bool) -> Result<Vec<Line>> {
    let raw = fs::read_to_string(path)?.replace("\r\n", "\n");
    Ok(raw.split("\n\n").filter_map(|block| {
        let mut l = block.trim().lines();
        l.next()?;
        let (a, b) = l.next()?.split_once("-->")?;
        let text = l.fold(String::new(), |mut t, x| {
            if japanese { join(&mut t, x); } else { if !t.is_empty() { t.push(' '); } t.push_str(x); }
            t
        });
        Some((seconds(a) + offset, seconds(b) + offset, text))
    }).collect())
}

/// Dấu chấm sau Mr, Dr... không phải hết câu
fn abbreviation(before: &[char]) -> bool {
    let word: String = before.iter().rev().take_while(|c| c.is_alphabetic()).collect::<Vec<_>>()
        .into_iter().rev().collect();
    ["Mr", "Mrs", "Ms", "Dr", "St", "vs"].contains(&word.as_str())
}

/// Cắt theo dấu câu (câu quá dài cắt thêm ở dấu phẩy), chia thời gian theo số ký tự
fn split(lines: Vec<Line>) -> Vec<Line> {
    let mut out = Vec::new();
    for (start, end, text) in lines {
        let chars: Vec<char> = text.chars().collect();
        let per_char = (end - start) / chars.len().max(1) as f64;
        let mut from = 0;
        for i in 0..chars.len() {
            let c = chars[i];
            let stop = "。！？!?".contains(c)
                || (c == '.' && chars.get(i + 1).map_or(true, |n| n.is_whitespace()) && !abbreviation(&chars[from..i]));
            let comma = "、,".contains(c) && (i - from) as f64 * per_char > 6.0;
            if stop || comma || i + 1 == chars.len() {
                let part: String = chars[from..=i].iter().collect();
                if part.chars().any(char::is_alphanumeric) {
                    out.push((start + from as f64 * per_char, start + (i + 1) as f64 * per_char,
                              part.trim().to_string()));
                }
                from = i + 1;
            }
        }
    }
    out
}

/// Nối các mảnh bị cắt giữa câu thành câu trọn (tối đa 10 giây)
fn merge(lines: Vec<Line>, japanese: bool) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    for line in lines {
        if let Some(last) = out.last_mut() {
            let open = !last.2.trim_end().ends_with(['.', '?', '!', '。', '？', '！']);
            let long_comma = last.2.trim_end().ends_with([',', '、']) && last.1 - last.0 > 6.0;
            if open && !long_comma && line.0 - last.1 < 1.0 && line.1 - last.0 <= 10.0 {
                last.1 = line.1;
                if japanese { join(&mut last.2, &line.2); } else { last.2.push(' '); last.2.push_str(&line.2); }
                continue;
            }
        }
        out.push(line);
    }
    out
}

fn stamp(t: f64) -> String {
    let ms = (t * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

pub fn run(video: &Path, out: &Path, japanese: bool, cancel: &AtomicBool, progress: &dyn Fn(f32, String)) -> Result<()> {
    let language = if japanese { Language::Japanese } else { Language::English };
    let model = |n: &str| model_default(n).with_context(|| "Không thấy thư mục models");
    let temp = tempfile::tempdir()?;
    let mut job = Job {
        audio: video.into(),
        asr_model: model(language.model_filename())?,
        vad_model: model("silero_vad.onnx.gz")?,
        output: temp.path().join("full.srt"),
        language,
        beam: 3,
        threads: thread::available_parallelism().map_or(4, |n| n.get().min(8)),
    };
    transcribe_job(&job, cancel, |p, t| progress(p * 0.6, t))?;
    let mut lines = load(&job.output, 0.0, japanese)?;

    // Nghe lại từng khoảng trống dài hơn 5 giây để vớt lời bị sót
    let total = probe_duration(video).unwrap_or(0.0);
    let mut report = std::collections::BTreeMap::new();
    // Nghe lại tối đa 3 lượt: lượt sau xử lý phần còn trống của lượt trước
    let mut silent: Vec<(f64, f64)> = Vec::new(); // đoạn đã nghe mà không có lời
    for round in 0..3 {
        lines.sort_by(|x, y| x.0.total_cmp(&y.0));
        let before = lines.len();
        let mut gaps = Vec::new();
        let mut last = 0.0_f64;
        for (s, e, _) in &lines {
            if s - last > 5.0 { gaps.push((last, *s)); }
            last = last.max(*e);
        }
        if total - last > 5.0 { gaps.push((last, total)); }
        gaps.retain(|g| !silent.iter().any(|s| (s.0 - g.0).abs() < 0.5 && (s.1 - g.1).abs() < 0.5));
        for (i, (a, b)) in gaps.iter().enumerate() {
            progress(0.6 + 0.3 * i as f32 / gaps.len() as f32, format!("Nghe lại đoạn trống {}/{}", i + 1, gaps.len()));
            let found = listen(&mut job, temp.path(), &format!("gap{round}_{i}"), video, *a, *b, japanese, cancel)?;
            let note = if found.is_empty() { "không nhận được lời, nên nghe kiểm tra" } else { "đã vớt thêm lời" };
            report.insert(format!("{} --> {}", stamp(*a), stamp(*b)), note);
            if found.is_empty() { silent.push((*a, *b)); }
            lines.extend(found);
        }
        if lines.len() == before { break; }
    }

    // Câu dài hơn 8 giây mà rất ít chữ thường che mất lời: nghe lại riêng
    progress(0.9, "Nghe lại các câu dài bất thường".into());
    let mut checked = Vec::new();
    for (i, line) in std::mem::take(&mut lines).into_iter().enumerate() {
        let (a, b) = (line.0, line.1);
        let count = line.2.chars().count();
        if b - a > 8.0 && (count as f64) < (b - a) * 2.0 {
            let found = listen(&mut job, temp.path(), &format!("long{i}"), video, a, b, japanese, cancel)?;
            // chỉ thay khi bản mới không ít chữ hơn bản cũ
            let better = !found.is_empty() && found.iter().map(|l| l.2.chars().count()).sum::<usize>() >= count;
            let note = if better { "câu dài, đã tách lại" } else { "câu dài ít chữ, nên nghe kiểm tra" };
            report.insert(format!("{} --> {}", stamp(a), stamp(b)), note);
            if better { checked.extend(found); continue; }
        }
        checked.push(line);
    }
    lines = checked;
    lines.sort_by(|x, y| x.0.total_cmp(&y.0));

    let srt: String = merge(split(lines), japanese).iter().enumerate()
        .map(|(i, (s, e, t))| format!("{}\n{} --> {}\n{t}\n\n", i + 1, stamp(*s), stamp(*e))).collect();
    let report: String = report.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect();
    fs::write(video.with_extension(if japanese { "ja.khoangtrong.txt" } else { "en.khoangtrong.txt" }), report)?;
    fs::write(out, srt)?;
    Ok(())
}
