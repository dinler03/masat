// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
//! Raporlar. Her rapor tek bir `Rapor` üretir; aynı yapı hem ekrandaki tabloyla hem PDF'le gösterilir.
use crate::db::*;
use crate::hesap::*;
use crate::util::*;
use std::collections::HashMap;

#[derive(Clone, Default)]
pub struct Rapor {
    pub baslik: String,
    pub alt: String,
    /// (başlık, göreli genişlik, hizalama 'L' | 'R' | 'C')
    pub kolonlar: Vec<(String, f64, char)>,
    pub satirlar: Vec<Vec<String>>,
    /// Satır vurgusu: 0 yok, 1 kırmızı (uyarı/zarar), 2 yeşil, 3 alt satır (fatura kalemi: küçük ve soluk yazılır).
    pub vurgu: Vec<u8>,
    pub ozet: Vec<(String, String)>,
    pub yatay: bool,
    /// Cari ekstresinin son bakiyesi (+ cari bize borçlu). Varsa ekranda bakiyeler renklenir.
    pub bakiye: Option<f64>,
}
impl Rapor {
    /// Ekranda yer açmak için adı verilen sütunları kaldırır (PDF'te tam hali kullanılır).
    pub fn sutun_cikar(&self, adlar: &[&str]) -> Rapor {
        let mut r = self.clone();
        let sil: Vec<usize> = r
            .kolonlar
            .iter()
            .enumerate()
            .filter(|(_, k)| adlar.contains(&k.0.as_str()))
            .map(|(i, _)| i)
            .rev()
            .collect();
        for i in sil {
            r.kolonlar.remove(i);
            for s in &mut r.satirlar {
                if i < s.len() {
                    s.remove(i);
                }
            }
        }
        r
    }
    fn yeni(baslik: &str, alt: String, kol: &[(&str, f64, char)]) -> Rapor {
        Rapor {
            baslik: baslik.into(),
            alt,
            kolonlar: kol.iter().map(|k| (k.0.to_string(), k.1, k.2)).collect(),
            yatay: kol.len() > 6,
            ..Default::default()
        }
    }
    fn ekle(&mut self, s: Vec<String>, v: u8) {
        self.satirlar.push(s);
        self.vurgu.push(v);
    }
    fn ozet(&mut self, a: &str, b: String) {
        self.ozet.push((a.into(), b));
    }
}
pub fn aralik_metni(bas: &str, bit: &str) -> String {
    format!(
        "{} - {}",
        if bas.is_empty() {
            "Başlangıç".into()
        } else {
            tarih(bas)
        },
        if bit.is_empty() {
            tarih(&bugun())
        } else {
            tarih(bit)
        }
    )
}

/// Faturanın ekstredeki vade metni: boş vade "Belirsiz", fatura tarihine eşit vade "Yok".
pub fn fatura_vade(vade: &str, tarih_: &str) -> String {
    if vade.is_empty() {
        "Belirsiz".into()
    } else if vade == tarih_ {
        "Yok".into()
    } else {
        tarih(vade)
    }
}
/// Bir fatura kaleminin tek satırlık açıklaması: "Dana but · 25 kg × 560,00 · %1 KDV = 14.000,00".
pub fn kalem_metni(v: &Veri, s: &Satir) -> String {
    let u = v.urun(s.urun_id);
    let isk = if s.isk > 0.0 {
        format!(" · %{} isk.", tr(s.isk, 3))
    } else {
        String::new()
    };
    format!(
        "{} · {} {} × {}{} · %{} KDV = {}",
        v.urun_ad(s.urun_id),
        miktar(s.miktar),
        u.map(|u| kb(&u.birim)).unwrap_or_default(),
        para(s.fiyat),
        isk,
        tr(s.kdv, 3),
        para(s.net())
    )
}

