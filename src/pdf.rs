//! Bağımlılıksız PDF üretimi. Yerleşik Helvetica fontu, Türkçe harfler için /Differences kodlaması
//! (128-133 -> Ğ ğ Ş ş İ ı) ve isteğe bağlı JPEG logo (DCTDecode ile olduğu gibi gömülür).
use crate::db::*;
use crate::rapor::Rapor;
use crate::util::*;
use std::io::Write;

const W: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const BORDO: (f64, f64, f64) = (0.64, 0.18, 0.18);
const GRI: (f64, f64, f64) = (0.42, 0.42, 0.45);
const SIYAH: (f64, f64, f64) = (0.1, 0.1, 0.12);
const KIRMIZI: (f64, f64, f64) = (0.75, 0.15, 0.17);

fn cw(c: char) -> f64 {
    (match c {
        'Ğ' => 778,
        'ğ' => 556,
        'Ş' => 667,
        'ş' => 500,
        'İ' => 278,
        'ı' => 278,
        'Ç' => 722,
        'ç' => 500,
        'Ö' => 778,
        'ö' => 556,
        'Ü' => 722,
        'ü' => 556,
        c if (' '..='~').contains(&c) => W[c as usize - 32],
        _ => 556,
    }) as f64
}
pub fn genislik(t: &str, pt: f64, kalin: bool) -> f64 {
    t.chars().map(cw).sum::<f64>() * pt / 1000.0 * if kalin { 1.07 } else { 1.0 }
}
fn kes(t: &str, w: f64, pt: f64, kalin: bool) -> String {
    if genislik(t, pt, kalin) <= w {
        return t.to_string();
    }
    let mut s: String = t.to_string();
    while !s.is_empty() && genislik(&s, pt, kalin) + genislik("..", pt, kalin) > w {
        s.pop();
    }
    s + ".."
}
fn kodla(t: &str) -> Vec<u8> {
    let mut o = vec![];
    for c in t.chars() {
        let b = match c {
            'Ğ' => 128,
            'ğ' => 129,
            'Ş' => 130,
            'ş' => 131,
            'İ' => 132,
            'ı' => 133,
            '·' => 183,
            '–' | '—' => b'-',
            c if (c as u32) < 256 && !(128..160).contains(&(c as u32)) => c as u32 as u8,
            _ => b'?',
        };
        if b == b'(' || b == b')' || b == b'\\' {
            o.push(b'\\');
        }
        o.push(b);
    }
    o
}

struct Jpeg {
    veri: Vec<u8>,
    w: u32,
    h: u32,
    renk: &'static str,
}
fn jpeg_oku(yol: &str) -> Option<Jpeg> {
    let veri = std::fs::read(yol.trim()).ok()?;
    if veri.len() < 4 || veri[0] != 0xFF || veri[1] != 0xD8 {
        return None;
    }
    let mut i = 2;
    while i + 9 < veri.len() {
        if veri[i] != 0xFF {
            i += 1;
            continue;
        }
        let m = veri[i + 1];
        let len = ((veri[i + 2] as usize) << 8) | veri[i + 3] as usize;
        if matches!(m, 0xC0..=0xC2) {
            let h = ((veri[i + 5] as u32) << 8) | veri[i + 6] as u32;
            let w = ((veri[i + 7] as u32) << 8) | veri[i + 8] as u32;
            let renk = match veri[i + 9] {
                1 => "/DeviceGray",
                4 => "/DeviceCMYK",
                _ => "/DeviceRGB",
            };
            return Some(Jpeg { veri, w, h, renk });
        }
        i += 2 + len;
    }
    None
}

pub struct Belge {
    pw: f64,
    ph: f64,
    pub m: f64,
    sayfalar: Vec<Vec<u8>>,
    cur: Vec<u8>,
    pub y: f64,
    logo: Option<Jpeg>,
    alt_bilgi: String,
}

