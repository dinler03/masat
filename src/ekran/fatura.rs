// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
use super::*;
use crate::db::*;
use crate::hesap::*;
use crate::yetki::Yetki;
use crate::{App, Ekran, Onay};
use std::collections::HashSet;

#[derive(Default)]
pub struct Durum {
    tur: Option<Tur>,
    ara: String,
    bas: String,
    bit: String,
    secili: Option<i64>,
    pub ed: Option<Editor>,
}

#[derive(Clone, Default)]
pub struct SatirEd {
    urun: Option<i64>,
    miktar: String,
    fiyat: String,
    isk: String,
    kdv: f64,
}
#[cfg(test)]
impl Editor {
    pub fn fiyat_yaz(&mut self, s: &str) {
        self.satirlar[0].fiyat = s.into();
    }
}
#[derive(Clone, Default)]
pub struct Editor {
    id: i64,
    no: String,
    tur: Tur,
    cari: Option<i64>,
    tarih: String,
    /// VADE_TIPLERI içindeki sıra: 0 yok, 1 belirsiz, 2 gün.
    vade_tip: usize,
    vade_gun: String,
    aciklama: String,
    hesap: Option<i64>,
    satirlar: Vec<SatirEd>,
    eski: Vec<Satir>,
}

/// Fatura vadesi seçenekleri. Yok: fatura tarihinde ödenir. Belirsiz: vade tarihi yok, hiç gecikmiş sayılmaz.
/// Gün: fatura tarihinden itibaren girilen gün kadar sonra.
const VADE_TIPLERI: [&str; 3] = ["Yok", "Belirsiz", "Gün"];
const VADE_YOK: usize = 0;
const VADE_BELIRSIZ: usize = 1;
const VADE_GUN: usize = 2;

pub fn yeni(app: &mut App, tur: Tur) {
    if !app.yapabilir(tur.yetki()) {
        return;
    }
    let kasa = app.v.hesaplar.first().map(|h| h.id);
    app.fat.ed = Some(Editor {
        no: app.v.sonraki_no(tur),
        tur,
        tarih: tarih(&bugun()),
        vade_tip: VADE_YOK,
        hesap: kasa,
        satirlar: vec![SatirEd::default()],
        ..Default::default()
    });
    app.ekran = Ekran::Fatura;
}
pub(crate) fn duzenle(app: &mut App, id: i64) {
    let Some(f) = app
        .v
        .faturalar
        .iter()
        .find(|f| f.id == id && app.yapabilir(f.tur.yetki()))
    else {
        return;
    };
    let mut satirlar: Vec<SatirEd> = f
        .satirlar
        .iter()
        .map(|s| SatirEd {
            urun: Some(s.urun_id),
            miktar: alan(s.miktar),
            fiyat: alan(s.fiyat),
            isk: alan(s.isk),
            kdv: s.kdv,
        })
        .collect();
    satirlar.push(SatirEd::default());
    app.fat.ed = Some(Editor {
        id,
        no: f.no.clone(),
        tur: f.tur,
        cari: f.cari_id,
        tarih: tarih(&f.tarih),
        vade_tip: if f.vade.is_empty() {
            VADE_BELIRSIZ
        } else if gun(&f.vade) > gun(&f.tarih) {
            VADE_GUN
        } else {
            VADE_YOK
        },
        vade_gun: if !f.vade.is_empty() && gun(&f.vade) > gun(&f.tarih) {
            (gun(&f.vade) - gun(&f.tarih)).to_string()
        } else {
            String::new()
        },
        aciklama: f.aciklama.clone(),
        hesap: f.hesap_id,
        satirlar,
        eski: f.satirlar.clone(),
    });
}

/// Faturaya cari atar: vadeyi carinin vade gününe göre ayarlar, vadeli caride ödemeyi açık hesaba çevirir.
pub fn cari_ata(e: &mut Editor, v: &Veri, cid: i64) {
    e.cari = Some(cid);
    if let Some(c) = v.cari(cid) {
        if c.vade_gun > 0 {
            e.vade_tip = VADE_GUN;
            e.vade_gun = c.vade_gun.to_string();
            e.hesap = None;
        } else {
            e.vade_tip = VADE_YOK;
            e.vade_gun.clear();
        }
    }
}

pub fn goster(app: &mut App, ui: &mut Ui) {
    if app.fat.ed.is_some() {
        editor(app, ui);
    } else {
        liste(app, ui);
    }
}