/// Cari hesap ekstresi. kalemler: faturaların altına kalemlerini küçük satırlar olarak ekler.
pub fn cari_ekstre(v: &Veri, cid: i64, bas: &str, bit: &str, kalemler: bool) -> Rapor {
    let c = v.cari(cid).cloned().unwrap_or_default();
    let mut r = Rapor::yeni(
        "Cari hesap ekstresi",
        format!("{} | {}", c.unvan, aralik_metni(bas, bit)),
        &[
            ("Tarih", 16.0, 'L'),
            ("Belge", 16.0, 'L'),
            ("Açıklama", 46.0, 'L'),
            ("Vade", 15.0, 'L'),
            ("Borç", 19.0, 'R'),
            ("Alacak", 19.0, 'R'),
            ("Bakiye", 21.0, 'R'),
        ],
    );
    r.yatay = false;
    let devir_satiri = |b: f64| {
        let mut s = vec![String::new(); 7];
        s[0] = tarih(bas);
        s[2] = "Devreden bakiye".into();
        s[6] = para(b);
        s
    };
    let mut b = 0.0;
    let mut devreden = 0.0;
    let (mut borc, mut alacak) = (0.0, 0.0);
    for o in cari_olaylar(v, cid) {
        if !bas.is_empty() && o.tarih.as_str() < bas {
            b += o.tutar;
            devreden = b;
            continue;
        }
        if !aralikta(&o.tarih, "", bit) {
            continue;
        }
        if r.satirlar.is_empty() && devreden != 0.0 {
            r.ekle(devir_satiri(devreden), 0);
        }
        b += o.tutar;
        if o.tutar > 0.0 {
            borc += o.tutar
        } else {
            alacak -= o.tutar
        }
        let fatura = o
            .fatura_id
            .and_then(|id| v.faturalar.iter().find(|f| f.id == id));
        r.ekle(
            vec![
                tarih(&o.tarih),
                o.belge,
                o.aciklama,
                fatura
                    .map(|f| fatura_vade(&f.vade, &f.tarih))
                    .unwrap_or_default(),
                if o.tutar > 0.0 {
                    para(o.tutar)
                } else {
                    String::new()
                },
                if o.tutar < 0.0 {
                    para(-o.tutar)
                } else {
                    String::new()
                },
                para(b),
            ],
            0,
        );
        if let Some(f) = fatura.filter(|_| kalemler) {
            for s in &f.satirlar {
                let bos = String::new;
                r.ekle(
                    vec![bos(), bos(), kalem_metni(v, s), bos(), bos(), bos(), bos()],
                    3,
                );
            }
        }
    }
    if devreden.abs() > 0.005 {
        if r.satirlar.is_empty() {
            r.ekle(devir_satiri(devreden), 0);
        }
        r.ozet("Devreden bakiye", para(devreden));
    }
    r.ozet("Toplam borç", para(borc));
    r.ozet("Toplam alacak", para(alacak));
    r.ozet(
        "Bakiye",
        format!(
            "{} TL ({})",
            para(b.abs()),
            if b > 0.005 {
                "cari bize borçlu"
            } else if b < -0.005 {
                "biz borçluyuz"
            } else {
                "kapalı"
            }
        ),
    );
    r.bakiye = Some(b);
    r
}

