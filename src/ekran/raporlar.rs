// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
use super::*;
use crate::App;
use crate::rapor;

#[derive(Default)]
pub struct Durum {
    tur: usize,
    bas: String,
    bit: String,
    urun: Option<i64>,
    /// Son hesaplanan rapor; rapor türü, tarih aralığı, ürün ve veri sürümü değişmedikçe yeniden hesaplanmaz.
    onbellek: Option<(Anahtar, rapor::Rapor, Option<rapor::KarOzet>)>,
}
#[cfg(debug_assertions)]
impl Durum {
    /// Ekran görüntüsü kipi: "Personel durumu" raporunu açar.
    pub fn personel_sec(&mut self) {
        self.tur = 10;
    }
}
type Anahtar = (usize, String, String, Option<i64>, u64);

/// Vade takibi kapalıyken gizlenen raporlar (yaşlandırma).
fn vadeye_bagli(i: usize) -> bool {
    matches!(i, 4 | 5)
}

const TURLER: [(&str, &str); 11] = [
    ("Kâr / zarar", "Satış"),
    ("KDV raporu", "Satış"),
    ("Ürün bazında satışlar", "Satış"),
    ("Cari bazında satışlar", "Satış"),
    ("Alacak yaşlandırma", "Cari"),
    ("Borç yaşlandırma", "Cari"),
    ("Stok durumu", "Stok"),
    ("Stok hareketleri", "Stok"),
    ("Çek ve senet", "Finans"),
    ("Gider raporu", "Finans"),
    ("Personel durumu", "Finans"),
];

pub fn goster(app: &mut App, ui: &mut Ui) {
    baslik(ui, "Raporlar", |_| {});
    let mut r_out = None;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(200.0);
            let mut grup = "";
            if !app.v.ayar.vade_takibi && vadeye_bagli(app.rap.tur) {
                app.rap.tur = 0;
            }
            for (i, (ad, g)) in TURLER.iter().enumerate() {
                if !app.v.ayar.vade_takibi && vadeye_bagli(i) {
                    continue;
                }
                if *g != grup {
                    grup = g;
                    ui.add_space(6.0);
                    ui.label(RichText::new(*g).color(palet().soluk).size(13.0));
                }
                let on = app.rap.tur == i;
                let p = palet();
                if menu_dugmesi(
                    ui,
                    ad,
                    on,
                    (p.ink, p.baslik),
                    (p.zemin_2, p.secim),
                    egui::vec2(196.0, 30.0),
                ) {
                    app.rap.tur = i;
                }
            }
        });
        ui.separator();
        ui.vertical(|ui| {
            let tarihli = !matches!(app.rap.tur, 4 | 5 | 6 | 8);
            ui.horizontal(|ui| {
                if tarihli {
                    tarih_araligi(ui, &mut app.rap.bas, &mut app.rap.bit);
                }
                if app.rap.tur == 7 {
                    let ul: Vec<(i64, String)> =
                        app.v.urunler.iter().map(|u| (u.id, u.ad.clone())).collect();
                    ara_sec(
                        ui,
                        "r_urun",
                        &mut app.rap.urun,
                        &ul,
                        Some("Tüm ürünler"),
                        200.0,
                    );
                }
            });
            let Some((bas, bit)) = aralik(&app.rap.bas, &app.rap.bit) else {
                ui.colored_label(palet().kirmizi, "Tarih GG.AA.YYYY biçiminde olmalı.");
                return;
            };
            let anahtar: Anahtar = (
                app.rap.tur,
                bas.clone(),
                bit.clone(),
                app.rap.urun,
                app.surum,
            );
            if app.rap.onbellek.as_ref().is_none_or(|o| o.0 != anahtar) {
                let v = &app.v;
                let (r, oz) = match app.rap.tur {
                    0 => {
                        let (r, o) = rapor::kar_zarar(v, &bas, &bit);
                        (r, Some(o))
                    }
                    1 => (rapor::kdv_raporu(v, &bas, &bit), None),
                    2 => (rapor::satis_urun(v, &bas, &bit), None),
                    3 => (rapor::satis_cari(v, &bas, &bit), None),
                    4 => (rapor::yaslandirma(v, true), None),
                    5 => (rapor::yaslandirma(v, false), None),
                    6 => (rapor::stok_durum(v, &app.oz), None),
                    7 => (rapor::stok_ekstre(v, app.rap.urun, &bas, &bit), None),
                    8 => (rapor::evrak_listesi(v, None, true), None),
                    9 => (rapor::gider_raporu(v, &bas, &bit), None),
                    _ => (rapor::personel_durum(v, &bas, &bit), None),
                };
                app.rap.onbellek = Some((anahtar, r, oz));
            }
            let Some((_, r, kar)) = &app.rap.onbellek else {
                return;
            };
            let r = r.clone();
            if let Some(o) = kar {
                kartlar(
                    ui,
                    &[
                        ("Net satış", format!("{} TL", para(o.ciro)), palet().ink),
                        (
                            "Brüt kâr",
                            format!("{} TL", para(o.brut())),
                            if o.brut() < 0.0 {
                                palet().kirmizi
                            } else {
                                palet().yesil
                            },
                        ),
                        ("Giderler", format!("{} TL", para(o.gider)), palet().ink),
                        (
                            "Net kâr / zarar",
                            format!("{} TL", para(o.net())),
                            if o.net() < 0.0 {
                                palet().kirmizi
                            } else {
                                palet().yesil
                            },
                        ),
                    ],
                );
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new(&r.alt).color(palet().soluk));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Excel (CSV)").clicked() {
                        r_out = Some((r.clone(), false));
                    }
                    if ui.add(birincil("PDF al")).clicked() {
                        r_out = Some((r.clone(), true));
                    }
                });
            });
            let h = ui.available_height() - 6.0;
            rapor_goster(ui, "r_tablo", &r, h);
        });
    });
    match r_out {
        Some((r, true)) => {
            let b = crate::pdf::rapor(&r, &app.v.firma);
            app.pdf(&r.baslik, b);
        }
        Some((r, false)) => app.csv(&r),
        None => {}
    }
}