fn liste(app: &mut App, ui: &mut Ui) {
    let mut yeni_tur = None;
    let (alis_gorur, silebilir) = (app.alis_gorur(), app.yapabilir(Yetki::Sil));
    baslik(ui, "Faturalar", |ui| {
        ui.menu_button("İade faturası", |ui| {
            if ui.button("Satış iadesi (müşteriden)").clicked() {
                yeni_tur = Some(Tur::SatisIade);
            }
            if alis_gorur && ui.button("Alış iadesi (tedarikçiye)").clicked() {
                yeni_tur = Some(Tur::AlisIade);
            }
        });
        if alis_gorur && ui.button("Yeni alış (F3)").clicked() {
            yeni_tur = Some(Tur::Alis);
        }
        if ui.add(birincil("Yeni satış (F2)")).clicked() {
            yeni_tur = Some(Tur::Satis);
        }
    });
    if let Some(t) = yeni_tur {
        yeni(app, t);
        return;
    }
    let d = &mut app.fat;
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("f_tur")
            .selected_text(d.tur.map(|t| t.kisa()).unwrap_or("Tüm türler"))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut d.tur, None, "Tüm türler");
                for t in Tur::HEPSI
                    .into_iter()
                    .filter(|t| alis_gorur || t.satis_mi())
                {
                    ui.selectable_value(&mut d.tur, Some(t), t.kisa());
                }
            });
        arama(ui, &mut d.ara, 200.0, "No veya cari ara (Ctrl+F)");
        ui.add_space(10.0);
        tarih_araligi(ui, &mut d.bas, &mut d.bit);
    });
    let Some((bas, bit)) = aralik(&d.bas, &d.bit) else {
        ui.colored_label(palet().kirmizi, "Tarih GG.AA.YYYY biçiminde olmalı.");
        return;
    };
    let v = &app.v;
    let vade_takip = v.ayar.vade_takibi;
    let gecikmis: HashSet<String> = tum_acik_kalemler(v)
        .into_iter()
        .filter(|k| vade_takip && gecikme(&k.vade) > 0)
        .map(|k| k.belge)
        .collect();
    let ara = kucuk(d.ara.trim());
    let fl: Vec<&Fatura> = v
        .faturalar
        .iter()
        .rev()
        .filter(|f| {
            (alis_gorur || f.tur.satis_mi())
                && d.tur.is_none_or(|t| t == f.tur)
                && aralikta(&f.tarih, &bas, &bit)
                && (ara.is_empty()
                    || kucuk(&f.no).contains(&ara)
                    || kucuk(&v.cari_ad(f.cari_id)).contains(&ara))
        })
        .collect();
    let mut kol: Vec<(String, f64, char)> = [
        ("No", 13.0, 'L'),
        ("Tarih", 12.0, 'L'),
        ("Tür", 13.0, 'L'),
        ("Cari", 30.0, 'L'),
        ("Vade", 13.0, 'L'),
        ("Ödeme", 14.0, 'L'),
        ("KDV", 13.0, 'R'),
        ("Toplam", 15.0, 'R'),
    ]
    .iter()
    .map(|k| (k.0.to_string(), k.1, k.2))
    .collect();
    let mut sat: Vec<Vec<String>> = fl
        .iter()
        .map(|f| {
            vec![
                f.no.clone(),
                tarih(&f.tarih),
                f.tur.kisa().into(),
                v.cari_ad(f.cari_id),
                if f.hesap_id.is_some() {
                    String::new()
                } else if gecikmis.contains(&f.no) {
                    vade_metni(&f.vade)
                } else {
                    crate::rapor::fatura_vade(&f.vade, &f.tarih)
                },
                f.hesap_id
                    .map(|h| v.hesap_ad(h))
                    .unwrap_or_else(|| "Açık hesap".into()),
                para(f.kdv()),
                para(f.toplam()),
            ]
        })
        .collect();
    let vurgu: Vec<u8> = fl
        .iter()
        .map(|f| if gecikmis.contains(&f.no) { 1 } else { 0 })
        .collect();
    if !vade_takip {
        kol.remove(4);
        for s in &mut sat {
            s.remove(4);
        }
    }
    let secili = fl.iter().position(|f| Some(f.id) == d.secili);
    let h = ui.available_height() - 90.0;
    let sc = super::liste(ui, "f_liste", &kol, &sat, &vurgu, secili, h.max(200.0));
    if let Some(i) = sc.tik {
        d.secili = Some(fl[i].id);
    }
    if fl.is_empty() {
        ui.label(
            RichText::new("Bu filtrede fatura yok. Yeni satış faturası için F2'ye basın.")
                .color(palet().soluk),
        );
    }
    let satis: f64 = fl
        .iter()
        .map(|f| match f.tur {
            Tur::Satis => f.toplam(),
            Tur::SatisIade => -f.toplam(),
            _ => 0.0,
        })
        .sum();
    let alis: f64 = fl
        .iter()
        .map(|f| match f.tur {
            Tur::Alis => f.toplam(),
            Tur::AlisIade => -f.toplam(),
            _ => 0.0,
        })
        .sum();
    ui.add_space(4.0);
    let sec = d
        .secili
        .and_then(|id| v.faturalar.iter().find(|f| f.id == id))
        .cloned();
    let mut islem = if sc.ac {
        1
    } else if sc.sil && silebilir {
        3
    } else {
        0
    };
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(if alis_gorur {
                format!(
                    "{} fatura   Satış: {} TL   Alış: {} TL",
                    fl.len(),
                    para(satis),
                    para(alis)
                )
            } else {
                format!("{} fatura   Satış: {} TL", fl.len(), para(satis))
            })
            .color(palet().soluk),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(f) = &sec {
                if silebilir && ui.button("Sil").clicked() {
                    islem = 3;
                }
                if ui.button("PDF").clicked() {
                    islem = 2;
                }
                if ui.add(birincil("Düzenle")).clicked() {
                    islem = 1;
                }
                ui.label(RichText::new(format!("Seçili: {}", f.no)).family(kalin()));
            }
        });
    });
    if let Some(f) = sec {
        match islem {
            1 => duzenle(app, f.id),
            2 => { let b = crate::pdf::fatura(&f, &app.v); app.pdf(&f.no, b); }
            3 => app.onayla(format!("{} numaralı {} silinecek. Stok ve cari bakiye buna göre değişir. Bu işlem geri alınamaz.", f.no, kucuk(f.tur.ad())), Onay::Sil("fatura", f.id)),
            _ => {}
        }
    }
}

