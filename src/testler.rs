// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
//! Hesap mantığı, veritabanı ve PDF testleri. Çalıştır: cargo test
use crate::db::*;
use crate::hesap::*;
use crate::util::*;

fn db() -> Db {
    Db::ac(std::path::Path::new(":memory:"), None).unwrap()
}
fn satir(u: i64, m: f64, f: f64, kdv: f64) -> Satir {
    Satir {
        urun_id: u,
        miktar: m,
        fiyat: f,
        isk: 0.0,
        kdv,
    }
}

/// Ürün, müşteri, tedarikçi ve kasa ile örnek veri kurar.
fn kur() -> (Db, i64, i64, i64, i64) {
    let mut d = db();
    let u = d
        .urun(&Urun {
            kod: "U001".into(),
            ad: "Dana but".into(),
            birim: "Kilogram".into(),
            kdv: 1.0,
            ..Default::default()
        })
        .unwrap();
    let m = d
        .cari(&Cari {
            unvan: "Öztürk Kasap".into(),
            vade_gun: 30,
            ..Default::default()
        })
        .unwrap();
    let t = d
        .cari(&Cari {
            unvan: "Ak Besi".into(),
            ..Default::default()
        })
        .unwrap();
    let kasa = d.yukle().unwrap().hesaplar[0].id;
    // 100 kg x 300 ve 100 kg x 400 alış (ort. 350), 50 kg x 500 satış.
    d.fatura(&Fatura {
        no: "ALF-0001".into(),
        tur: Tur::Alis,
        cari_id: Some(t),
        tarih: "2026-01-01".into(),
        vade: "2026-01-01".into(),
        satirlar: vec![satir(u, 100.0, 300.0, 1.0)],
        ..Default::default()
    })
    .unwrap();
    d.fatura(&Fatura {
        no: "ALF-0002".into(),
        tur: Tur::Alis,
        cari_id: None,
        hesap_id: Some(kasa),
        tarih: "2026-01-02".into(),
        satirlar: vec![satir(u, 100.0, 400.0, 1.0)],
        ..Default::default()
    })
    .unwrap();
    d.fatura(&Fatura {
        no: "STF-0001".into(),
        tur: Tur::Satis,
        cari_id: Some(m),
        tarih: "2026-01-03".into(),
        vade: "2026-02-02".into(),
        satirlar: vec![satir(u, 50.0, 500.0, 1.0)],
        ..Default::default()
    })
    .unwrap();
    (d, u, m, t, kasa)
}

#[test]
fn maliyet_ve_kar() {
    let (d, u, ..) = kur();
    let v = d.yukle().unwrap();
    let oz = Ozet::hesapla(&v);
    assert_eq!(oz.miktar(u), 150.0);
    assert!((oz.ort(u) - 350.0).abs() < 1e-9);
    let (_, kar) = maliyet(&v, "", "");
    assert_eq!(kar[&u].ciro, 25000.0);
    assert!((kar[&u].maliyet - 17500.0).abs() < 1e-9);
    let (_, o) = crate::rapor::kar_zarar(&v, "", "");
    assert!((o.brut() - 7500.0).abs() < 1e-9);
}

#[test]
fn iade_kar_ve_stogu_geri_alir() {
    let (mut d, u, m, ..) = kur();
    d.fatura(&Fatura {
        no: "SIF-0001".into(),
        tur: Tur::SatisIade,
        cari_id: Some(m),
        tarih: "2026-01-04".into(),
        satirlar: vec![satir(u, 10.0, 500.0, 1.0)],
        ..Default::default()
    })
    .unwrap();
    let v = d.yukle().unwrap();
    assert_eq!(Ozet::hesapla(&v).miktar(u), 160.0);
    let (_, o) = crate::rapor::kar_zarar(&v, "", "");
    assert!((o.ciro - 20000.0).abs() < 1e-9 && (o.brut() - 6000.0).abs() < 1e-9);
}

#[test]
fn cari_bakiye_ve_kasa() {
    let (d, _, m, t, kasa) = kur();
    let v = d.yukle().unwrap();
    let oz = Ozet::hesapla(&v);
    // Satış 25.000 + %1 KDV = 25.250 alacak; alış 30.000 + %1 = 30.300 borç.
    assert!((oz.bakiye(m) - 25250.0).abs() < 1e-6);
    assert!((oz.bakiye(t) + 30300.0).abs() < 1e-6);
    // Peşin alış kasadan düşer.
    assert!((oz.kasa(kasa) + 40400.0).abs() < 1e-6);
    d.fin(&Fin {
        tarih: "2026-01-10".into(),
        tur: "Tahsilat".into(),
        hesap_id: kasa,
        cari_id: Some(m),
        tutar: 10000.0,
        ..Default::default()
    })
    .unwrap();
    let v = d.yukle().unwrap();
    let oz = Ozet::hesapla(&v);
    assert!((oz.bakiye(m) - 15250.0).abs() < 1e-6);
    assert!((oz.kasa(kasa) + 30400.0).abs() < 1e-6);
}

#[test]
fn acik_kalemler_fifo() {
    let (mut d, u, m, _, kasa) = kur();
    d.fatura(&Fatura {
        no: "STF-0002".into(),
        tur: Tur::Satis,
        cari_id: Some(m),
        tarih: "2026-01-05".into(),
        vade: "2026-03-01".into(),
        satirlar: vec![satir(u, 10.0, 100.0, 0.0)],
        ..Default::default()
    })
    .unwrap();
    // 25.250 + 1.000 borç; 26.000 tahsilat -> yalnız ikinci faturadan 250 açık kalmalı.
    d.fin(&Fin {
        tarih: "2026-01-20".into(),
        tur: "Tahsilat".into(),
        hesap_id: kasa,
        cari_id: Some(m),
        tutar: 26000.0,
        ..Default::default()
    })
    .unwrap();
    let k = acik_kalemler(&d.yukle().unwrap(), m);
    assert_eq!(k.len(), 1);
    assert_eq!(k[0].belge, "STF-0002");
    assert!((k[0].kalan - 250.0).abs() < 1e-6 && k[0].alacak);
}

#[test]
fn kdv_raporu() {
    let (d, _, _, _, kasa) = kur();
    d.gider(&Gider {
        tarih: "2026-01-15".into(),
        kategori: "Kira".into(),
        tutar: 1200.0,
        kdv: 20.0,
        hesap_id: kasa,
        ..Default::default()
    })
    .unwrap();
    let (hes, ind) = kdv(&d.yukle().unwrap(), "", "");
    assert!((hes[&1].1 - 250.0).abs() < 1e-6);
    assert!((ind[&1].1 - 700.0).abs() < 1e-6);
    assert!((ind[&20].1 - 200.0).abs() < 1e-6);
}

#[test]
fn fatura_duzenleme_satirlari_degistirir_ve_baglanti_korunur() {
    let (mut d, u, m, ..) = kur();
    let mut f = d
        .yukle()
        .unwrap()
        .faturalar
        .into_iter()
        .find(|f| f.no == "STF-0001")
        .unwrap();
    f.satirlar = vec![satir(u, 20.0, 500.0, 0.0), satir(u, 5.0, 100.0, 0.0)];
    d.fatura(&f).unwrap();
    let v = d.yukle().unwrap();
    assert_eq!(
        v.faturalar
            .iter()
            .find(|x| x.id == f.id)
            .unwrap()
            .satirlar
            .len(),
        2
    );
    assert_eq!(Ozet::hesapla(&v).miktar(u), 175.0);
    // Faturası olan cari ve ürün silinemez.
    assert!(d.sil("cari", m).is_err());
    assert!(d.sil("urun", u).is_err());
    d.sil("fatura", f.id).unwrap();
    assert_eq!(Ozet::hesapla(&d.yukle().unwrap()).miktar(u), 200.0);
}

#[test]
fn yardimcilar() {
    assert_eq!(tr(1234567.5, 2), "1.234.567,50");
    assert_eq!(miktar(160.5), "160,5");
    assert_eq!(iso("5.3.2026").unwrap(), "2026-03-05");
    assert_eq!(gun_ekle("2026-12-20", 30), "2027-01-19");
    assert_eq!(gunden(gun("2024-02-29")), "2024-02-29");
    for g in ["nan", "inf", "1e999", "1e13"] {
        assert_eq!(sayi(g), None, "{g}");
    }
    assert_eq!(sayi("1.234,5"), Some(1234.5));
    // Binlik düzenindeki nokta binliktir (alanlar artık böyle yazıyor); diğerleri ondalık.
    assert_eq!(sayi("1.250"), Some(1250.0));
    assert_eq!(sayi("12.500.000"), Some(12_500_000.0));
    assert_eq!(sayi("-1.250"), Some(-1250.0));
    assert_eq!(sayi("12.5"), Some(12.5));
    assert_eq!(sayi("1.2500"), Some(1.25));
    for x in [1250.0, 0.5, 12500.75, 1234567.125, -40.0] {
        assert_eq!(sayi(&alan(x)), Some(x), "{}", alan(x));
    }
    assert_eq!(buyuk("Satış iadesi"), "SATIŞ İADESİ");
    assert_eq!(kucuk("IŞIK İLK"), "ışık ilk");
    assert_eq!(Veri::default().sonraki_no(Tur::Satis), "STF-0001");
}

#[test]
fn pdf_ciktilari() {
    let (d, ..) = kur();
    d.firma(&Firma {
        unvan: "Örnek Et Ltd. Şti.".into(),
        vkn: "1234567890".into(),
        ..Default::default()
    })
    .unwrap();
    let v = d.yukle().unwrap();
    let oz = Ozet::hesapla(&v);
    let kontrol = |b: Vec<u8>, ad: &str| {
        assert!(b.starts_with(b"%PDF") && b.ends_with(b"%%EOF"), "{ad}");
    };
    kontrol(crate::pdf::fatura(&v.faturalar[2], &v), "fatura");
    let fin = Fin {
        id: 7,
        tarih: "2026-01-10".into(),
        tur: "Tahsilat".into(),
        hesap_id: v.hesaplar[0].id,
        cari_id: Some(v.cariler[0].id),
        tutar: 1500.0,
        ..Default::default()
    };
    kontrol(crate::pdf::makbuz(&fin, &v), "makbuz");
    kontrol(
        crate::pdf::rapor(&crate::rapor::stok_durum(&v, &oz), &v.firma),
        "stok",
    );
    let mut r = crate::rapor::stok_ekstre(&v, None, "", "");
    for _ in 0..12 {
        let s = r.satirlar.clone();
        r.satirlar.extend(s);
        r.vurgu.resize(r.satirlar.len(), 0);
    }
    kontrol(crate::pdf::rapor(&r, &v.firma), "uzun");
}

#[test]
fn cek_senet_etkileri() {
    let (d, _, m, t, kasa) = kur();
    let cek = |alinan: bool, cari: i64, durum: &str| Evrak {
        tur: "Çek".into(),
        alinan,
        no: "A-1".into(),
        cari_id: Some(cari),
        tutar: 5000.0,
        tarih: "2026-01-10".into(),
        vade: "2026-03-10".into(),
        durum: durum.into(),
        ..Default::default()
    };
    // Müşteriden çek alınır: alacak 5.000 düşer, kasa değişmez.
    let id = d.evrak(&cek(true, m, "Portföyde")).unwrap();
    let oz = Ozet::hesapla(&d.yukle().unwrap());
    assert!((oz.bakiye(m) - 20250.0).abs() < 1e-6);
    assert!((oz.kasa(kasa) + 40400.0).abs() < 1e-6);
    // Tahsil edilince kasaya girer.
    d.evrak(&Evrak {
        id,
        durum: "Tahsil edildi".into(),
        durum_tarih: "2026-03-10".into(),
        hesap_id: Some(kasa),
        ..cek(true, m, "")
    })
    .unwrap();
    let oz = Ozet::hesapla(&d.yukle().unwrap());
    assert!((oz.kasa(kasa) + 35400.0).abs() < 1e-6 && (oz.bakiye(m) - 20250.0).abs() < 1e-6);
    // Ciro edilirse tedarikçi borcu düşer, kasa değişmez.
    d.evrak(&Evrak {
        id,
        durum: "Ciro edildi".into(),
        durum_tarih: "2026-02-01".into(),
        hesap_id: None,
        ciro_id: Some(t),
        ..cek(true, m, "")
    })
    .unwrap();
    let oz = Ozet::hesapla(&d.yukle().unwrap());
    assert!((oz.bakiye(t) + 25300.0).abs() < 1e-6 && (oz.kasa(kasa) + 40400.0).abs() < 1e-6);
    // Karşılıksız çıkarsa müşterinin alacağı geri gelir.
    d.evrak(&Evrak {
        id,
        durum: "Karşılıksız".into(),
        durum_tarih: "2026-03-11".into(),
        ..cek(true, m, "")
    })
    .unwrap();
    let v = d.yukle().unwrap();
    assert!((Ozet::hesapla(&v).bakiye(m) - 25250.0).abs() < 1e-6);
    assert!(crate::hesap::evrak_kalemleri(&v).is_empty());
    // Verilen çek tedarikçi borcunu düşürür, ödenince kasadan çıkar.
    let vid = d.evrak(&cek(false, t, "Ödenecek")).unwrap();
    assert!((Ozet::hesapla(&d.yukle().unwrap()).bakiye(t) + 25300.0).abs() < 1e-6);
    assert_eq!(crate::hesap::evrak_kalemleri(&d.yukle().unwrap()).len(), 1);
    d.evrak(&Evrak {
        id: vid,
        durum: "Ödendi".into(),
        durum_tarih: "2026-03-10".into(),
        hesap_id: Some(kasa),
        ..cek(false, t, "")
    })
    .unwrap();
    let v = d.yukle().unwrap();
    assert!((Ozet::hesapla(&v).kasa(kasa) + 45400.0).abs() < 1e-6);
    let r = crate::rapor::evrak_listesi(&v, None, false);
    assert_eq!(r.satirlar.len(), 2);
    assert!(crate::pdf::rapor(&r, &v.firma).starts_with(b"%PDF"));
    // Evrakı olan cari silinemez.
    assert!(d.sil("cari", t).is_err());
}

#[test]
fn belirsiz_vade_gecikmis_sayilmaz() {
    let (mut d, u, m, ..) = kur();
    // Eski tarihli, vadesi belirsiz satış: kapanmamış kalem ama hiçbir zaman "vadesi geçti" değil.
    d.fatura(&Fatura {
        no: "STF-0002".into(),
        tur: Tur::Satis,
        cari_id: Some(m),
        tarih: "2020-01-01".into(),
        vade: String::new(),
        satirlar: vec![satir(u, 1.0, 100.0, 0.0)],
        ..Default::default()
    })
    .unwrap();
    let v = d.yukle().unwrap();
    let k = acik_kalemler(&v, m);
    let b = k
        .iter()
        .find(|k| k.belge == "STF-0002")
        .expect("belirsiz kalem açık olmalı");
    assert!(!vadeli(&b.vade));
    assert!(gecikme(&b.vade) < 0);
    assert_eq!(vade_metni(&b.vade), "Belirsiz");
    // Yaşlandırma: 100 TL "Vadesi belirsiz" sütununda (1. sütun), gecikmiş sütunlarda değil.
    let r = crate::rapor::yaslandirma(&v, true);
    let s = r.satirlar.iter().find(|s| s[0] == "Öztürk Kasap").unwrap();
    assert_eq!(s[1], "100,00");
}

#[test]
fn ekstrede_fatura_kalemleri() {
    let (mut d, u, m, ..) = kur();
    d.fatura(&Fatura {
        no: "STF-0002".into(),
        tur: Tur::Satis,
        cari_id: Some(m),
        tarih: "2026-01-04".into(),
        vade: "2026-01-04".into(),
        satirlar: vec![satir(u, 2.0, 500.0, 1.0), satir(u, 3.0, 400.0, 1.0)],
        ..Default::default()
    })
    .unwrap();
    let v = d.yukle().unwrap();
    let kalemli = crate::rapor::cari_ekstre(&v, m, "", "", true);
    let kalemsiz = crate::rapor::cari_ekstre(&v, m, "", "", false);
    // STF-0001'de 1, STF-0002'de 2 kalem var.
    assert_eq!(kalemli.vurgu.iter().filter(|x| **x == 3).count(), 3);
    assert_eq!(kalemsiz.vurgu.iter().filter(|x| **x == 3).count(), 0);
    assert_eq!(kalemli.satirlar.len(), kalemsiz.satirlar.len() + 3);
    // Kalem satırı faturanın hemen altında, tutarlar ve bakiye boş.
    let i = kalemli
        .satirlar
        .iter()
        .position(|s| s[1] == "STF-0002")
        .unwrap();
    assert_eq!(kalemli.vurgu[i + 1], 3);
    assert!(kalemli.satirlar[i + 1][2].starts_with("Dana but · 2 kg × 500,00"));
    assert!(kalemli.satirlar[i + 1][4..].iter().all(|x| x.is_empty()));
    assert_eq!(kalemli.ozet, kalemsiz.ozet);
    let pdf = crate::pdf::rapor(&kalemli, &v.firma);
    assert!(pdf.starts_with(b"%PDF"));
    // Görsel kontrol için: MASAT_PDF_DIR verilirse PDF'ler oraya yazılır (normal test çalışması dosya bırakmaz).
    if let Ok(dir) = std::env::var("MASAT_PDF_DIR") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::write(dir.join("ekstre_kalemli.pdf"), pdf).unwrap();
        let mut f = v
            .faturalar
            .iter()
            .find(|f| f.no == "STF-0002")
            .unwrap()
            .clone();
        f.vade = String::new();
        std::fs::write(dir.join("fatura_belirsiz.pdf"), crate::pdf::fatura(&f, &v)).unwrap();
    }
}

#[test]
fn esit_karli_urunler_sabit_sirada() {
    let mut d = db();
    let kasa = d.yukle().unwrap().hesaplar[0].id;
    for i in 0..12 {
        let u = d
            .urun(&Urun {
                kod: format!("U{i:02}"),
                ad: format!("Ürün {i:02}"),
                birim: "Adet".into(),
                ..Default::default()
            })
            .unwrap();
        d.fatura(&Fatura {
            no: format!("ALF-{i:04}"),
            tur: Tur::Alis,
            hesap_id: Some(kasa),
            tarih: "2026-01-01".into(),
            satirlar: vec![satir(u, 5.0, 10.0, 0.0)],
            ..Default::default()
        })
        .unwrap();
        d.fatura(&Fatura {
            no: format!("STF-{i:04}"),
            tur: Tur::Satis,
            hesap_id: Some(kasa),
            tarih: "2026-01-02".into(),
            satirlar: vec![satir(u, 1.0, 20.0, 0.0)],
            ..Default::default()
        })
        .unwrap();
    }
    let v = d.yukle().unwrap();
    let ilk = crate::rapor::kar_zarar(&v, "", "").0.satirlar;
    for _ in 0..20 {
        assert_eq!(crate::rapor::kar_zarar(&v, "", "").0.satirlar, ilk);
        assert_eq!(
            crate::rapor::satis_urun(&v, "", "").satirlar,
            crate::rapor::satis_urun(&v, "", "").satirlar
        );
    }
    // Hepsinin kârı eşit (10 TL): ada göre sıralı.
    assert_eq!(ilk[0][0], "Ürün 00");
    assert_eq!(ilk[11][0], "Ürün 11");
}

#[test]
fn vade_takibi_ayari() {
    let d = db();
    assert!(d.yukle().unwrap().ayar.vade_takibi, "varsayılan açık");
    d.ayar(&Ayar {
        vade_takibi: false,
        ..Default::default()
    })
    .unwrap();
    assert!(!d.yukle().unwrap().ayar.vade_takibi);
    d.ayar(&Ayar {
        vade_takibi: true,
        ..Default::default()
    })
    .unwrap();
    assert!(d.yukle().unwrap().ayar.vade_takibi);
}

#[test]
fn fatura_vade_metni() {
    use crate::rapor::fatura_vade;
    assert_eq!(fatura_vade("", "2026-01-01"), "Belirsiz");
    assert_eq!(fatura_vade("2026-01-01", "2026-01-01"), "Yok");
    assert_eq!(fatura_vade("2026-01-31", "2026-01-01"), "31.01.2026");
}

#[test]
fn tema_ayari() {
    let d = Db::ac(std::path::Path::new(":memory:"), None).unwrap();
    assert!(!d.yukle().unwrap().ayar.koyu_tema, "varsayılan aydınlık");
    d.ayar(&Ayar {
        koyu_tema: true,
        vade_takibi: false,
        ..Default::default()
    })
    .unwrap();
    let a = d.yukle().unwrap().ayar;
    assert!(a.koyu_tema && !a.vade_takibi, "ayarlar birbirini ezmez");
}

#[test]
fn dar_pencerede_kuculur() {
    assert_eq!(crate::sigan_zum(1.0, 1280.0), 1.0);
    assert!((crate::sigan_zum(1.0, 1000.0) * 1200.0 - 1000.0).abs() < 0.1);
    assert_eq!(crate::sigan_zum(1.3, 1000.0), 1.3, "kullanıcı büyüttü");
    assert_eq!(crate::sigan_zum(0.8, 1280.0), 0.8, "kullanıcı küçülttü");
}

