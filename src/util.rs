// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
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
    // Virgül varsa ondalık işaretidir, noktalar binlik ayırıcıdır. Virgül yoksa nokta yalnızca
    // binlik düzeninde ("1.250", "12.500.000") binlik sayılır; "12.5" gibi yazımlar ondalıktır.
    let rakam = s.strip_prefix('-').unwrap_or(s);
    let binlik = rakam.split('.').count() > 1
        && rakam.split('.').enumerate().all(|(i, p)| {
            p.chars().all(|c| c.is_ascii_digit())
                && if i == 0 {
                    (1..=3).contains(&p.len())
                } else {
                    p.len() == 3
                }
        });
    let t = if s.contains(',') || binlik {
        s.replace('.', "").replace(',', ".")
    } else {
        s.to_string()
    };
    t.parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && x.abs() <= 1e12)
}
/// Sayı alanına geri yazmak için (0 -> boş). Alanlardaki yazım biçimiyle aynıdır: "12.500,5".
pub fn alan(x: f64) -> String {
    if x == 0.0 { String::new() } else { tr(x, 3) }
}

/// Alanda bir metin değişikliği: eski metin, yeni metin, imlecin önündeki karakter sayısı (yeni metinde).
/// Biçimlendiriciler yeni metni ve imlecin yeni yerini döndürür.
pub type Bicim = fn(&str, &str, usize) -> (String, usize);

