// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
use super::*;
use crate::db::*;
use crate::yetki::Yetki;
use crate::{App, Ekran, Onay};
use egui_extras::{Size, StripBuilder};

#[derive(Default)]
pub struct Durum {
    secili: Option<i64>,
    fin_sec: Option<i64>,
    tum: bool,
    bas: String,
    bit: String,
    hesap_form: Option<HesapForm>,
    fin_form: Option<FinForm>,
}
#[derive(Default, Clone)]
struct HesapForm {
    id: i64,
    ad: String,
    tur: String,
    iban: String,
    acilis: String,
}
#[derive(Default, Clone)]
struct FinForm {
    id: i64,
    tur: String,
    hesap: Option<i64>,
    hedef: Option<i64>,
    cari: Option<i64>,
    tutar: String,
    tarih: String,
    aciklama: String,
    makbuz: bool,
}

impl Durum {
    pub fn acik(&self) -> bool {
        self.hesap_form.is_some() || self.fin_form.is_some()
    }
}
impl GiderDurum {
    pub fn acik(&self) -> bool {
        self.form.is_some()
    }
}

#[derive(Default)]
pub struct GiderDurum {
    bas: String,
    bit: String,
    kategori: String,
    secili: Option<i64>,
    form: Option<GiderForm>,
}
#[derive(Default, Clone)]
struct GiderForm {
    id: i64,
    tarih: String,
    kategori: String,
    aciklama: String,
    tutar: String,
    kdv: f64,
    hesap: Option<i64>,
}

/// Tahsilat / tediye / virman formunu açar (F4, F5 ve cari ekranından).
pub fn fin_ac(app: &mut App, tur: &str, cari: Option<i64>) {
    if !app.yapabilir(if tur == "Tahsilat" {
        Yetki::TahsilatYaz
    } else {
        Yetki::FinansYaz
    }) {
        return;
    }
    let hesap = app
        .kasa
        .secili
        .or_else(|| app.v.hesaplar.first().map(|h| h.id));
    app.kasa.fin_form = Some(FinForm {
        tur: tur.into(),
        hesap,
        cari,
        tarih: tarih(&bugun()),
        makbuz: tur != "Virman",
        ..Default::default()
    });
}

pub fn goster(app: &mut App, ui: &mut Ui) {
    let mut islem = 0;
    baslik(ui, "Kasa ve banka", |ui| {
        if ui.button("Yeni hesap").clicked() {
            islem = 10;
        }
        if ui.button("Virman").clicked() {
            islem = 3;
        }
        if ui.button("Ödeme yap (F5)").clicked() {
            islem = 2;
        }
        if ui.add(birincil("Tahsilat al (F4)")).clicked() {
            islem = 1;
        }
    });
    let v = &app.v;
    if app.kasa.secili.is_none_or(|s| v.hesap(s).is_none()) {
        app.kasa.secili = v.hesaplar.first().map(|h| h.id);
    }
    let kol: Vec<(String, f64, char)> = [
        ("Hesap", 46.0, 'L'),
        ("Tür", 18.0, 'L'),
        ("Bakiye", 30.0, 'R'),
    ]
    .iter()
    .map(|k| (k.0.to_string(), k.1, k.2))
    .collect();
    let sat: Vec<Vec<String>> = v
        .hesaplar
        .iter()
        .map(|h| vec![h.ad.clone(), h.tur.clone(), para(app.oz.kasa(h.id))])
        .collect();
    let vurgu: Vec<u8> = v
        .hesaplar
        .iter()
        .map(|h| if app.oz.kasa(h.id) < -0.005 { 1 } else { 0 })
        .collect();
    let toplam: f64 = v.hesaplar.iter().map(|h| app.oz.kasa(h.id)).sum();
    let sec_i = v
        .hesaplar
        .iter()
        .position(|h| Some(h.id) == app.kasa.secili);
    let ids: Vec<i64> = v.hesaplar.iter().map(|h| h.id).collect();
    let h = ui.available_height();
    let mut tik = None;
    StripBuilder::new(ui)
        .size(Size::relative(0.34))
        .size(Size::exact(16.0))
        .size(Size::remainder())
        .horizontal(|mut s| {
            s.cell(|ui| {
                tik = tablo(ui, "k_hesap", &kol, &sat, &vurgu, sec_i, h - 80.0);
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("Toplam: {} TL", para(toplam)))
                        .family(kalin())
                        .size(17.0),
                );
            });
            s.empty();
            s.cell(|ui| hesap_detay(app, ui));
        });
    if let Some(i) = tik {
        app.kasa.secili = Some(ids[i]);
        app.kasa.fin_sec = None;
    }
    match islem {
        1 => fin_ac(app, "Tahsilat", None),
        2 => fin_ac(app, "Tediye", None),
        3 => fin_ac(app, "Virman", None),
        10 => {
            app.kasa.hesap_form = Some(HesapForm {
                tur: HESAP_TURLERI[1].into(),
                ..Default::default()
            })
        }
        _ => {}
    }
}