impl Belge {
    pub fn new(yatay: bool, alt_bilgi: &str) -> Belge {
        let (pw, ph) = if yatay {
            (842.0, 595.0)
        } else {
            (595.0, 842.0)
        };
        Belge {
            pw,
            ph,
            m: 36.0,
            sayfalar: vec![],
            cur: vec![],
            y: 36.0,
            logo: None,
            alt_bilgi: alt_bilgi.into(),
        }
    }
    pub fn gnis(&self) -> f64 {
        self.pw - 2.0 * self.m
    }
    fn kapat(&mut self) {
        let n = self.sayfalar.len() + 1;
        let (m, ph, pw) = (self.m, self.ph, self.pw);
        let ab = self.alt_bilgi.clone();
        self.renk(GRI);
        self.yaz_xy(m, ph - 20.0, &ab, 7.5, false, 'L', 0.0);
        self.yaz_xy(
            m,
            ph - 20.0,
            &format!("Sayfa {n}"),
            7.5,
            false,
            'R',
            pw - 2.0 * m,
        );
        let c = std::mem::take(&mut self.cur);
        self.sayfalar.push(c);
        self.y = self.m;
    }
    /// h puntoluk yer yoksa yeni sayfaya geçer; geçtiyse true döner.
    pub fn yer(&mut self, h: f64) -> bool {
        if self.y + h > self.ph - self.m - 10.0 {
            self.kapat();
            true
        } else {
            false
        }
    }
    pub fn renk(&mut self, c: (f64, f64, f64)) {
        let _ = writeln!(self.cur, "{:.2} {:.2} {:.2} rg", c.0, c.1, c.2);
    }
    #[allow(clippy::too_many_arguments)]
    fn yaz_xy(&mut self, x: f64, y: f64, t: &str, pt: f64, kalin: bool, hiza: char, w: f64) {
        let tw = genislik(t, pt, kalin);
        let x = match hiza {
            'R' => x + w - tw,
            'C' => x + (w - tw) / 2.0,
            _ => x,
        };
        let _ = write!(
            self.cur,
            "BT /F{} {} Tf {:.1} {:.1} Td (",
            if kalin { 2 } else { 1 },
            pt,
            x,
            self.ph - y
        );
        self.cur.extend(kodla(t));
        self.cur.extend(b") Tj ET\n");
    }
    /// Geçerli satıra (self.y taban çizgisi) yazar; w > 0 ise metni o genişliğe sığdırır.
    pub fn yaz(&mut self, x: f64, t: &str, pt: f64, kalin: bool, hiza: char, w: f64) {
        let t = if w > 0.0 {
            kes(t, w, pt, kalin)
        } else {
            t.to_string()
        };
        self.yaz_xy(x, self.y, &t, pt, kalin, hiza, w);
    }
    pub fn cizgi(&mut self, x1: f64, x2: f64, y: f64, kalin: f64, gri: f64) {
        let _ = writeln!(
            self.cur,
            "{gri:.2} G {kalin:.2} w {x1:.1} {:.1} m {x2:.1} {:.1} l S",
            self.ph - y,
            self.ph - y
        );
    }
    pub fn dolgu(&mut self, x: f64, y: f64, w: f64, h: f64, c: (f64, f64, f64)) {
        let _ = writeln!(
            self.cur,
            "{:.3} {:.3} {:.3} rg {x:.1} {:.1} {w:.1} {h:.1} re f",
            c.0,
            c.1,
            c.2,
            self.ph - y - h
        );
    }
    /// Logoyu (x, y) sol üst köşesine, en fazla (w, h) kutusuna oranını koruyarak yerleştirir.
    pub fn logo(&mut self, yol: &str, x: f64, y: f64, w: f64, h: f64) -> bool {
        if self.logo.is_none() {
            self.logo = jpeg_oku(yol);
        }
        let Some(j) = &self.logo else { return false };
        let o = (w / j.w as f64).min(h / j.h as f64);
        let (lw, lh) = (j.w as f64 * o, j.h as f64 * o);
        let _ = writeln!(
            self.cur,
            "q {lw:.1} 0 0 {lh:.1} {:.1} {:.1} cm /Im1 Do Q",
            x + w - lw,
            self.ph - y - lh
        );
        true
    }

