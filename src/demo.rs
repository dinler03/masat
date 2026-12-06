//! Yalnızca geliştirme sürümünde: örnek veri ve otomatik ekran görüntüsü.
//! MASAT_EKRAN=<klasör> ile çalıştırılınca her ekranın PNG'sini kaydedip kapanır.
use crate::db::*;
use crate::util::*;
use crate::{App, Ekran};
use eframe::egui;

pub fn doldur(d: &mut Db) -> Sonuc<()> {
    d.firma(&Firma {
        unvan: "Örnek Et Ürünleri Ltd. Şti.".into(),
        vkn: "1234567890".into(),
        vd: "Konak".into(),
        adres: "Mezbaha Cad. No: 12, İzmir".into(),
        tel: "0232 000 00 00".into(),
        iban: "TR00 0000 0000 0000 0000 0000 00".into(),
        ..Default::default()
    })?;
    let kasa = d.yukle()?.hesaplar[0].id;
    d.c.execute("UPDATE hesap SET acilis = 15000 WHERE id = ?", [kasa])
        .map_err(|e| e.to_string())?;
    let banka = d.hesap(&Hesap {
        ad: "Ziraat Bankası".into(),
        tur: "Banka".into(),
        acilis: 120000.0,
        ..Default::default()
    })?;
    d.hesap(&Hesap {
        ad: "POS cihazı".into(),
        tur: "POS".into(),
        ..Default::default()
    })?;
    let b = bugun();
    let g = |n: i64| gun_ekle(&b, n);
    let mut c = vec![];
    for (i, (ad, tip, vade)) in [
        ("Öztürk Kasap", "Müşteri", 30),
        ("Yıldız Lokantası", "Müşteri", 15),
        ("Ege Et Toptan", "Müşteri", 45),
        ("Şahin Market", "Müşteri", 0),
        ("Ak Besi Çiftliği", "Tedarikçi", 30),
        ("Doğan Ambalaj", "Tedarikçi", 0),
    ]
    .iter()
    .enumerate()
    {
        c.push(d.cari(&Cari {
            kod: format!("C{:03}", i + 1),
            unvan: ad.to_string(),
            tip: tip.to_string(),
            tel: format!("0532 100 0{i} 0{i}"),
            vade_gun: *vade,
            risk: if i == 0 { 30000.0 } else { 0.0 },
            ..Default::default()
        })?);
    }
    let mut u = vec![];
    for (i, (ad, kat, birim, kdv, alis, satis, min)) in [
        (
            "Dana kıyma",
            "Kırmızı et",
            "Kilogram",
            1.0,
            380.0,
            520.0,
            50.0,
        ),
        (
            "Dana but",
            "Kırmızı et",
            "Kilogram",
            1.0,
            400.0,
            560.0,
            30.0,
        ),
        (
            "Kuzu pirzola",
            "Kırmızı et",
            "Kilogram",
            1.0,
            520.0,
            750.0,
            15.0,
        ),
        (
            "Kuzu kol",
            "Kırmızı et",
            "Kilogram",
            1.0,
            360.0,
            480.0,
            10.0,
        ),
        (
            "Tavuk göğüs",
            "Beyaz et",
            "Kilogram",
            1.0,
            120.0,
            175.0,
            40.0,
        ),
        ("Sucuk", "İşlenmiş", "Kilogram", 1.0, 420.0, 600.0, 20.0),
        ("Ambalaj kutusu", "Sarf", "Adet", 20.0, 40.0, 56.0, 100.0),
    ]
    .iter()
    .enumerate()
    {
        u.push(d.urun(&Urun {
            kod: format!("U{:03}", i + 1),
            ad: ad.to_string(),
            kategori: kat.to_string(),
            birim: birim.to_string(),
            kdv: *kdv,
            alis: *alis,
            satis: *satis,
            min_stok: *min,
            ..Default::default()
        })?);
    }
    let s = |u: i64, m: f64, f: f64, k: f64| Satir {
        urun_id: u,
        miktar: m,
        fiyat: f,
        isk: 0.0,
        kdv: k,
    };
    let mut no = (0, 0);
    let mut fat = |d: &mut Db,
                   tur: Tur,
                   cari: Option<i64>,
                   gun: i64,
                   vade: i64,
                   hesap: Option<i64>,
                   sat: Vec<Satir>|
     -> Sonuc<i64> {
        let n = if tur == Tur::Alis {
            no.1 += 1;
            no.1
        } else {
            no.0 += 1;
            no.0
        };
        d.fatura(&Fatura {
            no: format!("{}-{:04}", tur.onek(), n),
            tur,
            cari_id: cari,
            tarih: g(gun),
            vade: g(gun + vade),
            hesap_id: hesap,
            satirlar: sat,
            ..Default::default()
        })
    };
    fat(
        d,
        Tur::Alis,
        Some(c[4]),
        -40,
        30,
        None,
        vec![
            s(u[0], 120.0, 380.0, 1.0),
            s(u[1], 90.0, 400.0, 1.0),
            s(u[2], 40.0, 520.0, 1.0),
            s(u[3], 30.0, 360.0, 1.0),
        ],
    )?;
    fat(
        d,
        Tur::Alis,
        Some(c[5]),
        -35,
        0,
        Some(kasa),
        vec![s(u[6], 400.0, 40.0, 20.0)],
    )?;
    fat(
        d,
        Tur::Alis,
        Some(c[4]),
        -20,
        30,
        None,
        vec![s(u[4], 150.0, 120.0, 1.0), s(u[5], 60.0, 420.0, 1.0)],
    )?;
    fat(
        d,
        Tur::Satis,
        Some(c[0]),
        -33,
        30,
        None,
        vec![s(u[0], 40.0, 520.0, 1.0), s(u[1], 20.0, 560.0, 1.0)],
    )?;
    fat(
        d,
        Tur::Satis,
        Some(c[1]),
        -14,
        15,
        None,
        vec![s(u[2], 12.0, 750.0, 1.0), s(u[6], 30.0, 56.0, 20.0)],
    )?;
    fat(
        d,
        Tur::Satis,
        Some(c[2]),
        -4,
        45,
        None,
        vec![
            s(u[1], 25.0, 560.0, 1.0),
            s(u[3], 12.0, 480.0, 1.0),
            s(u[6], 40.0, 56.0, 20.0),
        ],
    )?;
    fat(
        d,
        Tur::Satis,
        Some(c[3]),
        -2,
        0,
        Some(banka),
        vec![s(u[4], 60.0, 175.0, 1.0), s(u[5], 15.0, 600.0, 1.0)],
    )?;
    fat(
        d,
        Tur::Satis,
        None,
        0,
        0,
        Some(kasa),
        vec![s(u[0], 35.0, 520.0, 1.0), s(u[2], 20.0, 750.0, 1.0)],
    )?;
    fat(
        d,
        Tur::Satis,
        Some(c[0]),
        0,
        30,
        None,
        vec![s(u[0], 25.0, 520.0, 1.0)],
    )?;
    d.fin(&Fin {
        tarih: g(-10),
        tur: "Tahsilat".into(),
        hesap_id: kasa,
        cari_id: Some(c[0]),
        tutar: 10000.0,
        aciklama: "Nakit".into(),
        ..Default::default()
    })?;
    d.fin(&Fin {
        tarih: g(-6),
        tur: "Tediye".into(),
        hesap_id: banka,
        cari_id: Some(c[4]),
        tutar: 50000.0,
        aciklama: "Havale".into(),
        ..Default::default()
    })?;
    d.fin(&Fin {
        tarih: g(-3),
        tur: "Virman".into(),
        hesap_id: kasa,
        hedef_id: Some(banka),
        tutar: 8000.0,
        ..Default::default()
    })?;
    let e = |no: &str,
             alinan: bool,
             cari: i64,
             banka: &str,
             tutar: f64,
             gun: i64,
             vade: i64,
             durum: &str| Evrak {
        tur: if banka.is_empty() {
            "Senet".into()
        } else {
            "Çek".into()
        },
        alinan,
        no: no.into(),
        banka: banka.into(),
        cari_id: Some(cari),
        tutar,
        tarih: g(gun),
        vade: g(vade),
        durum: durum.into(),
        ..Default::default()
    };
    d.evrak(&e(
        "4471203",
        true,
        c[0],
        "Ziraat Bankası Konak",
        12000.0,
        -20,
        3,
        "Portföyde",
    ))?;
    d.evrak(&e(
        "8810054",
        true,
        c[2],
        "İş Bankası Bornova",
        18500.0,
        -15,
        -2,
        "Portföyde",
    ))?;
    d.evrak(&e("S-0012", true, c[1], "", 6000.0, -10, 25, "Portföyde"))?;
    d.evrak(&Evrak {
        durum_tarih: g(-5),
        ciro_id: Some(c[4]),
        ..e(
            "5520981",
            true,
            c[0],
            "Garanti BBVA Alsancak",
            9000.0,
            -30,
            10,
            "Ciro edildi",
        )
    })?;
    d.evrak(&e(
        "000231",
        false,
        c[4],
        "Ziraat Bankası Konak",
        25000.0,
        -6,
        12,
        "Ödenecek",
    ))?;
    d.gider(&Gider {
        tarih: g(-25),
        kategori: "Kira".into(),
        aciklama: "Dükkan kirası".into(),
        tutar: 18000.0,
        kdv: 20.0,
        hesap_id: banka,
        ..Default::default()
    })?;
    d.gider(&Gider {
        tarih: g(-12),
        kategori: "Elektrik".into(),
        aciklama: "Soğuk hava deposu".into(),
        tutar: 6400.0,
        kdv: 20.0,
        hesap_id: banka,
        ..Default::default()
    })?;
    d.gider(&Gider {
        tarih: g(-1),
        kategori: "Yakıt".into(),
        aciklama: "Dağıtım aracı".into(),
        tutar: 2500.0,
        kdv: 20.0,
        hesap_id: kasa,
        ..Default::default()
    })?;
    Ok(())
}