fn hesap_detay(app: &mut App, ui: &mut Ui) {
    let Some(h) = app.kasa.secili.and_then(|id| app.v.hesap(id)).cloned() else {
        return;
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(&h.ad).size(20.0).family(kalin()));
        ui.label(RichText::new(format!("{}  {}", h.tur, h.iban)).color(palet().soluk));
    });
    let mut islem = 0;
    ui.horizontal(|ui| {
        let bk = app.oz.kasa(h.id);
        ui.allocate_ui(egui::vec2(240.0, 70.0), |ui| {
            kartlar(
                ui,
                &[(
                    "Bakiye",
                    format!("{} TL", para(bk)),
                    if bk < 0.0 {
                        palet().kirmizi
                    } else {
                        palet().ink
                    },
                )],
            )
        });
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                if ui.button("Ekstre PDF").clicked() {
                    islem = 1;
                }
                if ui.button("Hesabı düzenle").clicked() {
                    islem = 2;
                }
                if ui.button("Hesabı sil").clicked() {
                    islem = 3;
                }
            });
            ui.horizontal(|ui| {
                ui.selectable_value(&mut app.kasa.tum, false, "Tahsilat, ödeme, virman");
                ui.selectable_value(&mut app.kasa.tum, true, "Tüm hareketler");
            });
        });
    });
    tarih_araligi(ui, &mut app.kasa.bas, &mut app.kasa.bit);
    let Some((bas, bit)) = aralik(&app.kasa.bas, &app.kasa.bit) else {
        ui.colored_label(palet().kirmizi, "Tarih GG.AA.YYYY biçiminde olmalı.");
        return;
    };
    let yh = ui.available_height() - 50.0;
    if app.kasa.tum {
        let r = crate::rapor::hesap_ekstre(&app.v, h.id, &bas, &bit);
        rapor_goster(ui, "k_ekstre", &r, yh + 44.0);
    } else {
        let v = &app.v;
        let fl: Vec<&Fin> = v
            .finler
            .iter()
            .rev()
            .filter(|x| {
                (x.hesap_id == h.id || x.hedef_id == Some(h.id)) && aralikta(&x.tarih, &bas, &bit)
            })
            .collect();
        let kol: Vec<(String, f64, char)> = [
            ("Tarih", 14.0, 'L'),
            ("İşlem", 13.0, 'L'),
            ("Cari / hesap", 30.0, 'L'),
            ("Açıklama", 25.0, 'L'),
            ("Tutar", 18.0, 'R'),
        ]
        .iter()
        .map(|k| (k.0.to_string(), k.1, k.2))
        .collect();
        let sat: Vec<Vec<String>> = fl
            .iter()
            .map(|x| {
                let karsi = if x.tur == "Virman" {
                    if x.hesap_id == h.id {
                        format!(
                            "→ {}",
                            x.hedef_id.map(|i| v.hesap_ad(i)).unwrap_or_default()
                        )
                    } else {
                        format!("← {}", v.hesap_ad(x.hesap_id))
                    }
                } else {
                    v.cari_ad(x.cari_id)
                };
                let isaret =
                    if x.tur == "Tahsilat" || (x.tur == "Virman" && x.hedef_id == Some(h.id)) {
                        1.0
                    } else {
                        -1.0
                    };
                vec![
                    tarih(&x.tarih),
                    x.tur.clone(),
                    karsi,
                    x.aciklama.clone(),
                    para(isaret * x.tutar),
                ]
            })
            .collect();
        let sec_i = fl.iter().position(|x| Some(x.id) == app.kasa.fin_sec);
        let sc = liste(ui, "k_fin", &kol, &sat, &[], sec_i, yh);
        if let Some(i) = sc.tik {
            app.kasa.fin_sec = Some(fl[i].id);
        }
        if sc.ac {
            islem = 5;
        } else if sc.sil {
            islem = 6;
        }
        if fl.is_empty() {
            ui.label(
                RichText::new("Bu aralıkta tahsilat, ödeme veya virman yok.").color(palet().soluk),
            );
        }
        if let Some(x) = app
            .kasa
            .fin_sec
            .and_then(|id| v.finler.iter().find(|x| x.id == id))
            .cloned()
        {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Seçili: {} {} TL", x.tur, para(x.tutar)))
                        .family(kalin()),
                );
                if x.tur != "Virman" && ui.button("Makbuz PDF").clicked() {
                    islem = 4;
                }
                if ui.button("Düzenle").clicked() {
                    islem = 5;
                }
                if ui.button("Sil").clicked() {
                    islem = 6;
                }
            });
            match islem {
                4 => {
                    let b = crate::pdf::makbuz(&x, &app.v);
                    app.pdf(&format!("makbuz_{}", x.id), b);
                }
                5 => {
                    app.kasa.fin_form = Some(FinForm {
                        id: x.id,
                        tur: x.tur.clone(),
                        hesap: Some(x.hesap_id),
                        hedef: x.hedef_id,
                        cari: x.cari_id,
                        tutar: alan(x.tutar),
                        tarih: tarih(&x.tarih),
                        aciklama: x.aciklama.clone(),
                        makbuz: false,
                    })
                }
                6 => app.onayla(
                    format!(
                        "{} TL tutarındaki {} kaydı silinecek. Bu işlem geri alınamaz.",
                        para(x.tutar),
                        kucuk(&x.tur)
                    ),
                    Onay::Sil("fin", x.id),
                ),
                _ => {}
            }
        }
    }
    match islem {
        1 => {
            let e = crate::rapor::hesap_ekstre_pdf(&app.v, h.id, &bas, &bit);
            let b = crate::pdf::ekstre(&e, &app.v.firma);
            app.pdf(&format!("hesap_{}", h.ad), b);
        }
        2 => {
            app.kasa.hesap_form = Some(HesapForm {
                id: h.id,
                ad: h.ad,
                tur: h.tur,
                iban: h.iban,
                acilis: alan(h.acilis),
            })
        }
        3 => app.onayla(
            format!(
                "{} hesabı silinecek. Hareketi olan hesap silinemez. Bu işlem geri alınamaz.",
                h.ad
            ),
            Onay::Sil("hesap", h.id),
        ),
        _ => {}
    }
}

