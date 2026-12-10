//! Sayı, tarih ve yol yardımcıları.
use std::{
    env,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

/// Türkçe sayı biçimi: 1.234.567,50. d == 3 ise sondaki sıfırlar atılır (miktarlar için).
pub fn tr(x: f64, d: usize) -> String {
    let s = format!("{:.*}", d, x.abs());
    let neg = x < 0.0 && s.chars().any(|c| c != '0' && c != '.');
    let (i, f) = s
        .split_once('.')
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .unwrap_or((s.clone(), String::new()));
    let mut o = String::new();
    for (k, c) in i.chars().enumerate() {
        if k > 0 && (i.len() - k) % 3 == 0 {
            o.push('.');
        }
        o.push(c);
    }
    let f = if d == 3 {
        f.trim_end_matches('0').to_string()
    } else {
        f
    };
    if !f.is_empty() {
        o.push(',');
        o.push_str(&f);
    }
    if neg { format!("-{o}") } else { o }
}
pub fn para(x: f64) -> String {
    tr(x, 2)
}
pub fn miktar(x: f64) -> String {
    tr(x, 3)
}

/// Kullanıcı girişini sayıya çevirir. NaN/sonsuz/aşırı büyük değerleri reddeder:
/// sonlu olmayan bir değer veritabanını ve hesapları bozar.
pub fn sayi(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return Some(0.0);
    }
    let t = if s.contains(',') {
        s.replace('.', "").replace(',', ".")
    } else {
        s.to_string()
    };
    t.parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && x.abs() <= 1e12)
}
/// Sayı alanına geri yazmak için (0 -> boş).
pub fn alan(x: f64) -> String {
    if x == 0.0 {
        String::new()
    } else {
        tr(x, 3).replace('.', "")
    }
}

fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}
/// ISO tarihten 1970'ten itibaren gün sayısı.
pub fn gun(iso: &str) -> i64 {
    let p: Vec<i64> = iso.split('-').filter_map(|x| x.parse().ok()).collect();
    if p.len() != 3 {
        return 0;
    }
    let (y, m, d) = (if p[1] <= 2 { p[0] - 1 } else { p[0] }, p[1], p[2]);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}
pub fn gunden(g: i64) -> String {
    let (y, m, d) = civil(g);
    format!("{y:04}-{m:02}-{d:02}")
}
pub fn simdi() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
/// Bugün, ISO biçiminde (yerel saat dilimi yerine UTC+3 kullanılır: Türkiye).
pub fn bugun() -> String {
    gunden(((simdi() + 3 * 3600) / 86400) as i64)
}
pub fn gun_ekle(iso: &str, n: i64) -> String {
    gunden(gun(iso) + n)
}

/// "GG.AA.YYYY" (veya YYYY-AA-GG) -> ISO. Boş metin -> Some("").
pub fn iso(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() {
        return Some(String::new());
    }
    let p: Vec<&str> = s.split(['.', '/', '-']).collect();
    if p.len() != 3 {
        return None;
    }
    let (y, m, d) = if p[0].len() == 4 {
        (p[0], p[1], p[2])
    } else {
        (p[2], p[1], p[0])
    };
    let (yi, mi, di): (u32, u32, u32) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    if !(1..=12).contains(&mi) || !(1..=31).contains(&di) || !(1900..=2200).contains(&yi) {
        return None;
    }
    Some(format!("{yi:04}-{mi:02}-{di:02}"))
}
/// ISO -> "GG.AA.YYYY"
pub fn tarih(t: &str) -> String {
    let p: Vec<&str> = t.split('-').collect();
    if p.len() == 3 {
        format!("{}.{}.{}", p[2], p[1], p[0])
    } else {
        t.to_string()
    }
}
pub fn aralikta(t: &str, bas: &str, bit: &str) -> bool {
    (bas.is_empty() || t >= bas) && (bit.is_empty() || t <= bit)
}