pub struct Cekim {
    pub dir: std::path::PathBuf,
    kare: u32,
    sira: usize,
    bitti: std::sync::Arc<std::sync::atomic::AtomicBool>,
}
const SIRA: [(Ekran, &str); 13] = [
    (Ekran::Panel, "1_panel"),
    (Ekran::Fatura, "2_fatura"),
    (Ekran::Fatura, "3_fatura_giris"),
    (Ekran::Cari, "4_cari"),
    (Ekran::Stok, "5_stok"),
    (Ekran::Kasa, "6_kasa"),
    (Ekran::Rapor, "7_rapor"),
    (Ekran::Ayar, "8_ayar"),
    (Ekran::Evrak, "8b_evrak"),
    (Ekran::Evrak, "8c_evrak_ok_tusu"),
    (Ekran::Evrak, "8d_evrak_enter"),
    (Ekran::Cari, "9_cari_form"),
    (Ekran::Kasa, "10_tahsilat"),
];
impl Cekim {
    pub fn yeni(dir: std::path::PathBuf) -> Cekim {
        Cekim {
            dir,
            kare: 0,
            sira: 0,
            bitti: Default::default(),
        }
    }
}

pub fn adim(app: &mut App, ctx: &egui::Context) {
    use std::sync::atomic::Ordering;
    let Some(c) = &mut app.cekim else { return };
    if c.bitti.swap(false, Ordering::SeqCst) {
        c.sira += 1;
        c.kare = 0;
    }
    if c.sira >= SIRA.len() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        return;
    }
    let (ekran, ad) = SIRA[c.sira];
    c.kare += 1;
    let kare = c.kare;
    let (yol, bitti) = (c.dir.join(format!("{ad}.png")), c.bitti.clone());
    if (ctx.pixels_per_point() - 1.0).abs() > 0.01 {
        ctx.set_pixels_per_point(1.0);
    }
    if c.sira == 0 && kare == 1 {
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1200.0, 750.0)));
    }
    if kare == 1 {
        app.ekran = ekran;
        if ad == "4_cari" {
            app.cari.secili = app
                .v
                .cariler
                .iter()
                .find(|x| x.unvan == "Öztürk Kasap")
                .map(|x| x.id);
        }
        if ad == "5_stok" {
            app.stok_sec();
        }
        if ad == "9_cari_form" {
            app.evrak = Default::default();
        }
        if ad == "9_cari_form" {
            crate::ekran::cari::yeni_form(app);
        }
        if ad == "10_tahsilat" {
            app.cari.form = None;
            let c = app.cari.secili;
            crate::ekran::finans::fin_ac(app, "Tahsilat", c);
        }
        if ad == "3_fatura_giris" {
            app.fatura_ornek();
        } else {
            app.fat.ed = None;
        }
    }
    // Klavye sınaması: iki kez aşağı ok, sonra Enter (gerçek tuş olayı olarak verilir).
    let tus = |k: egui::Key| {
        ctx.input_mut(|i| {
            i.events.push(egui::Event::Key {
                key: k,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            })
        })
    };
    if ad == "8c_evrak_ok_tusu" && (kare == 10 || kare == 20) {
        tus(egui::Key::ArrowDown);
    }
    if ad == "8d_evrak_enter" && kare == 10 {
        tus(egui::Key::Enter);
    }
    if kare == 45 {
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
            egui::ScreenshotCallback::new(move |img| {
                let _ = png_yaz(&yol, img.size[0], img.size[1], &img.pixels);
                bitti.store(true, Ordering::SeqCst);
            }),
        ));
    }
    ctx.request_repaint();
}