    /// Satırları sayfalara bölerek tablo çizer; başlık her sayfada tekrarlanır.
    pub fn tablo(
        &mut self,
        kol: &[(String, f64, char)],
        satirlar: &[Vec<String>],
        vurgu: &[u8],
        pt: f64,
    ) {
        let top: f64 = kol.iter().map(|k| k.1).sum();
        let w: Vec<f64> = kol.iter().map(|k| k.1 * self.gnis() / top).collect();
        let rh = pt * 2.0;
        let baslik = |b: &mut Belge| {
            let (m, gnis, y) = (b.m, b.gnis(), b.y);
            b.dolgu(m, y, gnis, rh, (0.97, 0.94, 0.94));
            b.renk(BORDO);
            b.y += rh * 0.66;
            let mut x = m;
            for (k, gw) in kol.iter().zip(&w) {
                b.yaz(x + 4.0, &k.0, pt, true, k.2, gw - 8.0);
                x += gw;
            }
            b.y += rh * 0.34;
            b.cizgi(m, m + gnis, b.y, 0.8, 0.55);
        };
        baslik(self);
        for (i, s) in satirlar.iter().enumerate() {
            // Alt satır (vurgu 3, ör. fatura kalemi): daha alçak, küçük ve gri; metin boş sütunlara taşabilir.
            if vurgu.get(i) == Some(&3) {
                let rh2 = rh * 0.72;
                if self.yer(rh2) {
                    baslik(self);
                }
                let m = self.m;
                self.renk(GRI);
                self.y += rh2 * 0.68;
                let mut x = m;
                for (j, (v, gw)) in s.iter().zip(&w).enumerate() {
                    if !v.is_empty() {
                        let kalan: f64 = w[j..].iter().sum();
                        self.yaz(x + 12.0, v, pt - 1.5, false, 'L', kalan - 16.0);
                        break;
                    }
                    x += gw;
                }
                self.y += rh2 * 0.32;
                continue;
            }
            if self.yer(rh) {
                baslik(self);
            }
            let (m, gnis, y) = (self.m, self.gnis(), self.y);
            if i % 2 == 1 {
                self.dolgu(m, y, gnis, rh, (0.975, 0.975, 0.98));
            }
            self.renk(if vurgu.get(i) == Some(&1) {
                KIRMIZI
            } else {
                SIYAH
            });
            self.y += rh * 0.66;
            let mut x = m;
            for ((v, k), gw) in s.iter().zip(kol).zip(&w) {
                self.yaz(x + 4.0, v, pt, false, k.2, gw - 8.0);
                x += gw;
            }
            self.y += rh * 0.34;
            self.cizgi(m, m + gnis, self.y, 0.3, 0.85);
        }
    }
    /// Sağa yaslı etiket/değer satırları; son satır kalın.
    pub fn ozet(&mut self, satirlar: &[(String, String)], vurgulu_son: bool) {
        let x = self.m + self.gnis() * 0.5;
        let w = self.gnis() * 0.5;
        for (i, (a, b)) in satirlar.iter().enumerate() {
            let son = vurgulu_son && i + 1 == satirlar.len();
            self.yer(16.0);
            self.y += if son { 18.0 } else { 14.0 };
            if son {
                self.cizgi(x, x + w, self.y - 13.0, 0.6, 0.5);
            }
            self.renk(if son { SIYAH } else { GRI });
            self.yaz(x, a, if son { 11.0 } else { 9.0 }, son, 'L', w * 0.55);
            self.renk(SIYAH);
            self.yaz(x, b, if son { 11.0 } else { 9.0 }, son, 'R', w);
        }
    }