/// İki metnin farkı: ortak baştan ve sondan sonra kalan, yeni metne eklenmiş parça (karakter aralığı).
fn eklenen(eski: &str, yeni: &str) -> (usize, usize) {
    let (e, y): (Vec<char>, Vec<char>) = (eski.chars().collect(), yeni.chars().collect());
    let bas = e.iter().zip(&y).take_while(|(a, b)| a == b).count();
    let son = e[bas..]
        .iter()
        .rev()
        .zip(y[bas..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    (bas, y.len() - son)
}
/// İmlecin yerini korur: önündeki "anlamlı" karakter sayısı biçimlendirmeden sonra da aynı kalır.
fn imlec(ham: &[char], k: usize, sonuc: &str, anlamli: impl Fn(char) -> bool) -> usize {
    let n = ham[..k.min(ham.len())]
        .iter()
        .filter(|c| anlamli(**c))
        .count();
    if n == 0 {
        return 0;
    }
    let mut say = 0;
    for (i, c) in sonuc.chars().enumerate() {
        if anlamli(c) {
            say += 1;
            if say == n {
                return i + 1;
            }
        }
    }
    sonuc.chars().count()
}
/// Sayı yazılırken: binlik noktaları kendiliğinden eklenir, yazılan nokta virgüle (ondalık) çevrilir,
/// ondalık basamak sayısı sınırlanır. Harf gibi sayı dışı karakterler alınmaz.
fn sayi_bicimi(eski: &str, yeni: &str, mut k: usize, ondalik: usize) -> (String, usize) {
    let mut ham: Vec<char> = yeni.chars().collect();
    let (a, b) = eklenen(eski, yeni);
    let parca: String = ham[a..b].iter().collect();
    // Tek nokta yazıldıysa (veya "12.5" yapıştırıldıysa) ondalıktır; virgüllü yapıştırmada noktalar binliktir.
    // Tek nokta yazıldıysa ondalıktır. Yapıştırmada yalnızca binlik düzenindeki nokta ("12.500") binlik sayılır.
    let binlik = parca
        .split_once('.')
        .is_some_and(|(_, son)| son.len() == 3 && son.chars().all(|c| c.is_ascii_digit()));
    if !parca.contains(',') && parca.matches('.').count() == 1 && !binlik {
        let i = a + parca
            .find('.')
            .map(|i| parca[..i].chars().count())
            .unwrap_or(0);
        ham[i] = ',';
    }
    // Binlik noktası silindiyse (geri gelecekti) önündeki rakam silinir.
    let e: Vec<char> = eski.chars().collect();
    let silinen_nokta =
        a == b && e.len() == ham.len() + 1 && e.get(a) == Some(&'.') && !e[..a].contains(&',');
    if silinen_nokta && a > 0 && ham[a - 1].is_ascii_digit() {
        ham.remove(a - 1);
        k = k.saturating_sub(1);
    }
    let mut eksi = false;
    let mut tam = String::new();
    let mut kesir: Option<String> = None;
    let mut tutulan = vec![false; ham.len()];
    for (i, c) in ham.iter().enumerate() {
        let kesirde = kesir.is_some();
        match (c, &mut kesir) {
            ('-', _) if tam.is_empty() && !kesirde && !eksi => eksi = true,
            (',', None) if ondalik > 0 => kesir = Some(String::new()),
            (d, None) if d.is_ascii_digit() => tam.push(*d),
            (d, Some(k)) if d.is_ascii_digit() && k.len() < ondalik => k.push(*d),
            _ => continue,
        }
        tutulan[i] = true;
    }
    // Baştaki sıfırlar atılır ("007" -> "7"), "0,5" korunur.
    let tam_sade = tam.trim_start_matches('0');
    let tam = if tam_sade.is_empty() && !tam.is_empty() {
        "0"
    } else {
        tam_sade
    };
    let mut o = String::new();
    if eksi {
        o.push('-');
    }
    for (i, c) in tam.chars().enumerate() {
        if i > 0 && (tam.len() - i) % 3 == 0 {
            o.push('.');
        }
        o.push(c);
    }
    // ",5" yazılınca başa eklenen sıfır kullanıcının yazdığı bir karakter değildir; imleç hesabında sayılmaz.
    let sifir = kesir.is_some() && tam.is_empty();
    let govde = o.chars().count();
    if let Some(k) = kesir {
        o.push_str(if sifir { "0," } else { "," });
        o.push_str(&k);
    }
    let ham: Vec<char> = ham
        .iter()
        .zip(&tutulan)
        .map(|(c, t)| if *t { *c } else { ' ' })
        .collect();
    let anlamli = |c: char| c.is_ascii_digit() || c == ',' || c == '-';
    let yer = if sifir {
        let y = imlec(&ham, k, &o.replacen("0,", ",", 1), anlamli);
        if y > govde { y + 1 } else { y }
    } else {
        imlec(&ham, k, &o, anlamli)
    };
    (o, yer)
}
pub fn para_bicimi(eski: &str, yeni: &str, k: usize) -> (String, usize) {
    sayi_bicimi(eski, yeni, k, 2)
}
pub fn miktar_bicimi(eski: &str, yeni: &str, k: usize) -> (String, usize) {
    sayi_bicimi(eski, yeni, k, 3)
}
/// Gün sayısı, VKN gibi yalnızca rakamdan oluşan alanlar.
pub fn rakam_bicimi(_eski: &str, yeni: &str, k: usize) -> (String, usize) {
    let ham: Vec<char> = yeni.chars().collect();
    let o: String = ham.iter().filter(|c| c.is_ascii_digit()).take(11).collect();
    let yer = imlec(&ham, k, &o, |c| c.is_ascii_digit());
    (o, yer)
}
/// Tarih yazılırken: "11122026" -> "11.12.2026". Nokta, sonraki rakam gelince eklenir (silinebilsin diye);
/// "1.5." gibi tek haneli gün ve ay başına sıfır alır. "2026-12-11" yapıştırılırsa çevrilir.
pub fn tarih_bicimi(_eski: &str, yeni: &str, k: usize) -> (String, usize) {
    let ham: Vec<char> = yeni.trim().chars().collect();
    let duz: String = ham.iter().collect();
    if let Some(t) = iso(&duz)
        .filter(|_| duz.len() == 10 && duz.chars().nth(4).is_some_and(|c| !c.is_ascii_digit()))
    {
        let o = tarih(&t);
        return (o.clone(), o.chars().count());
    }
    let mut p = [String::new(), String::new(), String::new()];
    let mut i = 0;
    for c in &ham {
        if c.is_ascii_digit() {
            if i < 2 && p[i].len() == 2 {
                i += 1;
            }
            if p[i].len() < if i == 2 { 4 } else { 2 } {
                p[i].push(*c);
            }
        } else if matches!(c, '.' | '/' | '-' | ',' | ' ') && i < 2 && !p[i].is_empty() {
            if p[i].len() == 1 {
                p[i].insert(0, '0');
            }
            i += 1;
        }
    }
    let mut o = p[0].clone();
    for parca in &p[1..=i] {
        o.push('.');
        o.push_str(parca);
    }
    // Sona yazılıyorsa imleç sonda kalır (başa eklenen sıfır rakam sayımını kaydırmasın).
    let yer = if k >= ham.len() {
        o.chars().count()
    } else {
        imlec(&ham, k, &o, |c| c.is_ascii_digit())
    };
    // İmleç bir ayırıcının hemen önündeyse (yeni eklenmiş nokta) ayırıcının arkasına geçer.
    let yer = if o.chars().nth(yer) == Some('.') && yer + 1 == o.chars().count() {
        yer + 1
    } else {
        yer
    };
    (o, yer)
}
/// Alandan çıkılınca: iki haneli yıl tamamlanır ("11.12.26" -> "11.12.2026").
pub fn tarih_tamamla(s: &str) -> Option<String> {
    let p: Vec<&str> = s.split('.').collect();
    (p.len() == 3 && p[2].len() == 2 && p[2].chars().all(|c| c.is_ascii_digit()))
        .then(|| format!("{}.{}.20{}", p[0], p[1], p[2]))
}
/// IBAN: büyük harf, dörderli gruplar ("TR00 0001 ..."); en fazla 34 karakter.
pub fn iban_bicimi(_eski: &str, yeni: &str, k: usize) -> (String, usize) {
    let ham: Vec<char> = yeni.chars().collect();
    let duz: Vec<char> = ham
        .iter()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_uppercase())
        .take(34)
        .collect();
    let o: String = duz
        .chunks(4)
        .map(|g| g.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ");
    let yer = imlec(&ham, k, &o, |c| c.is_ascii_alphanumeric());
    (o, yer)
}
/// Telefon: rakamlar "0532 100 00 00" düzeninde gruplanır. "+" ile başlayan numaralara dokunulmaz.
pub fn telefon_bicimi(_eski: &str, yeni: &str, k: usize) -> (String, usize) {
    let ham: Vec<char> = yeni.chars().collect();
    if yeni.trim_start().starts_with('+') || ham.iter().any(|c| !c.is_ascii_digit() && *c != ' ') {
        return (yeni.to_string(), k);
    }
    let r: Vec<char> = ham
        .iter()
        .filter(|c| c.is_ascii_digit())
        .copied()
        .take(11)
        .collect();
    let gruplar: &[usize] = if r.first() == Some(&'0') {
        &[4, 3, 2, 2]
    } else {
        &[3, 3, 2, 2]
    };
    let mut o = String::new();
    let mut i = 0;
    for g in gruplar {
        if i >= r.len() {
            break;
        }
        if !o.is_empty() {
            o.push(' ');
        }
        o.extend(&r[i..(i + g).min(r.len())]);
        i += g;
    }
    let yer = imlec(&ham, k, &o, |c| c.is_ascii_digit());
    (o, yer)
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
/// Şimdi, "YYYY-AA-GG SS:DD:sn" (UTC+3).
pub fn zaman() -> String {
    let s = simdi() + 3 * 3600;
    let g = s % 86400;
    format!(
        "{} {:02}:{:02}:{:02}",
        gunden((s / 86400) as i64),
        g / 3600,
        g % 3600 / 60,
        g % 60
    )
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
    // 31 Şubat gibi takvimde olmayan günler kabul edilmez.
    Some(format!("{yi:04}-{mi:02}-{di:02}")).filter(|t| gunden(gun(t)) == *t)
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
/// "2026-02" -> "2026-02-28"
pub fn ay_sonu(donem: &str) -> String {
    // Ayın 28'inden 4 gün sonrası hep sonraki aydadır.
    let sonraki = gun_ekle(&format!("{donem}-28"), 4);
    gun_ekle(&format!("{}-01", &sonraki[..7]), -1)
}
pub const AYLAR: [&str; 12] = [
    "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
    "Kasım", "Aralık",
];
/// "2026-02" -> "Şubat 2026"
pub fn ay_adi(donem: &str) -> String {
    let ay = donem
        .get(5..7)
        .and_then(|m| m.parse::<usize>().ok())
        .and_then(|m| AYLAR.get(m.checked_sub(1)?));
    match ay {
        Some(a) => format!("{a} {}", &donem[..4]),
        None => donem.to_string(),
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
        // Tam yol: Windows, adı yalnız verilen programı önce masat.exe'nin klasöründe arar;
        // oraya bırakılmış sahte bir explorer.exe çalışmasın.
        let kok = env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        Command::new(std::path::Path::new(&kok).join("explorer.exe"))
            .arg(p)
            .spawn()
    } else if cfg!(target_os = "macos") {
        Command::new("open").arg(p).spawn()
    } else {
        Command::new("xdg-open").arg(p).spawn()
    };
}

/// Veri klasörünü yalnızca bu kullanıcıya açar (Linux: 700). Windows'ta %APPDATA% zaten kullanıcıya özeldir.
pub fn klasoru_kilitle(d: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700));
    }
    #[cfg(not(unix))]
    let _ = d;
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