pub fn gider_goster(app: &mut App, ui: &mut Ui) {
    let mut yeni = false;
    baslik(ui, "Giderler", |ui| {
        if ui.add(birincil("Yeni gider")).clicked() {
            yeni = true;
        }
    });
    if yeni {
        app.gider.form = Some(GiderForm {
            tarih: tarih(&bugun()),
            kategori: GIDER_KATEGORILERI[0].into(),
            kdv: 20.0,
            hesap: app.v.hesaplar.first().map(|h| h.id),
            ..Default::default()
        });
    }
    let d = &mut app.gider;
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("g_kat")
            .selected_text(if d.kategori.is_empty() {
                "Tüm kategoriler"
            } else {
                &d.kategori
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut d.kategori, String::new(), "Tüm kategoriler");
                for k in GIDER_KATEGORILERI {
                    ui.selectable_value(&mut d.kategori, k.to_string(), k);
                }
            });
        tarih_araligi(ui, &mut d.bas, &mut d.bit);
    });
    let Some((bas, bit)) = aralik(&d.bas, &d.bit) else {
        ui.colored_label(palet().kirmizi, "Tarih GG.AA.YYYY biçiminde olmalı.");
        return;
    };
    let v = &app.v;
    let gl: Vec<&Gider> = v
        .giderler
        .iter()
        .rev()
        .filter(|g| {
            (d.kategori.is_empty() || g.kategori == d.kategori) && aralikta(&g.tarih, &bas, &bit)
        })
        .collect();
    let top: f64 = gl.iter().map(|g| g.tutar).sum();
    let kdv: f64 = gl.iter().map(|g| g.kdv_tutar()).sum();
    kartlar(
        ui,
        &[
            ("Toplam gider", format!("{} TL", para(top)), palet().ink),
            ("İndirilecek KDV", format!("{} TL", para(kdv)), palet().ink),
            ("Kayıt", gl.len().to_string(), palet().ink),
        ],
    );
    let maas = crate::hesap::maas_gideri(v, &bas, &bit).1;
    if maas > 0.0 {
        ui.label(
            RichText::new(format!(
                "Bu aralıktaki personel maaşları ({} TL) bu listede yoktur; gider raporunda ve kâr hesabında ayrıca yer alır.",
                para(maas)
            ))
            .small()
            .color(palet().soluk),
        );
    }
    let kol: Vec<(String, f64, char)> = [
        ("Tarih", 12.0, 'L'),
        ("Kategori", 16.0, 'L'),
        ("Açıklama", 34.0, 'L'),
        ("Ödeme", 16.0, 'L'),
        ("KDV", 12.0, 'R'),
        ("Tutar", 14.0, 'R'),
    ]
    .iter()
    .map(|k| (k.0.to_string(), k.1, k.2))
    .collect();
    let sat: Vec<Vec<String>> = gl
        .iter()
        .map(|g| {
            vec![
                tarih(&g.tarih),
                g.kategori.clone(),
                g.aciklama.clone(),
                v.hesap_ad(g.hesap_id),
                para(g.kdv_tutar()),
                para(g.tutar),
            ]
        })
        .collect();
    let sec_i = gl.iter().position(|g| Some(g.id) == d.secili);
    let h = ui.available_height() - 50.0;
    let sc = liste(ui, "g_liste", &kol, &sat, &[], sec_i, h);
    if let Some(i) = sc.tik {
        d.secili = Some(gl[i].id);
    }
    if gl.is_empty() {
        ui.label(
            RichText::new(
                "Bu aralıkta gider yok. Kira, elektrik gibi giderleri buraya, maaşları Personel ekranına girin.",
            )
            .color(palet().soluk),
        );
    }
    let mut islem = if sc.ac {
        1
    } else if sc.sil {
        2
    } else {
        0
    };
    let sec = d
        .secili
        .and_then(|id| v.giderler.iter().find(|g| g.id == id))
        .cloned();
    if let Some(g) = &sec {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Seçili: {} {} TL", g.kategori, para(g.tutar)))
                    .family(kalin()),
            );
            if ui.button("Düzenle").clicked() {
                islem = 1;
            }
            if ui.button("Sil").clicked() {
                islem = 2;
            }
        });
    }
    if let Some(g) = sec {
        match islem {
            1 => {
                app.gider.form = Some(GiderForm {
                    id: g.id,
                    tarih: tarih(&g.tarih),
                    kategori: g.kategori,
                    aciklama: g.aciklama,
                    tutar: alan(g.tutar),
                    kdv: g.kdv,
                    hesap: Some(g.hesap_id),
                })
            }
            2 => app.onayla(
                format!(
                    "{} TL tutarındaki gider silinecek. Bu işlem geri alınamaz.",
                    para(g.tutar)
                ),
                Onay::Sil("gider", g.id),
            ),
            _ => {}
        }
    }
}

