// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
//! Bellekteki `Veri` üzerinden türetilen değerler: stok, maliyet, kâr, bakiyeler, açık kalemler, KDV.
//! Stok ve bakiyeler hiçbir yerde saklanmaz; her zaman hareketlerden yeniden hesaplanır.
use crate::db::*;
use crate::util::*;
use std::collections::HashMap;

/// Ekranların her karede yeniden hesaplamaması için önbellek; veri her değiştiğinde yenilenir.
#[derive(Default)]
pub struct Ozet {
    /// urun -> (miktar, stok değeri). Ortalama maliyet = değer / miktar.
    pub stok: HashMap<i64, (f64, f64)>,
    pub cari: HashMap<i64, f64>,
    pub hesap: HashMap<i64, f64>,
    /// personel -> kalan (+ personele borcumuz var).
    pub personel: HashMap<i64, f64>,
}
impl Ozet {
    pub fn hesapla(v: &Veri) -> Ozet {
        let (stok, _) = maliyet(v, "", "");
        let mut cari = HashMap::new();
        for c in &v.cariler {
            cari.insert(c.id, cari_olaylar(v, c.id).iter().map(|o| o.tutar).sum());
        }
        let mut hesap = HashMap::new();
        for x in &v.hesaplar {
            hesap.insert(
                x.id,
                x.acilis + hesap_olaylar(v, x.id).iter().map(|o| o.tutar).sum::<f64>(),
            );
        }
        let mut personel = HashMap::new();
        for p in &v.personeller {
            let kalan = personel_olaylar(v, p.id).iter().map(|o| o.tutar).sum();
            personel.insert(p.id, kalan);
        }
        Ozet {
            stok,
            cari,
            hesap,
            personel,
        }
    }
    pub fn miktar(&self, u: i64) -> f64 {
        self.stok.get(&u).map_or(0.0, |x| x.0)
    }
    pub fn ort(&self, u: i64) -> f64 {
        self.stok
            .get(&u)
            .map_or(0.0, |x| if x.0 > 1e-9 { x.1 / x.0 } else { 0.0 })
    }
    pub fn deger(&self, u: i64) -> f64 {
        self.stok.get(&u).map_or(0.0, |x| x.1.max(0.0))
    }
    pub fn bakiye(&self, c: i64) -> f64 {
        self.cari.get(&c).copied().unwrap_or(0.0)
    }
    pub fn kasa(&self, h: i64) -> f64 {
        self.hesap.get(&h).copied().unwrap_or(0.0)
    }
    /// (personele kalan borç, personele fazla ödenen); biri diğerini götürmez.
    pub fn personel_toplam(&self) -> (f64, f64) {
        self.personel
            .values()
            .fold((0.0, 0.0), |(b, f), k| (b + k.max(0.0), f + (-k).max(0.0)))
    }
    pub fn personel_kalan(&self, p: i64) -> f64 {
        self.personel.get(&p).copied().unwrap_or(0.0)
    }
}

pub struct StokOlay {
    pub tarih: String,
    pub urun_id: i64,
    pub miktar: f64,
    pub birim_fiyat: f64,
    pub belge: String,
    pub tur: &'static str,
    pub cari: String,
    pub fatura: Option<Tur>,
}
/// Tüm stok hareketleri, tarih sırasıyla. miktar işaretlidir (+ giriş).
pub fn stok_olaylar(v: &Veri) -> Vec<StokOlay> {
    let mut o = vec![];
    for f in &v.faturalar {
        for s in &f.satirlar {
            o.push(StokOlay {
                tarih: f.tarih.clone(),
                urun_id: s.urun_id,
                miktar: f.tur.stok() * s.miktar,
                birim_fiyat: if s.miktar != 0.0 {
                    s.net() / s.miktar
                } else {
                    0.0
                },
                belge: f.no.clone(),
                tur: f.tur.kisa(),
                cari: v.cari_ad(f.cari_id),
                fatura: Some(f.tur),
            });
        }
    }
    for d in &v.duzeltler {
        o.push(StokOlay {
            tarih: d.tarih.clone(),
            urun_id: d.urun_id,
            miktar: d.miktar,
            birim_fiyat: d.maliyet,
            belge: String::new(),
            tur: if d.miktar >= 0.0 {
                "Giriş"
            } else {
                "Çıkış"
            },
            cari: d.aciklama.clone(),
            fatura: None,
        });
    }
    o.sort_by(|a, b| a.tarih.cmp(&b.tarih));
    o
}