pub fn veri_dir() -> PathBuf {
    let base = if cfg!(windows) {
        env::var("APPDATA").ok().map(PathBuf::from)
    } else {
        env::var("XDG_DATA_HOME")
            .ok()
            .map(PathBuf::from)
            .or_else(|| {
                env::var("HOME")
                    .ok()
                    .map(|h| PathBuf::from(h).join(".local/share"))
            })
    };
    base.unwrap_or_else(|| PathBuf::from(".")).join("Masat")
}
/// Linux uygulama menüsü kaydı (.desktop). Programın yolu tırnak içinde ve kaçışlı yazılır.
#[cfg(any(target_os = "linux", test))]
pub fn menu_kaydi(program: &str, ikon: &str) -> String {
    let mut yol = String::new();
    for c in program.chars() {
        match c {
            // Önce Exec kuralı (\\c), sonra dosyanın metin kuralı (\\ -> \\\\) uygulanır.
            '\\' => yol.push_str("\\\\\\\\"),
            '"' | '`' | '$' => {
                yol.push_str("\\\\");
                yol.push(c);
            }
            '%' => yol.push_str("%%"),
            c => yol.push(c),
        }
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=Masat\nGenericName=Ön muhasebe\nComment=Fatura, cari, stok, kasa ve raporlar\nExec=\"{yol}\"\nIcon={}\nTerminal=false\nCategories=Office;Finance;\nStartupWMClass=masat\n",
        ikon.replace('\\', "\\\\")
    )
}
/// Masat'ı yalnızca bu kullanıcının uygulama menüsüne ekler. Program taşınırsa yeniden çalıştırılmalıdır.
#[cfg(target_os = "linux")]
pub fn menuye_ekle(ikon: &[u8]) -> std::io::Result<()> {
    let program = env::current_exe()?;
    let program = program.to_string_lossy();
    if program.contains(['\n', '\r']) {
        return Err(std::io::Error::other("program yolu geçersiz"));
    }
    let veri = veri_dir();
    let kok = veri.parent().unwrap_or(&veri);
    let ikon_dir = kok.join("icons/hicolor/256x256/apps");
    let menu_dir = kok.join("applications");
    std::fs::create_dir_all(&ikon_dir)?;
    std::fs::create_dir_all(&menu_dir)?;
    let ikon_yol = ikon_dir.join("masat.png");
    std::fs::write(&ikon_yol, ikon)?;
    std::fs::write(
        menu_dir.join("masat.desktop"),
        menu_kaydi(&program, &ikon_yol.to_string_lossy()),
    )
}
/// Dosya adında yalnızca harf, rakam ve _ bırakır (yol aşımı ve kabuk karakterlerine karşı).
pub fn dosya_adi(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .take(50)
        .collect()
}
pub fn ac(p: &std::path::Path) {
    let _ = if cfg!(windows) {
        Command::new("explorer.exe").arg(p).spawn()
    } else if cfg!(target_os = "macos") {
        Command::new("open").arg(p).spawn()
    } else {
        Command::new("xdg-open").arg(p).spawn()
    };
}

/// Türkçe büyük harf: i -> İ, ı -> I.
pub fn buyuk(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'i' => "İ".into(),
            'ı' => "I".into(),
            c => c.to_uppercase().to_string(),
        })
        .collect()
}
/// Türkçe küçük harf: I -> ı, İ -> i. Aramalarda kullanılır.
pub fn kucuk(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'I' => "ı".into(),
            'İ' => "i".into(),
            c => c.to_lowercase().to_string(),
        })
        .collect()
}
/// Tablolarda kullanılan kısa birim adı.
pub fn kb(b: &str) -> String {
    match b {
        "Kilogram" => "kg".into(),
        "Gram" => "g".into(),
        "Litre" => "lt".into(),
        "Paket" => "pk".into(),
        "Metre" => "m".into(),
        x => kucuk(x),
    }
}
