use super::*;
use crate::db::Tur;
use crate::hesap::*;
use crate::{App, Ekran};

pub fn goster(app: &mut App, ui: &mut Ui) {
    let bugun = bugun();
    baslik(ui, "Ana panel", |ui| {
        ui.label(RichText::new(tarih(&bugun)).color(SOLUK));
    });
    let v = &app.v;
    let oz = &app.oz;
    let satis: f64 = v
        .faturalar
        .iter()
        .filter(|f| f.tarih == bugun)
        .map(|f| match f.tur {
            Tur::Satis => f.toplam(),
            Tur::SatisIade => -f.toplam(),
            _ => 0.0,
        })
        .sum();
    let tur_top = |t: &str| -> f64 {
        v.hesaplar
            .iter()
            .filter(|h| h.tur == t)
            .map(|h| oz.kasa(h.id))
            .sum()
    };
    let alacak: f64 = oz.cari.values().filter(|b| **b > 0.0).sum();
    let borc: f64 = -oz.cari.values().filter(|b| **b < 0.0).sum::<f64>();
    kartlar(
        ui,
        &[
            ("Bugünkü satış", format!("{} TL", para(satis)), INK),
            ("Kasa", format!("{} TL", para(tur_top("Kasa"))), INK),
            (
                "Banka ve POS",
                format!("{} TL", para(tur_top("Banka") + tur_top("POS"))),
                INK,
            ),
            ("Alacaklar", format!("{} TL", para(alacak)), YESIL),
            (
                "Borçlar",
                format!("{} TL", para(borc)),
                if borc > 0.0 { KIRMIZI } else { INK },
            ),
        ],
    );
    ui.add_space(10.0);

    let ufuk = gun_ekle(&bugun, 7);
    let kalemler: Vec<AcikKalem> = {
        let mut k: Vec<AcikKalem> = tum_acik_kalemler(v)
            .into_iter()
            .chain(evrak_kalemleri(v))
            .filter(|k| k.vade <= ufuk)
            .collect();
        k.sort_by(|a, b| a.vade.cmp(&b.vade));
        k
    };
    let kol = |a: &str| {
        vec![
            (a.to_string(), 34.0, 'L'),
            ("Belge".into(), 24.0, 'L'),
            ("Vade".into(), 22.0, 'L'),
            ("Tutar".into(), 20.0, 'R'),
        ]
    };
    let liste = |alacak: bool| -> (Vec<Vec<String>>, Vec<u8>) {
        let k: Vec<&AcikKalem> = kalemler.iter().filter(|k| k.alacak == alacak).collect();
        (
            k.iter()
                .map(|k| {
                    vec![
                        v.cari_ad(Some(k.cari_id)),
                        k.belge.clone(),
                        vade_metni(&k.vade),
                        para(k.kalan),
                    ]
                })
                .collect(),
            k.iter()
                .map(|k| if gecikme(&k.vade) > 0 { 1 } else { 0 })
                .collect(),
        )
    };
    let (ta, tv) = liste(true);
    let (oa, ov) = liste(false);
    let azalan: Vec<&crate::db::Urun> = v
        .urunler
        .iter()
        .filter(|u| u.min_stok > 0.0 && oz.miktar(u.id) <= u.min_stok)
        .collect();
    let az_sat: Vec<Vec<String>> = azalan
        .iter()
        .map(|u| {
            vec![
                u.ad.clone(),
                u.kod.clone(),
                format!("{} {}", miktar(oz.miktar(u.id)), kb(&u.birim)),
                miktar(u.min_stok),
            ]
        })
        .collect();
    let son: Vec<&crate::db::Fatura> = v.faturalar.iter().rev().take(8).collect();
    let son_sat: Vec<Vec<String>> = son
        .iter()
        .map(|f| {
            vec![
                f.no.clone(),
                tarih(&f.tarih),
                v.cari_ad(f.cari_id),
                para(f.toplam()),
            ]
        })
        .collect();
    let mut git = None;

    ui.columns(2, |c| {
        alt_baslik(&mut c[0], "Vadesi gelen tahsilatlar (7 gün)");
        if ta.is_empty() {
            c[0].label(RichText::new("Bu hafta tahsil edilecek alacak yok.").color(SOLUK));
        } else if tablo(&mut c[0], "p_ths", &kol("Müşteri"), &ta, &tv, None, 190.0).is_some() {
            git = Some(Ekran::Cari);
        }
        c[0].add_space(8.0);
        alt_baslik(&mut c[0], "Azalan stoklar");
        if az_sat.is_empty() {
            c[0].label(RichText::new("Minimumun altına düşen ürün yok.").color(SOLUK));
        } else if tablo(
            &mut c[0],
            "p_stok",
            &[
                ("Ürün".into(), 40.0, 'L'),
                ("Kod".into(), 16.0, 'L'),
                ("Mevcut".into(), 24.0, 'R'),
                ("Minimum".into(), 20.0, 'R'),
            ],
            &az_sat,
            &vec![1; az_sat.len()],
            None,
            190.0,
        )
        .is_some()
        {
            git = Some(Ekran::Stok);
        }

        alt_baslik(&mut c[1], "Vadesi gelen ödemeler (7 gün)");
        if oa.is_empty() {
            c[1].label(RichText::new("Bu hafta ödenecek borç yok.").color(SOLUK));
        } else if tablo(&mut c[1], "p_tdy", &kol("Tedarikçi"), &oa, &ov, None, 190.0).is_some() {
            git = Some(Ekran::Cari);
        }
        c[1].add_space(8.0);
        alt_baslik(&mut c[1], "Son faturalar");
        if son_sat.is_empty() {
            c[1].label(
                RichText::new("Henüz fatura yok. F2 ile satış faturası kesin.").color(SOLUK),
            );
        } else if tablo(
            &mut c[1],
            "p_fat",
            &[
                ("No".into(), 20.0, 'L'),
                ("Tarih".into(), 20.0, 'L'),
                ("Cari".into(), 38.0, 'L'),
                ("Tutar".into(), 22.0, 'R'),
            ],
            &son_sat,
            &[],
            None,
            190.0,
        )
        .is_some()
        {
            git = Some(Ekran::Fatura);
        }
    });
    if let Some(e) = git {
        app.ekran = e;
    }
}