fn editor(app: &mut App, ui: &mut Ui) {
    let Some(mut e) = app.fat.ed.take() else {
        return;
    };
    let v = &app.v;
    let oz = &app.oz;
    let cariler: Vec<(i64, String)> = v
        .cariler
        .iter()
        .map(|c| (c.id, format!("{}  {}", c.unvan, c.kod)))
        .collect();
    let urunler: Vec<(i64, String)> = v
        .urunler
        .iter()
        .map(|u| (u.id, format!("{}  ({})", u.ad, u.kod)))
        .collect();
    let hesaplar: Vec<(i64, String)> = v
        .hesaplar
        .iter()
        .map(|h| (h.id, format!("Peşin: {}", h.ad)))
        .collect();
    let mut kapat = false;
    let mut kaydet = 0;
    baslik(
        ui,
        &format!(
            "{}{}",
            e.tur.ad(),
            if e.id == 0 { "" } else { " (düzenleme)" }
        ),
        |ui| {
            if ui.button("Vazgeç").clicked() {
                kapat = true;
            }
            if ui.button("Kaydet ve PDF al").clicked() {
                kaydet = 2;
            }
            if ui.add(birincil("Kaydet")).on_hover_text("Ctrl+S").clicked() || kaydet_tusu(ui.ctx())
            {
                kaydet = 1;
            }
        },
    );

    egui::Frame::new()
        .fill(palet().zemin_2)
        .stroke(egui::Stroke::new(1.0, palet().cizgi))
        .corner_radius(8)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let alan = |ui: &mut Ui, etiket: &str, f: &mut dyn FnMut(&mut Ui)| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(etiket).color(palet().soluk).size(13.0));
                        f(ui);
                    });
                    ui.add_space(8.0);
                };
                alan(
                    ui,
                    if matches!(e.tur, Tur::Satis | Tur::SatisIade) {
                        "Müşteri"
                    } else {
                        "Tedarikçi"
                    },
                    &mut |ui| {
                        if ara_sec(
                            ui,
                            "ed_cari",
                            &mut e.cari,
                            &cariler,
                            Some("Cari yok (peşin)"),
                            250.0,
                        ) {
                            match e.cari {
                                Some(c) => cari_ata(&mut e, v, c),
                                None => {
                                    if e.hesap.is_none() {
                                        e.hesap = v.hesaplar.first().map(|h| h.id);
                                    }
                                }
                            }
                        }
                    },
                );
                alan(ui, "Ödeme", &mut |ui| {
                    ara_sec(
                        ui,
                        "ed_hesap",
                        &mut e.hesap,
                        &hesaplar,
                        Some("Açık hesap (veresiye)"),
                        206.0,
                    );
                });
                alan(ui, "Belge no", &mut |ui| {
                    metin(ui, &mut e.no, 100.0, "");
                });
                alan(ui, "Tarih", &mut |ui| {
                    tarih_alani(ui, &mut e.tarih, 104.0);
                });
                if v.ayar.vade_takibi {
                    // Gün seçiliyse hesaplanan vade tarihi başlığın yanında gösterilir (satır pencereye sığsın).
                    let vade_baslik = match (
                        e.hesap.is_none() && e.vade_tip == VADE_GUN,
                        iso(&e.tarih).filter(|t| !t.is_empty()),
                        e.vade_gun.trim().parse::<i64>(),
                    ) {
                        (true, Some(t), Ok(n)) if (1..=3650).contains(&n) => {
                            format!("Vade · {}", tarih(&gun_ekle(&t, n)))
                        }
                        _ => "Vade".to_string(),
                    };
                    alan(ui, &vade_baslik, &mut |ui| {
                        let pesin = e.hesap.is_some();
                        ui.add_enabled_ui(!pesin, |ui| {
                            ui.horizontal(|ui| {
                                let secili = if pesin { VADE_YOK } else { e.vade_tip };
                                egui::ComboBox::from_id_salt("ed_vade")
                                    .width(92.0)
                                    .selected_text(VADE_TIPLERI[secili])
                                    .show_ui(ui, |ui| {
                                        for (i, t) in VADE_TIPLERI.iter().enumerate() {
                                            ui.selectable_value(&mut e.vade_tip, i, *t);
                                        }
                                    })
                                    .response
                                    .on_hover_text("Yok: fatura tarihinde ödenir. Belirsiz: vade tarihi yoktur. Gün: fatura tarihinden kaç gün sonra ödeneceğini yazın.");
                                if !pesin && e.vade_tip == VADE_GUN {
                                    bicimli(ui, &mut e.vade_gun, 44.0, "30", rakam_bicimi);
                                    ui.label("gün");
                                }
                            });
                        });
                    });
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Açıklama").color(palet().soluk).size(13.0));
                metin(ui, &mut e.aciklama, 380.0, "İsteğe bağlı, faturada görünür");
                if let Some(c) = e.cari.and_then(|c| v.cari(c)) {
                    let b = app.gorunen_bakiye(c.id);
                    ui.add_space(12.0);
                    ui.label(bakiye_etiketi(b));
                    if c.vade_gun > 0 && v.ayar.vade_takibi {
                        ui.label(RichText::new(format!("Cari vadesi: {} gün", c.vade_gun)).color(palet().soluk));
                    }
                    if c.risk > 0.0 {
                        ui.label(
                            RichText::new(format!("Risk limiti: {} TL", para(c.risk))).color(palet().soluk),
                        );
                    }
                }
            });
        });
    ui.add_space(8.0);

    // Satırlar
    let cikis = e.tur.stok() < 0.0;
    let mut sil = None;
    let mut f = Fatura {
        tur: e.tur,
        ..Default::default()
    };
    let mut hata_satir = None;
    egui::ScrollArea::vertical()
        .max_height(ui.available_height() - 150.0)
        .show(ui, |ui| {
            egui::Grid::new("ed_satir")
                .num_columns(9)
                .spacing([10.0, 8.0])
                .striped(true)
                .show(ui, |ui| {
                    for b in [
                        "#",
                        "Ürün / hizmet",
                        "Miktar",
                        "Birim fiyat",
                        "İsk. (%)",
                        "KDV",
                        "Tutar",
                        "",
                        "",
                    ] {
                        ui.label(RichText::new(b).family(kalin()).color(palet().baslik));
                    }
                    ui.end_row();
                    for (i, s) in e.satirlar.iter_mut().enumerate() {
                        ui.label(RichText::new((i + 1).to_string()).color(palet().soluk));
                        if ara_sec(ui, ("ed_urun", i), &mut s.urun, &urunler, None, 300.0)
                            && let Some(u) = s.urun.and_then(|u| v.urun(u))
                        {
                            s.fiyat = alan(if matches!(e.tur, Tur::Satis | Tur::SatisIade) {
                                u.satis
                            } else {
                                u.alis
                            });
                            s.kdv = u.kdv;
                            if s.miktar.is_empty() {
                                s.miktar = "1".into();
                            }
                        }
                        let u = s.urun.and_then(|u| v.urun(u));
                        ui.horizontal(|ui| {
                            miktar_alani(ui, &mut s.miktar, 70.0, "");
                            ui.label(
                                RichText::new(u.map(|u| u.birim.as_str()).unwrap_or(""))
                                    .color(palet().soluk),
                            );
                        });
                        para_alani(ui, &mut s.fiyat, 90.0, "");
                        para_alani(ui, &mut s.isk, 46.0, "");
                        egui::ComboBox::from_id_salt(("ed_kdv", i))
                            .selected_text(format!("%{}", tr(s.kdv, 3)))
                            .width(64.0)
                            .show_ui(ui, |ui| {
                                for o in KDV_ORANLARI {
                                    ui.selectable_value(&mut s.kdv, o, format!("%{o}"));
                                }
                            });
                        let st = match (s.urun, sayi(&s.miktar), sayi(&s.fiyat), sayi(&s.isk)) {
                            (Some(u), Some(m), Some(fi), Some(is))
                                if (0.0..=100.0).contains(&is) =>
                            {
                                Some(Satir {
                                    urun_id: u,
                                    miktar: m,
                                    fiyat: fi,
                                    isk: is,
                                    kdv: s.kdv,
                                })
                            }
                            (None, ..) => None,
                            _ => {
                                hata_satir.get_or_insert(i + 1);
                                None
                            }
                        };
                        ui.label(st.as_ref().map(|x| para(x.net())).unwrap_or_default());
                        // Stok uyarısı: düzenlenen faturanın eski miktarı stoğa geri eklenerek bakılır.
                        match (&st, u) {
                            (Some(x), Some(u)) if cikis => {
                                let eski: f64 = e
                                    .eski
                                    .iter()
                                    .filter(|s| s.urun_id == u.id)
                                    .map(|s| s.miktar)
                                    .sum();
                                let mevcut = oz.miktar(u.id) + if e.id != 0 { eski } else { 0.0 };
                                if x.miktar > mevcut + 1e-9 {
                                    ui.label(
                                        RichText::new(format!("Stok: {}", miktar(mevcut)))
                                            .color(palet().kirmizi)
                                            .small(),
                                    );
                                } else {
                                    ui.label("");
                                }
                            }
                            _ => {
                                ui.label("");
                            }
                        }
                        if ui.small_button("×").on_hover_text("Satırı sil").clicked() {
                            sil = Some(i);
                        }
                        ui.end_row();
                        if let Some(x) = st
                            && x.miktar > 0.0
                        {
                            f.satirlar.push(x);
                        }
                    }
                });
        });
    if let Some(i) = sil {
        e.satirlar.remove(i);
    }
    if e.satirlar.last().is_none_or(|s| s.urun.is_some()) {
        e.satirlar.push(SatirEd::default());
    }

    // Toplamlar
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if let Some(n) = hata_satir {
            ui.colored_label(
                palet().kirmizi,
                format!("{n}. satırda sayı hatalı (iskonto 0-100 arası olmalı)."),
            );
        }
        if let Some(c) = e.cari.and_then(|c| v.cari(c)) {
            // Satış rolünün gördüğü bakiyeyle hesaplanır; borcumuz uyarıdan da çıkarılamaz.
            let yeni_b = app.gorunen_bakiye(c.id)
                + if e.hesap.is_none() {
                    e.tur.yon() * (f.toplam() - eski_toplam(v, e.id))
                } else {
                    0.0
                };
            if c.risk > 0.0 && yeni_b > c.risk {
                ui.colored_label(
                    palet().kirmizi,
                    if app.alis_gorur() {
                        format!("Risk limiti aşılıyor: bakiye {} TL olacak.", para(yeni_b))
                    } else {
                        "Risk limiti aşılıyor.".into()
                    },
                );
            }
        }
    });
    ui.horizontal(|ui| {
        ui.add_space((ui.available_width() - 340.0).max(0.0));
        egui::Frame::new()
            .fill(palet().zemin_2)
            .corner_radius(8)
            .inner_margin(egui::Margin::symmetric(16, 10))
            .show(ui, |ui| {
                ui.set_width(306.0);
                egui::Grid::new("ed_top")
                    .num_columns(2)
                    .spacing([28.0, 4.0])
                    .striped(false)
                    .show(ui, |ui| {
                        let brut: f64 = f.satirlar.iter().map(|s| s.miktar * s.fiyat).sum();
                        ui.label(RichText::new("Ara toplam").color(palet().soluk));
                        ui.label(para(brut));
                        ui.end_row();
                        if brut - f.ara() > 0.005 {
                            ui.label(RichText::new("İskonto").color(palet().soluk));
                            ui.label(format!("-{}", para(brut - f.ara())));
                            ui.end_row();
                        }
                        let mut oranlar: std::collections::BTreeMap<i64, f64> = Default::default();
                        for s in &f.satirlar {
                            *oranlar.entry(s.kdv.round() as i64).or_default() += s.kdv_tutar();
                        }
                        for (o, k) in oranlar {
                            if o > 0 {
                                ui.label(RichText::new(format!("KDV %{o}")).color(palet().soluk));
                                ui.label(para(k));
                                ui.end_row();
                            }
                        }
                        ui.label(RichText::new("Genel toplam").family(kalin()));
                        ui.label(
                            RichText::new(format!("{} TL", para(f.toplam())))
                                .family(kalin())
                                .size(20.0),
                        );
                        ui.end_row();
                    });
            });
    });

    if kaydet > 0 {
        match dogrula(v, &e, f) {
            Err(m) => app.hata(&m),
            Ok(f) => {
                let r = app.db.fatura(&f);
                if let Some(id) = app.sonuc(r, &format!("{} kaydedildi.", f.no)) {
                    if kaydet == 2 {
                        let f = Fatura { id, ..f };
                        let b = crate::pdf::fatura(&f, &app.v);
                        app.pdf(&f.no, b);
                    }
                    app.fat.secili = Some(id);
                    kapat = true;
                }
            }
        }
    }
    if !kapat {
        app.fat.ed = Some(e);
    }
}