#[derive(Default, Clone)]
pub struct KarSatir {
    pub urun_id: i64,
    pub miktar: f64,
    pub ciro: f64,
    pub maliyet: f64,
}

/// Hareketli ortalama maliyetle stok değerini ve [bas, bit] aralığındaki satış kârını hesaplar.
/// Alış ve maliyetli girişler ortalamayı günceller; satış, iade ve fire o anki ortalamadan düşülür.
/// Alış iadesi kendi fiyatından düşülür.
pub fn maliyet(
    v: &Veri,
    bas: &str,
    bit: &str,
) -> (HashMap<i64, (f64, f64)>, HashMap<i64, KarSatir>) {
    let mut st: HashMap<i64, (f64, f64)> = HashMap::new();
    let mut son_ort: HashMap<i64, f64> = HashMap::new();
    let mut kar: HashMap<i64, KarSatir> = HashMap::new();
    for o in stok_olaylar(v) {
        let e = st.entry(o.urun_id).or_insert((0.0, 0.0));
        let ort = if e.0 > 1e-9 {
            e.1 / e.0
        } else {
            *son_ort.get(&o.urun_id).unwrap_or(&o.birim_fiyat)
        };
        let q = o.miktar.abs();
        match o.fatura {
            Some(Tur::Alis) => {
                e.0 += q;
                e.1 += q * o.birim_fiyat;
            }
            Some(Tur::AlisIade) => {
                e.0 -= q;
                e.1 -= q * o.birim_fiyat;
            }
            None if o.miktar > 0.0 && o.birim_fiyat > 0.0 => {
                e.0 += q;
                e.1 += q * o.birim_fiyat;
            }
            _ => {
                // Satış, satış iadesi, maliyetsiz giriş veya fire: o anki ortalamadan.
                e.0 += o.miktar;
                e.1 += o.miktar * ort;
                if let Some(t @ (Tur::Satis | Tur::SatisIade)) = o.fatura
                    && aralikta(&o.tarih, bas, bit)
                {
                    let k = kar.entry(o.urun_id).or_insert(KarSatir {
                        urun_id: o.urun_id,
                        ..Default::default()
                    });
                    let y = if t == Tur::Satis { 1.0 } else { -1.0 };
                    k.miktar += y * q;
                    k.ciro += y * q * o.birim_fiyat;
                    k.maliyet += y * q * ort;
                }
            }
        }
        if e.0 > 1e-9 {
            son_ort.insert(o.urun_id, e.1 / e.0);
        } else {
            e.1 = 0.0;
        }
    }
    (st, kar)
}

