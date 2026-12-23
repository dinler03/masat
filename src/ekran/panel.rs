// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
use super::*;
use crate::db::Tur;
use crate::hesap::*;
use crate::yetki::Yetki;
use crate::{App, Ekran};

pub fn goster(app: &mut App, ui: &mut Ui) {
    let bugun = bugun();
    baslik(ui, "Ana panel", |ui| {
        ui.label(RichText::new(tarih(&bugun)).color(palet().soluk));
    });
    let (kasa_gorur, alis_gorur) = (app.yapabilir(Yetki::KasaGor), app.alis_gorur());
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
    let mut k = vec![("Bugünkü satış", format!("{} TL", para(satis)), palet().ink)];
    if kasa_gorur {
        k.push(("Kasa", format!("{} TL", para(tur_top("Kasa"))), palet().ink));
        k.push((
            "Banka ve POS",
            format!("{} TL", para(tur_top("Banka") + tur_top("POS"))),
            palet().ink,
        ));
    }
    k.push(("Alacaklar", format!("{} TL", para(alacak)), palet().yesil));
    if alis_gorur {
        k.push((
            "Borçlar",
            format!("{} TL", para(borc)),
            if borc > 0.0 {
                palet().kirmizi
            } else {
                palet().ink
            },
        ));
    }
    kartlar(ui, &k);
    ui.add_space(10.0);

    let ufuk = gun_ekle(&bugun, 7);
    let vt = v.ayar.vade_takibi;
    let kalemler: Vec<AcikKalem> = {
        // Belirsiz vadeli kalemler "vadesi gelen" sayılmaz.
        let mut k: Vec<AcikKalem> = tum_acik_kalemler(v)
            .into_iter()
            .filter(|k| alis_gorur || !alis_belgesi(v, k))
            .chain(if app.yapabilir(Yetki::EvrakYaz) {
                evrak_kalemleri(v)
            } else {
                vec![]
            })
            .filter(|k| vadeli(&k.vade) && k.vade <= ufuk)
            .collect();
        k.sort_by(|a, b| a.vade.cmp(&b.vade));
        k
    };
    let kol = |a: &str| {
        if vt {
            vec![
                (a.to_string(), 34.0, 'L'),
                ("Belge".into(), 24.0, 'L'),
                ("Vade".into(), 22.0, 'L'),
                ("Tutar".into(), 20.0, 'R'),
            ]
        } else {
            vec![
                ("Cari".to_string(), 58.0, 'L'),
                ("Kod".into(), 18.0, 'L'),
                ("Bakiye".into(), 24.0, 'R'),
            ]
        }
    };
    // Vade takibi kapalıyken: en yüksek alacak / borç bakiyeleri.
    let bakiye_liste = |alacak: bool| -> (Vec<Vec<String>>, Vec<u8>) {
        let mut l: Vec<(&crate::db::Cari, f64)> = v
            .cariler
            .iter()
            .map(|c| (c, oz.bakiye(c.id)))
            .filter(|(_, b)| if alacak { *b > 0.005 } else { *b < -0.005 })
            .collect();
        l.sort_by(|a, b| {
            b.1.abs()
                .total_cmp(&a.1.abs())
                .then_with(|| a.0.unvan.cmp(&b.0.unvan))
        });
        let s: Vec<Vec<String>> = l
            .iter()
            .take(8)
            .map(|(c, b)| vec![c.unvan.clone(), c.kod.clone(), para(b.abs())])
            .collect();
        let n = s.len();
        (s, vec![0; n])
    };
    let liste = |alacak: bool| -> (Vec<Vec<String>>, Vec<u8>) {
        if !vt {
            return bakiye_liste(alacak);
        }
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
    // Vade takibi kapalıyken listeler bakiyedir: alacaklar yeşil, borçlar kırmızı.
    let alacak_rengi = |_: usize, j: usize, _: &str| (!vt && j == 2).then(|| palet().yesil);
    let borc_rengi = |_: usize, j: usize, _: &str| (!vt && j == 2).then(|| palet().kirmizi);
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
    let son: Vec<&crate::db::Fatura> = v
        .faturalar
        .iter()
        .rev()
        .filter(|f| alis_gorur || f.tur.satis_mi())
        .take(8)
        .collect();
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

    ui.spacing_mut().item_spacing.x = 28.0;
    ui.columns(2, |c| {
        for ui in c.iter_mut() {
            ui.spacing_mut().item_spacing.x = 8.0;
        }
        alt_baslik(
            &mut c[0],
            if vt {
                "Vadesi gelen tahsilatlar (7 gün)"
            } else {
                "En yüksek alacaklar"
            },
        );
        if ta.is_empty() {
            c[0].label(
                RichText::new(if vt {
                    "Bu hafta tahsil edilecek alacak yok."
                } else {
                    "Alacaklı olduğunuz cari yok."
                })
                .color(palet().soluk),
            );
        } else if tablo_renkli(
            &mut c[0],
            "p_ths",
            &kol("Müşteri"),
            &ta,
            &tv,
            None,
            190.0,
            &alacak_rengi,
        )
        .is_some()
        {
            git = Some(Ekran::Cari);
        }
        c[0].add_space(8.0);
        alt_baslik(&mut c[0], "Azalan stoklar");
        if az_sat.is_empty() {
            c[0].label(RichText::new("Minimumun altına düşen ürün yok.").color(palet().soluk));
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

        if alis_gorur {
            alt_baslik(
                &mut c[1],
                if vt {
                    "Vadesi gelen ödemeler (7 gün)"
                } else {
                    "En yüksek borçlar"
                },
            );
            if oa.is_empty() {
                c[1].label(
                    RichText::new(if vt {
                        "Bu hafta ödenecek borç yok."
                    } else {
                        "Borçlu olduğunuz cari yok."
                    })
                    .color(palet().soluk),
                );
            } else if tablo_renkli(
                &mut c[1],
                "p_tdy",
                &kol("Tedarikçi"),
                &oa,
                &ov,
                None,
                190.0,
                &borc_rengi,
            )
            .is_some()
            {
                git = Some(Ekran::Cari);
            }
            c[1].add_space(8.0);
        }
        alt_baslik(&mut c[1], "Son faturalar");
        let son_h = (c[1].available_height() - 44.0).max(120.0);
        if son_sat.is_empty() {
            c[1].label(
                RichText::new("Henüz fatura yok. F2 ile satış faturası kesin.")
                    .color(palet().soluk),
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
            son_h,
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
/// Alış iadesinden doğan alacak: satış rolü alış belgelerini görmez.
fn alis_belgesi(v: &crate::db::Veri, k: &AcikKalem) -> bool {
    v.faturalar
        .iter()
        .any(|f| f.cari_id == Some(k.cari_id) && f.no == k.belge && !f.tur.satis_mi())
}