    pub fn bitir(mut self) -> Vec<u8> {
        self.kapat();
        let mut objs: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            vec![],
            b"<< /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [128 /Gbreve /gbreve /Scedilla /scedilla /Idotaccent /dotlessi] >>".to_vec(),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding 3 0 R >>".to_vec(),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding 3 0 R >>".to_vec(),
        ];
        let mut xobj = String::new();
        if let Some(j) = &self.logo {
            let mut o = format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace {} /BitsPerComponent 8 /Filter /DCTDecode{} /Length {} >>\nstream\n",
                j.w, j.h, j.renk, if j.renk == "/DeviceCMYK" { " /Decode [1 0 1 0 1 0 1 0]" } else { "" }, j.veri.len()).into_bytes();
            o.extend(&j.veri);
            o.extend(b"\nendstream");
            objs.push(o);
            xobj = format!("/XObject << /Im1 {} 0 R >>", objs.len());
        }
        let mut kids = vec![];
        for ic in &self.sayfalar {
            let pid = objs.len() + 1;
            objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 4 0 R /F2 5 0 R >> {xobj} >> /Contents {} 0 R >>", self.pw, self.ph, pid + 1).into_bytes());
            let mut s = format!("<< /Length {} >>\nstream\n", ic.len()).into_bytes();
            s.extend(ic);
            s.extend(b"\nendstream");
            objs.push(s);
            kids.push(format!("{pid} 0 R"));
        }
        objs[1] = format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            kids.len()
        )
        .into_bytes();
        let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offs = vec![];
        for (i, o) in objs.iter().enumerate() {
            offs.push(out.len());
            out.extend(format!("{} 0 obj\n", i + 1).into_bytes());
            out.extend(o);
            out.extend(b"\nendobj\n");
        }
        let xr = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).into_bytes());
        for o in offs {
            out.extend(format!("{o:010} 00000 n \n").into_bytes());
        }
        out.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xr}\n%%EOF",
                objs.len() + 1
            )
            .into_bytes(),
        );
        out
    }
}

fn vergi(vd: &str, vkn: &str) -> String {
    [
        if vd.is_empty() {
            String::new()
        } else {
            format!("V.D.: {vd}")
        },
        if vkn.is_empty() {
            String::new()
        } else {
            format!("VKN/TCKN: {vkn}")
        },
    ]
    .into_iter()
    .filter(|x| !x.is_empty())
    .collect::<Vec<_>>()
    .join("   ")
}