fn eski_toplam(v: &Veri, id: i64) -> f64 {
    v.faturalar
        .iter()
        .find(|f| f.id == id && f.hesap_id.is_none())
        .map(|f| f.toplam())
        .unwrap_or(0.0)
}

fn dogrula(v: &Veri, e: &Editor, mut f: Fatura) -> Result<Fatura, String> {
    let t = iso(&e.tarih)
        .filter(|t| !t.is_empty())
        .ok_or("Tarih GG.AA.YYYY biçiminde olmalı.")?;
    if e.no.trim().is_empty() {
        return Err("Belge numarası boş olamaz.".into());
    }
    if v.faturalar
        .iter()
        .any(|x| x.id != e.id && x.tur == e.tur && x.no == e.no.trim())
    {
        return Err(format!("{} numarası zaten kullanılıyor.", e.no.trim()));
    }
    if e.cari.is_none() && e.hesap.is_none() {
        return Err("Cari seçilmediyse ödeme peşin olmalı (kasa veya banka seçin).".into());
    }
    if f.satirlar.is_empty() {
        return Err("En az bir ürün satırı girin (miktar sıfırdan büyük).".into());
    }
    if e.satirlar.iter().any(|s| {
        s.urun.is_some()
            && (sayi(&s.miktar).is_none()
                || sayi(&s.fiyat).is_none()
                || !sayi(&s.isk).is_some_and(|i| (0.0..=100.0).contains(&i)))
    }) {
        return Err("Satırlarda hatalı sayı var; kırmızı uyarıya bakın.".into());
    }
    f.id = e.id;
    f.no = e.no.trim().into();
    f.cari_id = e.cari;
    f.hesap_id = e.hesap;
    f.vade = if e.hesap.is_some() {
        // Peşin faturada vade yoktur.
        t.clone()
    } else if !v.ayar.vade_takibi {
        // Vade takibi kapalı: yeni fatura belirsiz vadeli, düzenlenen fatura eski vadesini korur.
        v.faturalar
            .iter()
            .find(|x| x.id == e.id)
            .map(|x| x.vade.clone())
            .unwrap_or_default()
    } else {
        match e.vade_tip {
            VADE_BELIRSIZ => String::new(),
            VADE_GUN => {
                let n: i64 = e
                    .vade_gun
                    .trim()
                    .parse()
                    .ok()
                    .filter(|n| (1..=3650).contains(n))
                    .ok_or("Vade gün sayısı 1 ile 3650 arasında bir tam sayı olmalı.")?;
                gun_ekle(&t, n)
            }
            _ => t.clone(),
        }
    };
    f.tarih = t;
    f.aciklama = e.aciklama.trim().into();
    Ok(f)
}