pub fn formlar(app: &mut App, ctx: &egui::Context) {
    let hesaplar: Vec<(i64, String)> = app
        .v
        .hesaplar
        .iter()
        .map(|h| (h.id, format!("{} ({})", h.ad, h.tur)))
        .collect();
    let cariler: Vec<(i64, String)> = app
        .v
        .cariler
        .iter()
        .map(|c| (c.id, c.unvan.clone()))
        .collect();

    if let Some(mut f) = app.kasa.hesap_form.take() {
        let mut kaydet = false;
        let kapat = pencere(
            ctx,
            "hesap_form",
            if f.id == 0 {
                "Yeni kasa / banka hesabı"
            } else {
                "Hesap"
            },
            440.0,
            |ui| {
                form_izgara(ui, "hf", |ui| {
                    satir(ui, "Hesap adı", |ui| {
                        metin(ui, &mut f.ad, 260.0, "Ziraat Bankası");
                    });
                    satir(ui, "Tür", |ui| {
                        sec_metin(ui, "hf_tur", &mut f.tur, &HESAP_TURLERI, 140.0);
                    });
                    satir(ui, "IBAN", |ui| {
                        bicimli(ui, &mut f.iban, 260.0, "TR00 0000 ...", iban_bicimi);
                    });
                    satir(ui, "Açılış bakiyesi", |ui| {
                        para_alani(ui, &mut f.acilis, 120.0, "0,00");
                    });
                });
                form_butonlari(ui, &mut kaydet)
            },
        );
        if kaydet {
            match sayi(&f.acilis) {
                Some(a) if !f.ad.trim().is_empty() => {
                    let r = app.db.hesap(&Hesap {
                        id: f.id,
                        ad: f.ad.trim().into(),
                        tur: f.tur.clone(),
                        iban: f.iban.trim().into(),
                        acilis: a,
                    });
                    if let Some(id) = app.sonuc(r, "Hesap kaydedildi.") {
                        app.kasa.secili = Some(id);
                    } else {
                        app.kasa.hesap_form = Some(f);
                    }
                }
                _ => {
                    app.hata("Hesap adı boş olamaz ve açılış bakiyesi sayı olmalı.");
                    app.kasa.hesap_form = Some(f);
                }
            }
        } else if !kapat {
            app.kasa.hesap_form = Some(f);
        }
    }

    if let Some(mut f) = app.kasa.fin_form.take() {
        let mut kaydet = false;
        let baslik = match f.tur.as_str() {
            "Tahsilat" => "Tahsilat al",
            "Tediye" => "Ödeme yap",
            _ => "Hesaplar arası virman",
        };
        let bakiye = f.cari.map(|c| app.gorunen_bakiye(c));
        let kapat = pencere(ctx, "fin_form", baslik, 480.0, |ui| {
            form_izgara(ui, "ff", |ui| {
                if f.tur == "Virman" {
                    satir(ui, "Çıkan hesap", |ui| {
                        ara_sec(ui, "ff_h", &mut f.hesap, &hesaplar, None, 260.0);
                    });
                    satir(ui, "Giren hesap", |ui| {
                        ara_sec(ui, "ff_hd", &mut f.hedef, &hesaplar, None, 260.0);
                    });
                } else {
                    satir(
                        ui,
                        if f.tur == "Tahsilat" {
                            "Kimden"
                        } else {
                            "Kime"
                        },
                        |ui| {
                            ui.vertical(|ui| {
                                ara_sec(ui, "ff_c", &mut f.cari, &cariler, None, 300.0);
                                if let Some(b) = bakiye {
                                    ui.label(bakiye_etiketi(b).small());
                                }
                            });
                        },
                    );
                    satir(
                        ui,
                        if f.tur == "Tahsilat" {
                            "Giren hesap"
                        } else {
                            "Çıkan hesap"
                        },
                        |ui| {
                            ara_sec(ui, "ff_h", &mut f.hesap, &hesaplar, None, 260.0);
                        },
                    );
                }
                satir(ui, "Tutar (TL)", |ui| {
                    para_alani(ui, &mut f.tutar, 140.0, "0,00");
                });
                satir(ui, "Tarih", |ui| {
                    tarih_alani(ui, &mut f.tarih, 110.0);
                });
                satir(ui, "Açıklama", |ui| {
                    metin(
                        ui,
                        &mut f.aciklama,
                        280.0,
                        if f.tur == "Virman" {
                            ""
                        } else {
                            "Nakit, havale, çek no..."
                        },
                    );
                });
                if f.tur != "Virman" {
                    satir(ui, "", |ui| {
                        ui.checkbox(&mut f.makbuz, "Kaydettikten sonra makbuzu aç");
                    });
                }
            });
            form_butonlari(ui, &mut kaydet)
        });
        if kaydet {
            let hata = match (sayi(&f.tutar), iso(&f.tarih).filter(|t| !t.is_empty())) {
                (Some(t), Some(_)) if t > 0.0 => {
                    if f.hesap.is_none() {
                        Some("Hesap seçin.")
                    } else if f.tur == "Virman" && (f.hedef.is_none() || f.hedef == f.hesap) {
                        Some("Virman için iki farklı hesap seçin.")
                    } else if f.tur != "Virman" && f.cari.is_none() {
                        Some("Cari seçin.")
                    } else {
                        None
                    }
                }
                _ => Some("Tutar sıfırdan büyük, tarih GG.AA.YYYY olmalı."),
            };
            if let Some(m) = hata {
                app.hata(m);
                app.kasa.fin_form = Some(f);
                return;
            }
            let x = Fin {
                id: f.id,
                tarih: iso(&f.tarih).unwrap(),
                tur: f.tur.clone(),
                hesap_id: f.hesap.unwrap(),
                hedef_id: if f.tur == "Virman" { f.hedef } else { None },
                cari_id: if f.tur == "Virman" { None } else { f.cari },
                tutar: sayi(&f.tutar).unwrap(),
                aciklama: f.aciklama.trim().into(),
            };
            let r = app.db.fin(&x);
            if let Some(id) = app.sonuc(r, &format!("{} kaydedildi.", x.tur)) {
                if f.makbuz {
                    let x = Fin { id, ..x };
                    let b = crate::pdf::makbuz(&x, &app.v);
                    app.pdf(&format!("makbuz_{id}"), b);
                }
                app.kasa.fin_sec = Some(id);
                if app.ekran == Ekran::Kasa {
                    app.kasa.secili = Some(x.hesap_id);
                }
            } else {
                app.kasa.fin_form = Some(f);
            }
        } else if !kapat {
            app.kasa.fin_form = Some(f);
        }
    }

    if let Some(mut f) = app.gider.form.take() {
        let mut kaydet = false;
        let kapat = pencere(
            ctx,
            "gider_form",
            if f.id == 0 { "Yeni gider" } else { "Gider" },
            460.0,
            |ui| {
                form_izgara(ui, "gf", |ui| {
                    satir(ui, "Kategori", |ui| {
                        sec_metin(ui, "gf_k", &mut f.kategori, &GIDER_KATEGORILERI, 200.0);
                    });
                    if f.kategori == "Personel" {
                        satir(ui, "", |ui| {
                            ui.label(
                                RichText::new("Maaş ve avansı Personel ekranından girin; burada\nSGK, yemek gibi masraflar kalsın.")
                                    .small()
                                    .color(palet().soluk),
                            );
                        });
                    }
                    satir(ui, "Açıklama", |ui| {
                        metin(ui, &mut f.aciklama, 280.0, "Aralık kirası");
                    });
                    satir(ui, "Tutar (KDV dahil)", |ui| {
                        para_alani(ui, &mut f.tutar, 140.0, "0,00");
                    });
                    satir(ui, "KDV oranı", |ui| {
                        ui.horizontal(|ui| {
                            for o in KDV_ORANLARI {
                                ui.selectable_value(&mut f.kdv, o, format!("%{o}"));
                            }
                        });
                    });
                    satir(ui, "Ödendiği hesap", |ui| {
                        ara_sec(ui, "gf_h", &mut f.hesap, &hesaplar, None, 240.0);
                    });
                    satir(ui, "Tarih", |ui| {
                        tarih_alani(ui, &mut f.tarih, 110.0);
                    });
                });
                form_butonlari(ui, &mut kaydet)
            },
        );
        if kaydet {
            match (
                sayi(&f.tutar),
                iso(&f.tarih).filter(|t| !t.is_empty()),
                f.hesap,
            ) {
                (Some(t), Some(d), Some(h)) if t > 0.0 => {
                    let r = app.db.gider(&Gider {
                        id: f.id,
                        tarih: d,
                        kategori: f.kategori.clone(),
                        aciklama: f.aciklama.trim().into(),
                        tutar: t,
                        kdv: f.kdv,
                        hesap_id: h,
                    });
                    if app.sonuc(r, "Gider kaydedildi.").is_none() {
                        app.gider.form = Some(f);
                    }
                }
                _ => {
                    app.hata("Tutar sıfırdan büyük, tarih GG.AA.YYYY olmalı ve hesap seçilmeli.");
                    app.gider.form = Some(f);
                }
            }
        } else if !kapat {
            app.gider.form = Some(f);
        }
    }
}