pub struct CariOlay {
    pub tarih: String,
    /// Boş metin: vadesi belirsiz.
    pub vade: String,
    /// Olay bir faturanın kendisiyse o faturanın kimliği (ekstrede kalemleri göstermek için).
    pub fatura_id: Option<i64>,
    pub belge: String,
    pub aciklama: String,
    pub tutar: f64,
    /// Alış tarafının hareketi (alış, ödeme, verilen veya ciro edilen evrak): satış rolüne kapalıdır.
    pub alis: bool,
}
/// Cari hesap hareketleri. İşaret: + müşteri bize borçlanır (satış, tediye), - biz borçlanırız / tahsil ederiz.
pub fn cari_olaylar(v: &Veri, cid: i64) -> Vec<CariOlay> {
    let mut o = vec![];
    for f in v.faturalar.iter().filter(|f| f.cari_id == Some(cid)) {
        let t = f.tur.yon() * f.toplam();
        o.push(CariOlay {
            alis: !f.tur.satis_mi(),
            tarih: f.tarih.clone(),
            vade: f.vade.clone(),
            fatura_id: Some(f.id),
            belge: f.no.clone(),
            aciklama: f.tur.ad().into(),
            tutar: t,
        });
        if let Some(h) = f.hesap_id {
            o.push(CariOlay {
                alis: !f.tur.satis_mi(),
                tarih: f.tarih.clone(),
                vade: f.tarih.clone(),
                fatura_id: None,
                belge: f.no.clone(),
                aciklama: format!("Peşin ({})", v.hesap_ad(h)),
                tutar: -t,
            });
        }
    }
    for x in v.finler.iter().filter(|x| x.cari_id == Some(cid)) {
        let t = if x.tur == "Tahsilat" {
            -x.tutar
        } else {
            x.tutar
        };
        let ac = if x.aciklama.is_empty() {
            format!("{} ({})", x.tur, v.hesap_ad(x.hesap_id))
        } else {
            format!("{}: {}", x.tur, x.aciklama)
        };
        o.push(CariOlay {
            alis: x.tur != "Tahsilat",
            tarih: x.tarih.clone(),
            vade: x.tarih.clone(),
            fatura_id: None,
            belge: format!(
                "{}-{}",
                if x.tur == "Tahsilat" { "THS" } else { "TDY" },
                x.id
            ),
            aciklama: ac,
            tutar: t,
        });
    }
    for e in &v.evraklar {
        let b = e.belge();
        if e.cari_id == Some(cid) {
            if e.alinan {
                o.push(CariOlay {
                    alis: false,
                    tarih: e.tarih.clone(),
                    vade: e.tarih.clone(),
                    fatura_id: None,
                    belge: b.clone(),
                    aciklama: format!("Alınan {} (vade {})", kucuk(&e.tur), tarih(&e.vade)),
                    tutar: -e.tutar,
                });
                if e.durum == "Karşılıksız" || e.durum == "İade edildi" {
                    o.push(CariOlay {
                        alis: false,
                        tarih: e.durum_tarih.clone(),
                        vade: e.durum_tarih.clone(),
                        fatura_id: None,
                        belge: b.clone(),
                        aciklama: format!("{} {}", e.tur, kucuk(&e.durum)),
                        tutar: e.tutar,
                    });
                }
            } else {
                o.push(CariOlay {
                    alis: true,
                    tarih: e.tarih.clone(),
                    vade: e.tarih.clone(),
                    fatura_id: None,
                    belge: b.clone(),
                    aciklama: format!("Verilen {} (vade {})", kucuk(&e.tur), tarih(&e.vade)),
                    tutar: e.tutar,
                });
                if e.durum == "İade alındı" {
                    o.push(CariOlay {
                        alis: true,
                        tarih: e.durum_tarih.clone(),
                        vade: e.durum_tarih.clone(),
                        fatura_id: None,
                        belge: b.clone(),
                        aciklama: format!("{} iade alındı", e.tur),
                        tutar: -e.tutar,
                    });
                }
            }
        }
        if e.alinan && e.durum == "Ciro edildi" && e.ciro_id == Some(cid) {
            o.push(CariOlay {
                alis: true,
                tarih: e.durum_tarih.clone(),
                vade: e.durum_tarih.clone(),
                fatura_id: None,
                belge: b,
                aciklama: format!("Ciro edilen {} (vade {})", kucuk(&e.tur), tarih(&e.vade)),
                tutar: e.tutar,
            });
        }
    }
    o.sort_by(|a, b| a.tarih.cmp(&b.tarih));
    o
}