/// Ekstre PDF'inin verisi (cari veya kasa/banka). Tutarlar ekrandaki ekstreyle aynı olaylardan gelir.
#[derive(Default)]
pub struct Ekstre {
    pub baslik: String,
    pub donem: String,
    /// Kime ait: üst etiket, ad ve altındaki bilgi satırları.
    pub kime: (String, String, Vec<String>),
    /// Üstteki kutu: etiket ve varsa vadesi geçen tutar.
    pub kutu: String,
    pub geciken: f64,
    /// Sütun adları: belge, artış, azalış.
    pub kolonlar: [&'static str; 3],
    pub vadeli: bool,
    /// true: bakiye "B" / "A" ekiyle yazılır; false: eksi işaretiyle.
    pub borc_alacak: bool,
    pub devir_adi: &'static str,
    pub devreden: f64,
    pub artis: f64,
    pub azalis: f64,
    pub bakiye: f64,
    pub satirlar: Vec<EkstreSatir>,
    pub notlar: Vec<String>,
}
#[derive(Default)]
pub struct EkstreSatir {
    pub tarih: String,
    pub belge: String,
    pub aciklama: String,
    pub vade: String,
    pub tutar: f64,
    pub bakiye: f64,
    /// Fatura kalemleri ve KDV: ad, miktar ve fiyat, tutar. Toplamları faturanın tutarını verir.
    pub kalemler: Vec<[String; 3]>,
}
impl Ekstre {
    fn isle(&mut self, s: EkstreSatir, devreden: bool) {
        self.bakiye += s.tutar;
        if devreden {
            self.devreden = self.bakiye;
            return;
        }
        if s.tutar > 0.0 {
            self.artis += s.tutar;
        } else {
            self.azalis -= s.tutar;
        }
        self.satirlar.push(EkstreSatir {
            bakiye: self.bakiye,
            ..s
        });
    }
    /// Başlangıç seçilmediyse dönem ilk hareketin tarihinden başlar.
    fn donem_yaz(&mut self, bas: &str, bit: &str) {
        let son = tarih(if bit.is_empty() { bugun() } else { bit.into() }.as_str());
        let ilk = if bas.is_empty() {
            self.satirlar.first().map(|s| s.tarih.clone())
        } else {
            Some(tarih(bas))
        };
        self.donem = match ilk {
            Some(i) if i != son => format!("{i} - {son} dönemi"),
            _ => son,
        };
    }
}
fn fatura_kalemleri(v: &Veri, f: &Fatura) -> Vec<[String; 3]> {
    let mut k: Vec<[String; 3]> = f
        .satirlar
        .iter()
        .map(|s| {
            let birim = v.urun(s.urun_id).map(|u| kb(&u.birim)).unwrap_or_default();
            let isk = if s.isk > 0.0 {
                format!(" (%{} isk.)", tr(s.isk, 3))
            } else {
                String::new()
            };
            [
                v.urun_ad(s.urun_id),
                format!("{} {birim} × {}{isk}", miktar(s.miktar), para(s.fiyat)),
                para(s.net()),
            ]
        })
        .collect();
    if f.kdv().abs() > 0.005 {
        k.push(["KDV".into(), String::new(), para(f.kdv())]);
    }
    k
}
/// Cariye gönderilecek ekstre: ifadeler alıcının gözünden yazılır ("borcunuz", "alacağınız").
pub fn cari_ekstre_pdf(v: &Veri, cid: i64, bas: &str, bit: &str, kalemler: bool) -> Ekstre {
    let c = v.cari(cid).cloned().unwrap_or_default();
    let mut e = Ekstre {
        baslik: "Cari hesap ekstresi".into(),
        kolonlar: ["Belge", "Borç", "Alacak"],
        vadeli: v.ayar.vade_takibi,
        borc_alacak: true,
        devir_adi: "Devreden bakiye",
        ..Default::default()
    };
    for o in cari_olaylar(v, cid) {
        if !aralikta(&o.tarih, "", bit) {
            continue;
        }
        let f = o
            .fatura_id
            .and_then(|id| v.faturalar.iter().find(|f| f.id == id));
        let once = !bas.is_empty() && o.tarih.as_str() < bas;
        e.isle(
            EkstreSatir {
                tarih: tarih(&o.tarih),
                belge: o.belge,
                aciklama: o.aciklama,
                vade: f
                    .map(|f| fatura_vade(&f.vade, &f.tarih))
                    .unwrap_or_default(),
                tutar: o.tutar,
                kalemler: f
                    .filter(|_| kalemler)
                    .map(|f| fatura_kalemleri(v, f))
                    .unwrap_or_default(),
                ..Default::default()
            },
            once,
        );
    }
    e.donem_yaz(bas, bit);
    let b = bugun();
    let gun = tarih(if bit.is_empty() { &b } else { bit });
    e.kutu = if e.bakiye > 0.005 {
        format!("{gun} itibarıyla borcunuz")
    } else if e.bakiye < -0.005 {
        format!("{gun} itibarıyla alacağınız")
    } else {
        format!("{gun} itibarıyla bakiyeniz")
    };
    // Gecikme bugüne göre hesaplanır; geçmiş bir tarihte biten ekstrede yazılmaz.
    if v.ayar.vade_takibi && e.bakiye > 0.005 && (bit.is_empty() || bit >= b.as_str()) {
        e.geciken = acik_kalemler(v, cid)
            .iter()
            .filter(|k| k.alacak && gecikme(&k.vade) > 0)
            .map(|k| k.kalan)
            .sum();
    }
    let vergi = [("V.D.: ", &c.vd), ("VKN/TCKN: ", &c.vkn)]
        .iter()
        .filter(|x| !x.1.is_empty())
        .map(|x| format!("{}{}", x.0, x.1))
        .collect::<Vec<_>>()
        .join(", ");
    e.kime = ("Sayın".into(), c.unvan, vec![c.adres, vergi, c.tel]);
    e.notlar
        .push("B: borcunuz, A: alacağınız. Tutarlar TL'dir.".into());
    if e.bakiye > 0.005 && !v.firma.iban.is_empty() {
        e.notlar
            .push(format!("Ödemeleriniz için IBAN: {}", v.firma.iban));
    }
    e.notlar
        .push("Kayıtlarınızla fark varsa lütfen bize bildirin.".into());
    e
}
pub fn hesap_ekstre_pdf(v: &Veri, hid: i64, bas: &str, bit: &str) -> Ekstre {
    let h = v.hesap(hid).cloned().unwrap_or_default();
    let mut e = Ekstre {
        baslik: "Hesap ekstresi".into(),
        kolonlar: ["İşlem", "Giriş", "Çıkış"],
        devir_adi: if bas.is_empty() {
            "Açılış bakiyesi"
        } else {
            "Devreden bakiye"
        },
        devreden: h.acilis,
        bakiye: h.acilis,
        ..Default::default()
    };
    for o in hesap_olaylar(v, hid) {
        if !aralikta(&o.tarih, "", bit) {
            continue;
        }
        let once = !bas.is_empty() && o.tarih.as_str() < bas;
        e.isle(
            EkstreSatir {
                tarih: tarih(&o.tarih),
                belge: o.tur,
                aciklama: o.aciklama,
                tutar: o.tutar,
                ..Default::default()
            },
            once,
        );
    }
    e.donem_yaz(bas, bit);
    let b = bugun();
    e.kutu = format!(
        "{} itibarıyla bakiye",
        tarih(if bit.is_empty() { &b } else { bit })
    );
    e.kime = (h.tur, h.ad, vec![h.iban]);
    e.notlar.push("Tutarlar TL'dir.".into());
    e
}

/// Personele verilecek ekstre, personelin gözünden: + personel bize borçlu (B), - alacaklı (A).
pub fn personel_ekstre_pdf(v: &Veri, pid: i64, bas: &str, bit: &str) -> Ekstre {
    let p = v.personel(pid).cloned().unwrap_or_default();
    let mut e = Ekstre {
        baslik: "Personel ekstresi".into(),
        kolonlar: ["İşlem", "Borç", "Alacak"],
        borc_alacak: true,
        devir_adi: "Devreden bakiye",
        ..Default::default()
    };
    let olaylar = personel_olaylar(v, pid);
    // Ay bitmeden yazılan maaşın tarihi ayın sonudur; ekstre o günü de kapsar.
    let son = match olaylar.last() {
        _ if !bit.is_empty() => bit.to_string(),
        Some(o) => o.tarih.clone().max(bugun()),
        None => bugun(),
    };
    for o in olaylar {
        if !aralikta(&o.tarih, "", bit) {
            continue;
        }
        let once = !bas.is_empty() && o.tarih.as_str() < bas;
        e.isle(
            EkstreSatir {
                tarih: tarih(&o.tarih),
                belge: o.tur,
                aciklama: o.aciklama,
                tutar: -o.tutar,
                ..Default::default()
            },
            once,
        );
    }
    e.donem_yaz(bas, &son);
    e.kutu = format!(
        "{} itibarıyla {}",
        tarih(&son),
        if e.bakiye > 0.005 {
            "borcunuz"
        } else if e.bakiye < -0.005 {
            "alacağınız"
        } else {
            "bakiyeniz"
        }
    );
    e.kime = ("Sayın".into(), p.ad, vec![p.gorev, p.tel, p.iban]);
    e.notlar
        .push("B: borcunuz, A: alacağınız. Tutarlar TL'dir.".into());
    e.notlar
        .push("Bu belge bilgi amaçlıdır, ücret bordrosu yerine geçmez.".into());
    e
}
pub fn stok_ekstre(v: &Veri, urun: Option<i64>, bas: &str, bit: &str) -> Rapor {
    let ad = urun
        .map(|u| v.urun_ad(u))
        .unwrap_or_else(|| "Tüm ürünler".into());
    let mut r = Rapor::yeni(
        "Stok hareket dökümü",
        format!("{ad} | {}", aralik_metni(bas, bit)),
        &[
            ("Tarih", 19.0, 'L'),
            ("Belge", 16.0, 'L'),
            ("Ürün", 32.0, 'L'),
            ("İşlem", 15.0, 'L'),
            ("Cari / açıklama", 36.0, 'L'),
            ("Giriş", 18.0, 'R'),
            ("Çıkış", 18.0, 'R'),
            ("Birim fiyat", 18.0, 'R'),
            ("Kalan", 18.0, 'R'),
        ],
    );
    let mut kalan: HashMap<i64, f64> = HashMap::new();
    for o in stok_olaylar(v) {
        let k = kalan.entry(o.urun_id).or_insert(0.0);
        *k += o.miktar;
        if urun.is_some_and(|u| u != o.urun_id) || !aralikta(&o.tarih, bas, bit) {
            continue;
        }
        let b = v.urun(o.urun_id).map(|u| kb(&u.birim)).unwrap_or_default();
        r.ekle(
            vec![
                tarih(&o.tarih),
                o.belge,
                v.urun_ad(o.urun_id),
                o.tur.into(),
                o.cari,
                if o.miktar > 0.0 {
                    format!("{} {b}", miktar(o.miktar))
                } else {
                    String::new()
                },
                if o.miktar < 0.0 {
                    format!("{} {b}", miktar(-o.miktar))
                } else {
                    String::new()
                },
                para(o.birim_fiyat),
                miktar(*k),
            ],
            0,
        );
    }
    r
}

pub fn stok_durum(v: &Veri, oz: &Ozet) -> Rapor {
    let mut r = Rapor::yeni(
        "Stok durum raporu",
        tarih(&bugun()),
        &[
            ("Kod", 12.0, 'L'),
            ("Ürün", 36.0, 'L'),
            ("Kategori", 18.0, 'L'),
            ("Mevcut", 18.0, 'R'),
            ("Minimum", 14.0, 'R'),
            ("Ort. maliyet", 18.0, 'R'),
            ("Satış fiyatı", 18.0, 'R'),
            ("Stok değeri", 20.0, 'R'),
        ],
    );
    let mut top = 0.0;
    for u in &v.urunler {
        let m = oz.miktar(u.id);
        top += oz.deger(u.id);
        r.ekle(
            vec![
                u.kod.clone(),
                u.ad.clone(),
                u.kategori.clone(),
                format!("{} {}", miktar(m), kb(&u.birim)),
                miktar(u.min_stok),
                para(oz.ort(u.id)),
                para(u.satis),
                para(oz.deger(u.id)),
            ],
            if u.min_stok > 0.0 && m <= u.min_stok {
                1
            } else {
                0
            },
        );
    }
    r.ozet("Toplam stok değeri (maliyet)", format!("{} TL", para(top)));
    r
}

pub fn hesap_ekstre(v: &Veri, hid: i64, bas: &str, bit: &str) -> Rapor {
    let h = v.hesap(hid).cloned().unwrap_or_default();
    let mut r = Rapor::yeni(
        "Kasa / banka hareketleri",
        format!("{} | {}", h.ad, aralik_metni(bas, bit)),
        &[
            ("Tarih", 16.0, 'C'),
            ("İşlem", 16.0, 'C'),
            ("Açıklama", 50.0, 'L'),
            ("Giriş", 20.0, 'R'),
            ("Çıkış", 20.0, 'R'),
            ("Bakiye", 22.0, 'R'),
        ],
    );
    let mut b = h.acilis;
    let (mut gir, mut cik) = (0.0, 0.0);
    r.ekle(
        vec![
            String::new(),
            String::new(),
            "Açılış bakiyesi".into(),
            String::new(),
            String::new(),
            para(b),
        ],
        0,
    );
    for o in hesap_olaylar(v, hid) {
        if !bas.is_empty() && o.tarih.as_str() < bas {
            b += o.tutar;
            r.satirlar[0][5] = para(b);
            r.satirlar[0][2] = "Devreden bakiye".into();
            continue;
        }
        if !aralikta(&o.tarih, "", bit) {
            continue;
        }
        b += o.tutar;
        if o.tutar > 0.0 {
            gir += o.tutar
        } else {
            cik -= o.tutar
        }
        r.ekle(
            vec![
                tarih(&o.tarih),
                o.tur,
                o.aciklama,
                if o.tutar > 0.0 {
                    para(o.tutar)
                } else {
                    String::new()
                },
                if o.tutar < 0.0 {
                    para(-o.tutar)
                } else {
                    String::new()
                },
                para(b),
            ],
            0,
        );
    }
    r.ozet("Toplam giriş", para(gir));
    r.ozet("Toplam çıkış", para(cik));
    r.ozet("Bakiye", format!("{} TL", para(b)));
    r
}

#[derive(Clone)]
pub struct KarOzet {
    pub ciro: f64,
    pub maliyet: f64,
    pub gider: f64,
}
impl KarOzet {
    pub fn brut(&self) -> f64 {
        self.ciro - self.maliyet
    }
    pub fn net(&self) -> f64 {
        self.brut() - self.gider
    }
}
pub fn kar_zarar(v: &Veri, bas: &str, bit: &str) -> (Rapor, KarOzet) {
    let mut r = Rapor::yeni(
        "Kâr / zarar raporu",
        format!(
            "{} | Maliyet: hareketli ortalama, tutarlar KDV hariç",
            aralik_metni(bas, bit)
        ),
        &[
            ("Ürün", 40.0, 'L'),
            ("Satılan", 20.0, 'R'),
            ("Satış (net)", 22.0, 'R'),
            ("Maliyet", 22.0, 'R'),
            ("Kâr / zarar", 22.0, 'R'),
            ("Marj (%)", 12.0, 'R'),
        ],
    );
    let (_, kar) = maliyet(v, bas, bit);
    let mut ks: Vec<&KarSatir> = kar.values().collect();
    // Eşit kârlı ürünler her seferinde aynı sırada çıksın diye ad ve kimlik de sıralamaya katılır
    // (kaynak HashMap'in sırası her hesaplamada değişir; yoksa tablo titrer).
    ks.sort_by(|a, b| {
        (b.ciro - b.maliyet)
            .total_cmp(&(a.ciro - a.maliyet))
            .then_with(|| v.urun_ad(a.urun_id).cmp(&v.urun_ad(b.urun_id)))
            .then(a.urun_id.cmp(&b.urun_id))
    });
    let (mut ciro, mut mal) = (0.0, 0.0);
    for k in ks {
        let u = v.urun(k.urun_id);
        let kz = k.ciro - k.maliyet;
        ciro += k.ciro;
        mal += k.maliyet;
        r.ekle(
            vec![
                v.urun_ad(k.urun_id),
                format!(
                    "{} {}",
                    miktar(k.miktar),
                    u.map(|u| kb(&u.birim)).unwrap_or_default()
                ),
                para(k.ciro),
                para(k.maliyet),
                para(kz),
                if k.ciro.abs() > 0.005 {
                    tr(kz / k.ciro * 100.0, 1)
                } else {
                    "-".into()
                },
            ],
            if kz < 0.0 { 1 } else { 0 },
        );
    }
    let gider: f64 = v
        .giderler
        .iter()
        .filter(|g| aralikta(&g.tarih, bas, bit))
        .map(|g| g.tutar - g.kdv_tutar())
        .sum::<f64>()
        + maas_gideri(v, bas, bit).1;
    let o = KarOzet {
        ciro,
        maliyet: mal,
        gider,
    };
    r.ozet("Net satış", para(o.ciro));
    r.ozet("Satılan malın maliyeti", para(o.maliyet));
    r.ozet("Brüt kâr / zarar", para(o.brut()));
    r.ozet("Giderler (KDV hariç)", para(o.gider));
    r.ozet("Net kâr / zarar", format!("{} TL", para(o.net())));
    (r, o)
}

pub fn kdv_raporu(v: &Veri, bas: &str, bit: &str) -> Rapor {
    let (hes, ind) = kdv(v, bas, bit);
    let mut r = Rapor::yeni(
        "KDV raporu",
        aralik_metni(bas, bit),
        &[
            ("Taraf", 30.0, 'L'),
            ("KDV oranı", 16.0, 'C'),
            ("Matrah", 24.0, 'R'),
            ("KDV", 24.0, 'R'),
        ],
    );
    let (mut th, mut ti) = (0.0, 0.0);
    for (o, (m, k)) in &hes {
        th += k;
        r.ekle(
            vec![
                "Hesaplanan (satış)".into(),
                format!("%{o}"),
                para(*m),
                para(*k),
            ],
            0,
        );
    }
    for (o, (m, k)) in &ind {
        ti += k;
        r.ekle(
            vec![
                "İndirilecek (alış, gider)".into(),
                format!("%{o}"),
                para(*m),
                para(*k),
            ],
            0,
        );
    }
    r.ozet("Hesaplanan KDV", para(th));
    r.ozet("İndirilecek KDV", para(ti));
    let f = th - ti;
    r.ozet(
        if f >= 0.0 {
            "Ödenecek KDV"
        } else {
            "Devreden KDV"
        },
        format!("{} TL", para(f.abs())),
    );
    r
}

pub fn satis_urun(v: &Veri, bas: &str, bit: &str) -> Rapor {
    let mut r = Rapor::yeni(
        "Ürün bazında satışlar",
        format!(
            "{} | İadeler düşülmüştür, KDV hariç",
            aralik_metni(bas, bit)
        ),
        &[
            ("Ürün", 44.0, 'L'),
            ("Miktar", 22.0, 'R'),
            ("Ort. fiyat", 20.0, 'R'),
            ("Tutar", 24.0, 'R'),
            ("Pay (%)", 12.0, 'R'),
        ],
    );
    let mut m: HashMap<i64, (f64, f64)> = HashMap::new();
    for f in v
        .faturalar
        .iter()
        .filter(|f| matches!(f.tur, Tur::Satis | Tur::SatisIade) && aralikta(&f.tarih, bas, bit))
    {
        let y = if f.tur == Tur::Satis { 1.0 } else { -1.0 };
        for s in &f.satirlar {
            let e = m.entry(s.urun_id).or_default();
            e.0 += y * s.miktar;
            e.1 += y * s.net();
        }
    }
    let top: f64 = m.values().map(|x| x.1).sum();
    let mut l: Vec<_> = m.into_iter().collect();
    l.sort_by(|a, b| {
        b.1.1
            .total_cmp(&a.1.1)
            .then_with(|| v.urun_ad(a.0).cmp(&v.urun_ad(b.0)))
            .then(a.0.cmp(&b.0))
    });
    for (u, (q, t)) in l {
        let b = v.urun(u).map(|u| kb(&u.birim)).unwrap_or_default();
        r.ekle(
            vec![
                v.urun_ad(u),
                format!("{} {b}", miktar(q)),
                para(if q != 0.0 { t / q } else { 0.0 }),
                para(t),
                if top != 0.0 {
                    tr(t / top * 100.0, 1)
                } else {
                    "-".into()
                },
            ],
            0,
        );
    }
    r.ozet("Toplam net satış", format!("{} TL", para(top)));
    r
}

pub fn satis_cari(v: &Veri, bas: &str, bit: &str) -> Rapor {
    let mut r = Rapor::yeni(
        "Cari bazında satışlar",
        format!(
            "{} | KDV dahil, iadeler düşülmüştür",
            aralik_metni(bas, bit)
        ),
        &[
            ("Cari", 50.0, 'L'),
            ("Fatura sayısı", 16.0, 'R'),
            ("Tutar", 24.0, 'R'),
            ("Pay (%)", 12.0, 'R'),
        ],
    );
    let mut m: HashMap<Option<i64>, (u32, f64)> = HashMap::new();
    for f in v
        .faturalar
        .iter()
        .filter(|f| matches!(f.tur, Tur::Satis | Tur::SatisIade) && aralikta(&f.tarih, bas, bit))
    {
        let e = m.entry(f.cari_id).or_default();
        if f.tur == Tur::Satis {
            e.0 += 1;
            e.1 += f.toplam();
        } else {
            e.1 -= f.toplam();
        }
    }
    let top: f64 = m.values().map(|x| x.1).sum();
    let mut l: Vec<_> = m.into_iter().collect();
    l.sort_by(|a, b| {
        b.1.1
            .total_cmp(&a.1.1)
            .then_with(|| v.cari_ad(a.0).cmp(&v.cari_ad(b.0)))
            .then(a.0.cmp(&b.0))
    });
    for (c, (n, t)) in l {
        r.ekle(
            vec![
                v.cari_ad(c),
                n.to_string(),
                para(t),
                if top != 0.0 {
                    tr(t / top * 100.0, 1)
                } else {
                    "-".into()
                },
            ],
            0,
        );
    }
    r.ozet("Toplam", format!("{} TL", para(top)));
    r
}

/// Vadesi geçen alacak ve borçların gün aralıklarına göre dağılımı.
pub fn yaslandirma(v: &Veri, alacak: bool) -> Rapor {
    let mut r = Rapor::yeni(
        if alacak {
            "Alacak yaşlandırma raporu"
        } else {
            "Borç yaşlandırma raporu"
        },
        tarih(&bugun()),
        &[
            ("Cari", 34.0, 'L'),
            ("Vadesi belirsiz", 16.0, 'R'),
            ("Vadesi gelmemiş", 16.0, 'R'),
            ("0-30 gün", 15.0, 'R'),
            ("31-60 gün", 15.0, 'R'),
            ("61-90 gün", 15.0, 'R'),
            ("90+ gün", 15.0, 'R'),
            ("Toplam", 17.0, 'R'),
        ],
    );
    let mut top = [0.0; 7];
    for c in &v.cariler {
        let mut k = [0.0; 7];
        for a in acik_kalemler(v, c.id).iter().filter(|a| a.alacak == alacak) {
            let i = if !vadeli(&a.vade) {
                0
            } else {
                match gecikme(&a.vade) {
                    g if g <= 0 => 1,
                    1..=30 => 2,
                    31..=60 => 3,
                    61..=90 => 4,
                    _ => 5,
                }
            };
            k[i] += a.kalan;
            k[6] += a.kalan;
        }
        if k[6] < 0.005 {
            continue;
        }
        for i in 0..7 {
            top[i] += k[i];
        }
        let mut s = vec![c.unvan.clone()];
        s.extend(
            k.iter()
                .map(|x| if *x > 0.005 { para(*x) } else { String::new() }),
        );
        r.ekle(s, if k[4] + k[5] > 0.005 { 1 } else { 0 });
    }
    let mut s = vec!["Toplam".to_string()];
    s.extend(top.iter().map(|x| para(*x)));
    r.ekle(s, 0);
    r
}

/// Çek ve senetler. alinan: Some(true) alınan, Some(false) verilen, None hepsi. acik: yalnız bekleyenler.
pub fn evrak_listesi(v: &Veri, alinan: Option<bool>, acik: bool) -> Rapor {
    let mut r = Rapor::yeni(
        "Çek ve senet listesi",
        format!(
            "{} | {}",
            match alinan {
                Some(true) => "Alınan",
                Some(false) => "Verilen",
                None => "Alınan ve verilen",
            },
            if acik { "Vadesi bekleyenler" } else { "Tümü" }
        ),
        &[
            ("Tür", 12.0, 'L'),
            ("No", 14.0, 'L'),
            ("Cari", 30.0, 'L'),
            ("Banka / borçlu", 26.0, 'L'),
            ("Vade", 15.0, 'L'),
            ("Durum", 18.0, 'L'),
            ("Tutar", 20.0, 'R'),
        ],
    );
    r.yatay = true;
    let (mut port, mut oden) = (0.0, 0.0);
    for e in v
        .evraklar
        .iter()
        .filter(|e| alinan.is_none_or(|a| a == e.alinan) && (!acik || e.acik()))
    {
        if e.acik() {
            if e.alinan {
                port += e.tutar
            } else {
                oden += e.tutar
            }
        }
        let gec = e.acik() && crate::hesap::gecikme(&e.vade) > 0;
        r.ekle(
            vec![
                format!(
                    "{} ({})",
                    e.tur,
                    if e.alinan { "alınan" } else { "verilen" }
                ),
                e.no.clone(),
                v.cari_ad(e.cari_id),
                if e.banka.is_empty() {
                    e.borclu.clone()
                } else {
                    e.banka.clone()
                },
                tarih(&e.vade),
                e.durum.clone(),
                para(e.tutar),
            ],
            if gec { 1 } else { 0 },
        );
    }
    if alinan != Some(false) {
        r.ozet("Portföydeki alınan evrak", format!("{} TL", para(port)));
    }
    if alinan != Some(true) {
        r.ozet("Ödenecek verilen evrak", format!("{} TL", para(oden)));
    }
    r
}

pub fn personel_durum(v: &Veri, bas: &str, bit: &str) -> Rapor {
    let mut r = Rapor::yeni(
        "Personel durumu",
        format!("{} | Kalan: ödenecek tutar", aralik_metni(bas, bit)),
        &[
            ("Personel", 40.0, 'L'),
            ("Görev", 24.0, 'L'),
            ("Devreden", 20.0, 'R'),
            ("Maaş", 20.0, 'R'),
            ("Avans", 20.0, 'R'),
            ("Ödeme", 20.0, 'R'),
            ("İade", 18.0, 'R'),
            ("Kalan", 20.0, 'R'),
        ],
    );
    let mut top = [0.0; 6];
    let mut fazla = 0.0;
    for p in &v.personeller {
        // Devreden, maaş, avans, ödeme, iade, kalan
        let mut t = [0.0; 6];
        for o in personel_olaylar(v, p.id) {
            if !aralikta(&o.tarih, "", bit) {
                continue;
            }
            t[5] += o.tutar;
            let i = if !bas.is_empty() && o.tarih.as_str() < bas {
                t[0] += o.tutar;
                continue;
            } else {
                match o.tur.as_str() {
                    "Maaş" => 1,
                    "Avans" => 2,
                    "Ödeme" => 3,
                    _ => 4,
                }
            };
            t[i] += o.tutar.abs();
        }
        // Ayrılmış ve hesabı kapanmış personel, aralıkta hareketi yoksa listelenmez.
        if !p.cikis.is_empty() && t.iter().all(|x| x.abs() < 0.005) {
            continue;
        }
        for (a, b) in top.iter_mut().zip(t) {
            *a += b;
        }
        fazla += (-t[5]).max(0.0);
        let mut s = vec![p.ad.clone(), p.gorev.clone()];
        s.extend(t.map(para));
        r.ekle(s, if t[5] < -0.005 { 1 } else { 0 });
    }
    r.ozet("Toplam maaş", para(top[1]));
    r.ozet(
        "Ödenen (avans ve ödeme, iade düşülmüş)",
        para(top[2] + top[3] - top[4]),
    );
    if fazla > 0.005 {
        r.ozet("Personele fazla ödenen", para(fazla));
    }
    r.ozet(
        "Personele kalan borç",
        format!("{} TL", para(top[5] + fazla)),
    );
    r
}

pub fn gider_raporu(v: &Veri, bas: &str, bit: &str) -> Rapor {
    let mut r = Rapor::yeni(
        "Gider raporu",
        aralik_metni(bas, bit),
        &[
            ("Kategori", 40.0, 'L'),
            ("Adet", 12.0, 'R'),
            ("KDV hariç", 22.0, 'R'),
            ("KDV", 18.0, 'R'),
            ("Toplam", 22.0, 'R'),
        ],
    );
    let mut m: std::collections::BTreeMap<String, (u32, f64, f64)> = Default::default();
    for g in v.giderler.iter().filter(|g| aralikta(&g.tarih, bas, bit)) {
        let e = m.entry(g.kategori.clone()).or_default();
        e.0 += 1;
        e.1 += g.tutar;
        e.2 += g.kdv_tutar();
    }
    let mut top = 0.0;
    for (k, (n, t, kd)) in m {
        top += t;
        r.ekle(vec![k, n.to_string(), para(t - kd), para(kd), para(t)], 0);
    }
    let (n, t) = maas_gideri(v, bas, bit);
    if n > 0 {
        top += t;
        r.ekle(
            vec![
                "Personel maaşları".into(),
                n.to_string(),
                para(t),
                para(0.0),
                para(t),
            ],
            0,
        );
    }
    r.ozet("Toplam gider", format!("{} TL", para(top)));
    r
}

/// Kullanıcıların işlem kaydı, yeniden eskiye.
pub fn islem_raporu(l: &[IslemKaydi], bas: &str, bit: &str) -> Rapor {
    let mut r = Rapor::yeni(
        "İşlem kaydı",
        aralik_metni(bas, bit),
        &[
            ("Zaman", 22.0, 'L'),
            ("Kullanıcı", 20.0, 'L'),
            ("İşlem", 24.0, 'L'),
            ("Tür", 20.0, 'L'),
            ("Ayrıntı", 90.0, 'L'),
        ],
    );
    r.yatay = true;
    for k in l {
        let (gun, saat) = k.zaman.split_at(k.zaman.len().min(10));
        let tur = match k.tablo.as_str() {
            "fatura" => "Fatura",
            "cari" => "Cari",
            "urun" => "Ürün",
            "hesap" => "Hesap",
            "fin" => "Kasa ve banka",
            "gider" => "Gider",
            "duzelt" => "Stok düzeltme",
            "evrak" => "Çek ve senet",
            "personel" => "Personel",
            "personel_hareket" => "Personel hareketi",
            "firma" => "Firma bilgileri",
            "ayar" => "Ayarlar",
            _ => "",
        };
        r.ekle(
            vec![
                format!("{}{}", tarih(gun), saat.get(..6).unwrap_or(saat)),
                k.kullanici.clone(),
                k.islem.clone(),
                tur.into(),
                k.ozet.clone(),
            ],
            if k.islem == "Silindi" { 1 } else { 0 },
        );
    }
    r
}