/// Belgenin sol üstüne firma bilgisini, sağ üstüne logoyu basar.
fn firma_basligi(b: &mut Belge, f: &Firma) {
    let m = b.m;
    let logo =
        !f.logo.trim().is_empty() && b.logo(&f.logo, m + b.gnis() - 130.0, m - 6.0, 130.0, 56.0);
    let w = b.gnis() - if logo { 140.0 } else { 0.0 };
    b.y = m + 10.0;
    b.renk(SIYAH);
    b.yaz(
        m,
        if f.unvan.is_empty() {
            "Firma unvanı (Ayarlar > Firma bilgileri)"
        } else {
            &f.unvan
        },
        12.0,
        true,
        'L',
        w,
    );
    b.renk(GRI);
    for s in [
        f.adres.clone(),
        [f.tel.clone(), f.eposta.clone()]
            .iter()
            .filter(|x| !x.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("  ·  "),
        vergi(&f.vd, &f.vkn),
    ] {
        if !s.is_empty() {
            b.y += 12.0;
            b.yaz(m, &s, 8.5, false, 'L', w);
        }
    }
    b.y = b.y.max(m + 56.0) + 10.0;
    b.cizgi(m, m + b.gnis(), b.y, 0.6, 0.8);
}

pub fn rapor(r: &Rapor, f: &Firma) -> Vec<u8> {
    let mut b = Belge::new(
        r.yatay,
        // Firma adı boşsa alt bilgi "·" ile başlamasın.
        &[f.unvan.as_str(), "Masat ön muhasebe", &tarih(&bugun())]
            .iter()
            .filter(|x| !x.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("  ·  "),
    );
    let m = b.m;
    b.renk(GRI);
    b.yaz(m, &f.unvan, 8.5, false, 'L', b.gnis() * 0.6);
    b.y += 22.0;
    b.renk(BORDO);
    b.yaz(m, &r.baslik, 16.0, true, 'L', 0.0);
    b.y += 14.0;
    b.renk(GRI);
    b.yaz(m, &r.alt, 9.0, false, 'L', b.gnis());
    b.y += 10.0;
    b.tablo(
        &r.kolonlar,
        &r.satirlar,
        &r.vurgu,
        if r.kolonlar.len() > 7 { 8.0 } else { 8.5 },
    );
    if r.satirlar.is_empty() {
        b.y += 18.0;
        b.renk(GRI);
        b.yaz(m, "Bu aralıkta kayıt yok.", 9.0, false, 'L', 0.0);
    }
    b.y += 6.0;
    b.ozet(&r.ozet, true);
    b.bitir()
}

pub fn fatura(fat: &Fatura, v: &Veri) -> Vec<u8> {
    let mut b = Belge::new(
        false,
        "Bu belge bilgi amaçlıdır; e-Fatura / e-Arşiv fatura yerine geçmez.",
    );
    firma_basligi(&mut b, &v.firma);
    let m = b.m;
    let gnis = b.gnis();
    let ust = b.y;
    // Sol: cari bilgisi. Sağ: belge bilgisi.
    b.y = ust + 20.0;
    b.renk(BORDO);
    b.yaz(m, &buyuk(fat.tur.ad()), 17.0, true, 'L', 0.0);
    let c = fat.cari_id.and_then(|i| v.cari(i)).cloned();
    b.y += 22.0;
    b.renk(GRI);
    b.yaz(m, "Sayın", 8.5, false, 'L', 0.0);
    b.y += 13.0;
    b.renk(SIYAH);
    b.yaz(
        m,
        &c.as_ref()
            .map(|c| c.unvan.clone())
            .unwrap_or_else(|| "Peşin satış".into()),
        10.5,
        true,
        'L',
        gnis * 0.55,
    );
    if let Some(c) = &c {
        b.renk(GRI);
        for s in [c.adres.clone(), vergi(&c.vd, &c.vkn), c.tel.clone()] {
            if !s.is_empty() {
                b.y += 12.0;
                b.yaz(m, &s, 8.5, false, 'L', gnis * 0.55);
            }
        }
    }
    let sol_alt = b.y;
    let kx = m + gnis * 0.62;
    let kw = gnis * 0.38;
    b.y = ust + 22.0;
    let odeme = match fat.hesap_id {
        Some(h) => format!("Peşin ({})", v.hesap_ad(h)),
        None => "Açık hesap".into(),
    };
    let mut bilgiler = vec![("Belge no", fat.no.clone()), ("Tarih", tarih(&fat.tarih))];
    // Peşin faturada ve vade takibi kapalıyken vade satırı basılmaz.
    if v.ayar.vade_takibi && fat.hesap_id.is_none() {
        bilgiler.push(("Vade", crate::rapor::fatura_vade(&fat.vade, &fat.tarih)));
    }
    bilgiler.push(("Ödeme", odeme));
    for (a, d) in bilgiler {
        b.y += 15.0;
        b.renk(GRI);
        b.yaz(kx, a, 9.0, false, 'L', 0.0);
        b.renk(SIYAH);
        b.yaz(kx, &d, 9.0, true, 'R', kw);
    }
    b.y = b.y.max(sol_alt) + 22.0;
    let kol: Vec<(String, f64, char)> = [
        ("#", 5.0, 'C'),
        ("Kod", 12.0, 'L'),
        ("Ürün / hizmet", 40.0, 'L'),
        ("Miktar", 15.0, 'R'),
        ("Birim fiyat", 16.0, 'R'),
        ("İsk.", 8.0, 'R'),
        ("KDV", 8.0, 'R'),
        ("Tutar", 18.0, 'R'),
    ]
    .iter()
    .map(|k| (k.0.to_string(), k.1, k.2))
    .collect();
    let satirlar: Vec<Vec<String>> = fat
        .satirlar
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let u = v.urun(s.urun_id);
            vec![
                (i + 1).to_string(),
                u.map(|u| u.kod.clone()).unwrap_or_default(),
                v.urun_ad(s.urun_id),
                format!(
                    "{} {}",
                    miktar(s.miktar),
                    u.map(|u| kb(&u.birim)).unwrap_or_default()
                ),
                para(s.fiyat),
                if s.isk > 0.0 {
                    format!("%{}", tr(s.isk, 3))
                } else {
                    String::new()
                },
                format!("%{}", tr(s.kdv, 3)),
                para(s.net()),
            ]
        })
        .collect();
    b.tablo(&kol, &satirlar, &[], 9.0);
    let brut: f64 = fat.satirlar.iter().map(|s| s.miktar * s.fiyat).sum();
    let mut oz = vec![("Ara toplam".to_string(), para(brut))];
    if brut - fat.ara() > 0.005 {
        oz.push(("İskonto".into(), format!("-{}", para(brut - fat.ara()))));
        oz.push(("Net tutar".into(), para(fat.ara())));
    }
    let mut oranlar: std::collections::BTreeMap<i64, f64> = Default::default();
    for s in &fat.satirlar {
        *oranlar.entry(s.kdv.round() as i64).or_default() += s.kdv_tutar();
    }
    for (o, k) in oranlar {
        if o > 0 {
            oz.push((format!("KDV %{o}"), para(k)));
        }
    }
    oz.push(("Genel toplam".into(), format!("{} TL", para(fat.toplam()))));
    b.y += 4.0;
    b.ozet(&oz, true);
    b.y += 24.0;
    b.renk(GRI);
    if !fat.aciklama.is_empty() {
        b.yer(14.0);
        b.yaz(
            m,
            &format!("Açıklama: {}", fat.aciklama),
            9.0,
            false,
            'L',
            gnis,
        );
        b.y += 13.0;
    }
    if !v.firma.iban.is_empty() {
        b.yer(14.0);
        b.yaz(m, &format!("IBAN: {}", v.firma.iban), 9.0, false, 'L', gnis);
    }
    b.bitir()
}