/// Cariyle alış tarafında bir hareket var mı: alış, alış iadesi, ödeme, verilen veya ciro edilen evrak.
pub fn alis_hareketi_var(v: &Veri, cid: i64) -> bool {
    v.faturalar
        .iter()
        .any(|f| f.cari_id == Some(cid) && !f.tur.satis_mi())
        || v.finler
            .iter()
            .any(|x| x.cari_id == Some(cid) && x.tur != "Tahsilat")
        || v.evraklar
            .iter()
            .any(|e| (e.cari_id == Some(cid) && !e.alinan) || e.ciro_id == Some(cid))
}

/// Vadesi bekleyen çek ve senetler, açık kalem biçiminde (alacak = alınan, portföyde).
pub fn evrak_kalemleri(v: &Veri) -> Vec<AcikKalem> {
    v.evraklar
        .iter()
        .filter(|e| e.acik())
        .map(|e| AcikKalem {
            alis: !e.alinan,
            cari_id: e.cari_id.unwrap_or(0),
            vade: e.vade.clone(),
            belge: e.belge(),
            kalan: e.tutar,
            alacak: e.alinan,
        })
        .collect()
}

pub struct HesapOlay {
    pub tarih: String,
    pub tur: String,
    pub aciklama: String,
    pub tutar: f64,
}
pub fn hesap_olaylar(v: &Veri, hid: i64) -> Vec<HesapOlay> {
    let mut o = vec![];
    for f in v.faturalar.iter().filter(|f| f.hesap_id == Some(hid)) {
        o.push(HesapOlay {
            tarih: f.tarih.clone(),
            tur: f.tur.kisa().into(),
            aciklama: format!("{} {}", f.no, v.cari_ad(f.cari_id)),
            tutar: f.tur.yon() * f.toplam(),
        });
    }
    for x in &v.finler {
        let (t, ac) = match x.tur.as_str() {
            "Tahsilat" if x.hesap_id == hid => (x.tutar, v.cari_ad(x.cari_id)),
            "Tediye" if x.hesap_id == hid => (-x.tutar, v.cari_ad(x.cari_id)),
            "Virman" if x.hesap_id == hid => (
                -x.tutar,
                format!(
                    "{} hesabına",
                    x.hedef_id.map(|h| v.hesap_ad(h)).unwrap_or_default()
                ),
            ),
            "Virman" if x.hedef_id == Some(hid) => {
                (x.tutar, format!("{} hesabından", v.hesap_ad(x.hesap_id)))
            }
            _ => continue,
        };
        let ac = if x.aciklama.is_empty() {
            ac
        } else {
            format!("{ac} · {}", x.aciklama)
        };
        o.push(HesapOlay {
            tarih: x.tarih.clone(),
            tur: x.tur.clone(),
            aciklama: ac,
            tutar: t,
        });
    }
    for e in v.evraklar.iter().filter(|e| e.hesap_id == Some(hid)) {
        let t = match (e.alinan, e.durum.as_str()) {
            (true, "Tahsil edildi") => e.tutar,
            (false, "Ödendi") => -e.tutar,
            _ => continue,
        };
        o.push(HesapOlay {
            tarih: e.durum_tarih.clone(),
            tur: if t > 0.0 {
                "Tahsilat".into()
            } else {
                "Tediye".into()
            },
            aciklama: format!("{} {}", e.belge(), v.cari_ad(e.cari_id)),
            tutar: t,
        });
    }
    for g in v.giderler.iter().filter(|g| g.hesap_id == hid) {
        o.push(HesapOlay {
            tarih: g.tarih.clone(),
            tur: "Gider".into(),
            aciklama: format!("{} {}", g.kategori, g.aciklama),
            tutar: -g.tutar,
        });
    }
    for x in v
        .personel_hareketleri
        .iter()
        .filter(|x| x.hesap_id == Some(hid))
    {
        let (tur, yon) = match x.tur.as_str() {
            "Avans" => ("Personel avansı", -1.0),
            "Ödeme" => ("Personel ödemesi", -1.0),
            "İade" => ("Personel iadesi", 1.0),
            _ => continue,
        };
        o.push(HesapOlay {
            tarih: x.tarih.clone(),
            tur: tur.into(),
            aciklama: ekle_aciklama(v.personel_ad(x.personel_id), &x.aciklama),
            tutar: yon * x.tutar,
        });
    }
    o.sort_by(|a, b| a.tarih.cmp(&b.tarih));
    o
}
fn ekle_aciklama(ad: String, aciklama: &str) -> String {
    if aciklama.is_empty() {
        ad
    } else {
        format!("{ad} · {aciklama}")
    }
}