/// Sıkıştırmasız (stored deflate) PNG yazar.
fn png_yaz(p: &std::path::Path, w: usize, h: usize, px: &[egui::Color32]) -> std::io::Result<()> {
    fn crc(d: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in d {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    }
    fn parca(o: &mut Vec<u8>, t: &[u8], d: &[u8]) {
        o.extend((d.len() as u32).to_be_bytes());
        let mut x = t.to_vec();
        x.extend(d);
        o.extend(&x);
        o.extend(crc(&x).to_be_bytes());
    }
    let mut ham = Vec::with_capacity(h * (w * 3 + 1));
    for y in 0..h {
        ham.push(0);
        for x in 0..w {
            let c = px[y * w + x];
            ham.extend([c.r(), c.g(), c.b()]);
        }
    }
    let mut z = vec![0x78, 0x01];
    for (i, blok) in ham.chunks(65535).enumerate() {
        z.push(if (i + 1) * 65535 >= ham.len() { 1 } else { 0 });
        z.extend((blok.len() as u16).to_le_bytes());
        z.extend((!(blok.len() as u16)).to_le_bytes());
        z.extend(blok);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &ham {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut o = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ih = (w as u32).to_be_bytes().to_vec();
    ih.extend((h as u32).to_be_bytes());
    ih.extend([8, 2, 0, 0, 0]);
    parca(&mut o, b"IHDR", &ih);
    parca(&mut o, b"IDAT", &z);
    parca(&mut o, b"IEND", &[]);
    std::fs::write(p, o)
}