pub fn makbuz(x: &Fin, v: &Veri) -> Vec<u8> {
    let mut b = Belge::new(false, "Masat ön muhasebe");
    firma_basligi(&mut b, &v.firma);
    let (m, gnis) = (b.m, b.gnis());
    b.y += 30.0;
    b.renk(BORDO);
    b.yaz(
        m,
        &format!(
            "{} MAKBUZU",
            if x.tur == "Tahsilat" {
                "TAHSİLAT"
            } else {
                "TEDİYE"
            }
        ),
        17.0,
        true,
        'L',
        0.0,
    );
    b.y += 14.0;
    for (a, d) in [
        (
            "Makbuz no",
            format!(
                "{}-{}",
                if x.tur == "Tahsilat" { "THS" } else { "TDY" },
                x.id
            ),
        ),
        ("Tarih", tarih(&x.tarih)),
        (
            if x.tur == "Tahsilat" {
                "Ödeyen"
            } else {
                "Ödenen"
            },
            v.cari_ad(x.cari_id),
        ),
        ("Kasa / banka", v.hesap_ad(x.hesap_id)),
        ("Açıklama", x.aciklama.clone()),
    ] {
        b.y += 20.0;
        b.renk(GRI);
        b.yaz(m, a, 10.0, false, 'L', 0.0);
        b.renk(SIYAH);
        b.yaz(m + 110.0, &d, 10.0, a != "Açıklama", 'L', gnis - 110.0);
        b.cizgi(m + 110.0, m + gnis, b.y + 5.0, 0.3, 0.85);
    }
    b.y += 40.0;
    b.dolgu(m, b.y - 22.0, gnis, 36.0, (0.97, 0.94, 0.94));
    b.renk(GRI);
    b.yaz(m + 12.0, "Tutar", 11.0, false, 'L', 0.0);
    b.renk(BORDO);
    b.yaz(
        m,
        &format!("{} TL", para(x.tutar)),
        18.0,
        true,
        'R',
        gnis - 12.0,
    );
    b.y += 90.0;
    b.renk(GRI);
    b.cizgi(m, m + 180.0, b.y - 12.0, 0.5, 0.6);
    b.cizgi(m + gnis - 180.0, m + gnis, b.y - 12.0, 0.5, 0.6);
    b.yaz(m, "Teslim eden", 9.0, false, 'C', 180.0);
    b.yaz(m + gnis - 180.0, "Teslim alan", 9.0, false, 'C', 180.0);
    b.bitir()
}