pub struct PersonelOlay {
    pub id: i64,
    pub tarih: String,
    pub tur: String,
    pub aciklama: String,
    /// + personele borcumuz artar (maaş, iade), - azalır (avans, ödeme).
    pub tutar: f64,
}
/// Maaş, girildiği günde değil ait olduğu ayın son gününde yer alır.
pub fn personel_olaylar(v: &Veri, pid: i64) -> Vec<PersonelOlay> {
    let mut o: Vec<PersonelOlay> = v
        .personel_hareketleri
        .iter()
        .filter(|x| x.personel_id == pid)
        .map(|x| {
            let maas = x.tur == "Maaş";
            PersonelOlay {
                id: x.id,
                tarih: if maas {
                    ay_sonu(&x.donem)
                } else {
                    x.tarih.clone()
                },
                tur: x.tur.clone(),
                aciklama: if maas {
                    ekle_aciklama(ay_adi(&x.donem), &x.aciklama)
                } else {
                    x.aciklama.clone()
                },
                tutar: if maas || x.tur == "İade" {
                    x.tutar
                } else {
                    -x.tutar
                },
            }
        })
        .collect();
    o.sort_by(|a, b| a.tarih.cmp(&b.tarih).then(a.id.cmp(&b.id)));
    o
}
/// Aralıktaki maaşlar (adet, tutar). Avans ve ödeme gider değildir; yalnız maaş gider sayılır.
pub fn maas_gideri(v: &Veri, bas: &str, bit: &str) -> (u32, f64) {
    v.personel_hareketleri
        .iter()
        .filter(|x| x.tur == "Maaş" && aralikta(&ay_sonu(&x.donem), bas, bit))
        .fold((0, 0.0), |(n, t), x| (n + 1, t + x.tutar))
}
/// Ayın önerilen maaşı: ay boyunca çalıştıysa tamamı, giriş veya çıkış ayında 30 gün üzerinden pay.
pub fn onerilen_maas(p: &Personel, donem: &str) -> f64 {
    let (ilk, son) = (format!("{donem}-01"), ay_sonu(donem));
    let bas = p.giris.as_str().max(&ilk);
    let bit = if p.cikis.is_empty() {
        son.as_str()
    } else {
        p.cikis.as_str().min(&son)
    };
    if bas > bit {
        return 0.0;
    }
    if bas == ilk && bit == son {
        return p.maas;
    }
    let gunler = (gun(bit) - gun(bas) + 1).min(30) as f64;
    (p.maas * gunler / 30.0 * 100.0).round() / 100.0
}