/// Ekstre PDF'i ekrandaki ekstreyle aynı tutarları verir; kalemler + KDV fatura tutarına eşittir.
#[test]
fn ekstre_pdf_tutarlari() {
    let (mut d, u, m, ..) = kur();
    for i in 0..70 {
        d.fatura(&Fatura {
            no: format!("STF-1{i:03}"),
            tur: Tur::Satis,
            cari_id: Some(m),
            tarih: gun_ekle("2026-02-01", i),
            vade: gun_ekle("2026-02-01", i + 30),
            satirlar: (0..1 + i % 4)
                .map(|k| satir(u, 1.0 + k as f64, 500.0, 1.0))
                .collect(),
            ..Default::default()
        })
        .unwrap();
    }
    let v = d.yukle().unwrap();
    for (bas, bit) in [("", ""), ("2026-03-01", "2026-03-31"), ("2030-01-01", "")] {
        let e = crate::rapor::cari_ekstre_pdf(&v, m, bas, bit, true);
        let r = crate::rapor::cari_ekstre(&v, m, bas, bit, false);
        let oz = |ad: &str| r.ozet.iter().find(|o| o.0 == ad).map(|o| o.1.clone());
        assert_eq!(oz("Toplam borç").unwrap(), para(e.artis));
        assert_eq!(oz("Toplam alacak").unwrap(), para(e.azalis));
        assert!(oz("Bakiye").unwrap().starts_with(&para(e.bakiye.abs())));
        assert!((e.devreden + e.artis - e.azalis - e.bakiye).abs() < 0.005);
        assert_eq!(oz("Devreden bakiye").is_some(), e.devreden.abs() > 0.005);
        for s in e.satirlar.iter().filter(|s| !s.kalemler.is_empty()) {
            let t: f64 = s.kalemler.iter().map(|k| sayi(&k[2]).unwrap()).sum();
            assert!((t - s.tutar.abs()).abs() < 0.02, "{}", s.belge);
        }
        assert!(crate::pdf::ekstre(&e, &v.firma).starts_with(b"%PDF"));
    }
    let h = v.hesaplar[0].id;
    let e = crate::rapor::hesap_ekstre_pdf(&v, h, "", "");
    assert!((e.bakiye - Ozet::hesapla(&v).kasa(h)).abs() < 0.005);
    assert!(crate::pdf::ekstre(&e, &v.firma).starts_with(b"%PDF"));
}
/// Görsel kontrol: MASAT_PDF_DIR verilirse örnek verilerle ekstre, fatura, makbuz ve rapor PDF'leri yazar.
#[cfg(debug_assertions)]
#[test]
fn ornek_pdfler() {
    let Ok(dir) = std::env::var("MASAT_PDF_DIR") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let yaz = |ad: &str, b: Vec<u8>| std::fs::write(dir.join(format!("{ad}.pdf")), b).unwrap();
    let mut d = db();
    crate::demo::doldur(&mut d).unwrap();
    let b = bugun();
    let hazirla = |v: &Veri, on: &str| {
        for c in &v.cariler {
            let e = crate::rapor::cari_ekstre_pdf(v, c.id, "", "", true);
            yaz(&format!("{on}_{}", c.kod), crate::pdf::ekstre(&e, &v.firma));
        }
    };
    let v = d.yukle().unwrap();
    hazirla(&v, "kisa");
    let c = v
        .cariler
        .iter()
        .find(|c| c.unvan == "Öztürk Kasap")
        .unwrap();
    let e = crate::rapor::cari_ekstre_pdf(&v, c.id, &gun_ekle(&b, -15), "", false);
    yaz("devreden", crate::pdf::ekstre(&e, &v.firma));
    let e = crate::rapor::hesap_ekstre_pdf(&v, v.hesaplar[0].id, "", "");
    yaz("hesap", crate::pdf::ekstre(&e, &v.firma));
    yaz("fatura", crate::pdf::fatura(&v.faturalar[0], &v));
    yaz("makbuz", crate::pdf::makbuz(&v.finler[0], &v));
    let h = v.personel_hareketleri.iter().find(|h| h.tur == "Avans");
    yaz(
        "personel_makbuz",
        crate::pdf::personel_makbuz(h.unwrap(), &v),
    );
    let e = crate::rapor::personel_ekstre_pdf(&v, v.personeller[0].id, "", "");
    yaz("personel_ekstre", crate::pdf::ekstre(&e, &v.firma));
    let r = crate::rapor::personel_durum(&v, "", "");
    yaz("personel_durum", crate::pdf::rapor(&r, &v.firma));
    let r = crate::rapor::kar_zarar(&v, "", "").0;
    yaz("rapor", crate::pdf::rapor(&r, &v.firma));
    crate::demo::kalabalik(&mut d).unwrap();
    let mut v = d.yukle().unwrap();
    hazirla(&v, "uzun");
    // Uç durumlar: 70 kalemli fatura, çok satırlı adres, logo (MASAT_LOGO), hareketsiz dönem, vade takibi kapalı.
    v.firma.logo = std::env::var("MASAT_LOGO").unwrap_or_default();
    let c = v
        .cariler
        .iter_mut()
        .find(|c| c.unvan == "Öztürk Kasap")
        .unwrap();
    c.adres = "Kemeraltı Çarşısı 871 Sokak\nNo: 14/B Konak / İzmir".into();
    (c.vd, c.vkn) = ("Konak".into(), "1234567890".into());
    let id = c.id;
    let f = v.faturalar.iter_mut().find(|f| f.no == "STF-0001").unwrap();
    f.satirlar = f.satirlar.iter().cycle().take(70).cloned().collect();
    let e = crate::rapor::cari_ekstre_pdf(&v, id, &f_tarih(&v, "STF-0001"), "", true);
    yaz("cok_kalemli", crate::pdf::ekstre(&e, &v.firma));
    v.ayar.vade_takibi = false;
    let e = crate::rapor::cari_ekstre_pdf(&v, id, "2030-01-01", "2030-01-31", true);
    yaz("hareketsiz", crate::pdf::ekstre(&e, &v.firma));
}
#[cfg(debug_assertions)]
fn f_tarih(v: &Veri, no: &str) -> String {
    v.faturalar
        .iter()
        .find(|f| f.no == no)
        .map(|f| f.tarih.clone())
        .unwrap_or_default()
}

#[test]
fn ikon_ve_menu_kaydi() {
    let i = crate::ikon();
    assert_eq!((i.width, i.height), (256, 256));
    let k = menu_kaydi("/home/ad/Yeni Klasör/%50 $x/masat-linux", "/i/masat.png");
    assert!(
        k.contains("\nExec=\"/home/ad/Yeni Klasör/%%50 \\\\$x/masat-linux\"\n"),
        "{k}"
    );
    assert!(k.contains("\nIcon=/i/masat.png\n"));
    // Elle deneme: XDG_DATA_HOME=<geçici klasör> MASAT_MENU_DENE=1 cargo test ikon_ve
    #[cfg(target_os = "linux")]
    if std::env::var("MASAT_MENU_DENE").is_ok() {
        menuye_ekle(crate::IKON).unwrap();
    }
}

/// Bağımlılık sürümü değişince lisans listesi de yenilenmeli: python3 araclar/lisanslar.py
#[test]
fn lisans_listesi_guncel() {
    use crate::ekran::ayarlar::{LISANS, UCUNCU_TARAF};
    assert!(LISANS.contains("GNU GENERAL PUBLIC LICENSE"));
    assert!(UCUNCU_TARAF.contains("| [OpenSSL]") && UCUNCU_TARAF.contains("| [SQLCipher]"));
    assert!(UCUNCU_TARAF.contains("ZETETIC LLC"));
    let kilit = include_str!("../Cargo.lock").replace('\r', "");
    let paketler: std::collections::HashSet<(&str, &str)> = kilit
        .split("[[package]]")
        .filter_map(|p| {
            let al = |k: &str| p.lines().find_map(|s| s.strip_prefix(k)?.strip_suffix('"'));
            Some((al("name = \"")?, al("version = \"")?))
        })
        .collect();
    let mut n = 0;
    for s in UCUNCU_TARAF.lines().filter(|s| s.starts_with("| ")) {
        let h: Vec<&str> = s.split('|').map(str::trim).collect();
        let ad = h[1].trim_start_matches('[').split(']').next().unwrap();
        if h[2].starts_with(|c: char| c.is_ascii_digit()) {
            assert!(paketler.contains(&(ad, h[2])), "liste eski: {ad} {}", h[2]);
            n += 1;
        }
    }
    assert!(n > 200, "{n}");
}

/// Klavyeden tek tek yazılmış gibi: her karakter imlecin yerine eklenir ve alan biçimlenir.
fn yaz(f: Bicim, bas: &str, imlec: usize, girdi: &str) -> (String, usize) {
    let (mut s, mut k) = (bas.to_string(), imlec);
    for c in girdi.chars() {
        let eski = s.clone();
        let mut v: Vec<char> = s.chars().collect();
        if c == '\u{8}' {
            if k == 0 {
                continue;
            }
            v.remove(k - 1);
            k -= 1;
        } else {
            v.insert(k, c);
            k += 1;
        }
        (s, k) = f(&eski, &v.iter().collect::<String>(), k);
    }
    (s, k)
}

#[test]
fn yazarken_bicimlenir() {
    let sil = '\u{8}';
    assert_eq!(yaz(para_bicimi, "", 0, "10000").0, "10.000");
    assert_eq!(yaz(para_bicimi, "", 0, "1234567,891").0, "1.234.567,89");
    assert_eq!(
        yaz(para_bicimi, "", 0, "1500.5").0,
        "1.500,5",
        "nokta ondalık sayılır"
    );
    assert_eq!(yaz(para_bicimi, "", 0, "12a3").0, "123");
    assert_eq!(yaz(para_bicimi, "", 0, ",5").0, "0,5");
    assert_eq!(yaz(para_bicimi, "", 0, "-250").0, "-250");
    assert_eq!(yaz(miktar_bicimi, "", 0, "12,3456").0, "12,345");
    // Ortaya yazma ve silme: imleç rakamların arasında kalır.
    assert_eq!(yaz(para_bicimi, "10.000", 1, "5"), ("150.000".into(), 2));
    assert_eq!(yaz(para_bicimi, "10.000", 6, &sil.to_string()).0, "1.000");
    assert_eq!(
        yaz(para_bicimi, "12.345", 3, &sil.to_string()),
        ("1.345".into(), 1),
        "noktayı silmek önündeki rakamı siler"
    );
    assert_eq!(para_bicimi("", "1500.5", 6).0, "1.500,5");
    // Yapıştırma: Türkçe yazım olduğu gibi okunur.
    assert_eq!(para_bicimi("", "12.500,75", 9).0, "12.500,75");
    assert_eq!(para_bicimi("", "12.500.000", 10).0, "12.500.000");
    assert_eq!(sayi(&yaz(para_bicimi, "", 0, "10000").0), Some(10000.0));

    assert_eq!(yaz(tarih_bicimi, "", 0, "11122026").0, "11.12.2026");
    assert_eq!(yaz(tarih_bicimi, "", 0, "1.5.2026").0, "01.05.2026");
    assert_eq!(
        yaz(tarih_bicimi, "", 0, "11"),
        ("11".into(), 2),
        "nokta sonraki rakamla gelir"
    );
    assert_eq!(yaz(tarih_bicimi, "", 0, "111"), ("11.1".into(), 4));
    assert_eq!(yaz(tarih_bicimi, "", 0, "1112202699").0, "11.12.2026");
    assert_eq!(
        yaz(
            tarih_bicimi,
            "11.12.2026",
            10,
            &format!("{sil}{sil}{sil}{sil}{sil}")
        )
        .0,
        "11.12"
    );
    assert_eq!(tarih_bicimi("", "2026-12-11", 10).0, "11.12.2026");
    assert_eq!(tarih_tamamla("11.12.26").as_deref(), Some("11.12.2026"));
    assert_eq!(
        iso(&yaz(tarih_bicimi, "", 0, "11122026").0).unwrap(),
        "2026-12-11"
    );

    assert_eq!(
        yaz(iban_bicimi, "", 0, "tr330006100519786457841326").0,
        "TR33 0006 1005 1978 6457 8413 26"
    );
    assert_eq!(
        yaz(telefon_bicimi, "", 0, "05321000000").0,
        "0532 100 00 00"
    );
    assert_eq!(yaz(telefon_bicimi, "", 0, "2320000000").0, "232 000 00 00");
    assert_eq!(yaz(telefon_bicimi, "", 0, "+90 532").0, "+90 532");
    assert_eq!(yaz(rakam_bicimi, "", 0, "30 gün").0, "30");
}

/// Gerçek alanda deneme: arayüz ekransız çalıştırılır, alana tuş tuş yazılır.
fn alana_yaz(alan: fn(&mut egui::Ui, &mut String), olaylar: Vec<egui::Event>) -> String {
    use eframe::egui;
    let ctx = egui::Context::default();
    let mut s = String::new();
    let kare = |ev: Vec<egui::Event>, odak: bool, s: &mut String| {
        let girdi = egui::RawInput {
            events: ev,
            ..Default::default()
        };
        let mut cikti = ctx.run_ui(girdi, |ui| {
            let id = ui.next_auto_id();
            alan(ui, s);
            if odak {
                ui.memory_mut(|m| m.request_focus(id));
            }
        });
        cikti.textures_delta.clear();
    };
    kare(vec![], true, &mut s);
    kare(vec![], false, &mut s);
    for e in olaylar {
        kare(vec![e], false, &mut s);
    }
    s
}
use eframe::egui;
fn harfler(t: &str) -> Vec<egui::Event> {
    t.chars()
        .map(|c| egui::Event::Text(c.to_string()))
        .collect()
}
fn tus(k: egui::Key) -> egui::Event {
    egui::Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }
}

#[test]
fn alanlar_yazarken_bicimlenir() {
    use crate::ekran::{para_alani, tarih_alani};
    let para = |ui: &mut egui::Ui, s: &mut String| {
        para_alani(ui, s, 120.0, "");
    };
    let tarih = |ui: &mut egui::Ui, s: &mut String| {
        tarih_alani(ui, s, 110.0);
    };
    assert_eq!(alana_yaz(para, harfler("10000")), "10.000");
    assert_eq!(alana_yaz(para, harfler("1250000,5")), "1.250.000,5");
    assert_eq!(alana_yaz(tarih, harfler("11122026")), "11.12.2026");
    // İmleç yerinde kalır: başa gidip 5 yazmak 510.000 yapar, sona gidip silmek son rakamı siler.
    let mut e = harfler("10000");
    e.push(tus(egui::Key::Home));
    e.extend(harfler("5"));
    assert_eq!(alana_yaz(para, e), "510.000");
    let mut e = harfler("123456");
    e.push(tus(egui::Key::Backspace));
    assert_eq!(alana_yaz(para, e), "12.345");
}