pub struct AcikKalem {
    pub cari_id: i64,
    pub vade: String,
    pub belge: String,
    pub kalan: f64,
    pub alacak: bool,
    /// `CariOlay::alis`
    pub alis: bool,
}
/// Ödenmemiş kalemler (FIFO): bakiye yönündeki belgelere karşı taraftaki ödemeler en eskiden başlayarak mahsup edilir.
/// alacak = true: müşteri bize borçlu; false: biz tedarikçiye borçluyuz.
pub fn acik_kalemler(v: &Veri, cid: i64) -> Vec<AcikKalem> {
    let ol = cari_olaylar(v, cid);
    let net: f64 = ol.iter().map(|o| o.tutar).sum();
    if net.abs() < 0.005 {
        return vec![];
    }
    let alacak = net > 0.0;
    let mut karsi: f64 = ol
        .iter()
        .filter(|o| (o.tutar > 0.0) != alacak)
        .map(|o| o.tutar.abs())
        .sum();
    let mut kalemler: Vec<&CariOlay> = ol.iter().filter(|o| (o.tutar > 0.0) == alacak).collect();
    // Belirsiz vadeli belgeler mahsup sırasında kendi tarihleriyle yer alır.
    kalemler.sort_by(|a, b| sira_vade(&a.vade, &a.tarih).cmp(sira_vade(&b.vade, &b.tarih)));
    let mut sonuc = vec![];
    for k in kalemler {
        let t = k.tutar.abs();
        let d = t.min(karsi);
        karsi -= d;
        if t - d > 0.005 {
            sonuc.push(AcikKalem {
                cari_id: cid,
                vade: k.vade.clone(),
                belge: k.belge.clone(),
                kalan: t - d,
                alacak,
                alis: k.alis,
            });
        }
    }
    sonuc
}
pub fn tum_acik_kalemler(v: &Veri) -> Vec<AcikKalem> {
    let mut o: Vec<AcikKalem> = v
        .cariler
        .iter()
        .flat_map(|c| acik_kalemler(v, c.id))
        .collect();
    // Belirsiz vadeliler en sona.
    o.sort_by(|a, b| (a.vade.is_empty(), &a.vade).cmp(&(b.vade.is_empty(), &b.vade)));
    o
}
fn sira_vade<'a>(vade: &'a str, tarih: &'a str) -> &'a str {
    if vade.is_empty() { tarih } else { vade }
}
/// Vadesi belirsiz (boş) değilse true.
pub fn vadeli(vade: &str) -> bool {
    !vade.is_empty()
}
/// Vadeden bu yana geçen gün (negatifse vadeye kalan gün). Belirsiz vade hiçbir zaman gecikmiş sayılmaz.
pub fn gecikme(vade: &str) -> i64 {
    if !vadeli(vade) {
        return i64::MIN / 2;
    }
    gun(&bugun()) - gun(vade)
}
pub fn vade_metni(vade: &str) -> String {
    if !vadeli(vade) {
        return "Belirsiz".into();
    }
    match gecikme(vade) {
        0 => "Bugün".into(),
        g if g > 0 => format!("{g} gün geçti"),
        g => format!("{} gün var", -g),
    }
}

/// (oran -> matrah, oran -> KDV) çiftleri: hesaplanan (satış) ve indirilecek (alış + gider).
pub type KdvTablo = std::collections::BTreeMap<i64, (f64, f64)>;
pub fn kdv(v: &Veri, bas: &str, bit: &str) -> (KdvTablo, KdvTablo) {
    let (mut hes, mut ind) = (KdvTablo::new(), KdvTablo::new());
    for f in v.faturalar.iter().filter(|f| aralikta(&f.tarih, bas, bit)) {
        let (tab, y) = match f.tur {
            Tur::Satis => (&mut hes, 1.0),
            Tur::SatisIade => (&mut hes, -1.0),
            Tur::Alis => (&mut ind, 1.0),
            Tur::AlisIade => (&mut ind, -1.0),
        };
        for s in &f.satirlar {
            let e = tab.entry(s.kdv.round() as i64).or_default();
            e.0 += y * s.net();
            e.1 += y * s.kdv_tutar();
        }
    }
    for g in v
        .giderler
        .iter()
        .filter(|g| aralikta(&g.tarih, bas, bit) && g.kdv > 0.0)
    {
        let e = ind.entry(g.kdv.round() as i64).or_default();
        e.0 += g.tutar - g.kdv_tutar();
        e.1 += g.kdv_tutar();
    }
    (hes, ind)
}