/// Geri yükleme yalnızca sağlam ve tetikleyici / görünüm içermeyen Masat yedeklerini kabul eder.
#[test]
fn yedek_denetimi() {
    let dir = std::env::temp_dir().join(format!("masat_yedek_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (iyi, kotu, yabanci) = (
        dir.join("iyi.db"),
        dir.join("kotu.db"),
        dir.join("yabanci.db"),
    );
    db().yedekle(&iyi).unwrap();
    assert!(Db::yedek_denetle(&iyi, None).is_ok());
    std::fs::copy(&iyi, &kotu).unwrap();
    let c = rusqlite::Connection::open(&kotu).unwrap();
    c.execute_batch("CREATE TRIGGER t AFTER INSERT ON cari BEGIN DELETE FROM fatura; END;")
        .unwrap();
    drop(c);
    assert!(
        Db::yedek_denetle(&kotu, None).is_err(),
        "tetikleyicili yedek reddedilmeli"
    );
    rusqlite::Connection::open(&yabanci)
        .unwrap()
        .execute_batch("CREATE TABLE x(a);")
        .unwrap();
    assert!(
        Db::yedek_denetle(&yabanci, None).is_err(),
        "başka bir SQLite dosyası reddedilmeli"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn veri_klasoru_kilitlenir() {
    use std::os::unix::fs::PermissionsExt;
    let d = std::env::temp_dir().join(format!("masat_izin_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    klasoru_kilitle(&d);
    assert_eq!(
        std::fs::metadata(&d).unwrap().permissions().mode() & 0o777,
        0o700
    );
    let _ = std::fs::remove_dir_all(&d);
}

fn personel(d: &Db, ad: &str, maas: f64, giris: &str) -> i64 {
    d.personel(&Personel {
        ad: ad.into(),
        maas,
        giris: giris.into(),
        ..Default::default()
    })
    .unwrap()
}
fn hareket(p: i64, tur: &str, tarih: &str, tutar: f64, hesap: Option<i64>) -> PersonelHareket {
    PersonelHareket {
        personel_id: p,
        tur: tur.into(),
        tarih: tarih.into(),
        donem: if tur == "Maaş" {
            tarih[..7].into()
        } else {
            String::new()
        },
        tutar,
        hesap_id: hesap,
        ..Default::default()
    }
}

/// Bir personele aynı ayın maaşı yalnızca bir kez yazılır; avans tekrarlanabilir.
#[test]
fn personel_kaydi_ve_tek_maas() {
    let (d, _, _, _, kasa) = kur();
    let p = personel(&d, "Ahmet Yılmaz", 30000.0, "2025-03-12");
    let q = personel(&d, "Mehmet Kaya", 25000.0, "");
    let m = hareket(p, "Maaş", "2026-01-31", 30000.0, None);
    let id = d.personel_hareket(&m).unwrap();
    assert_eq!(
        d.personel_hareket(&m).unwrap_err(),
        "Bu ayın maaşı zaten yazılmış."
    );
    // Aynı kaydı düzenlemek, başka ay ve başka personel serbesttir.
    d.personel_hareket(&PersonelHareket {
        id,
        tutar: 31000.0,
        ..m.clone()
    })
    .unwrap();
    d.personel_hareket(&hareket(p, "Maaş", "2026-02-28", 30000.0, None))
        .unwrap();
    d.personel_hareket(&hareket(q, "Maaş", "2026-01-31", 25000.0, None))
        .unwrap();
    for _ in 0..2 {
        d.personel_hareket(&hareket(p, "Avans", "2026-01-10", 500.0, Some(kasa)))
            .unwrap();
    }
    let v = d.yukle().unwrap();
    assert_eq!(v.personeller.len(), 2);
    assert_eq!(v.personel_ad(p), "Ahmet Yılmaz");
    assert_eq!(v.personel(p).unwrap().giris, "2025-03-12");
    assert_eq!(v.personel_hareketleri.len(), 5);
    let h = v.personel_hareketleri.iter().find(|h| h.id == id).unwrap();
    assert_eq!((h.tutar, h.donem.as_str()), (31000.0, "2026-01"));
}
#[test]
fn hareketli_personel_ve_hesabi_silinmez() {
    let d = db();
    let p = personel(&d, "Ahmet", 30000.0, "");
    let bos = personel(&d, "Yanlış kayıt", 0.0, "");
    let banka = d
        .hesap(&Hesap {
            ad: "Banka".into(),
            tur: "Banka".into(),
            ..Default::default()
        })
        .unwrap();
    d.personel_hareket(&hareket(p, "Avans", "2026-01-10", 500.0, Some(banka)))
        .unwrap();
    assert!(d.sil("personel", p).unwrap_err().contains("bağlı işlemler"));
    assert!(
        d.sil("hesap", banka)
            .unwrap_err()
            .contains("bağlı işlemler")
    );
    d.sil("personel", bos).unwrap();
}
#[test]
fn maaslari_yaz_ya_hep_ya_hic() {
    let mut d = db();
    let p = personel(&d, "Ahmet", 30000.0, "");
    let q = personel(&d, "Mehmet", 25000.0, "");
    let (a, b) = (
        hareket(p, "Maaş", "2026-01-31", 30000.0, None),
        hareket(q, "Maaş", "2026-01-31", 25000.0, None),
    );
    assert!(d.maaslari_yaz(&[a.clone(), b.clone(), a.clone()]).is_err());
    assert!(d.yukle().unwrap().personel_hareketleri.is_empty());
    assert_eq!(d.maaslari_yaz(&[a, b]).unwrap(), 2);
    assert_eq!(d.yukle().unwrap().personel_hareketleri.len(), 2);
}
/// 1.3.1 dosyası (sürüm 0) yükseltilir; daha yeni sürümün dosyasına dokunulmaz.
#[test]
fn yeni_surum_dosyasi_acilmaz() {
    let dir = std::env::temp_dir().join(format!("masat_surum_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let yol = dir.join("a.db");
    let surum = |yaz: Option<i64>| -> i64 {
        let c = rusqlite::Connection::open(&yol).unwrap();
        if let Some(s) = yaz {
            c.pragma_update(None, "user_version", s).unwrap();
        }
        c.query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap()
    };
    drop(Db::ac(&yol, None).unwrap());
    assert_eq!(surum(None), SEMA_SURUM);
    surum(Some(0));
    drop(Db::ac(&yol, None).unwrap());
    assert_eq!(surum(None), SEMA_SURUM);
    surum(Some(SEMA_SURUM + 1));
    for hata in [
        Db::ac(&yol, None).err().unwrap(),
        Db::yedek_denetle(&yol, None).unwrap_err(),
    ] {
        assert!(hata.contains("daha yeni bir Masat sürümü"), "{hata}");
    }
    assert_eq!(surum(None), SEMA_SURUM + 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Avans gider sayılmaz; maaş, girildiği güne değil ait olduğu aya gider yazılır.
#[test]
fn personel_kalan_kasa_ve_kar() {
    use crate::rapor::{gider_raporu, kar_zarar, kdv_raporu, personel_durum, personel_ekstre_pdf};
    let (d, _, _, _, kasa) = kur();
    d.gider(&Gider {
        tarih: "2026-01-05".into(),
        kategori: "Kira".into(),
        tutar: 1200.0,
        kdv: 20.0,
        hesap_id: kasa,
        ..Default::default()
    })
    .unwrap();
    let once = d.yukle().unwrap();
    let kasa_once = Ozet::hesapla(&once).kasa(kasa);
    let net = |v: &Veri, a: &str, b: &str| kar_zarar(v, a, b).1.net();
    let ocak = net(&once, "2026-01-01", "2026-01-31");
    let subat = net(&once, "2026-02-01", "2026-02-28");
    let kdv = kdv_raporu(&once, "", "").satirlar;

    let p = personel(&d, "Ahmet", 30000.0, "");
    for (tur, t, tutar) in [
        ("Avans", "2026-01-10", 5000.0),
        ("Ödeme", "2026-02-05", 20000.0),
        ("İade", "2026-02-06", 1000.0),
    ] {
        d.personel_hareket(&hareket(p, tur, t, tutar, Some(kasa)))
            .unwrap();
    }
    // Ocak maaşı 3 Şubat'ta giriliyor.
    d.personel_hareket(&PersonelHareket {
        donem: "2026-01".into(),
        ..hareket(p, "Maaş", "2026-02-03", 30000.0, None)
    })
    .unwrap();
    let v = d.yukle().unwrap();
    let oz = Ozet::hesapla(&v);
    assert_eq!(oz.personel_kalan(p), 6000.0);
    assert!((oz.kasa(kasa) - (kasa_once - 24000.0)).abs() < 0.005);
    assert!((net(&v, "2026-01-01", "2026-01-31") - (ocak - 30000.0)).abs() < 0.005);
    assert!((net(&v, "2026-02-01", "2026-02-28") - subat).abs() < 0.005);
    assert_eq!(kdv_raporu(&v, "", "").satirlar, kdv);

    // Gider raporu: maaş ayrı satırda, KDV'siz; toplam kâr raporundaki giderle tutar.
    let g = gider_raporu(&v, "", "");
    let s = g
        .satirlar
        .iter()
        .find(|s| s[0] == "Personel maaşları")
        .unwrap();
    assert_eq!(s[1..], ["1", "30.000,00", "0,00", "30.000,00"]);
    assert_eq!(g.ozet[0].1, "31.200,00 TL");
    assert_eq!(kar_zarar(&v, "", "").1.gider, 31000.0);

    // Personel durumu: devreden + hareketler = kalan; ekstre personelin gözünden, işareti ters.
    let r = personel_durum(&v, "2026-02-01", "");
    assert_eq!(
        r.satirlar[0][2..],
        [
            "25.000,00",
            "0,00",
            "0,00",
            "20.000,00",
            "1.000,00",
            "6.000,00"
        ]
    );
    let e = personel_ekstre_pdf(&v, p, "", "");
    assert_eq!(e.bakiye, -6000.0);
    assert!(e.kutu.contains("alacağınız"), "{}", e.kutu);
    assert!(crate::pdf::ekstre(&e, &v.firma).starts_with(b"%PDF"));
}
#[test]
fn maas_onerisi() {
    let p = |giris: &str, cikis: &str| Personel {
        maas: 30000.0,
        giris: giris.into(),
        cikis: cikis.into(),
        ..Default::default()
    };
    for (giris, cikis, donem, tutar) in [
        ("", "", "2026-02", 30000.0),
        ("2025-01-01", "", "2026-01", 30000.0),
        ("2026-01-01", "2026-01-31", "2026-01", 30000.0),
        ("2026-02-01", "2026-02-28", "2026-02", 30000.0),
        ("2026-01-02", "", "2026-01", 30000.0), // 30 gün
        ("2026-01-16", "", "2026-01", 16000.0),
        ("2026-01-10", "2026-01-19", "2026-01", 10000.0),
        ("2025-01-01", "2026-01-15", "2026-01", 15000.0),
        ("2025-01-01", "2026-01-15", "2026-02", 0.0),
        ("2026-03-01", "", "2026-02", 0.0),
    ] {
        assert_eq!(
            onerilen_maas(&p(giris, cikis), donem),
            tutar,
            "{giris} {cikis} {donem}"
        );
    }
    assert_eq!(ay_sonu("2026-02"), "2026-02-28");
    assert_eq!(ay_sonu("2028-02"), "2028-02-29");
    assert_eq!(ay_sonu("2026-12"), "2026-12-31");
    assert_eq!(ay_adi("2026-02"), "Şubat 2026");
}

#[test]
fn personel_makbuzu() {
    use crate::pdf::{personel_makbuz, personel_makbuz_basligi};
    let (d, _, _, _, kasa) = kur();
    let p = personel(&d, "Şükrü Çağlar", 30000.0, "");
    let v = d.yukle().unwrap();
    for (tur, baslik) in [
        ("Avans", "PERSONEL AVANS MAKBUZU"),
        ("Ödeme", "PERSONEL ÖDEME MAKBUZU"),
        ("İade", "PERSONEL İADE MAKBUZU"),
    ] {
        assert_eq!(personel_makbuz_basligi(tur), baslik);
        let h = hareket(p, tur, "2026-01-10", 500.0, Some(kasa));
        assert!(personel_makbuz(&h, &v).starts_with(b"%PDF"));
    }
}
/// Personel formlarının denetimi: hatalı giriş kaydedilmez, geçerli giriş doğru çevrilir.
#[test]
fn personel_form_denetimi() {
    use crate::ekran::personel::{HareketForm, PersonelForm};
    let f = PersonelForm {
        ad: " Ahmet ".into(),
        maas: "30.000,00".into(),
        giris: "12.03.2025".into(),
        cikis: "31.01.2026".into(),
        ..Default::default()
    };
    let p = f.coz().unwrap();
    assert_eq!((p.ad.as_str(), p.maas), ("Ahmet", 30000.0));
    assert_eq!(
        (p.giris.as_str(), p.cikis.as_str()),
        ("2025-03-12", "2026-01-31")
    );
    let bozuk = |d: &dyn Fn(&mut PersonelForm)| {
        let mut g = f.clone();
        d(&mut g);
        g.coz().is_err()
    };
    assert!(bozuk(&|g| g.ad = "  ".into()));
    assert!(bozuk(&|g| g.maas = "-5".into()));
    assert!(bozuk(&|g| g.maas = "abc".into()));
    assert!(bozuk(&|g| g.giris = "45.01.2025".into()));
    assert!(bozuk(&|g| g.cikis = "11.03.2025".into()));

    let h = HareketForm {
        personel: Some(1),
        tur: "Avans".into(),
        tarih: "10.01.2026".into(),
        tutar: "1.500".into(),
        hesap: Some(1),
        ..Default::default()
    };
    let x = h.coz().unwrap();
    assert_eq!((x.tutar, x.tarih.as_str()), (1500.0, "2026-01-10"));
    let bozuk = |d: &dyn Fn(&mut HareketForm)| {
        let mut g = h.clone();
        d(&mut g);
        g.coz().is_err()
    };
    assert!(bozuk(&|g| g.personel = None));
    assert!(bozuk(&|g| g.hesap = None));
    assert!(bozuk(&|g| g.tutar = "0".into()));
    assert!(bozuk(&|g| g.tarih = String::new()));
    // Maaş kaydı düzenlenirken hesap aranmaz ve hiçbir zaman hesaba bağlanmaz.
    let m = HareketForm {
        tur: "Maaş".into(),
        donem: "2026-01".into(),
        ..h.clone()
    };
    assert_eq!(m.coz().unwrap().hesap_id, None);
}
/// Aylık maaş listesi: yazılmış ay yeniden yazılamaz, çalışmayan listelenmez.
#[test]
fn maas_listesi() {
    use crate::ekran::personel::MaasForm;
    let d = db();
    let a = personel(&d, "Ahmet", 30000.0, "");
    let b = personel(&d, "Mehmet", 25000.0, "2026-01-16");
    personel(&d, "Yeni", 20000.0, "2026-02-01");
    let c = personel(&d, "Maaşı girilmemiş", 0.0, "");
    d.personel_hareket(&hareket(a, "Maaş", "2026-01-31", 30000.0, None))
        .unwrap();
    let f = MaasForm::hazirla(&d.yukle().unwrap(), "2026-01");
    let ozet: Vec<_> = f
        .satirlar
        .iter()
        .map(|s| (s.personel_id, s.sec, s.tutar.as_str(), s.yazilmis))
        .collect();
    assert_eq!(
        ozet,
        [
            (a, false, "30.000", true),
            (c, false, "", false),
            (b, true, "13.333,33", false)
        ]
    );
    let y = f.coz().unwrap();
    assert_eq!(y.len(), 1);
    assert_eq!(
        (y[0].personel_id, y[0].donem.as_str(), y[0].tutar),
        (b, "2026-01", 13333.33)
    );
}

/// Veritabanı açılamadıysa geri yükleme, açılamayan dosyayı saklamadan üzerine yazmaz.
#[test]
fn acilamayan_veritabani_saklanir() {
    use crate::kasa_dosya::geri_yukle;
    let dir = std::env::temp_dir().join(format!("masat_geri_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (yol, yedek, guv) = (dir.join("masat.db"), dir.join("y.db"), dir.join("guv.db"));
    let eski = db();
    personel(&eski, "Yedekteki", 1.0, "");
    eski.yedekle(&yedek).unwrap();
    // Asıl dosya daha yeni sürümden: program onu açamaz, geçici veritabanıyla başlar.
    let asil = Db::ac(&yol, None).unwrap();
    personel(&asil, "Asıl kayıt", 1.0, "");
    asil.c
        .pragma_update(None, "user_version", SEMA_SURUM + 1)
        .unwrap();
    drop(asil);
    assert!(Db::ac(&yol, None).is_err());
    let mut d = Db::gecici().unwrap();
    // Geçici veritabanına kayıt girilemez ve ondan yedek alınamaz.
    assert!(
        d.personel(&Personel {
            ad: "x".into(),
            ..Default::default()
        })
        .unwrap_err()
        .contains("kaydedilemez")
    );
    assert!(d.yedekle(&dir.join("bos.db")).is_err());
    geri_yukle(&mut d, &yol, &yedek, &guv, None, &None).unwrap();
    assert!(!d.gecici);
    assert_eq!(d.yukle().unwrap().personeller[0].ad, "Yedekteki");
    let c = rusqlite::Connection::open(&guv).unwrap();
    let ad: String = c
        .query_row("SELECT ad FROM personel", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ad, "Asıl kayıt");
    drop(c);
    // Olağan durumda güvenlik yedeği açık veritabanından alınır.
    personel(&d, "Sonradan", 1.0, "");
    geri_yukle(&mut d, &yol, &yedek, &guv, None, &None).unwrap();
    assert_eq!(d.yukle().unwrap().personeller.len(), 1);
    drop(d);
    assert_eq!(
        Db::ac(&guv, None)
            .unwrap()
            .yukle()
            .unwrap()
            .personeller
            .len(),
        2
    );
    let _ = std::fs::remove_dir_all(&dir);
}
/// Başka aya bakıp dönünce o ay için yazılan tutarlar ve seçimler durur.
#[test]
fn maas_formu_ay_degisince_korunur() {
    use crate::ekran::personel::MaasForm;
    let d = db();
    personel(&d, "Ahmet", 30000.0, "");
    personel(&d, "Mehmet", 25000.0, "");
    let v = d.yukle().unwrap();
    let mut f = MaasForm::hazirla(&v, "2026-01");
    f.satirlar[0].tutar = "32.500".into();
    f.satirlar[1].sec = false;
    f.ay_degistir(&v, "2026-02");
    assert_eq!(f.donem, "2026-02");
    assert_eq!(f.satirlar[0].tutar, "30.000");
    f.ay_degistir(&v, "2026-01");
    assert_eq!(f.satirlar[0].tutar, "32.500");
    assert!(!f.satirlar[1].sec);
}
/// Biri alacaklı, biri fazla almışsa tutarlar birbirini götürmez.
#[test]
fn personel_borcu_ve_fazla_odeme_ayri() {
    let (d, _, _, _, kasa) = kur();
    let a = personel(&d, "Alacaklı", 0.0, "");
    let b = personel(&d, "Fazla alan", 0.0, "");
    d.personel_hareket(&hareket(a, "Maaş", "2026-01-31", 10000.0, None))
        .unwrap();
    d.personel_hareket(&hareket(b, "Avans", "2026-01-31", 9000.0, Some(kasa)))
        .unwrap();
    let v = d.yukle().unwrap();
    assert_eq!(Ozet::hesapla(&v).personel_toplam(), (10000.0, 9000.0));
    let o = crate::rapor::personel_durum(&v, "", "").ozet;
    let bul = |ad: &str| o.iter().find(|x| x.0 == ad).unwrap().1.clone();
    assert_eq!(bul("Personele kalan borç"), "10.000,00 TL");
    assert_eq!(bul("Personele fazla ödenen"), "9.000,00");
}
/// Ay bitmeden yazılan maaş, ekstrede ayın son gününün tarihiyle anılır.
#[test]
fn ekstre_tarihi_maasi_kapsar() {
    let d = db();
    let p = personel(&d, "Ahmet", 0.0, "");
    d.personel_hareket(&hareket(p, "Maaş", "2099-12-10", 100.0, None))
        .unwrap();
    let v = d.yukle().unwrap();
    let e = crate::rapor::personel_ekstre_pdf(&v, p, "", "");
    assert_eq!(e.kutu, "31.12.2099 itibarıyla alacağınız");
    assert!(e.donem.ends_with("31.12.2099"), "{}", e.donem);
}
#[test]
fn olmayan_tarih_reddedilir() {
    for t in ["31.02.2026", "29.02.2026", "31.04.2026", "2026-02-30"] {
        assert_eq!(iso(t), None, "{t}");
    }
    assert_eq!(iso("29.02.2028").as_deref(), Some("2028-02-29"));
}
/// Seçili personel ayrılınca listeden kaybolup seçim başkasına geçmez.
#[test]
fn ayrilan_secili_personel_gorunur() {
    use crate::ekran::personel::gorunenler;
    let d = db();
    let a = personel(&d, "Ahmet", 0.0, "");
    let m = d
        .personel(&Personel {
            ad: "Mehmet".into(),
            cikis: "2026-01-31".into(),
            ..Default::default()
        })
        .unwrap();
    let v = d.yukle().unwrap();
    let ids = |hepsi, sec| -> Vec<i64> {
        gorunenler(&v, hepsi, sec, "2026-02-10")
            .iter()
            .map(|p| p.id)
            .collect()
    };
    assert_eq!(ids(false, Some(a)), [a]);
    assert_eq!(ids(false, Some(m)), [a, m]);
    assert_eq!(ids(true, None), [a, m]);
}

/// Veritabanı kitaplığı şifreleme desteğiyle derlenmiş.
#[test]
fn sqlcipher_var() {
    let s: String = db()
        .c
        .query_row("PRAGMA cipher_version", [], |r| r.get(0))
        .unwrap();
    assert!(!s.is_empty());
}

// --- Şifreleme anahtarları ---
use crate::anahtar::{AnahtarDosyasi, Kdf, VeriAnahtari, ekli, kod_duzelt};
/// Testler hızlı bitsin diye zayıf ayar; program Kdf::GUCLU kullanır.
const HIZLI: Kdf = Kdf {
    kib: 64,
    tur: 1,
    is: 1,
};
fn gecici_dizin(ad: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("masat_{ad}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn ayni(a: Option<VeriAnahtari>, b: &VeriAnahtari) -> bool {
    a.is_some_and(|a| *a.pragma() == *b.pragma())
}
#[test]
fn anahtar_parolayla_acilir() {
    let k = VeriAnahtari::yeni().unwrap();
    assert_ne!(*k.pragma(), *VeriAnahtari::yeni().unwrap().pragma());
    assert_eq!(k.pragma().len(), 67);
    let mut a = AnahtarDosyasi::default();
    a.parola_yaz(1, "Yönetici", "doğru parola", &k, HIZLI)
        .unwrap();
    assert!(ayni(a.parola_ac(1, "doğru parola"), &k));
    for p in ["yanlış parola", "", "doğru parola ", "Doğru parola"] {
        assert!(a.parola_ac(1, p).is_none(), "{p}");
    }
    assert!(a.parola_ac(2, "doğru parola").is_none());
    // Kısa parola kabul edilmez; harf sayılır, bayt değil.
    assert!(a.parola_yaz(1, "Y", "ğüşiöçı", &k, HIZLI).is_err());
    assert!(ayni(a.parola_ac(1, "doğru parola"), &k));
    // Başka kullanıcının satırına taşınan anahtar açılmaz.
    let m = a.metin().replace("P;1;", "P;2;");
    let govde = &m[..m.rfind("S;").unwrap()];
    let imzali = govde.to_string() + &crate::anahtar::saglama(govde);
    let tasinan = AnahtarDosyasi::coz(&imzali).unwrap();
    assert_eq!(tasinan.kullanicilar(), [(2, "Yönetici".to_string())]);
    assert!(tasinan.parola_ac(2, "doğru parola").is_none());
}
#[test]
fn parola_degisince_eskisi_gecmez() {
    let k = VeriAnahtari::yeni().unwrap();
    let mut a = AnahtarDosyasi::default();
    a.parola_yaz(1, "Yönetici", "eski parola", &k, HIZLI)
        .unwrap();
    a.parola_yaz(1, "Yönetici", "yeni parola", &k, HIZLI)
        .unwrap();
    assert!(a.parola_ac(1, "eski parola").is_none());
    assert!(ayni(a.parola_ac(1, "yeni parola"), &k));
    assert_eq!(a.kullanicilar(), [(1, "Yönetici".to_string())]);
    a.sil(1);
    assert!(a.kullanicilar().is_empty() && a.parola_ac(1, "yeni parola").is_none());
}
#[test]
fn kurtarma_kodu() {
    let k = VeriAnahtari::yeni().unwrap();
    let mut a = AnahtarDosyasi::default();
    let kod = a.kurtarma_yaz(&k, HIZLI).unwrap();
    assert_eq!(kod.split('-').map(str::len).collect::<Vec<_>>(), [4; 7]);
    assert!(!kod.contains(['I', 'L', 'O', 'U']));
    let bosluklu = kod.to_lowercase().replace('-', " ");
    for y in [kod.to_string(), bosluklu, kod.replace('-', "")] {
        assert!(ayni(a.kurtarma_ac(&y), &k), "{y}");
    }
    // Tek harf hatası ve yan yana iki harfin yer değiştirmesi denetim karakterlerinde yakalanır.
    let duz: Vec<char> = kod.replace('-', "").chars().collect();
    for i in 0..duz.len() {
        let mut y = duz.clone();
        y[i] = if y[i] == '7' { '8' } else { '7' };
        assert!(kod_duzelt(&y.iter().collect::<String>()).is_none(), "{i}");
        if i + 1 < 26 && duz[i] != duz[i + 1] {
            let mut y = duz.clone();
            y.swap(i, i + 1);
            assert!(kod_duzelt(&y.iter().collect::<String>()).is_none());
        }
    }
    assert!(kod_duzelt("").is_none() && kod_duzelt(&kod[..10]).is_none());
    // Yeni kod alınınca eskisi geçmez.
    let yeni = a.kurtarma_yaz(&k, HIZLI).unwrap();
    assert!(a.kurtarma_ac(&kod).is_none() && ayni(a.kurtarma_ac(&yeni), &k));
}
#[test]
fn anahtar_dosyasi_okunur() {
    let k = VeriAnahtari::yeni().unwrap();
    let mut a = AnahtarDosyasi::default();
    a.parola_yaz(1, "Ayşe; Ğ\nx", "parola 123", &k, HIZLI)
        .unwrap();
    let kod = a.kurtarma_yaz(&k, HIZLI).unwrap();
    let m = a.metin();
    assert!(m.starts_with("MASAT-ANAHTAR 1\n"));
    let b = AnahtarDosyasi::coz(&m.replace('\n', "\r\n")).unwrap();
    assert_eq!(b.metin(), m);
    assert_eq!(b.kullanicilar(), [(1, "Ayşe; Ğ\nx".to_string())]);
    assert!(ayni(b.parola_ac(1, "parola 123"), &k) && ayni(b.kurtarma_ac(&kod), &k));
    for bozuk in [
        "".to_string(),
        "MASAT-ANAHTAR 1\n".into(),
        m.replace("ANAHTAR 1", "ANAHTAR 2"),
        m.replace(";64;1;1;", ";262145;1;1;"),
        m.replace(";64;1;1;", ";64;11;1;"),
        m.replace(";64;1;1;", ";64;1;5;"),
        m.replace(";64;1;1;", ";1;1;1;"),
        m.replace("P;1;", "X;1;"),
        m[..m.len() - 20].to_string(),
        format!("{m}çöp"),
        m.replace("P;1;", "P;1;ğ"),
    ] {
        assert!(AnahtarDosyasi::coz(&bozuk).is_err(), "{bozuk}");
        // Sağlaması doğru olsa bile geçersiz içerik kabul edilmez.
        let govde = bozuk.lines().filter(|l| !l.starts_with("S;"));
        let govde: String = govde.map(|l| format!("{l}\n")).collect();
        let imzali = govde.clone() + &crate::anahtar::saglama(&govde);
        if imzali != m {
            assert!(AnahtarDosyasi::coz(&imzali).is_err(), "{imzali}");
        }
    }
}
#[test]
fn anahtar_yedekten_okunur() {
    let d = gecici_dizin("anahtar");
    let yol = d.join("masat.anahtar");
    assert!(AnahtarDosyasi::oku(&yol).is_err());
    let k = VeriAnahtari::yeni().unwrap();
    let mut a = AnahtarDosyasi::default();
    a.parola_yaz(1, "Yönetici", "parola 123", &k, HIZLI)
        .unwrap();
    a.kaydet(&yol).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let izin = std::fs::metadata(&yol).unwrap().permissions().mode();
        assert_eq!(izin & 0o777, 0o600);
    }
    let ac = || AnahtarDosyasi::oku(&yol).is_ok_and(|a| ayni(a.parola_ac(1, "parola 123"), &k));
    assert!(ac());
    std::fs::write(&yol, [0u8, 255, 3]).unwrap();
    assert!(ac());
    std::fs::remove_file(&yol).unwrap();
    assert!(ac());
    std::fs::write(d.join("masat.anahtar.yedek"), "x").unwrap();
    assert!(!ac());
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(&d);
}

// --- Şifreli dosya ---
use crate::kasa_dosya::{self, Acilis, YedekTuru};
/// kur() verisini dosyaya yazar.
fn dosyada(yol: &std::path::Path) -> Db {
    let (d, ..) = kur();
    d.yedekle(yol).unwrap();
    Db::ac(yol, None).unwrap()
}
fn anahtarli() -> (AnahtarDosyasi, VeriAnahtari) {
    let k = VeriAnahtari::yeni().unwrap();
    let mut a = AnahtarDosyasi::default();
    a.parola_yaz(1, "Yönetici", "parola 123", &k, HIZLI)
        .unwrap();
    (a, k)
}
/// Kayıtların özeti: sayılar, bakiyeler ve net kâr.
fn ozet(d: &Db) -> String {
    let v = d.yukle().unwrap();
    let o = Ozet::hesapla(&v);
    let siradaki = |m: &std::collections::HashMap<i64, f64>| {
        let mut x: Vec<_> = m.iter().map(|(k, v)| (*k, *v)).collect();
        x.sort_by_key(|x| x.0);
        format!("{x:?}")
    };
    format!(
        "{} {} {} {} {} | {} | {} | {:?}",
        v.cariler.len(),
        v.urunler.len(),
        v.faturalar.len(),
        v.finler.len(),
        v.giderler.len(),
        siradaki(&o.hesap),
        siradaki(&o.cari),
        crate::rapor::kar_zarar(&v, "", "").0.ozet
    )
}
fn iceriyor(p: &std::path::Path, aranan: &str) -> bool {
    let b = std::fs::read(p).unwrap();
    b.windows(aranan.len()).any(|w| w == aranan.as_bytes())
}
fn dosyalar(d: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}
#[test]
fn sifreli_dosya_okunamaz() {
    let d = gecici_dizin("sifreli");
    let yol = d.join("masat.db");
    let db = dosyada(&yol);
    assert!(iceriyor(&yol, "Öztürk Kasap"));
    let (a, k) = anahtarli();
    let db = kasa_dosya::sifrele(db, &yol, &a, &k)
        .map_err(|e| e.1)
        .unwrap();
    db.cari(&Cari {
        unvan: "Sonradan Eklenen".into(),
        ..Default::default()
    })
    .unwrap();
    for f in dosyalar(&d) {
        let p = d.join(&f);
        for m in ["Öztürk Kasap", "Sonradan Eklenen", "SQLite format 3"] {
            assert!(!iceriyor(&p, m), "{f}: {m}");
        }
    }
    drop(db);
    let hata = |k: Option<&VeriAnahtari>| Db::ac(&yol, k).err().unwrap();
    assert_eq!(hata(None), "Parola yanlış veya dosya bozuk.");
    assert_eq!(
        hata(Some(&VeriAnahtari::yeni().unwrap())),
        "Parola yanlış veya dosya bozuk."
    );
    assert!(Db::ac(&yol, Some(&k)).is_ok());
    // Anahtar verilmişse olmayan dosya oluşturulmaz.
    assert!(Db::ac(&d.join("yok.db"), Some(&k)).is_err());
    assert!(!d.join("yok.db").exists());
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn sifreleme_ve_kaldirma_kayitlari_korur() {
    let d = gecici_dizin("donustur");
    let yol = d.join("masat.db");
    let db = dosyada(&yol);
    let once = ozet(&db);
    let surum = |d: &Db| -> i64 {
        d.c.query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap()
    };
    let (a, k) = anahtarli();
    let db = kasa_dosya::sifrele(db, &yol, &a, &k)
        .map_err(|e| e.1)
        .unwrap();
    assert_eq!((ozet(&db), surum(&db)), (once.clone(), SEMA_SURUM));
    drop(db);
    assert_eq!(
        dosyalar(&d),
        ["masat.anahtar", "masat.anahtar.yedek", "masat.db"]
    );
    let Acilis::Sifreli(b) = kasa_dosya::baslangic(&yol) else {
        panic!()
    };
    let k2 = b.parola_ac(1, "parola 123").unwrap();
    let db = Db::ac(&yol, Some(&k2)).unwrap();
    assert_eq!(ozet(&db), once);
    let db = kasa_dosya::sifreyi_kaldir(db, &yol, &k2)
        .map_err(|e| e.1)
        .unwrap();
    assert_eq!((ozet(&db), surum(&db)), (once, SEMA_SURUM));
    drop(db);
    assert_eq!(dosyalar(&d), ["masat.db"]);
    assert!(matches!(kasa_dosya::baslangic(&yol), Acilis::Duz));
    let _ = std::fs::remove_dir_all(&d);
}
/// Dönüştürmenin her anında kesilme: açılışta kayıtlar eksiksiz bulunur.
#[test]
fn yarim_kalan_donusturme() {
    let d = gecici_dizin("yarim");
    let hazir = d.join("hazir");
    std::fs::create_dir_all(&hazir).unwrap();
    let (duz, sif) = (hazir.join("duz.db"), hazir.join("sif.db"));
    let db = dosyada(&duz);
    let once = ozet(&db);
    drop(db);
    let (a, k) = anahtarli();
    kasa_dosya::kopyala(&duz, None, &sif, Some(&k)).unwrap();
    // (masat.db, .yeni, .eski, anahtar var mı, beklenen: 'D'üz, 'S'ifreli, 's'orun, 'Y'eni)
    let durumlar: [(&str, &str, &str, bool, char); 16] = [
        ("duz", "", "", false, 'D'),
        ("duz", "cop", "", false, 'D'),
        ("duz", "sif", "", false, 'D'),
        ("duz", "sif", "", true, 'D'),
        ("", "sif", "duz", true, 'S'),
        ("sif", "", "duz", true, 'S'),
        ("sif", "", "", true, 'S'),
        ("sif", "cop", "", true, 'S'),
        ("sif", "duz", "", true, 'S'),
        ("", "duz", "sif", true, 'D'),
        ("duz", "", "sif", true, 'D'),
        ("", "", "duz", false, 'D'),
        ("", "", "sif", true, 'S'),
        ("", "", "", true, 's'),
        ("", "sif", "", false, 's'),
        ("sif", "", "", false, 's'),
    ];
    for (i, (asil, yeni, eski, anahtar, beklenen)) in durumlar.into_iter().enumerate() {
        let c = d.join(i.to_string());
        std::fs::create_dir_all(&c).unwrap();
        let yol = c.join("masat.db");
        for (ad, tur) in [
            ("masat.db", asil),
            ("masat.db.yeni", yeni),
            ("masat.db.eski", eski),
        ] {
            match tur {
                "" => {}
                "cop" => std::fs::write(c.join(ad), "yarım").unwrap(),
                t => drop(std::fs::copy(hazir.join(format!("{t}.db")), c.join(ad)).unwrap()),
            }
        }
        if anahtar {
            a.kaydet(&kasa_dosya::anahtar_yolu(&yol)).unwrap();
        }
        // Eski dosyanın günlüğü kalmış olsa bile yeni dosyaya uygulanmaz.
        if asil.is_empty() && !yeni.is_empty() {
            std::fs::write(c.join("masat.db-wal"), "eski günlük").unwrap();
        }
        let (anahtar, bul) = match kasa_dosya::baslangic(&yol) {
            Acilis::Duz => (None, 'D'),
            Acilis::Sifreli(a) => (a.parola_ac(1, "parola 123"), 'S'),
            Acilis::Sorun(m) => {
                assert!(!m.is_empty());
                (None, 's')
            }
            Acilis::Yeni => (None, 'Y'),
        };
        assert_eq!(bul, beklenen, "durum {i}");
        if beklenen == 's' {
            assert_eq!(yol.exists(), !asil.is_empty(), "durum {i}");
            continue;
        }
        let db = Db::ac(&yol, anahtar.as_ref()).unwrap();
        assert_eq!(ozet(&db), once, "durum {i}");
        kasa_dosya::temizle(&yol, anahtar.is_some());
        drop(db);
        let kalan: &[&str] = if beklenen == 'S' {
            &["masat.anahtar", "masat.anahtar.yedek", "masat.db"]
        } else {
            &["masat.db"]
        };
        assert_eq!(dosyalar(&c), kalan, "durum {i}");
    }
    let bos = d.join("bos");
    std::fs::create_dir_all(&bos).unwrap();
    assert!(matches!(
        kasa_dosya::baslangic(&bos.join("masat.db")),
        Acilis::Yeni
    ));
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn yazilamayan_yerde_asil_dosya_durur() {
    let d = gecici_dizin("yazilamaz");
    let yol = d.join("masat.db");
    let db = dosyada(&yol);
    let once = ozet(&db);
    let (a, k) = anahtarli();
    std::fs::create_dir_all(d.join("masat.db.yeni/dolu")).unwrap();
    let (db, e) = *kasa_dosya::sifrele(db, &yol, &a, &k).err().unwrap();
    assert!(!e.is_empty());
    let db = db.unwrap();
    assert_eq!(ozet(&db), once);
    // Aynı dosya ikinci bir pencerede açıkken dönüştürülmez; oradaki kayıtlar kaybolurdu.
    std::fs::remove_dir_all(d.join("masat.db.yeni")).unwrap();
    let ikinci = Db::ac(&yol, None).unwrap();
    ikinci.yukle().unwrap();
    let (db, e) = *kasa_dosya::sifrele(db, &yol, &a, &k).err().unwrap();
    assert!(e.contains("başka bir"), "{e}");
    drop(ikinci);
    assert!(matches!(kasa_dosya::baslangic(&yol), Acilis::Duz));
    assert!(kasa_dosya::sifrele(db.unwrap(), &yol, &a, &k).is_ok());
    let _ = std::fs::remove_dir_all(&d);
}

/// Virüs tarayıcısı gibi: dosyayı silmeye ve ad değiştirmeye kapalı açar, 600 ms sonra bırakır.
#[cfg(windows)]
fn kisa_sure_tut(p: &std::path::Path) -> std::thread::JoinHandle<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let f = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(3) // okuma ve yazma paylaşılır, silme paylaşılmaz
        .open(p)
        .unwrap();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(600));
        drop(f);
    })
}
/// Başka programın bir anlığına tuttuğu dosya şifrelemeyi, yedeği ve geri yüklemeyi durdurmaz.
#[cfg(windows)]
#[test]
fn kisa_sure_tutulan_dosya_beklenir() {
    let d = gecici_dizin("tutulan");
    let yol = d.join("masat.db");
    let mut db = dosyada(&yol);
    let once = ozet(&db);
    let (a, k) = anahtarli();
    let (yedek, guv) = (d.join("y.masat"), d.join("g.masat"));
    let mut hatalar = vec![];
    // Asıl dosya ile önceki denemeden kalan dosyalar.
    for ad in [
        "masat.db",
        "masat.db.eski",
        "masat.db.yeni",
        "masat.anahtar.tmp",
    ] {
        let p = d.join(ad);
        if !p.exists() {
            std::fs::write(&p, "artık").unwrap();
        }
        let t = kisa_sure_tut(&p);
        let r = kasa_dosya::sifrele(db, &yol, &a, &k);
        t.join().unwrap();
        db = match r {
            Ok(s) => kasa_dosya::sifreyi_kaldir(s, &yol, &k)
                .map_err(|e| e.1)
                .unwrap(),
            Err(e) => {
                hatalar.push(format!("{ad}: {}", e.1));
                e.0.unwrap()
            }
        };
        assert_eq!(ozet(&db), once, "{ad}");
    }
    let mut db = kasa_dosya::sifrele(db, &yol, &a, &k)
        .map_err(|e| e.1)
        .unwrap();
    // Üzerine yazılan yedek ve geri yüklemede değişen asıl dosya.
    kasa_dosya::yedek_yaz(&db, Some(&a), &yedek).unwrap();
    let t = kisa_sure_tut(&yedek);
    if let Err(e) = kasa_dosya::yedek_yaz(&db, Some(&a), &yedek) {
        hatalar.push(format!("yedek: {e}"));
    }
    t.join().unwrap();
    let sifre = Some((a.clone(), k.clone()));
    let t = kisa_sure_tut(&yol);
    if let Err(e) = kasa_dosya::geri_yukle(&mut db, &yol, &yedek, &guv, Some(&k), &sifre) {
        hatalar.push(format!("geri yükleme: {e}"));
    }
    t.join().unwrap();
    assert!(hatalar.is_empty(), "{hatalar:#?}");
    assert_eq!(ozet(&db), once);
    drop(db);
    let _ = std::fs::remove_dir_all(&d);
}

// --- Şifreli yedek ---
#[test]
fn yedek_kabi_gidis_donus() {
    let d = gecici_dizin("kap");
    let yol = d.join("masat.db");
    let db = dosyada(&yol);
    let once = ozet(&db);
    let (a, k) = anahtarli();
    let mut db = kasa_dosya::sifrele(db, &yol, &a, &k)
        .map_err(|e| e.1)
        .unwrap();
    let (yedek, guv) = (d.join("y.masat"), d.join("guv.masat"));
    kasa_dosya::yedek_yaz(&db, Some(&a), &yedek).unwrap();
    assert!(!iceriyor(&yedek, "Öztürk Kasap") && !iceriyor(&yedek, "SQLite format 3"));
    db.cari(&Cari {
        unvan: "Yedekten sonra".into(),
        ..Default::default()
    })
    .unwrap();
    let sonra = ozet(&db);
    let sifre = Some((a.clone(), k.clone()));
    let s = kasa_dosya::geri_yukle(&mut db, &yol, &yedek, &guv, Some(&k), &sifre).unwrap();
    assert!(s.is_some());
    assert_eq!(ozet(&db), once);
    // Güvenlik yedeği de şifrelidir ve geri yüklenebilir.
    assert!(!iceriyor(&guv, "Yedekten sonra") && !iceriyor(&guv, "SQLite format 3"));
    let guv2 = d.join("guv2.masat");
    kasa_dosya::geri_yukle(&mut db, &yol, &guv, &guv2, Some(&k), &sifre).unwrap();
    assert_eq!(ozet(&db), sonra);
    // Yanlış anahtarla hiçbir şey değişmez.
    let yanlis = VeriAnahtari::yeni().unwrap();
    assert!(kasa_dosya::geri_yukle(&mut db, &yol, &yedek, &guv2, Some(&yanlis), &sifre).is_err());
    assert!(kasa_dosya::geri_yukle(&mut db, &yol, &yedek, &guv2, None, &sifre).is_err());
    assert_eq!(ozet(&db), sonra);
    drop(db);
    assert_eq!(
        dosyalar(&d),
        [
            "guv.masat",
            "guv2.masat",
            "masat.anahtar",
            "masat.anahtar.yedek",
            "masat.db",
            "y.masat"
        ]
    );
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn eski_duz_yedek_sifreli_programa() {
    let d = gecici_dizin("duzyedek");
    let yol = d.join("masat.db");
    let db = dosyada(&yol);
    let (once, yedek) = (ozet(&db), d.join("eski.db"));
    db.yedekle(&yedek).unwrap();
    let (a, k) = anahtarli();
    let mut db = kasa_dosya::sifrele(db, &yol, &a, &k)
        .map_err(|e| e.1)
        .unwrap();
    assert!(matches!(kasa_dosya::yedek_oku(&yedek), Ok(YedekTuru::Duz)));
    let sifre = Some((a, k.clone()));
    kasa_dosya::geri_yukle(&mut db, &yol, &yedek, &d.join("g.masat"), None, &sifre).unwrap();
    assert_eq!(ozet(&db), once);
    drop(db);
    assert!(!iceriyor(&yol, "Öztürk Kasap") && !iceriyor(&yol, "SQLite format 3"));
    assert!(Db::ac(&yol, Some(&k)).is_ok());
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn parola_degisince_eski_yedek() {
    let d = gecici_dizin("eskiparola");
    let yol = d.join("masat.db");
    let db = dosyada(&yol);
    let (mut a, k) = anahtarli();
    let mut db = kasa_dosya::sifrele(db, &yol, &a, &k)
        .map_err(|e| e.1)
        .unwrap();
    let yedek = d.join("y.masat");
    kasa_dosya::yedek_yaz(&db, Some(&a), &yedek).unwrap();
    a.parola_yaz(1, "Yönetici", "yepyeni parola", &k, HIZLI)
        .unwrap();
    a.kaydet(&kasa_dosya::anahtar_yolu(&yol)).unwrap();
    let Ok(YedekTuru::Sifreli(y)) = kasa_dosya::yedek_oku(&yedek) else {
        panic!()
    };
    assert!(y.parola_ac(1, "yepyeni parola").is_none());
    let acan = y.parola_ac(1, "parola 123").unwrap();
    let sifre = Some((a, k));
    kasa_dosya::geri_yukle(
        &mut db,
        &yol,
        &yedek,
        &d.join("g.masat"),
        Some(&acan),
        &sifre,
    )
    .unwrap();
    drop(db);
    let Acilis::Sifreli(a) = kasa_dosya::baslangic(&yol) else {
        panic!()
    };
    assert!(a.parola_ac(1, "parola 123").is_none());
    let k = a.parola_ac(1, "yepyeni parola").unwrap();
    assert!(Db::ac(&yol, Some(&k)).is_ok());
    let _ = std::fs::remove_dir_all(&d);
}
/// Yeni bilgisayar: şifreli yedek kendi parolasıyla gelir.
#[test]
fn sifreli_yedek_bos_bilgisayara() {
    let d = gecici_dizin("yenipc");
    let ilk = d.join("ilk.db");
    let db = dosyada(&ilk);
    let once = ozet(&db);
    let (a, k) = anahtarli();
    let db = kasa_dosya::sifrele(db, &ilk, &a, &k)
        .map_err(|e| e.1)
        .unwrap();
    let yedek = d.join("y.masat");
    kasa_dosya::yedek_yaz(&db, Some(&a), &yedek).unwrap();
    let yol = d.join("yeni/masat.db");
    std::fs::create_dir_all(yol.parent().unwrap()).unwrap();
    let mut bos = Db::ac(&yol, None).unwrap();
    let s =
        kasa_dosya::geri_yukle(&mut bos, &yol, &yedek, &d.join("g.db"), Some(&k), &None).unwrap();
    assert!(s.is_some());
    assert_eq!(ozet(&bos), once);
    drop(bos);
    let Acilis::Sifreli(a) = kasa_dosya::baslangic(&yol) else {
        panic!()
    };
    let k = a.parola_ac(1, "parola 123").unwrap();
    assert_eq!(ozet(&Db::ac(&yol, Some(&k)).unwrap()), once);
    // Veritabanı kaybolmuş, anahtar dosyası kalmışsa da yedekten dönülür.
    std::fs::remove_file(&yol).unwrap();
    assert!(matches!(kasa_dosya::baslangic(&yol), Acilis::Sorun(_)));
    let mut g = Db::gecici().unwrap();
    kasa_dosya::geri_yukle(&mut g, &yol, &yedek, &d.join("h.db"), Some(&k), &None).unwrap();
    assert_eq!(ozet(&g), once);
    let _ = std::fs::remove_dir_all(&d);
}
#[test]
fn bozuk_kap_reddedilir() {
    let d = gecici_dizin("bozukkap");
    let yol = d.join("masat.db");
    let db = dosyada(&yol);
    let (a, k) = anahtarli();
    let mut db = kasa_dosya::sifrele(db, &yol, &a, &k)
        .map_err(|e| e.1)
        .unwrap();
    let once = ozet(&db);
    let yedek = d.join("y.masat");
    kasa_dosya::yedek_yaz(&db, Some(&a), &yedek).unwrap();
    let b = std::fs::read(&yedek).unwrap();
    let kotu = d.join("kotu.masat");
    let mut uzun = b.clone();
    uzun[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    for k in [&b"rastgele"[..], b"", &b[..14], &b[..200], &uzun] {
        std::fs::write(&kotu, k).unwrap();
        assert!(kasa_dosya::yedek_oku(&kotu).is_err());
    }
    let mut degisik = b.clone();
    let orta = b.len() - 6000;
    degisik[orta] ^= 1;
    let sifre = Some((a.clone(), k.clone()));
    for x in [&b[..b.len() - 5000], &degisik] {
        std::fs::write(&kotu, x).unwrap();
        let r = kasa_dosya::geri_yukle(&mut db, &yol, &kotu, &d.join("g"), Some(&k), &sifre);
        assert!(r.is_err());
        assert_eq!(ozet(&db), once);
    }
    // Tetikleyici taşıyan şifreli veritabanı da reddedilir.
    let c = d.join("tetik.db");
    let t = dosyada(&c);
    t.c.execute_batch("CREATE TRIGGER x AFTER INSERT ON cari BEGIN DELETE FROM fatura; END;")
        .unwrap();
    let t = kasa_dosya::sifrele(t, &c, &a, &k).map_err(|e| e.1).unwrap();
    kasa_dosya::yedek_yaz(&t, Some(&a), &kotu).unwrap();
    let e = kasa_dosya::geri_yukle(&mut db, &yol, &kotu, &d.join("g"), Some(&k), &sifre)
        .err()
        .unwrap();
    assert!(e.contains("Masat'a ait olmayan"), "{e}");
    assert_eq!(ozet(&db), once);
    let _ = std::fs::remove_dir_all(&d);
}

// --- Kilit ve şifreleme ekranları: gerçek tuş olaylarıyla, penceresiz ---
struct Sahne {
    ctx: egui::Context,
    olay: Vec<egui::Event>,
}
impl Sahne {
    fn yeni() -> Self {
        let ctx = egui::Context::default();
        crate::ekran::stil(&ctx);
        Sahne { ctx, olay: vec![] }
    }
    fn yaz(&mut self, s: &str) {
        self.olay.push(egui::Event::Text(s.into()));
    }
    fn tus(&mut self, key: egui::Key) {
        self.olay.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        });
    }
    /// Bekleyen olayları tek tek karelere dağıtır, sonra `bitti` olana kadar çizer.
    fn oyna(&mut self, mut ciz: impl FnMut(&mut egui::Ui) -> bool) {
        let bas = std::time::Instant::now();
        let mut olay = std::mem::take(&mut self.olay).into_iter();
        let mut kare = 0;
        loop {
            let ri = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Default::default(),
                    egui::vec2(1200.0, 750.0),
                )),
                // İlk iki karede alan odağı alır.
                events: if kare < 2 {
                    vec![]
                } else {
                    olay.next().into_iter().collect()
                },
                ..Default::default()
            };
            let mut tamam = false;
            self.ctx
                .run_ui(ri, |ui| tamam = ciz(ui))
                .textures_delta
                .clear();
            kare += 1;
            if tamam && olay.len() == 0 && kare > 3 {
                return;
            }
            assert!(
                bas.elapsed().as_secs() < 60,
                "ekran beklenen duruma gelmedi"
            );
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}
/// Ayarlar'dan aç → kapat → yanlış ve doğru parola → kurtarma kodu → yedek → kaldır.
#[test]
fn sifreleme_ekranlari_bastan_sona() {
    use crate::App;
    use crate::ekran::{kilit, sifre};
    use egui::Key::{Enter, Tab};
    let d = gecici_dizin("ekran");
    let yol = d.join("masat.db");
    let db = dosyada(&yol);
    let once = ozet(&db);
    let mut app = App::kur(db, yol.clone(), None);
    let mut s = Sahne::yeni();

    // 1. Şifrelemeyi aç: parola iki kez, kod, kodun yeniden yazılması.
    app.ayar.sifre = Some(sifre::Form::yeni(sifre::Tur::Ac));
    s.yaz("kısa");
    s.tus(Tab);
    s.tus(Tab);
    s.yaz("kısa");
    s.tus(Enter);
    let form = |app: &App| app.ayar.sifre.as_ref().map(|f| f.hata().to_string());
    s.oyna(|ui| {
        sifre::formlar(&mut app, ui.ctx());
        form(&app).is_some_and(|h| h.contains("en az 8"))
    });
    app.ayar.sifre = Some(sifre::Form::yeni(sifre::Tur::Ac));
    s.yaz("parola 123");
    s.tus(Tab);
    s.tus(Tab);
    s.yaz("parola 123");
    s.tus(Enter);
    s.oyna(|ui| {
        sifre::formlar(&mut app, ui.ctx());
        app.ayar.sifre.as_ref().unwrap().kod().is_some()
    });
    let kod = app.ayar.sifre.as_ref().unwrap().kod().unwrap();
    // Kod doğrulanmadan hiçbir dosya değişmez.
    assert!(app.sifre.is_none());
    assert!(matches!(kasa_dosya::baslangic(&yol), Acilis::Duz));
    assert!(!kasa_dosya::anahtar_yolu(&yol).exists());
    app.ayar.sifre.as_mut().unwrap().kod_yazildi();
    s.yaz("yanlış");
    s.tus(Enter);
    s.oyna(|ui| {
        sifre::formlar(&mut app, ui.ctx());
        form(&app).is_some_and(|h| h.contains("aynı değil"))
    });
    app.ayar.sifre.as_mut().unwrap().kod_yazildi();
    s.yaz(&kod.to_lowercase());
    s.tus(Enter);
    s.oyna(|ui| {
        sifre::formlar(&mut app, ui.ctx());
        app.ayar.sifre.is_none()
    });
    assert!(app.sifre.is_some());
    assert_eq!(ozet(&app.db), once);
    drop(app);

    // 2. Kapanıp açılınca parola sorulur; yanlış parola açmaz.
    let kilitli = || kilit::Durum::yeni(&yol, kasa_dosya::baslangic(&yol)).unwrap();
    let mut k = kilitli();
    let mut acilan = None;
    s.yaz("yanlış parola");
    s.tus(Enter);
    s.oyna(|ui| {
        acilan = kilit::goster(&mut k, ui);
        k.hata() == "Parola yanlış."
    });
    assert!(acilan.is_none());
    s.yaz("parola 123");
    s.tus(Enter);
    s.oyna(|ui| {
        if acilan.is_none() {
            acilan = kilit::goster(&mut k, ui);
        }
        acilan.is_some()
    });
    assert_eq!(ozet(&acilan.take().unwrap().db), once);

    // 3. Parola unutuldu: kurtarma kodu ve yeni parola.
    let mut k = kilitli();
    k.kod_ekrani();
    s.yaz(&kod);
    s.tus(Enter);
    s.oyna(|ui| {
        acilan = kilit::goster(&mut k, ui);
        k.yeni_parola_mi()
    });
    s.yaz("yepyeni parola");
    s.tus(Tab);
    s.tus(Tab);
    s.yaz("yepyeni parola");
    s.tus(Enter);
    s.oyna(|ui| {
        if acilan.is_none() {
            acilan = kilit::goster(&mut k, ui);
        }
        acilan.is_some()
    });
    let a = acilan.take().unwrap();
    let (dosya, _) = a.sifre.as_ref().unwrap();
    assert!(dosya.parola_ac(1, "parola 123").is_none());
    let mut app = App::kur(a.db, yol.clone(), a.sifre);

    // 4. Geri yükleme (geçerli anahtarla, parola sorulmadan) ve şifrelemeyi kaldırma.
    let yedek = d.join("Yedekler/y.masat");
    kasa_dosya::yedek_yaz(&app.db, app.sifre.as_ref().map(|s| &s.0), &yedek).unwrap();
    app.db
        .cari(&Cari {
            unvan: "Sonradan".into(),
            ..Default::default()
        })
        .unwrap();
    let ctx = s.ctx.clone();
    sifre::yedek_yukle(&mut app, &ctx, &yedek);
    s.oyna(|ui| {
        sifre::formlar(&mut app, ui.ctx());
        app.ayar.sifre.is_none()
    });
    assert_eq!(ozet(&app.db), once);
    app.ayar.sifre = Some(sifre::Form::yeni(sifre::Tur::Kaldir));
    s.yaz("parola 123");
    s.tus(Enter);
    s.oyna(|ui| {
        sifre::formlar(&mut app, ui.ctx());
        form(&app).is_some_and(|h| h.contains("yanlış"))
    });
    assert!(!app.db.gecici && app.sifre.is_some());
    app.ayar.sifre = Some(sifre::Form::yeni(sifre::Tur::Kaldir));
    s.yaz("yepyeni parola");
    s.tus(Enter);
    s.oyna(|ui| {
        sifre::formlar(&mut app, ui.ctx());
        app.ayar.sifre.is_none()
    });
    assert!(app.sifre.is_none());
    assert_eq!(ozet(&app.db), once);
    assert!(matches!(kasa_dosya::baslangic(&yol), Acilis::Duz));

    // 5. Şifresiz programda şifreli yedek parolasını sorar.
    sifre::yedek_yukle(&mut app, &ctx, &yedek);
    s.yaz("yepyeni parola");
    s.tus(Enter);
    s.oyna(|ui| {
        sifre::formlar(&mut app, ui.ctx());
        app.ayar.sifre.is_none()
    });
    assert!(app.sifre.is_some());
    assert_eq!(ozet(&app.db), once);
    drop(app);
    let _ = std::fs::remove_dir_all(&d);
}

/// `kesilen_donusturme` testinin öldürdüğü iş: dosyayı durmadan şifreler ve şifresini kaldırır.
#[test]
#[ignore = "kesilen_donusturme tarafından ayrı süreçte çalıştırılır"]
fn kesme_isi() {
    let Ok(yol) = std::env::var("MASAT_KESME") else {
        return;
    };
    let yol = std::path::PathBuf::from(yol);
    let (a, k) = anahtarli();
    let mut db = Db::ac(&yol, None).unwrap();
    let (yedek, guv) = (yol.with_file_name("y.masat"), yol.with_file_name("g.db"));
    if std::env::var("MASAT_KESME_TUR").is_ok() {
        db = kasa_dosya::sifrele(db, &yol, &a, &k)
            .map_err(|e| e.1)
            .unwrap();
        kasa_dosya::yedek_yaz(&db, Some(&a), &yedek).unwrap();
        db = kasa_dosya::sifreyi_kaldir(db, &yol, &k)
            .map_err(|e| e.1)
            .unwrap();
        std::fs::write(yol.with_file_name("basladi"), "").unwrap();
        loop {
            kasa_dosya::geri_yukle(&mut db, &yol, &yedek, &guv, Some(&k), &None).unwrap();
            db = kasa_dosya::sifreyi_kaldir(db, &yol, &k)
                .map_err(|e| e.1)
                .unwrap();
        }
    }
    std::fs::write(yol.with_file_name("basladi"), "").unwrap();
    loop {
        db = kasa_dosya::sifrele(db, &yol, &a, &k)
            .map_err(|e| e.1)
            .unwrap();
        db = kasa_dosya::sifreyi_kaldir(db, &yol, &k)
            .map_err(|e| e.1)
            .unwrap();
    }
}
/// Dönüştürme sırasında program zorla öldürülür (elektrik kesintisine benzer); kayıtlar hep durur.
#[test]
fn kesilen_donusturme() {
    kesme_denemesi("kesme", false);
}
#[test]
fn kesilen_geri_yukleme() {
    kesme_denemesi("kesme_geri", true);
}
fn kesme_denemesi(ad: &str, geri_yukleme: bool) {
    let d = gecici_dizin(ad);
    let yol = d.join("masat.db");
    let db = dosyada(&yol);
    for i in 0..300 {
        db.cari(&Cari {
            unvan: format!("Cari {i}"),
            ..Default::default()
        })
        .unwrap();
    }
    let once = ozet(&db);
    drop(db);
    let mut gorulen = std::collections::BTreeMap::new();
    // Yardımcı sürecin iletileri; veri klasörünün dışında durur.
    let gunluk = d.with_extension("gunluk");
    for i in 0..40u64 {
        let _ = std::fs::remove_file(d.join("basladi"));
        let mut komut = std::process::Command::new(std::env::current_exe().unwrap());
        if geri_yukleme {
            komut.env("MASAT_KESME_TUR", "geri");
        }
        let mut is = komut
            .args(["--exact", "testler::kesme_isi", "--ignored"])
            .env("MASAT_KESME", &yol)
            .arg("--nocapture")
            .stdout(std::process::Stdio::null())
            .stderr(std::fs::File::create(&gunluk).unwrap())
            .spawn()
            .unwrap();
        let bas = std::time::Instant::now();
        while !d.join("basladi").exists() {
            // Hata verip kapanan süreç ile yavaş çalışan süreç ayrı bildirilir.
            if let Some(kod) = is.try_wait().unwrap() {
                panic!(
                    "{i}: yardımcı süreç hazırlıkta kapandı ({kod}), {:?}: {}\n{}",
                    bas.elapsed(),
                    std::fs::read_to_string(&gunluk).unwrap_or_default(),
                    dosyalar(&d).join(" ")
                );
            }
            if bas.elapsed().as_secs() >= 60 {
                let _ = is.kill();
                panic!(
                    "{i}: hazırlık 60 saniyede bitmedi: {}",
                    dosyalar(&d).join(" ")
                );
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        std::thread::sleep(std::time::Duration::from_micros(i * 2300 % 60_000));
        assert!(
            is.try_wait().unwrap().is_none(),
            "{i}: iş kendiliğinden bitti: {}",
            std::fs::read_to_string(&gunluk).unwrap_or_default()
        );
        is.kill().unwrap();
        is.wait().unwrap();
        *gorulen.entry(dosyalar(&d).join(" ")).or_insert(0) += 1;
        let anahtar = match kasa_dosya::baslangic(&yol) {
            Acilis::Duz => None,
            Acilis::Sifreli(a) => Some(a.parola_ac(1, "parola 123").unwrap()),
            Acilis::Sorun(e) => panic!("{i}: {e}"),
            Acilis::Yeni => panic!("{i}: veritabanı yok"),
        };
        let db = Db::ac(&yol, anahtar.as_ref()).unwrap();
        assert_eq!(ozet(&db), once, "{i}");
        kasa_dosya::temizle(&yol, anahtar.is_some());
        // Sonraki deneme düz dosyayla başlar.
        if let Some(k) = anahtar {
            drop(
                kasa_dosya::sifreyi_kaldir(db, &yol, &k)
                    .map_err(|e| e.1)
                    .unwrap(),
            );
        }
    }
    println!("{gorulen:#?}");
    let _ = std::fs::remove_file(&gunluk);
    let _ = std::fs::remove_dir_all(&d);
}

// --- İnceleme bulguları ---
/// Boşalmış masat.db, önceki dosyalar dururken boş veritabanı olarak açılmaz.
#[test]
fn bosalmis_dosya_bos_acilmaz() {
    let d = gecici_dizin("bosalmis");
    let kaynak = d.join("kaynak.db");
    let db = dosyada(&kaynak);
    let once = ozet(&db);
    drop(db);
    let (a, k) = anahtarli();
    // Yalnız anahtar dosyası var: sorun ekranı, hiçbir şey silinmez.
    let c = d.join("1");
    std::fs::create_dir_all(&c).unwrap();
    let yol = c.join("masat.db");
    std::fs::write(&yol, "").unwrap();
    a.kaydet(&kasa_dosya::anahtar_yolu(&yol)).unwrap();
    assert!(matches!(kasa_dosya::baslangic(&yol), Acilis::Sorun(_)));
    kasa_dosya::temizle(&yol, false);
    assert!(kasa_dosya::anahtar_yolu(&yol).exists());
    // Sağlam .eski de var: o kullanılır.
    kasa_dosya::kopyala(&kaynak, None, &c.join("masat.db.eski"), Some(&k)).unwrap();
    assert!(matches!(kasa_dosya::baslangic(&yol), Acilis::Sifreli(_)));
    assert_eq!(ozet(&Db::ac(&yol, Some(&k)).unwrap()), once);
    // Kalıntı yok ama yedek var: kullanıcı uyarılır. Hiçbiri yoksa yeni kurulum sayılır.
    let c = d.join("2");
    std::fs::create_dir_all(c.join("Yedekler")).unwrap();
    let yol = c.join("masat.db");
    std::fs::write(&yol, "").unwrap();
    assert!(matches!(kasa_dosya::baslangic(&yol), Acilis::Duz));
    std::fs::copy(&kaynak, c.join("Yedekler/y.db")).unwrap();
    assert!(matches!(kasa_dosya::baslangic(&yol), Acilis::Sorun(_)));
    let _ = std::fs::remove_dir_all(&d);
}
/// Şifreli dosya dururken "düz açıldı" temizliği anahtarı silmez.
#[test]
fn temizlik_gerekli_anahtari_silmez() {
    let d = gecici_dizin("temizlik");
    let yol = d.join("masat.db");
    let db = dosyada(&yol);
    let (a, k) = anahtarli();
    drop(
        kasa_dosya::sifrele(db, &yol, &a, &k)
            .map_err(|e| e.1)
            .unwrap(),
    );
    kasa_dosya::temizle(&yol, false);
    assert!(matches!(kasa_dosya::baslangic(&yol), Acilis::Sifreli(_)));
    let _ = std::fs::remove_dir_all(&d);
}
/// Sorun ekranından yedeğe dönerken sağlam olabilecek .eski ve .yeni de Yedekler'e saklanır.
#[test]
fn geri_yukleme_kalintilari_saklar() {
    let d = gecici_dizin("kalinti");
    let yol = d.join("masat.db");
    let kaynak = d.join("kaynak.db");
    let db = dosyada(&kaynak);
    let once = ozet(&db);
    drop(db);
    let (a, k) = anahtarli();
    std::fs::write(&yol, "bozuk veritabanı").unwrap();
    a.kaydet(&kasa_dosya::anahtar_yolu(&yol)).unwrap();
    for ek in ["masat.db.eski", "masat.db.yeni"] {
        kasa_dosya::kopyala(&kaynak, None, &d.join(ek), Some(&k)).unwrap();
    }
    let y = d.join("Yedekler");
    std::fs::create_dir_all(&y).unwrap();
    let mut g = Db::gecici().unwrap();
    kasa_dosya::geri_yukle(
        &mut g,
        &yol,
        &kaynak,
        &y.join("a_acilamayan.db"),
        None,
        &None,
    )
    .unwrap();
    drop(g);
    // Saklanan kopyalar parolayla geri yüklenebilen yedeklerdir.
    let mut saglam = 0;
    for f in dosyalar(&y).iter().filter(|f| f.ends_with(".masat")) {
        let Ok(YedekTuru::Sifreli(a)) = kasa_dosya::yedek_oku(&y.join(f)) else {
            panic!("{f}")
        };
        let k = a.parola_ac(1, "parola 123").unwrap();
        let mut b = Db::gecici().unwrap();
        let hedef = d.join(format!("sinama{saglam}"));
        std::fs::create_dir_all(&hedef).unwrap();
        let hy = hedef.join("masat.db");
        kasa_dosya::geri_yukle(&mut b, &hy, &y.join(f), &hedef.join("g"), Some(&k), &None).unwrap();
        assert_eq!(ozet(&b), once);
        saglam += 1;
    }
    assert_eq!(saglam, 2, "{:?}", dosyalar(&y));
    let _ = std::fs::remove_dir_all(&d);
}
/// Anahtar dosyası kaybolmuşsa yedeğin anahtarı önce şimdiki veritabanında denenir.
#[test]
fn kayip_anahtar_yedekten_bulunur() {
    use crate::ekran::kilit::{Cevap, yedekten};
    let d = gecici_dizin("kayipanahtar");
    let yol = d.join("masat.db");
    let db = dosyada(&yol);
    let (a, k) = anahtarli();
    let db = kasa_dosya::sifrele(db, &yol, &a, &k)
        .map_err(|e| e.1)
        .unwrap();
    let yedek = d.join("y.masat");
    kasa_dosya::yedek_yaz(&db, Some(&a), &yedek).unwrap();
    db.cari(&Cari {
        unvan: "Yedekten sonra".into(),
        ..Default::default()
    })
    .unwrap();
    let guncel = ozet(&db);
    drop(db);
    for f in ["masat.anahtar", "masat.anahtar.yedek"] {
        std::fs::remove_file(d.join(f)).unwrap();
    }
    assert!(matches!(kasa_dosya::baslangic(&yol), Acilis::Sorun(_)));
    let Cevap::Acildi(x) = yedekten(&yol, &yedek, "parola 123") else {
        panic!()
    };
    assert_eq!(ozet(&x.db), guncel);
    drop(x);
    assert!(matches!(kasa_dosya::baslangic(&yol), Acilis::Sifreli(_)));
    let _ = std::fs::remove_dir_all(&d);
}
/// Anahtar dosyasında tek karakter bozulsa bile .yedek eşi kullanılır.
#[test]
fn bozuk_anahtar_fark_edilir() {
    let d = gecici_dizin("tekharf");
    let yol = d.join("masat.anahtar");
    let (a, k) = anahtarli();
    a.kaydet(&yol).unwrap();
    let m = std::fs::read_to_string(&yol).unwrap();
    let satir = m.lines().nth(1).unwrap();
    let son = satir.chars().last().unwrap();
    let yeni = format!(
        "{}{}",
        &satir[..satir.len() - 1],
        if son == '0' { '1' } else { '0' }
    );
    std::fs::write(&yol, m.replace(satir, &yeni)).unwrap();
    let b = AnahtarDosyasi::oku(&yol).unwrap();
    assert!(ayni(b.parola_ac(1, "parola 123"), &k));
    let _ = std::fs::remove_dir_all(&d);
}

/// İkinci pencere aynı veritabanını açamaz; ilki kapanınca açabilir.
#[test]
fn ikinci_pencere_acilmaz() {
    let d = gecici_dizin("pencere");
    let yol = d.join("masat.db");
    let ilk = kasa_dosya::tek_pencere(&yol).unwrap();
    assert!(ilk.is_some());
    assert!(kasa_dosya::tek_pencere(&yol).is_err());
    drop(ilk);
    assert!(kasa_dosya::tek_pencere(&yol).is_ok());
    let _ = std::fs::remove_dir_all(&d);
}
/// Yeni dosya açılamazsa asıl dosyaya dönülür; önceden kalmış .eski sağlam dosyanın yerine geçmez.
#[test]
fn acilamayan_yeni_dosyadan_donulur() {
    let d = gecici_dizin("geridon");
    let yol = d.join("masat.db");
    let db = dosyada(&yol);
    let once = ozet(&db);
    drop(db);
    std::fs::write(d.join("masat.db.yeni"), "açılamayan dosya").unwrap();
    std::fs::write(d.join("masat.db.eski"), "önceden kalmış").unwrap();
    assert!(kasa_dosya::koy_ve_ac(&yol, None).is_err());
    assert_eq!(ozet(&Db::ac(&yol, None).unwrap()), once);
    // .yeni hiç yoksa da asıl dosya yerinde kalır.
    assert!(kasa_dosya::koy_ve_ac(&yol, None).is_err());
    assert_eq!(ozet(&Db::ac(&yol, None).unwrap()), once);
    let _ = std::fs::remove_dir_all(&d);
}
/// Boşalmış veritabanından şifreli yedeğe dönülür; "kayıtlar güncel" denip boş açılmaz.
#[test]
fn bosalmis_dosyadan_yedege_donulur() {
    use crate::ekran::kilit::{Cevap, yedekten};
    let d = gecici_dizin("bosyedek");
    let yol = d.join("masat.db");
    let db = dosyada(&yol);
    let once = ozet(&db);
    let (a, k) = anahtarli();
    let db = kasa_dosya::sifrele(db, &yol, &a, &k)
        .map_err(|e| e.1)
        .unwrap();
    let yedek = d.join("y.masat");
    kasa_dosya::yedek_yaz(&db, Some(&a), &yedek).unwrap();
    drop(db);
    for anahtar_var in [true, false] {
        std::fs::write(&yol, "").unwrap();
        if !anahtar_var {
            for f in ["masat.anahtar", "masat.anahtar.yedek"] {
                std::fs::remove_file(d.join(f)).unwrap();
            }
        }
        assert!(Db::ac(&yol, Some(&k)).is_err());
        let Cevap::Acildi(x) = yedekten(&yol, &yedek, "parola 123") else {
            panic!()
        };
        assert_eq!(ozet(&x.db), once);
    }
    let _ = std::fs::remove_dir_all(&d);
}
/// Anahtar dosyası sağlamsa yedekteki eski parola onun yerine geçmez.
#[test]
fn saglam_anahtarin_ustune_yazilmaz() {
    use crate::ekran::kilit::{Cevap, yedekten};
    let d = gecici_dizin("saglamanahtar");
    let yol = d.join("masat.db");
    let db = dosyada(&yol);
    let (mut a, k) = anahtarli();
    let db = kasa_dosya::sifrele(db, &yol, &a, &k)
        .map_err(|e| e.1)
        .unwrap();
    let yedek = d.join("y.masat");
    kasa_dosya::yedek_yaz(&db, Some(&a), &yedek).unwrap();
    drop(db);
    a.parola_yaz(1, "Yönetici", "yeni parola", &k, HIZLI)
        .unwrap();
    a.kaydet(&kasa_dosya::anahtar_yolu(&yol)).unwrap();
    let Cevap::Acildi(x) = yedekten(&yol, &yedek, "parola 123") else {
        panic!()
    };
    // Kullanıcının istediği yapılır: yedeğe dönülür, şimdiki dosya ve anahtarı saklanır.
    assert!(x.mesaj.starts_with("Yedek geri yüklendi"), "{}", x.mesaj);
    let sakli = dosyalar(&d.join("Yedekler"));
    assert!(sakli.iter().any(|f| f.ends_with(".anahtar")), "{sakli:?}");
    let _ = std::fs::remove_dir_all(&d);
}
/// Açılışta görülebilecek bütün dosya birleşimleri: sağlam kopya varken boş veritabanı sessizce
/// açılmaz ve açılış temizliği son sağlam kopyayı silmez.
#[test]
fn acilis_birlesimleri() {
    let d = gecici_dizin("birlesim");
    let duz = d.join("duz.db");
    let db = dosyada(&duz);
    let once = ozet(&db);
    drop(db);
    let (a, k) = anahtarli();
    let sifreli = d.join("sifreli.db");
    kasa_dosya::kopyala(&duz, None, &sifreli, Some(&k)).unwrap();
    std::fs::rename(d.join("sifreli.db.yeni"), &sifreli).unwrap_or(());
    let (duz, sifreli) = (
        std::fs::read(&duz).unwrap(),
        std::fs::read(&sifreli).unwrap(),
    );
    let turler: [Option<&[u8]>; 5] = [
        None,
        Some(b""),
        Some(b"bozuk dosya, veritabani degil"),
        Some(&duz),
        Some(&sifreli),
    ];
    let saglam = |t: usize, anahtar: bool| t == 3 || (t == 4 && anahtar);
    let mut hatalar = vec![];
    for i in 0..5 * 5 * 5 * 2 * 2 {
        let (asil, yeni, eski) = (i % 5, i / 5 % 5, i / 25 % 5);
        let (anahtar, yedek) = (i / 125 % 2 == 1, i / 250 == 1);
        let c = d.join(i.to_string());
        std::fs::create_dir_all(c.join("Yedekler")).unwrap();
        let yol = c.join("masat.db");
        for (t, ad) in [
            (asil, "masat.db"),
            (yeni, "masat.db.yeni"),
            (eski, "masat.db.eski"),
        ] {
            if let Some(b) = turler[t] {
                std::fs::write(c.join(ad), b).unwrap();
            }
        }
        if anahtar {
            a.kaydet(&kasa_dosya::anahtar_yolu(&yol)).unwrap();
        }
        if yedek {
            std::fs::write(c.join("Yedekler/y.db"), &duz).unwrap();
        }
        let vardi = [asil, yeni, eski].iter().any(|&t| saglam(t, anahtar));
        let iz = vardi || yedek || anahtar;
        let sifreli_mi = match kasa_dosya::baslangic(&yol) {
            Acilis::Sorun(_) => {
                let kaldi = ["masat.db", "masat.db.yeni", "masat.db.eski"]
                    .iter()
                    .filter_map(|f| std::fs::read(c.join(f)).ok())
                    .any(|b| b == duz || (b == sifreli && anahtar));
                if vardi && !kaldi {
                    hatalar.push(format!("{asil}{yeni}{eski} {anahtar} {yedek}: kopya kayıp"));
                }
                continue;
            }
            Acilis::Sifreli(_) => true,
            _ => false,
        };
        let Ok(db) = Db::ac(&yol, sifreli_mi.then_some(&k)) else {
            continue;
        };
        if ozet(&db) != once && iz {
            hatalar.push(format!("{asil}{yeni}{eski} {anahtar} {yedek}: boş açıldı"));
        }
    }
    assert!(hatalar.is_empty(), "{}: {hatalar:#?}", hatalar.len());
    let _ = std::fs::remove_dir_all(&d);
}

// --- Kullanıcılar, yetkiler ve işlem kaydı ---
use crate::yetki::{self, Kullanici, Oturum, Rol, Yetki, yapabilir};

fn kisi(ad: &str, rol: Rol) -> Kullanici {
    Kullanici {
        ad: ad.into(),
        rol,
        aktif: true,
        ..Default::default()
    }
}
fn oturumlu(d: &mut Db, rol: Rol) {
    d.oturum = Some(Oturum {
        kullanici_id: 9,
        ad: "Deneme".into(),
        rol,
    });
}
/// Şifreli dosya, anahtarları ve ilk yöneticisi (kimlik 1, parola "parola 123").
fn coklu(ad: &str) -> (std::path::PathBuf, Db, AnahtarDosyasi, VeriAnahtari) {
    let yol = gecici_dizin(ad).join("masat.db");
    let (mut a, k) = anahtarli();
    a.kurtarma_yaz(&k, HIZLI).unwrap();
    let mut db = kasa_dosya::sifrele(dosyada(&yol), &yol, &a, &k)
        .map_err(|e| e.1)
        .unwrap();
    yetki::coklu_ac(&mut db, &mut a, &yol, "Patron").unwrap();
    (yol, db, a, k)
}
fn sil_dizin(yol: &std::path::Path) {
    let _ = std::fs::remove_dir_all(yol.parent().unwrap());
}

#[test]
fn yetki_tablosu() {
    use Yetki::*;
    // [Yönetici, Muhasebe, Satış]
    let t = [
        (SatisYaz, [true, true, true]),
        (CariYaz, [true, true, true]),
        (TahsilatYaz, [true, true, true]),
        (AlisYaz, [true, true, false]),
        (FinansYaz, [true, true, false]),
        (EvrakYaz, [true, true, false]),
        (GiderYaz, [true, true, false]),
        (PersonelYaz, [true, true, false]),
        (StokYaz, [true, true, false]),
        (Sil, [true, true, false]),
        (MaliyetGor, [true, true, false]),
        (KasaGor, [true, true, false]),
        (RaporGor, [true, true, false]),
        (FirmaYaz, [true, true, false]),
        (AyarYaz, [true, true, false]),
        (YedekAl, [true, true, false]),
        (GeriYukle, [true, false, false]),
        (KullaniciYonet, [true, false, false]),
        (KayitGor, [true, false, false]),
        (SifreYonet, [true, false, false]),
    ];
    for (y, beklenen) in t {
        let r = [Rol::Yonetici, Rol::Muhasebe, Rol::Satis].map(|r| yapabilir(r, y));
        assert_eq!(r, beklenen, "{y:?}");
    }
    for r in Rol::HEPSI {
        assert_eq!(Rol::coz(r.kod()), r);
    }
    assert_eq!(Rol::coz("bilinmeyen"), Rol::Satis);
}
#[test]
fn son_yonetici_kalir() {
    let (yol, mut db, mut a, k) = coklu("sonyon");
    let patron = db.kullanicilar().unwrap()[0].clone();
    assert_eq!((patron.id, patron.rol), (1, Rol::Yonetici));
    let dusuk = Kullanici {
        rol: Rol::Satis,
        ..patron.clone()
    };
    let e = yetki::kullanici_yaz(&db, &mut a, &yol, &dusuk, None, &k, HIZLI).unwrap_err();
    assert!(e.contains("yönetici"), "{e}");
    assert!(yetki::kullanici_pasif(&db, &mut a, &yol, 1).is_err());
    assert!(a.parola_ac(1, "parola 123").is_some());
    assert_eq!(db.kullanicilar().unwrap()[0].rol, Rol::Yonetici);
    // İkinci yönetici varken ilki satışa düşebilir; oturumun rolü de düşer.
    let ali = kisi("Ali", Rol::Yonetici);
    yetki::kullanici_yaz(&db, &mut a, &yol, &ali, Some("ali parola"), &k, HIZLI).unwrap();
    yetki::kullanici_yaz(&db, &mut a, &yol, &dusuk, None, &k, HIZLI).unwrap();
    db.oturum_yenile().unwrap();
    assert_eq!(db.oturum.as_ref().unwrap().rol, Rol::Satis);
    assert!(db.izin(Yetki::KullaniciYonet).is_err());
    sil_dizin(&yol);
}
#[test]
fn kullanici_ekleme_yarim_kalmaz() {
    let (yol, db, mut a, k) = coklu("yarim");
    let yok = yol.with_file_name("olmayan").join("masat.db");
    let ayse = kisi("Ayşe", Rol::Satis);
    let p = Some("ayşe parola");
    assert!(yetki::kullanici_yaz(&db, &mut a, &yok, &ayse, p, &k, HIZLI).is_err());
    // Kısa parola da, parolasız yeni kullanıcı da iz bırakmaz.
    assert!(yetki::kullanici_yaz(&db, &mut a, &yol, &ayse, Some("kısa"), &k, HIZLI).is_err());
    assert!(yetki::kullanici_yaz(&db, &mut a, &yol, &ayse, None, &k, HIZLI).is_err());
    assert_eq!(db.kullanicilar().unwrap().len(), 1);
    assert_eq!(a.kullanicilar().len(), 1);
    assert_eq!(
        AnahtarDosyasi::oku(&kasa_dosya::anahtar_yolu(&yol))
            .unwrap()
            .kullanicilar()
            .len(),
        1
    );
    // Yuva sınırı aşılınca okunamayan bir anahtar dosyası yazılmaz.
    for i in 2..=31 {
        let x = kisi(&format!("K{i}"), Rol::Satis);
        yetki::kullanici_yaz(&db, &mut a, &yol, &x, p, &k, HIZLI).unwrap();
    }
    let e = yetki::kullanici_yaz(&db, &mut a, &yol, &ayse, p, &k, HIZLI).unwrap_err();
    assert!(e.contains("31"), "{e}");
    assert!(AnahtarDosyasi::oku(&kasa_dosya::anahtar_yolu(&yol)).is_ok());
    sil_dizin(&yol);
}
#[test]
fn pasif_kullanici_giremez() {
    let (yol, mut db, mut a, k) = coklu("pasif");
    let id = yetki::kullanici_yaz(
        &db,
        &mut a,
        &yol,
        &Kullanici {
            parola_degismeli: true,
            ..kisi("Ayşe", Rol::Satis)
        },
        Some("ayşe parola"),
        &k,
        HIZLI,
    )
    .unwrap();
    let mut baska = Db::ac(&yol, Some(&k)).unwrap();
    assert!(baska.giris(id).unwrap(), "yeni parola sorulmalı");
    assert_eq!(baska.oturum.as_ref().unwrap().rol, Rol::Satis);
    // Kendi parolasını koyunca bir daha sorulmaz.
    yetki::parola_yenile(&baska, &mut a, &yol, id, "Ayşe", "yeni ayşe 1", &k, HIZLI).unwrap();
    assert!(!baska.giris(id).unwrap());
    assert!(a.parola_ac(id, "ayşe parola").is_none());

    let once = a.clone();
    yetki::kullanici_pasif(&db, &mut a, &yol, id).unwrap();
    assert!(a.parola_ac(id, "yeni ayşe 1").is_none());
    assert!(
        yetki::kullanici_pasif(&db, &mut a, &yol, 1).is_err(),
        "kendisi"
    );
    // Eski anahtar dosyası geri konsa bile pasif kullanıcı giremez.
    assert!(once.parola_ac(id, "yeni ayşe 1").is_some());
    baska.oturum = None;
    assert!(baska.giris(id).unwrap_err().contains("etkin değil"));
    assert!(baska.oturum.is_none());
    assert!(baska.giris(77).is_err());
    // Oturumsuz bağlantı, kullanıcı varken hiçbir şey yazamaz.
    assert!(baska.cari(&Cari::default()).is_err());
    db.giris(1).unwrap();
    // Yeniden etkinleştirmek yeni parola ister.
    let mut ayse = db.kullanicilar().unwrap().pop().unwrap();
    assert!(!ayse.aktif);
    ayse.aktif = true;
    assert!(yetki::kullanici_yaz(&db, &mut a, &yol, &ayse, None, &k, HIZLI).is_err());
    yetki::kullanici_yaz(&db, &mut a, &yol, &ayse, Some("üçüncü parola"), &k, HIZLI).unwrap();
    baska.giris(id).unwrap();
    sil_dizin(&yol);
}
#[test]
fn ayni_ad_reddedilir() {
    let (yol, db, mut a, k) = coklu("ayniad");
    let p = Some("uzun parola");
    let mut ekle =
        |ad: &str| yetki::kullanici_yaz(&db, &mut a, &yol, &kisi(ad, Rol::Satis), p, &k, HIZLI);
    ekle("Şükrü Işık").unwrap();
    for ad in ["şükrü ışık", " ŞÜKRÜ IŞIK ", "patron", "", "  "] {
        assert!(ekle(ad).is_err(), "{ad}");
    }
    // Ad değişince giriş ekranındaki ad da değişir, parola aynı kalır.
    let mut u = db.kullanicilar().unwrap().pop().unwrap();
    u.ad = "Şükrü".into();
    yetki::kullanici_yaz(&db, &mut a, &yol, &u, None, &k, HIZLI).unwrap();
    assert!(a.kullanicilar().contains(&(u.id, "Şükrü".into())));
    assert!(a.parola_ac(u.id, "uzun parola").is_some());
    sil_dizin(&yol);
}

/// Her tabloyla ilgili satır sayısı ve içerik özeti.
fn tablolar(d: &Db) -> String {
    let v = d.yukle().unwrap();
    format!(
        "{:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
        v.firma,
        v.cariler,
        v.urunler,
        v.faturalar,
        v.hesaplar,
        v.finler,
        v.giderler,
        v.duzeltler,
        v.evraklar,
        v.personeller,
        v.personel_hareketleri
    )
}
#[test]
fn satis_rolu_yazma() {
    let (mut d, u, m, t, kasa) = kur();
    let p = d
        .personel(&Personel {
            ad: "Usta".into(),
            ..Default::default()
        })
        .unwrap();
    oturumlu(&mut d, Rol::Satis);
    let fat = |tur: Tur, no: &str| Fatura {
        no: no.into(),
        tur,
        cari_id: Some(m),
        tarih: "2026-02-01".into(),
        satirlar: vec![satir(u, 1.0, 500.0, 1.0)],
        ..Default::default()
    };
    let fin = |tur: &str| Fin {
        tarih: "2026-02-01".into(),
        tur: tur.into(),
        hesap_id: kasa,
        cari_id: Some(m),
        tutar: 10.0,
        ..Default::default()
    };
    d.fatura(&fat(Tur::Satis, "STF-9")).unwrap();
    d.fatura(&fat(Tur::SatisIade, "SIF-9")).unwrap();
    d.cari(&Cari {
        unvan: "Yeni".into(),
        ..Default::default()
    })
    .unwrap();
    d.fin(&fin("Tahsilat")).unwrap();

    let once = tablolar(&d);
    let v = d.yukle().unwrap();
    let hata = "Bu işlem için yetkiniz yok.";
    macro_rules! red {
        ($($x:expr),* $(,)?) => { $(assert_eq!($x.map(|_| ()).unwrap_err(), hata, "{}", stringify!($x));)* };
    }
    red![
        d.fatura(&fat(Tur::Alis, "ALF-9")),
        d.fatura(&fat(Tur::AlisIade, "AIF-9")),
        d.fin(&fin("Tediye")),
        d.fin(&fin("Virman")),
        d.evrak(&Evrak::default()),
        d.gider(&Gider {
            hesap_id: kasa,
            ..Default::default()
        }),
        d.personel(&Personel::default()),
        d.personel_hareket(&PersonelHareket {
            personel_id: p,
            ..Default::default()
        }),
        d.maaslari_yaz(&[PersonelHareket {
            personel_id: p,
            ..Default::default()
        }]),
        d.duzelt(&Duzelt {
            urun_id: u,
            ..Default::default()
        }),
        d.urun(&Urun::default()),
        d.hesap(&Hesap::default()),
        d.firma(&Firma::default()),
        d.ayar(&Ayar {
            vade_takibi: false,
            ..Default::default()
        }),
        d.kullanici(&kisi("Ben", Rol::Yonetici)),
        d.yedekle(std::path::Path::new("/olmaz")),
        d.islem_kayitlari("", ""),
        d.sil("fatura", v.faturalar[0].id),
        d.sil("cari", t),
    ];
    assert_eq!(tablolar(&d), once);
    assert!(d.yukle().unwrap().ayar.vade_takibi);
    // Tema herkese açıktır.
    d.ayar(&Ayar {
        koyu_tema: true,
        ..Default::default()
    })
    .unwrap();
    assert!(d.yukle().unwrap().ayar.koyu_tema);
    // Kullanıcılar ve kayıt genel silme yoluyla yöneticiye de kapalıdır.
    oturumlu(&mut d, Rol::Yonetici);
    assert!(d.sil("islem_kaydi", 1).is_err());
    assert!(d.sil("kullanici", 1).is_err());
}
#[test]
fn satis_rolu_tur_degistiremez() {
    let (mut d, _, m, _, kasa) = kur();
    let mut odeme = Fin {
        tarih: "2026-02-01".into(),
        tur: "Tediye".into(),
        hesap_id: kasa,
        cari_id: Some(m),
        tutar: 10.0,
        ..Default::default()
    };
    odeme.id = d.fin(&odeme).unwrap();
    let v = d.yukle().unwrap();
    let alis = v.faturalar.iter().find(|f| f.tur == Tur::Alis).unwrap();
    let satis = v.faturalar.iter().find(|f| f.tur == Tur::Satis).unwrap();
    oturumlu(&mut d, Rol::Satis);
    let once = tablolar(&d);
    assert!(
        d.fatura(&Fatura {
            tur: Tur::Satis,
            ..alis.clone()
        })
        .is_err()
    );
    assert!(
        d.fatura(&Fatura {
            tur: Tur::Alis,
            ..satis.clone()
        })
        .is_err()
    );
    odeme.tur = "Tahsilat".into();
    assert!(d.fin(&odeme).is_err());
    assert_eq!(tablolar(&d), once);
    d.fatura(satis).unwrap();
}
#[test]
fn islem_kaydi_tutulur() {
    let (mut d, u, m, ..) = kur();
    oturumlu(&mut d, Rol::Yonetici);
    assert!(
        d.islem_kayitlari("", "").unwrap().is_empty(),
        "oturumsuz işler kayda geçmez"
    );
    let mut f = Fatura {
        no: "STF-0042".into(),
        tur: Tur::Satis,
        cari_id: Some(m),
        tarih: "2026-02-01".into(),
        satirlar: vec![satir(u, 2.0, 500.0, 0.0)],
        ..Default::default()
    };
    f.id = d.fatura(&f).unwrap();
    f.satirlar[0].miktar = 3.0;
    d.fatura(&f).unwrap();
    d.sil("fatura", f.id).unwrap();
    // Yeniden eskiye sıralıdır.
    let k = d.islem_kayitlari("", "").unwrap();
    let islem: Vec<&str> = k.iter().map(|k| k.islem.as_str()).collect();
    assert_eq!(islem, ["Silindi", "Değiştirildi", "Eklendi"]);
    for x in &k {
        assert_eq!(
            (x.kullanici.as_str(), x.tablo.as_str()),
            ("Deneme", "fatura")
        );
        assert_eq!(x.kayit_id, f.id);
        assert!(x.ozet.contains("STF-0042") && x.ozet.contains("Öztürk Kasap"));
        assert_eq!(x.zaman.len(), 19);
    }
    assert!(k[0].ozet.contains("1.500,00 TL"), "{}", k[0].ozet);
    assert!(
        k[1].ozet.contains("Toplam: 1.000,00 → 1.500,00"),
        "{}",
        k[1].ozet
    );
    // Tarih aralığı, son günün tamamını kapsar.
    let gun = &k[0].zaman[..10];
    assert_eq!(d.islem_kayitlari(gun, gun).unwrap().len(), 3);
    assert!(
        d.islem_kayitlari("2000-01-01", "2000-01-02")
            .unwrap()
            .is_empty()
    );
    // Başarısız yazma ve tema kayda geçmez.
    assert!(d.sil("urun", u).is_err());
    d.ayar(&Ayar {
        koyu_tema: true,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(d.islem_kayitlari("", "").unwrap().len(), 3);
    d.olay("Deneme olayı", "ayrıntı").unwrap();
    assert_eq!(d.islem_kayitlari("", "").unwrap()[0].islem, "Deneme olayı");
}
#[test]
fn her_yazma_kayda_gecer() {
    let (mut d, u, m, _, kasa) = kur();
    oturumlu(&mut d, Rol::Muhasebe);
    let t = || "2026-02-01".to_string();
    d.firma(&Firma::default()).unwrap();
    d.ayar(&Ayar {
        vade_takibi: false,
        ..Default::default()
    })
    .unwrap();
    d.cari(&Cari {
        unvan: "C".into(),
        ..Default::default()
    })
    .unwrap();
    d.urun(&Urun {
        ad: "Kıyma".into(),
        ..Default::default()
    })
    .unwrap();
    d.hesap(&Hesap {
        ad: "Banka".into(),
        ..Default::default()
    })
    .unwrap();
    d.fin(&Fin {
        tarih: t(),
        tur: "Tediye".into(),
        hesap_id: kasa,
        cari_id: Some(m),
        tutar: 5.0,
        ..Default::default()
    })
    .unwrap();
    d.gider(&Gider {
        tarih: t(),
        kategori: "Kira".into(),
        tutar: 7.0,
        hesap_id: kasa,
        ..Default::default()
    })
    .unwrap();
    d.duzelt(&Duzelt {
        urun_id: u,
        tarih: t(),
        miktar: -2.5,
        aciklama: "Fire".into(),
        ..Default::default()
    })
    .unwrap();
    d.evrak(&Evrak {
        tur: "Çek".into(),
        no: "123".into(),
        cari_id: Some(m),
        tutar: 9.0,
        durum: "Portföyde".into(),
        ..Default::default()
    })
    .unwrap();
    let p = d
        .personel(&Personel {
            ad: "Usta".into(),
            ..Default::default()
        })
        .unwrap();
    d.maaslari_yaz(&[PersonelHareket {
        personel_id: p,
        tur: "Maaş".into(),
        tarih: t(),
        donem: "2026-02".into(),
        tutar: 11.0,
        ..Default::default()
    }])
    .unwrap();
    oturumlu(&mut d, Rol::Yonetici);
    let k = d.islem_kayitlari("", "").unwrap();
    let tablo: Vec<&str> = k.iter().rev().map(|k| k.tablo.as_str()).collect();
    assert_eq!(
        tablo,
        [
            "firma",
            "ayar",
            "cari",
            "urun",
            "hesap",
            "fin",
            "gider",
            "duzelt",
            "evrak",
            "personel",
            "personel_hareket"
        ]
    );
    assert!(k.iter().all(|k| !k.ozet.is_empty() || k.tablo == "firma"));
    for (tablo, metin) in [
        ("fin", "Tediye"),
        ("gider", "7,00 TL"),
        ("duzelt", "-2,5"),
        ("evrak", "123"),
        ("personel_hareket", "Usta"),
    ] {
        let o = &k.iter().find(|k| k.tablo == tablo).unwrap().ozet;
        assert!(o.contains(metin), "{tablo}: {o}");
    }
}
#[test]
fn kayit_yazilamazsa_islem_de_olmaz() {
    let (mut d, u, m, ..) = kur();
    oturumlu(&mut d, Rol::Yonetici);
    d.c.execute_batch("DROP TABLE islem_kaydi").unwrap();
    let once = tablolar(&d);
    let f = Fatura {
        no: "STF-0042".into(),
        cari_id: Some(m),
        tarih: "2026-02-01".into(),
        satirlar: vec![satir(u, 2.0, 500.0, 0.0)],
        ..Default::default()
    };
    assert!(d.fatura(&f).is_err());
    assert!(d.cari(&Cari::default()).is_err());
    let id = d.yukle().unwrap().faturalar[0].id;
    assert!(d.sil("fatura", id).is_err());
    assert_eq!(tablolar(&d), once);
}

#[test]
fn geri_yukleme_kullanicilari_korur() {
    let (yol, mut db, mut a, k) = coklu("geri_kul");
    let yedek = yol.with_file_name("y.masat");
    kasa_dosya::yedek_yaz(&db, Some(&a), &yedek).unwrap();
    let once = tablolar(&db);
    // Yedekten sonra: yeni kullanıcı, parola değişikliği ve kayıt.
    let ayse = kisi("Ayşe", Rol::Satis);
    let id = yetki::kullanici_yaz(&db, &mut a, &yol, &ayse, Some("ayşe parola"), &k, HIZLI);
    let id = id.unwrap();
    db.cari(&Cari {
        unvan: "Sonradan".into(),
        ..Default::default()
    })
    .unwrap();
    let kayit = db.islem_kayitlari("", "").unwrap().len();
    let guv = yol.with_file_name("g.masat");
    let sifre = Some((a.clone(), k.clone()));
    // Yönetici olmayan geri yükleyemez, dosyaya dokunulmaz.
    let patron = db.oturum.clone();
    oturumlu(&mut db, Rol::Muhasebe);
    assert!(kasa_dosya::geri_yukle(&mut db, &yol, &yedek, &guv, Some(&k), &sifre).is_err());
    assert!(!guv.exists());
    db.oturum = patron;
    kasa_dosya::geri_yukle(&mut db, &yol, &yedek, &guv, Some(&k), &sifre).unwrap();
    assert_eq!(tablolar(&db), once);
    assert!(db.oturum.is_none(), "yeniden giriş gerekir");
    assert!(db.izin(Yetki::SatisYaz).is_err());
    let b = AnahtarDosyasi::oku(&kasa_dosya::anahtar_yolu(&yol)).unwrap();
    assert!(b.parola_ac(id, "ayşe parola").is_some());
    db.giris(id).unwrap();
    db.giris(1).unwrap();
    let l = db.islem_kayitlari("", "").unwrap();
    assert_eq!(l.len(), kayit + 1);
    assert_eq!(l[0].islem, "Yedek geri yüklendi");
    assert_eq!(
        (l[0].kullanici.as_str(), l[0].ozet.as_str()),
        ("Patron", "y.masat")
    );
    // Kullanıcı ve kayıt tabloları olmayan eski sürüm yedeği de bugünkü kullanıcıları korur.
    let eski = yol.with_file_name("eski.db");
    let e = dosyada(&eski);
    e.c.execute_batch("DROP TABLE kullanici; DROP TABLE islem_kaydi; PRAGMA user_version=1;")
        .unwrap();
    drop(e);
    kasa_dosya::geri_yukle(&mut db, &yol, &eski, &guv, None, &sifre).unwrap();
    assert_eq!(db.kullanicilar().unwrap().len(), 2);
    db.giris(1).unwrap();
    assert_eq!(db.islem_kayitlari("", "").unwrap().len(), kayit + 2);
    sil_dizin(&yol);
}
/// Geri yükleme başarısız olursa kişi oturumunda kalır; yetkisiz kalıp açıkta da kalmaz.
#[test]
fn basarisiz_geri_yukleme_oturumu_korur() {
    let (yol, mut db, a, k) = coklu("geri_hata");
    let sifre = Some((a.clone(), k.clone()));
    let kotu = yol.with_file_name("kotu.db");
    let t = dosyada(&kotu);
    t.c.execute_batch("DROP TABLE kullanici; CREATE TABLE kullanici(x TEXT);")
        .unwrap();
    drop(t);
    let once = tablolar(&db);
    let guv = yol.with_file_name("g.masat");
    assert!(kasa_dosya::geri_yukle(&mut db, &yol, &kotu, &guv, None, &sifre).is_err());
    assert_eq!(db.oturum.as_ref().unwrap().ad, "Patron");
    assert_eq!(tablolar(&db), once);
    assert!(!crate::anahtar::ekli(&yol, ".yeni").exists());
    sil_dizin(&yol);
}
#[test]
fn yeni_bilgisayarda_yedekteki_kullanicilar() {
    let (yol, db, mut a, k) = coklu("yeni_pc");
    let ayse = kisi("Ayşe", Rol::Satis);
    let id = yetki::kullanici_yaz(&db, &mut a, &yol, &ayse, Some("ayşe parola"), &k, HIZLI);
    let id = id.unwrap();
    let yedek = yol.with_file_name("y.masat");
    kasa_dosya::yedek_yaz(&db, Some(&a), &yedek).unwrap();
    let yeni = gecici_dizin("yeni_pc2").join("masat.db");
    let mut d = Db::ac(&yeni, None).unwrap();
    let guv = yeni.with_file_name("g.db");
    let s = kasa_dosya::geri_yukle(&mut d, &yeni, &yedek, &guv, Some(&k), &None)
        .unwrap()
        .unwrap();
    assert_eq!(s.0.kullanicilar().len(), 2);
    assert!(d.oturum.is_none());
    d.giris(id).unwrap();
    assert_eq!(d.oturum.as_ref().unwrap().rol, Rol::Satis);
    d.giris(1).unwrap();
    let l = d.islem_kayitlari("", "").unwrap();
    assert_eq!(l[0].islem, "Yedek geri yüklendi");
    assert!(l.len() > 1, "yedekteki işlem kaydı gelir");
    // Şifre kalkınca kullanıcılar da kalkar, kayıt kalır; yeniden şifrelenince tek kişiliktir.
    let mut d = Some(d);
    oturumlu(d.as_mut().unwrap(), Rol::Muhasebe);
    let e = kasa_dosya::sifreyi_kaldir(d.take().unwrap(), &yeni, &k)
        .err()
        .unwrap();
    assert!(e.1.contains("yetkiniz yok"));
    let mut d = e.0.unwrap();
    assert_eq!(d.oturum.as_ref().unwrap().rol, Rol::Muhasebe);
    d.giris(1).unwrap();
    let d = kasa_dosya::sifreyi_kaldir(d, &yeni, &k)
        .map_err(|e| e.1)
        .unwrap();
    assert!(!d.kullanici_var().unwrap() && d.oturum.is_none());
    assert_eq!(d.islem_kayitlari("", "").unwrap().len(), l.len() + 1);
    d.cari(&Cari::default()).unwrap();
    sil_dizin(&yol);
    sil_dizin(&yeni);
}
#[test]
fn kurtarma_koduyla_yonetici() {
    let (yol, mut db, mut a, k) = coklu("kurtar");
    let id = yetki::kullanici_yaz(
        &db,
        &mut a,
        &yol,
        &kisi("Ayşe", Rol::Satis),
        Some("ayşe parola"),
        &k,
        HIZLI,
    )
    .unwrap();
    db.oturum = None;
    assert_eq!(
        yetki::kurtarilabilir(&db).unwrap(),
        [(1, "Patron".to_string())]
    );
    assert!(yetki::kurtar(&mut db, &mut a, &yol, id, "başka parola", &k, HIZLI).is_err());
    assert!(db.oturum.is_none());
    yetki::kurtar(&mut db, &mut a, &yol, 1, "yeni patron", &k, HIZLI).unwrap();
    assert_eq!(db.oturum.as_ref().unwrap().rol, Rol::Yonetici);
    assert!(a.parola_ac(1, "parola 123").is_none());
    assert!(a.parola_ac(1, "yeni patron").is_some());
    assert!(a.parola_ac(id, "ayşe parola").is_some());
    let l = db.islem_kayitlari("", "").unwrap();
    assert_eq!(l[0].islem, "Kurtarma koduyla giriş");
    sil_dizin(&yol);
}

/// Kilit ekranında `kim` kişisini seçip parolasını yazar; açılana kadar çizer.
fn gir(kok: &mut crate::Kok, s: &mut Sahne, kim: i64, parola: &str) {
    use crate::ekran::kilit;
    let k = kok.kilit.as_mut().unwrap();
    k.sec(kim);
    s.yaz(parola);
    s.tus(egui::Key::Enter);
    let mut acilan = None;
    s.oyna(|ui| {
        if acilan.is_none() {
            acilan = kilit::goster(k, ui);
        }
        acilan.is_some()
    });
    let yol = k.yol();
    kok.ac(&s.ctx.clone(), yol, acilan.unwrap());
}
/// Patron (1, yönetici) ve Ayşe (2, satış) ile açık program.
fn acik_program(ad: &str) -> (crate::Kok, Sahne, std::path::PathBuf) {
    let (yol, db, mut a, k) = coklu(ad);
    let ayse = kisi("Ayşe", Rol::Satis);
    yetki::kullanici_yaz(&db, &mut a, &yol, &ayse, Some("ayşe parola"), &k, HIZLI).unwrap();
    let app = crate::App::kur(db, yol.clone(), Some((a, k)));
    let kok = crate::Kok {
        kilit: None,
        app: Some(Box::new(app)),
    };
    (kok, Sahne::yeni(), yol)
}
#[test]
fn kilit_formu_korur() {
    let (mut kok, mut s, yol) = acik_program("kilit1");
    let ctx = s.ctx.clone();
    let app = kok.app.as_mut().unwrap();
    crate::ekran::cari::yeni_form(app);
    crate::ekran::fatura::yeni(app, Tur::Alis);
    kok.kilitle(&ctx, crate::Cikis::Kilitle);
    assert!(kok.kilit.is_some() && kok.app.is_some());
    // Yanlış parola açmaz.
    let k = kok.kilit.as_mut().unwrap();
    s.yaz("yanlış parola");
    s.tus(egui::Key::Enter);
    s.oyna(|ui| {
        assert!(crate::ekran::kilit::goster(k, ui).is_none());
        k.hata() == "Parola yanlış."
    });
    gir(&mut kok, &mut s, 1, "parola 123");
    let app = kok.app.as_ref().unwrap();
    assert!(kok.kilit.is_none());
    assert!(app.cari.acik() && app.fat.ed.is_some());
    assert_eq!(app.db.oturum.as_ref().unwrap().ad, "Patron");
    sil_dizin(&yol);
}
#[test]
fn baska_kullanici_formu_gormez() {
    let (mut kok, mut s, yol) = acik_program("kilit2");
    let ctx = s.ctx.clone();
    let app = kok.app.as_mut().unwrap();
    crate::ekran::cari::yeni_form(app);
    crate::ekran::fatura::yeni(app, Tur::Alis);
    app.ekran = crate::Ekran::Kasa;
    let iz = egui::Id::unique("yazı geçmişi");
    ctx.data_mut(|d| d.insert_temp(iz, "gizli".to_string()));
    kok.kilitle(&ctx, crate::Cikis::Kilitle);
    assert!(ctx.data(|d| d.get_temp::<String>(iz)).is_none());
    gir(&mut kok, &mut s, 2, "ayşe parola");
    let app = kok.app.as_mut().unwrap();
    assert!(!app.cari.acik() && app.fat.ed.is_none());
    assert!(app.ekran == crate::Ekran::Panel);
    assert_eq!(app.db.oturum.as_ref().unwrap().rol, Rol::Satis);
    // Geri yüklemeden sonraki çıkış, aynı kişi için de programı baştan kurar.
    crate::ekran::cari::yeni_form(app);
    kok.kilitle(&ctx, crate::Cikis::Giris("Yedek geri yüklendi.".into()));
    assert!(kok.app.is_none());
    gir(&mut kok, &mut s, 2, "ayşe parola");
    assert!(!kok.app.as_ref().unwrap().cari.acik());
    sil_dizin(&yol);
}
#[test]
fn bosta_kalinca_kilitlenir() {
    let (mut kok, s, yol) = acik_program("bosta");
    let app = kok.app.as_mut().unwrap();
    assert!(!app.bosta_kaldi(&s.ctx));
    app.girdi.1 -= 599;
    assert!(!app.bosta_kaldi(&s.ctx));
    app.girdi.1 -= 2;
    assert!(app.bosta_kaldi(&s.ctx), "varsayılan 10 dakika");
    app.v.ayar.kilit_dk = 0;
    assert!(!app.bosta_kaldi(&s.ctx), "kapalı");
    app.v.ayar.kilit_dk = 5;
    app.girdi.1 -= 301;
    assert!(app.bosta_kaldi(&s.ctx));
    // Tek kişilik kullanımda hiç kilitlenmez.
    app.db.oturum = None;
    assert!(!app.bosta_kaldi(&s.ctx));
    sil_dizin(&yol);
}
#[test]
fn satis_ekranlari() {
    use crate::Ekran::*;
    use crate::ekran::{fatura, finans};
    let hepsi = [
        Panel, Fatura, Cari, Stok, Kasa, Evrak, Gider, Personel, Rapor, Ayar,
    ];
    let (d, ..) = kur();
    let mut app = crate::App::kur(d, "yok.db".into(), None);
    let acik = |app: &crate::App| hepsi.map(|e| app.ekran_acik(e));
    assert_eq!(acik(&app), [true; 10], "tek kişilik");
    let v = app.db.yukle().unwrap();
    let alis = v.faturalar.iter().find(|f| f.tur == Tur::Alis).unwrap().id;
    let satis = v.faturalar.iter().find(|f| f.tur == Tur::Satis).unwrap().id;
    let bul = |ad: &str| v.cariler.iter().find(|c| c.unvan == ad).unwrap().id;
    let (musteri, tedarikci) = (bul("Öztürk Kasap"), bul("Ak Besi"));
    assert!(app.gorunen_bakiye(tedarikci) < 0.0 && app.ekstre_acik(tedarikci));

    oturumlu(&mut app.db, Rol::Muhasebe);
    assert_eq!(acik(&app), [true; 10]);
    oturumlu(&mut app.db, Rol::Satis);
    let mut bekle = [false; 10];
    bekle[..4].fill(true);
    assert_eq!(acik(&app), bekle);
    // Alış ve ödeme hiçbir yoldan açılmaz.
    fatura::yeni(&mut app, Tur::Alis);
    fatura::yeni(&mut app, Tur::AlisIade);
    fatura::duzenle(&mut app, alis);
    assert!(app.fat.ed.is_none());
    finans::fin_ac(&mut app, "Tediye", None);
    finans::fin_ac(&mut app, "Virman", None);
    assert!(!app.kasa.acik());
    fatura::duzenle(&mut app, satis);
    assert!(app.fat.ed.is_some());
    finans::fin_ac(&mut app, "Tahsilat", None);
    assert!(app.kasa.acik());
    // Borcumuz ve tedarikçi ekstresi görünmez.
    assert_eq!(app.gorunen_bakiye(tedarikci), 0.0);
    assert!(app.gorunen_bakiye(musteri) > 0.0);
    assert!(!app.ekstre_acik(tedarikci) && app.ekstre_acik(musteri));
}
/// Yöneticinin koyduğu parolayla girilince yeni parola sorulmadan program açılmaz.
#[test]
fn gecici_parola_degistirilir() {
    use crate::ekran::kilit;
    use egui::Key::{Enter, Tab};
    let (yol, db, mut a, k) = coklu("gecici_parola");
    let ayse = Kullanici {
        parola_degismeli: true,
        ..kisi("Ayşe", Rol::Satis)
    };
    yetki::kullanici_yaz(&db, &mut a, &yol, &ayse, Some("geçici parola"), &k, HIZLI).unwrap();
    drop(db);
    let mut s = Sahne::yeni();
    let mut k = kilit::Durum::yeni(&yol, kasa_dosya::baslangic(&yol)).unwrap();
    k.sec(2);
    s.yaz("geçici parola");
    s.tus(Enter);
    s.oyna(|ui| {
        assert!(kilit::goster(&mut k, ui).is_none());
        k.ilk_parola_mi()
    });
    // Aynı parola kabul edilmez.
    for (p, olur) in [("geçici parola", false), ("kendi parolam", true)] {
        s.yaz(p);
        s.tus(Tab);
        s.tus(Tab);
        s.yaz(p);
        s.tus(Enter);
        let mut acilan = None;
        s.oyna(|ui| {
            if acilan.is_none() {
                acilan = kilit::goster(&mut k, ui);
            }
            acilan.is_some() || k.hata().contains("farklı")
        });
        assert_eq!(acilan.is_some(), olur, "{p}");
        if !olur {
            k.temizle_parolalar();
        }
    }
    let a = AnahtarDosyasi::oku(&kasa_dosya::anahtar_yolu(&yol)).unwrap();
    assert!(a.parola_ac(2, "geçici parola").is_none());
    assert!(a.parola_ac(2, "kendi parolam").is_some());
    sil_dizin(&yol);
}
/// Açılamayan veritabanının yerine konan yedek, parolası kimin olursa olsun giriş ekranı ister.
#[test]
fn acilis_ekranindan_donus_giris_ister() {
    use crate::ekran::kilit::{Cevap, yedekten};
    let (yol, db, mut a, k) = coklu("acilis_kul");
    let ayse = kisi("Ayşe", Rol::Satis);
    yetki::kullanici_yaz(&db, &mut a, &yol, &ayse, Some("ayşe parola"), &k, HIZLI).unwrap();
    let yedek = yol.with_file_name("y.masat");
    kasa_dosya::yedek_yaz(&db, Some(&a), &yedek).unwrap();
    drop(db);
    std::fs::write(&yol, vec![7u8; 9000]).unwrap();
    let Cevap::Giris(a, m) = yedekten(&yol, &yedek, "ayşe parola") else {
        panic!("giriş istenmeli");
    };
    assert_eq!(a.kullanicilar().len(), 2);
    assert!(m.contains("giriş yapın"), "{m}");
    // Yalnız anahtar dosyası kaybolduğunda da oturum kendiliğinden açılmaz.
    for ek in ["", ".yedek"] {
        let p = kasa_dosya::anahtar_yolu(&yol);
        std::fs::remove_file(crate::anahtar::ekli(&p, ek)).unwrap();
    }
    assert!(matches!(
        yedekten(&yol, &yedek, "ayşe parola"),
        Cevap::Giris(..)
    ));
    sil_dizin(&yol);
}

/// Bir karede ekrana çizilen bütün yazılar.
fn cizilen(ctx: &egui::Context, mut ciz: impl FnMut(&mut egui::Ui)) -> String {
    fn topla(s: &egui::Shape, o: &mut String) {
        match s {
            egui::Shape::Text(t) => {
                *o += t.galley.text();
                *o += "\n";
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| topla(s, o)),
            _ => {}
        }
    }
    let mut o = String::new();
    // Tablolar ikinci karede yerleşir.
    for _ in 0..3 {
        let ri = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                Default::default(),
                egui::vec2(1200.0, 1500.0),
            )),
            ..Default::default()
        };
        o.clear();
        let mut c = ctx.run_ui(ri, |ui| ciz(ui));
        c.textures_delta.clear();
        c.shapes.iter().for_each(|s| topla(&s.shape, &mut o));
    }
    o
}
/// Satış rolünün ekranlarında alış, maliyet, kasa ve borç bilgisi hiç çizilmez.
#[test]
fn satis_ekraninda_gizli_bilgi_yok() {
    use crate::Ekran;
    let (mut d, u, m, t, kasa) = kur();
    // Karışık cari: hem satış hem alış; ayrıca borçlu olduğumuz tedarikçi ve vadeli alış iadesi.
    for (no, tur, c, f) in [
        ("ALF-0777", Tur::Alis, m, 111.0),
        ("AIF-0888", Tur::AlisIade, t, 222.0),
    ] {
        d.fatura(&Fatura {
            no: no.into(),
            tur,
            cari_id: Some(c),
            tarih: "2026-01-05".into(),
            vade: "2026-01-06".into(),
            satirlar: vec![satir(u, 1.0, f, 1.0)],
            ..Default::default()
        })
        .unwrap();
    }
    d.evrak(&Evrak {
        tur: "Çek".into(),
        no: "ÇEK-999".into(),
        alinan: true,
        cari_id: Some(m),
        tutar: 10.0,
        tarih: "2026-01-05".into(),
        vade: "2026-01-06".into(),
        durum: "Portföyde".into(),
        ..Default::default()
    })
    .unwrap();
    let v = d.yukle().unwrap();
    let oz = Ozet::hesapla(&v);
    let gizli = [
        "ALF-".to_string(),
        "AIF-".into(),
        "ÇEK-999".into(),
        "Kasa ve banka".into(),
        "Ödeme yap".into(),
        "Borc".into(),
        "Borç".into(),
        "aliyet".into(),
        "Yeni alış".into(),
        "Alış:".into(),
        "Ayarlar".into(),
        "Raporlar".into(),
        "Sil".into(),
        "F5".into(),
        para(oz.kasa(kasa)),
        para(oz.bakiye(t).abs()),
        para(oz.ort(u)),
        para(oz.deger(u)),
    ];
    let mut app = crate::App::kur(d, "yok.db".into(), None);
    app.cari.secili = Some(m);
    app.stok.secili = Some(u);
    app.ayar.sifre = None;
    let ctx = Sahne::yeni().ctx;
    let goster = |app: &mut crate::App| {
        [
            Ekran::Panel,
            Ekran::Fatura,
            Ekran::Cari,
            Ekran::Stok,
            Ekran::Kasa,
            Ekran::Rapor,
            Ekran::Cari,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, e)| {
            app.ekran = e;
            // Son tur: borçlu olduğumuz tedarikçi seçili.
            app.cari.secili = Some(if i == 6 { t } else { m });
            cizilen(&ctx, |ui| app.ciz(ui))
        })
        .collect::<Vec<_>>()
        .join("\n")
    };
    // Karşılaştırma: aynı ekranlar yöneticide bu bilgilerin hepsini gösterir.
    let hepsi = goster(&mut app);
    for g in &gizli {
        assert!(hepsi.contains(g.as_str()), "yöneticide yok: {g}");
    }
    oturumlu(&mut app.db, Rol::Satis);
    let satis = goster(&mut app);
    assert!(satis.contains("STF-0001") && satis.contains("Deneme · Satış"));
    assert!(satis.contains("ekstresini yalnız muhasebe"));
    for g in &gizli {
        let nerede = satis.lines().find(|l| l.contains(g.as_str()));
        assert!(nerede.is_none(), "satışta görünüyor: {g} → {nerede:?}");
    }
}
/// Kullanıcılar eklenmeden önceki kodun yazdığı şifreli veritabanı (deneme dosyayı değiştirir):
/// `ESKI_SIFRELI=<klasör> cargo test eski_sifreli_dosya -- --ignored`
#[test]
#[ignore]
fn eski_sifreli_dosya() {
    let yol = std::path::PathBuf::from(std::env::var("ESKI_SIFRELI").unwrap()).join("masat.db");
    let mut a = AnahtarDosyasi::oku(&kasa_dosya::anahtar_yolu(&yol)).unwrap();
    let k = a.parola_ac(1, "parola 123").unwrap();
    let mut db = Db::ac(&yol, Some(&k)).unwrap();
    let beklenen = ozet(&kur().0);
    assert_eq!(ozet(&db), beklenen);
    assert!(!db.kullanici_var().unwrap());
    yetki::coklu_ac(&mut db, &mut a, &yol, "Patron").unwrap();
    drop(db);
    let a = AnahtarDosyasi::oku(&kasa_dosya::anahtar_yolu(&yol)).unwrap();
    let k = a.parola_ac(1, "parola 123").unwrap();
    let mut db = Db::ac(&yol, Some(&k)).unwrap();
    db.giris(1).unwrap();
    let o = db.oturum.clone().unwrap();
    assert!(o.ad == "Patron" && o.rol == Rol::Yonetici);
    assert_eq!(ozet(&db), beklenen);
}

// --- Kullanıcılar: inceleme bulguları ---
/// Risk uyarısı, satış rolüne gösterilmeyen borcumuzu ele vermez.
#[test]
fn risk_uyarisi_borcu_gostermez() {
    let (mut d, u, _, t, _) = kur();
    let mut c = d.yukle().unwrap().cari(t).unwrap().clone();
    c.risk = 1.0;
    d.cari(&c).unwrap();
    let f = d
        .fatura(&Fatura {
            no: "STF-0900".into(),
            tur: Tur::Satis,
            cari_id: Some(t),
            tarih: "2026-01-05".into(),
            vade: "2026-01-05".into(),
            satirlar: vec![satir(u, 1.0, 100.0, 0.0)],
            ..Default::default()
        })
        .unwrap();
    let mut app = crate::App::kur(d, "yok.db".into(), None);
    let b = app.oz.bakiye(t);
    assert!(b < 0.0);
    let ctx = Sahne::yeni().ctx;
    let ciz = |app: &mut crate::App| {
        crate::ekran::fatura::duzenle(app, f);
        app.fat.ed.as_mut().unwrap().fiyat_yaz("1.000.000");
        app.ekran = crate::Ekran::Fatura;
        cizilen(&ctx, |ui| app.ciz(ui))
    };
    let gercek = para(b + 1_000_000.0 - 100.0);
    let y = ciz(&mut app);
    assert!(y.contains("Risk limiti aşılıyor") && y.contains(&gercek));
    oturumlu(&mut app.db, Rol::Satis);
    let s = ciz(&mut app);
    assert!(s.contains("Risk limiti aşılıyor"));
    assert!(!s.contains(&gercek));
}
/// Tedarikçiye yapılan ödeme, alacak gibi görünse de satış rolünün ana panelinde yer almaz.
#[test]
fn satis_panelinde_odeme_yok() {
    let (d, _, _, _, kasa) = kur();
    let c = d
        .cari(&Cari {
            unvan: "Avans Tedarik".into(),
            tip: "Tedarikçi".into(),
            ..Default::default()
        })
        .unwrap();
    d.fin(&Fin {
        tarih: gun_ekle(&bugun(), -3),
        tur: "Tediye".into(),
        hesap_id: kasa,
        cari_id: Some(c),
        tutar: 543.21,
        ..Default::default()
    })
    .unwrap();
    let mut app = crate::App::kur(d, "yok.db".into(), None);
    let ctx = Sahne::yeni().ctx;
    let ciz = |app: &mut crate::App, e| {
        app.ekran = e;
        cizilen(&ctx, |ui| app.ciz(ui))
    };
    assert!(ciz(&mut app, crate::Ekran::Panel).contains("TDY-"));
    oturumlu(&mut app.db, Rol::Satis);
    assert!(!ciz(&mut app, crate::Ekran::Panel).contains("TDY-"));
    // Cariler: alacak olarak bir kez görünür, "Vadesi geçen" sütununda görünmez.
    let s = ciz(&mut app, crate::Ekran::Cari);
    assert_eq!(s.lines().filter(|l| *l == "543,21").count(), 1);
}
/// İşlem kaydı hangi alanın nasıl değiştiğini yazar.
#[test]
fn kayit_degisen_alani_yazar() {
    let (mut d, u, m, _, _) = kur();
    oturumlu(&mut d, Rol::Yonetici);
    let v = d.yukle().unwrap();
    let son = |d: &Db| d.islem_kayitlari("", "").unwrap()[0].ozet.clone();
    let mut x = v.urunler.iter().find(|x| x.id == u).unwrap().clone();
    let eski = para(x.satis);
    x.satis = 5.0;
    d.urun(&x).unwrap();
    assert!(
        son(&d).contains(&format!("Satış fiyatı: {eski} → 5,00")),
        "{}",
        son(&d)
    );
    let mut c = v.cari(m).unwrap().clone();
    c.risk += 1234.0;
    c.tel = "0532 000 00 00".into();
    d.cari(&c).unwrap();
    assert!(
        son(&d).contains("Risk limiti: ") && son(&d).contains("Telefon: "),
        "{}",
        son(&d)
    );
    let mut f = v
        .faturalar
        .iter()
        .find(|f| f.tur == Tur::Satis)
        .unwrap()
        .clone();
    f.tarih = "2026-03-04".into();
    f.satirlar[0].fiyat += 1.0;
    d.fatura(&f).unwrap();
    let s = son(&d);
    assert!(
        s.contains("→ 04.03.2026") && s.contains("Kalemler: ") && s.contains("Toplam: "),
        "{s}"
    );
    let mut firma = v.firma.clone();
    firma.iban = "TR11".into();
    d.firma(&firma).unwrap();
    assert!(son(&d).contains("IBAN: boş → TR11"), "{}", son(&d));
    // Hiçbir şey değişmediyse uydurma ayrıntı yazılmaz.
    d.firma(&firma).unwrap();
    assert!(!son(&d).contains('→'));
    // Olmayan kayıt değiştirilemez, silinemez ve kayda geçmez.
    let n = d.islem_kayitlari("", "").unwrap().len();
    assert!(d.sil("cari", 99_999).is_err());
    assert!(
        d.cari(&Cari {
            id: 99_999,
            unvan: "Yok".into(),
            ..Default::default()
        })
        .is_err()
    );
    assert_eq!(d.islem_kayitlari("", "").unwrap().len(), n);
}
/// Açık kalan "Yeni kurtarma kodu" penceresi, kilit ekranında yenilenen parolayı geri almaz.
#[test]
fn acik_kod_penceresi_parolayi_geri_almaz() {
    use crate::ekran::sifre;
    let (mut kok, mut s, yol) = acik_program("kod_penceresi");
    let ctx = s.ctx.clone();
    let app = kok.app.as_mut().unwrap();
    app.ayar.sifre = Some(sifre::Form::yeni(sifre::Tur::YeniKod));
    s.yaz("parola 123");
    s.tus(egui::Key::Enter);
    s.oyna(|ui| {
        sifre::formlar(app, &ui.ctx().clone());
        app.ayar.sifre.as_ref().unwrap().kod().is_some()
    });
    let kod = app.ayar.sifre.as_ref().unwrap().kod().unwrap();
    kok.kilitle(&ctx, crate::Cikis::Kilitle);
    let mut a = AnahtarDosyasi::oku(&kasa_dosya::anahtar_yolu(&yol)).unwrap();
    let va = a.parola_ac(1, "parola 123").unwrap();
    let mut db = Db::ac(&yol, Some(&va)).unwrap();
    yetki::kurtar(&mut db, &mut a, &yol, 1, "yepyeni parola", &va, HIZLI).unwrap();
    let acilan = crate::ekran::kilit::Acilan {
        db,
        sifre: Some((a, va)),
        mesaj: String::new(),
    };
    kok.ac(&ctx, yol.clone(), acilan);
    let app = kok.app.as_mut().unwrap();
    if let Some(f) = &mut app.ayar.sifre {
        f.kod_yazildi();
        s.yaz(&kod);
        s.tus(egui::Key::Enter);
        s.oyna(|ui| {
            sifre::formlar(app, &ui.ctx().clone());
            app.ayar.sifre.is_none()
        });
    }
    let a = AnahtarDosyasi::oku(&kasa_dosya::anahtar_yolu(&yol)).unwrap();
    assert!(a.parola_ac(1, "yepyeni parola").is_some());
    assert!(a.parola_ac(1, "parola 123").is_none());
    sil_dizin(&yol);
}
/// Anahtar dosyası kaybolunca, şimdiki yöneticilerin parolasını içermeyen eski yedek benimsenmez.
#[test]
fn eski_yedegin_anahtari_yoneticiyi_disarida_birakmaz() {
    use crate::ekran::kilit::{Cevap, Hata, yedekten};
    let (yol, mut db, mut a, k) = coklu("eski_yuva");
    let eski = yol.with_file_name("eski.masat");
    kasa_dosya::yedek_yaz(&db, Some(&a), &eski).unwrap();
    let sahip = kisi("Sahip", Rol::Yonetici);
    let id =
        yetki::kullanici_yaz(&db, &mut a, &yol, &sahip, Some("sahip parola"), &k, HIZLI).unwrap();
    db.giris(id).unwrap();
    yetki::kullanici_pasif(&db, &mut a, &yol, 1).unwrap();
    let yeni = yol.with_file_name("yeni.masat");
    kasa_dosya::yedek_yaz(&db, Some(&a), &yeni).unwrap();
    drop(db);
    let ay = kasa_dosya::anahtar_yolu(&yol);
    for p in [ay.clone(), crate::anahtar::ekli(&ay, ".yedek")] {
        std::fs::remove_file(p).unwrap();
    }
    let icerik = || ozet(&Db::ac(&yol, Some(&k)).unwrap());
    let once = icerik();
    let Cevap::Hata(Hata::Giris(e)) = yedekten(&yol, &eski, "parola 123") else {
        panic!("eski yedek reddedilmeli");
    };
    assert!(e.contains("daha yeni"), "{e}");
    assert!(!ay.exists() && icerik() == once);
    assert!(icerik_kisi(&yol, &k) == 2, "kullanıcılar yerinde");
    assert!(matches!(
        yedekten(&yol, &yeni, "sahip parola"),
        Cevap::Giris(..)
    ));
    sil_dizin(&yol);
}
fn icerik_kisi(yol: &std::path::Path, k: &VeriAnahtari) -> usize {
    Db::ac(yol, Some(k)).unwrap().kullanicilar().unwrap().len()
}
/// Veritabanı geçici haldeyken geri yükleme kullanıcıları silmez.
#[test]
fn gecici_veritabani_kullanicilari_silmez() {
    let (yol, db, a, k) = coklu("gecici_kul");
    let yedek = yol.with_file_name("y.masat");
    kasa_dosya::yedek_yaz(&db, Some(&a), &yedek).unwrap();
    drop(db);
    let mut g = Db::gecici().unwrap();
    let s = Some((a, k.clone()));
    let guvenlik = yol.with_file_name("g.masat");
    assert!(kasa_dosya::geri_yukle(&mut g, &yol, &yedek, &guvenlik, Some(&k), &s).is_err());
    assert!(Db::ac(&yol, Some(&k)).unwrap().kullanici_var().unwrap());
    sil_dizin(&yol);
}
/// Kilit ekranından yedeğe dönülürse önceki formlar eski kayıtların üstünde açılmaz.
#[test]
fn acilamayan_dosyada_bekleyen_program_atilir() {
    let (mut kok, mut s, yol) = acik_program("bekleyen");
    let ctx = s.ctx.clone();
    crate::ekran::cari::yeni_form(kok.app.as_mut().unwrap());
    kok.kilitle(&ctx, crate::Cikis::Kilitle);
    // Yarım form varken giriş ekranı uyarır.
    assert!(kok.kilit.as_ref().unwrap().mesaj().contains("Patron"));
    let k = kok.kilit.as_mut().unwrap();
    k.sorun_goster("Dosya açılamadı.");
    s.oyna(|ui| {
        kok.kare(ui);
        true
    });
    assert!(kok.kilit.is_some() && kok.app.is_none());
    sil_dizin(&yol);
}
/// Kendi rolünü değiştiren yönetici yeniden giriş yapar; önceki yetkisiyle açtıkları kalmaz.
#[test]
fn kendi_rolu_degisince_yeniden_giris() {
    use crate::ekran::kullanicilar;
    let (mut kok, _, yol) = acik_program("kendi_rol");
    let app = kok.app.as_mut().unwrap();
    let (a, k) = app.sifre.as_mut().unwrap();
    let ikinci = kisi("İkinci", Rol::Yonetici);
    yetki::kullanici_yaz(&app.db, a, &yol, &ikinci, Some("ikinci parola"), k, HIZLI).unwrap();
    let mut ben = app
        .db
        .kullanicilar()
        .unwrap()
        .into_iter()
        .find(|k| k.id == 1)
        .unwrap();
    ben.ad = "Patron Bey".into();
    kullanicilar::duzenle_uygula(app, &ben).unwrap();
    assert!(app.cikis.is_none(), "yalnız ad değişti");
    ben.rol = Rol::Satis;
    kullanicilar::duzenle_uygula(app, &ben).unwrap();
    assert!(matches!(app.cikis, Some(crate::Cikis::Giris(_))));
    sil_dizin(&yol);
}
/// Dar pencerede küçülen arayüz, kullanıcı değişince o ölçekte takılı kalmaz.
#[test]
fn kullanici_degisince_olcek_korunur() {
    let (mut kok, mut s, yol) = acik_program("olcek");
    let ctx = s.ctx.clone();
    let kare = |kok: &mut crate::Kok, en: f32| {
        for _ in 0..3 {
            let ri = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Default::default(),
                    egui::vec2(en, 700.0) / ctx.zoom_factor(),
                )),
                ..Default::default()
            };
            let mut c = ctx.run_ui(ri, |ui| {
                if let Some(a) = &mut kok.app {
                    a.sigdir(ui.ctx());
                }
            });
            c.textures_delta.clear();
        }
        ctx.zoom_factor()
    };
    assert!(kare(&mut kok, 1000.0) < 0.9);
    kok.kilitle(&ctx, crate::Cikis::Kilitle);
    gir(&mut kok, &mut s, 2, "ayşe parola");
    assert!((kare(&mut kok, 1500.0) - 1.0).abs() < 0.01);
    sil_dizin(&yol);
}

// --- Kurtarma sırasında güncel kayıtlar ---
/// Program aniden kapanmış gibi: son cari yalnız `-wal` günlüğünde duran veritabanı yazar.
/// (günlüksüz, günlüklü) cari sayısını döndürür.
fn gunluklu(yol: &std::path::Path, k: Option<&VeriAnahtari>) -> (usize, usize) {
    let gecici = yol.with_file_name("kapanmadan.db");
    let kaynak = yol.with_file_name("kaynak.db");
    drop(dosyada(&kaynak));
    kasa_dosya::kopyala(&kaynak, None, &gecici, k).unwrap();
    std::fs::remove_file(&kaynak).unwrap();
    drop(Db::ac(&gecici, k).unwrap());
    let db = Db::ac(&gecici, k).unwrap();
    let once = db.yukle().unwrap().cariler.len();
    db.cari(&Cari {
        unvan: "Yalnız günlükte".into(),
        ..Default::default()
    })
    .unwrap();
    for ek in ["", "-wal"] {
        std::fs::copy(ekli(&gecici, ek), ekli(yol, ek)).unwrap();
    }
    drop(db);
    std::fs::remove_file(&gecici).unwrap();
    (once, once + 1)
}
fn cari_sayisi(yol: &std::path::Path, k: Option<&VeriAnahtari>) -> usize {
    Db::ac(yol, k).unwrap().yukle().unwrap().cariler.len()
}
/// Yeni dosya yerine konamaz veya açılamazsa asıl dosya günlüğüyle birlikte geri gelir.
#[test]
fn geri_alinan_dosyanin_gunlugu_durur() {
    let d = gecici_dizin("gunluk");
    let (_, k) = anahtarli();
    for (i, (sifreli, yeni)) in [(false, ""), (false, "bozuk"), (true, ""), (true, "bozuk")]
        .into_iter()
        .enumerate()
    {
        let k = sifreli.then_some(&k);
        let c = d.join(i.to_string());
        std::fs::create_dir_all(&c).unwrap();
        let yol = c.join("masat.db");
        let (once, sonra) = gunluklu(&yol, k);
        // Kayıt gerçekten yalnız günlükte: günlüksüz kopyada görünmez.
        std::fs::copy(&yol, c.join("yalin.db")).unwrap();
        assert_eq!(cari_sayisi(&c.join("yalin.db"), k), once);
        if !yeni.is_empty() {
            std::fs::write(ekli(&yol, ".yeni"), "açılamayan yeni dosya").unwrap();
        }
        // Önceki değişimden kalan günlük bu dosyanınkiyle karışmaz.
        std::fs::write(ekli(&yol, ".eski"), "önceden kalmış").unwrap();
        std::fs::write(ekli(&yol, ".eski-wal"), "önceden kalmış günlük").unwrap();
        assert!(kasa_dosya::koy_ve_ac(&yol, k).is_err());
        assert_eq!(cari_sayisi(&yol, k), sonra, "durum {i}");
    }
    let _ = std::fs::remove_dir_all(&d);
}
/// Dosya değişimi hangi adımda kesilirse kesilsin, açılışta dönülen dosyanın günlüğü de gelir.
#[test]
fn kesilen_degisimde_gunluk_durur() {
    let d = gecici_dizin("gunlukkesme");
    for (i, (gunluk, bos_asil)) in [("-wal", false), (".eski-wal", false), (".eski-wal", true)]
        .into_iter()
        .enumerate()
    {
        let c = d.join(i.to_string());
        std::fs::create_dir_all(&c).unwrap();
        let yol = c.join("masat.db");
        let (_, sonra) = gunluklu(&yol, None);
        std::fs::rename(&yol, ekli(&yol, ".eski")).unwrap();
        std::fs::rename(ekli(&yol, "-wal"), ekli(&yol, gunluk)).unwrap();
        if bos_asil {
            std::fs::write(&yol, "").unwrap();
        }
        assert!(matches!(kasa_dosya::baslangic(&yol), Acilis::Duz));
        assert_eq!(cari_sayisi(&yol, None), sonra, "durum {i}");
    }
    // `.yeni` hazırsa o kullanılır; eski dosyanın günlüğü ona uygulanmaz, `.eski` yanında kalır.
    let c = d.join("yeni");
    std::fs::create_dir_all(&c).unwrap();
    let yol = c.join("masat.db");
    let (once, sonra) = gunluklu(&yol, None);
    std::fs::copy(&yol, ekli(&yol, ".yeni")).unwrap();
    std::fs::rename(&yol, ekli(&yol, ".eski")).unwrap();
    assert!(matches!(kasa_dosya::baslangic(&yol), Acilis::Duz));
    assert_eq!(cari_sayisi(&yol, None), once);
    assert_eq!(cari_sayisi(&ekli(&yol, ".eski"), None), sonra);
    kasa_dosya::temizle(&yol, false);
    assert!(!dosyalar(&c).iter().any(|f| f.contains(".eski")));
    let _ = std::fs::remove_dir_all(&d);
}
/// Geri yüklemeden önce saklanan `.eski` kopyası günlüğüyle saklanır.
#[test]
fn saklanan_kalintinin_gunlugu_durur() {
    let d = gecici_dizin("gunlukkalinti");
    let yol = d.join("masat.db");
    let (_, sonra) = gunluklu(&yol, None);
    for ek in ["", "-wal"] {
        std::fs::rename(ekli(&yol, ek), ekli(&ekli(&yol, ".eski"), ek)).unwrap();
    }
    std::fs::write(&yol, "bozuk veritabanı").unwrap();
    let yedek = d.join("yedek.db");
    drop(dosyada(&yedek));
    let y = d.join("Yedekler");
    std::fs::create_dir_all(&y).unwrap();
    let mut g = Db::gecici().unwrap();
    kasa_dosya::geri_yukle(&mut g, &yol, &yedek, &y.join("a.db"), None, &None).unwrap();
    assert_eq!(cari_sayisi(&y.join("a_eski.db"), None), sonra);
    drop(g);
    let _ = std::fs::remove_dir_all(&d);
}
/// Kayıtlar güncel, yalnız anahtar dosyası yazılamıyorsa eski yedeğe dönülmez.
#[test]
fn anahtar_yazilamazsa_eski_yedege_donulmez() {
    use crate::ekran::kilit::{Cevap, Hata, yedekten};
    // `.yedek` önce yazılır: engel ondaysa hiçbiri, asıl addaysa yalnız `.yedek` yazılabilir.
    for engel in ["masat.anahtar.yedek", "masat.anahtar"] {
        let d = gecici_dizin("anahtaryazilamaz");
        let yol = d.join("masat.db");
        let db = dosyada(&yol);
        let (a, k) = anahtarli();
        let db = kasa_dosya::sifrele(db, &yol, &a, &k)
            .map_err(|e| e.1)
            .unwrap();
        let yedek = d.join("y.masat");
        kasa_dosya::yedek_yaz(&db, Some(&a), &yedek).unwrap();
        db.cari(&Cari {
            unvan: "Yedekten sonra".into(),
            ..Default::default()
        })
        .unwrap();
        let guncel = ozet(&db);
        drop(db);
        for f in ["masat.anahtar", "masat.anahtar.yedek"] {
            std::fs::remove_file(d.join(f)).unwrap();
        }
        std::fs::create_dir_all(d.join(engel).join("dolu")).unwrap();
        let mut c = yedekten(&yol, &yedek, "parola 123");
        // Geri yükleme hiç denenmedi: açılamayan dosya diye bir kopya saklanmadı.
        assert!(!d.join("Yedekler").exists(), "{engel}");
        if engel == "masat.anahtar.yedek" {
            let Cevap::Hata(Hata::Giris(e)) = c else {
                panic!("{engel}")
            };
            assert!(e.contains("güncel") && e.contains("yeniden"), "{e}");
            assert_eq!(ozet(&Db::ac(&yol, Some(&k)).unwrap()), guncel);
            // Engel kalkınca aynı işlem anahtarı geri getirir, kayıtlar güncel kalır.
            std::fs::remove_dir_all(d.join(engel)).unwrap();
            c = yedekten(&yol, &yedek, "parola 123");
        }
        let Cevap::Acildi(x) = c else {
            panic!("{engel}")
        };
        assert_eq!(ozet(&x.db), guncel, "{engel}");
        assert!(x.mesaj.contains("güncel"), "{}", x.mesaj);
        drop(x);
        assert!(matches!(kasa_dosya::baslangic(&yol), Acilis::Sifreli(_)));
        let _ = std::fs::remove_dir_all(&d);
    }
}
/// Şifreli kalıntı da günlüğüyle saklanır; o yedeğe dönülünce son kayıtlar gelir.
#[test]
fn sifreli_kalintinin_gunlugu_geri_yuklenir() {
    // Günlük `.eski` yanında veya (yarıda kesilen taşımada) asıl adın yanında olabilir.
    for bolunmus in [false, true] {
        let d = gecici_dizin("sifrelikalinti");
        let yol = d.join("masat.db");
        let (a, k) = anahtarli();
        let (_, sonra) = gunluklu(&yol, Some(&k));
        a.kaydet(&kasa_dosya::anahtar_yolu(&yol)).unwrap();
        std::fs::rename(&yol, ekli(&yol, ".eski")).unwrap();
        if !bolunmus {
            std::fs::rename(ekli(&yol, "-wal"), ekli(&yol, ".eski-wal")).unwrap();
            std::fs::write(&yol, "bozuk veritabanı").unwrap();
        }
        let yedek = d.join("yedek.db");
        drop(dosyada(&yedek));
        let y = d.join("Yedekler");
        std::fs::create_dir_all(&y).unwrap();
        let mut g = Db::gecici().unwrap();
        kasa_dosya::geri_yukle(&mut g, &yol, &yedek, &y.join("a.db"), None, &None).unwrap();
        drop(g);
        let hedef = d.join("sinama");
        std::fs::create_dir_all(&hedef).unwrap();
        let mut b = Db::gecici().unwrap();
        kasa_dosya::geri_yukle(
            &mut b,
            &hedef.join("masat.db"),
            &y.join("a_eski.masat"),
            &hedef.join("g"),
            Some(&k),
            &None,
        )
        .unwrap();
        assert_eq!(b.yukle().unwrap().cariler.len(), sonra, "{bolunmus}");
        assert!(!dosyalar(&hedef).iter().any(|f| f.contains(".gelen")));
        drop(b);
        let _ = std::fs::remove_dir_all(&d);
    }
}
/// Açılamayan dosyanın güvenlik kopyası her iki günlüğü de içerir.
#[test]
fn guvenlik_kopyasi_gunlukleri_icerir() {
    let d = gecici_dizin("gunlukkopya");
    let yol = d.join("masat.db");
    std::fs::write(&yol, "bozuk veritabanı").unwrap();
    for ek in ["-wal", "-journal"] {
        std::fs::write(ekli(&yol, ek), ek).unwrap();
    }
    let yedek = d.join("yedek.db");
    drop(dosyada(&yedek));
    let guvenlik = d.join("guvenlik.db");
    let mut g = Db::gecici().unwrap();
    kasa_dosya::geri_yukle(&mut g, &yol, &yedek, &guvenlik, None, &None).unwrap();
    drop(g);
    for ek in ["-wal", "-journal"] {
        assert_eq!(std::fs::read(ekli(&guvenlik, ek)).unwrap(), ek.as_bytes());
    }
    let _ = std::fs::remove_dir_all(&d);
}
/// Yedeğin anahtarı şimdiki kayıtları açıyorsa ama dosya daha yeni sürümünse eski yedeğe dönülmez.
#[test]
fn yeni_surumun_dosyasi_eski_yedege_donmez() {
    use crate::ekran::kilit::{Cevap, Hata, yedekten};
    let d = gecici_dizin("yenisurum");
    let yol = d.join("masat.db");
    let db = dosyada(&yol);
    let (a, k) = anahtarli();
    let db = kasa_dosya::sifrele(db, &yol, &a, &k)
        .map_err(|e| e.1)
        .unwrap();
    let yedek = d.join("y.masat");
    kasa_dosya::yedek_yaz(&db, Some(&a), &yedek).unwrap();
    db.c.pragma_update(None, "user_version", 999).unwrap();
    drop(db);
    for f in ["masat.anahtar", "masat.anahtar.yedek"] {
        std::fs::remove_file(d.join(f)).unwrap();
    }
    let once = std::fs::read(&yol).unwrap();
    let Cevap::Hata(Hata::Giris(e)) = yedekten(&yol, &yedek, "parola 123") else {
        panic!()
    };
    assert!(e.contains("daha yeni"), "{e}");
    assert_eq!(std::fs::read(&yol).unwrap(), once);
    let _ = std::fs::remove_dir_all(&d);
}
