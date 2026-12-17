// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
//! Çek ve senet portföyü: alınan ve verilen evrak, vade takibi, tahsil / ciro / ödeme / karşılıksız / iade.
use super::*;
use crate::db::*;
use crate::hesap::gecikme;
use crate::{App, Onay};

#[derive(Default)]
pub struct Durum {
    verilen: bool,
    filtre: String,
    ara: String,
    secili: Option<i64>,
    form: Option<Form>,
    islem: Option<Islem>,
}
impl Durum {
    pub fn acik(&self) -> bool {
        self.form.is_some() || self.islem.is_some()
    }
}

#[derive(Default, Clone)]
struct Form {
    id: i64,
    tur: String,
    alinan: bool,
    no: String,
    banka: String,
    borclu: String,
    cari: Option<i64>,
    tutar: String,
    tarih: String,
    vade: String,
    aciklama: String,
    durum: String,
}
/// Durum değiştirme: hedef durum, tarih, (tahsil/ödemede) hesap, (ciroda) cari.
#[derive(Default, Clone)]
struct Islem {
    id: i64,
    durum: String,
    tarih: String,
    hesap: Option<i64>,
    ciro: Option<i64>,
}

fn yeni_form(app: &mut App, alinan: bool) {
    app.evrak.form = Some(Form {
        tur: EVRAK_TURLERI[0].into(),
        alinan,
        tarih: tarih(&bugun()),
        durum: (if alinan {
            ALINAN_DURUM[0]
        } else {
            VERILEN_DURUM[0]
        })
        .into(),
        ..Default::default()
    });
}
fn duzenle(app: &mut App, e: &Evrak) {
    app.evrak.form = Some(Form {
        id: e.id,
        tur: e.tur.clone(),
        alinan: e.alinan,
        no: e.no.clone(),
        banka: e.banka.clone(),
        borclu: e.borclu.clone(),
        cari: e.cari_id,
        tutar: alan(e.tutar),
        tarih: tarih(&e.tarih),
        vade: tarih(&e.vade),
        aciklama: e.aciklama.clone(),
        durum: e.durum.clone(),
    });
}

pub fn goster(app: &mut App, ui: &mut Ui) {
    let mut yeni = None;
    baslik(ui, "Çek ve senet", |ui| {
        if ui.button("Verilen çek / senet").clicked() {
            yeni = Some(false);
        }
        if ui.add(birincil("Alınan çek / senet")).clicked() {
            yeni = Some(true);
        }
    });
    if let Some(a) = yeni {
        yeni_form(app, a);
    }
    let v = &app.v;
    let ufuk = gun_ekle(&bugun(), 7);
    let topla = |f: &dyn Fn(&Evrak) -> bool| -> (f64, usize) {
        let l: Vec<&Evrak> = v.evraklar.iter().filter(|e| f(e)).collect();
        (l.iter().map(|e| e.tutar).sum(), l.len())
    };
    let port = topla(&|e| e.alinan && e.acik());
    let hafta = topla(&|e| e.alinan && e.acik() && e.vade <= ufuk);
    let oden = topla(&|e| !e.alinan && e.acik());
    let gecmis = topla(&|e| e.acik() && gecikme(&e.vade) > 0);
    kartlar(
        ui,
        &[
            (
                "Portföydeki alınan",
                format!("{} TL ({})", para(port.0), port.1),
                palet().ink,
            ),
            (
                "7 gün içinde tahsil",
                format!("{} TL ({})", para(hafta.0), hafta.1),
                palet().ink,
            ),
            (
                "Ödenecek verilen",
                format!("{} TL ({})", para(oden.0), oden.1),
                palet().ink,
            ),
            (
                "Vadesi geçmiş",
                format!("{} TL ({})", para(gecmis.0), gecmis.1),
                if gecmis.1 > 0 {
                    palet().kirmizi
                } else {
                    palet().ink
                },
            ),
        ],
    );

    let d = &mut app.evrak;
    let durumlar: &[&str] = if d.verilen {
        &VERILEN_DURUM
    } else {
        &ALINAN_DURUM
    };
    if !d.filtre.is_empty() && d.filtre != "Tümü" && !durumlar.contains(&d.filtre.as_str()) {
        d.filtre.clear();
    }
    ui.horizontal(|ui| {
        if ui
            .selectable_value(&mut d.verilen, false, RichText::new("Alınan").size(15.5))
            .clicked()
        {
            d.secili = None;
        }
        if ui
            .selectable_value(&mut d.verilen, true, RichText::new("Verilen").size(15.5))
            .clicked()
        {
            d.secili = None;
        }
        ui.add_space(12.0);
        egui::ComboBox::from_id_salt("e_durum")
            .selected_text(if d.filtre.is_empty() {
                "Vadesi bekleyenler"
            } else {
                &d.filtre
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut d.filtre, String::new(), "Vadesi bekleyenler");
                ui.selectable_value(&mut d.filtre, "Tümü".to_string(), "Tümü");
                for s in durumlar {
                    ui.selectable_value(&mut d.filtre, s.to_string(), *s);
                }
            });
        arama(ui, &mut d.ara, 240.0, "No, cari, banka ara (Ctrl+F)");
    });
    let ara = kucuk(d.ara.trim());
    let mut el: Vec<&Evrak> = v
        .evraklar
        .iter()
        .filter(|e| {
            e.alinan != d.verilen
                && match d.filtre.as_str() {
                    "" => e.acik(),
                    "Tümü" => true,
                    f => e.durum == f,
                }
                && (ara.is_empty()
                    || [&e.no, &e.banka, &e.borclu, &v.cari_ad(e.cari_id)]
                        .iter()
                        .any(|x| kucuk(x).contains(&ara)))
        })
        .collect();
    el.sort_by(|a, b| a.vade.cmp(&b.vade));
    let kol: Vec<(String, f64, char)> = [
        ("Tür", 8.0, 'L'),
        ("No", 12.0, 'L'),
        ("Cari", 24.0, 'L'),
        ("Banka / borçlu", 18.0, 'L'),
        ("Vade", 13.0, 'L'),
        ("Kalan", 11.0, 'L'),
        ("Durum", 13.0, 'L'),
        ("Tutar", 14.0, 'R'),
    ]
    .iter()
    .map(|k| (k.0.to_string(), k.1, k.2))
    .collect();
    let sat: Vec<Vec<String>> = el
        .iter()
        .map(|e| {
            vec![
                e.tur.clone(),
                e.no.clone(),
                v.cari_ad(e.cari_id),
                if e.banka.is_empty() {
                    e.borclu.clone()
                } else {
                    e.banka.clone()
                },
                tarih(&e.vade),
                if e.acik() {
                    crate::hesap::vade_metni(&e.vade)
                } else {
                    String::new()
                },
                e.durum.clone(),
                para(e.tutar),
            ]
        })
        .collect();
    let vurgu: Vec<u8> = el
        .iter()
        .map(|e| {
            if e.acik() && gecikme(&e.vade) > 0 {
                1
            } else {
                0
            }
        })
        .collect();
    let sec_i = el.iter().position(|e| Some(e.id) == d.secili);
    let h = ui.available_height() - 50.0;
    let sc = liste(ui, "e_liste", &kol, &sat, &vurgu, sec_i, h);
    if let Some(i) = sc.tik {
        d.secili = Some(el[i].id);
    }
    if el.is_empty() {
        ui.label(RichText::new(if d.verilen { "Vadesi bekleyen verilen çek veya senet yok." } else { "Portföyde bekleyen çek veya senet yok. Müşteriden aldığınız evrakı “Alınan çek / senet” düğmesiyle girin." }).color(palet().soluk));
    }
    let toplam: f64 = el.iter().map(|e| e.tutar).sum();

    let sec = d
        .secili
        .and_then(|id| v.evraklar.iter().find(|e| e.id == id))
        .cloned();
    let mut hedef: Option<&str> = None;
    let mut islem = if sc.ac {
        1
    } else if sc.sil {
        2
    } else {
        0
    };
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{} evrak   Toplam: {} TL", el.len(), para(toplam)))
                .color(palet().soluk),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let Some(e) = &sec else { return };
            if ui.button("Sil").clicked() {
                islem = 2;
            }
            if ui.button("Düzenle").clicked() {
                islem = 1;
            }
            match (e.alinan, e.durum.as_str()) {
                (true, "Portföyde") => {
                    if ui
                        .button("İade et")
                        .on_hover_text("Müşteriye geri verildi")
                        .clicked()
                    {
                        hedef = Some("İade edildi");
                    }
                    if ui.button("Karşılıksız").clicked() {
                        hedef = Some("Karşılıksız");
                    }
                    if ui
                        .button("Ciro et")
                        .on_hover_text("Tedarikçiye ödeme olarak verildi")
                        .clicked()
                    {
                        hedef = Some("Ciro edildi");
                    }
                    if ui.add(birincil("Tahsil et")).clicked() {
                        hedef = Some("Tahsil edildi");
                    }
                }
                (false, "Ödenecek") => {
                    if ui.button("İade alındı").clicked() {
                        hedef = Some("İade alındı");
                    }
                    if ui.add(birincil("Ödendi")).clicked() {
                        hedef = Some("Ödendi");
                    }
                }
                _ => {
                    if ui
                        .button(if e.alinan {
                            "Portföye geri al"
                        } else {
                            "“Ödenecek” durumuna geri al"
                        })
                        .on_hover_text("Son durum değişikliğini geri alır")
                        .clicked()
                    {
                        islem = 3;
                    }
                }
            }
            ui.label(RichText::new(format!("{}: {}", e.belge(), e.durum)).family(kalin()));
        });
    });
    let Some(e) = sec else { return };
    if let Some(h) = hedef {
        let hesap = if h == "Tahsil edildi" || h == "Ödendi" {
            app.v
                .hesaplar
                .iter()
                .find(|x| x.tur == "Banka")
                .or(app.v.hesaplar.first())
                .map(|x| x.id)
        } else {
            None
        };
        app.evrak.islem = Some(Islem {
            id: e.id,
            durum: h.into(),
            tarih: tarih(&bugun()),
            hesap,
            ciro: None,
        });
    }
    match islem {
        1 => duzenle(app, &e),
        2 => app.onayla(format!("{} ({} TL) silinecek. Cari ve kasa bakiyeleri buna göre değişir. Bu işlem geri alınamaz.", e.belge(), para(e.tutar)), Onay::Sil("evrak", e.id)),
        3 => {
            let geri = Evrak { durum: (if e.alinan { ALINAN_DURUM[0] } else { VERILEN_DURUM[0] }).into(), durum_tarih: String::new(), hesap_id: None, ciro_id: None, ..e.clone() };
            let r = app.db.evrak(&geri);
            app.sonuc(r, &format!("{} yeniden {}.", e.belge(), if e.alinan { "portföyde" } else { "ödenecek" }));
        }
        _ => {}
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

    if let Some(mut f) = app.evrak.form.take() {
        let mut kaydet = false;
        let baslik = format!(
            "{} {}",
            if f.alinan { "Alınan" } else { "Verilen" },
            if f.id == 0 { "çek / senet" } else { "evrak" }
        );
        let kapat = pencere(ctx, "evrak_form", &baslik, 500.0, |ui| {
            form_izgara(ui, "ef", |ui| {
                satir(ui, "Tür", |ui| {
                    ui.horizontal(|ui| {
                        for t in EVRAK_TURLERI {
                            ui.selectable_value(&mut f.tur, t.to_string(), t);
                        }
                    });
                });
                satir(
                    ui,
                    if f.alinan {
                        "Kimden alındı"
                    } else {
                        "Kime verildi"
                    },
                    |ui| {
                        ara_sec(ui, "ef_c", &mut f.cari, &cariler, None, 300.0);
                    },
                );
                satir(
                    ui,
                    if f.tur == "Çek" {
                        "Çek no"
                    } else {
                        "Senet no"
                    },
                    |ui| {
                        metin(ui, &mut f.no, 160.0, "");
                    },
                );
                if f.tur == "Çek" {
                    satir(ui, "Banka / şube", |ui| {
                        metin(ui, &mut f.banka, 260.0, "Ziraat Bankası Konak");
                    });
                }
                satir(
                    ui,
                    if f.tur == "Çek" {
                        "Keşideci"
                    } else {
                        "Borçlu"
                    },
                    |ui| {
                        metin(
                            ui,
                            &mut f.borclu,
                            260.0,
                            if f.alinan {
                                "Evrakı düzenleyen kişi / firma"
                            } else {
                                "Firmanız"
                            },
                        );
                    },
                );
                satir(ui, "Tutar (TL)", |ui| {
                    para_alani(ui, &mut f.tutar, 140.0, "0,00");
                });
                satir(
                    ui,
                    if f.alinan {
                        "Alındığı tarih"
                    } else {
                        "Verildiği tarih"
                    },
                    |ui| {
                        tarih_alani(ui, &mut f.tarih, 110.0);
                    },
                );
                satir(ui, "Vade", |ui| {
                    tarih_alani(ui, &mut f.vade, 110.0);
                });
                satir(ui, "Açıklama", |ui| {
                    metin(ui, &mut f.aciklama, 280.0, "İsteğe bağlı");
                });
            });
            form_butonlari(ui, &mut kaydet)
        });
        if kaydet {
            let hata = match (
                sayi(&f.tutar),
                iso(&f.tarih).filter(|t| !t.is_empty()),
                iso(&f.vade).filter(|t| !t.is_empty()),
            ) {
                _ if f.cari.is_none() => Some("Cari seçin."),
                _ if f.no.trim().is_empty() => Some("Evrak numarası boş olamaz."),
                (Some(t), Some(_), Some(_)) if t > 0.0 => None,
                _ => Some("Tutar sıfırdan büyük, tarih ve vade GG.AA.YYYY olmalı."),
            };
            if let Some(m) = hata {
                app.hata(m);
                app.evrak.form = Some(f);
                return;
            }
            // Düzenlemede durum bilgisi (tahsil hesabı, ciro carisi, tarih) korunur.
            let eski = app
                .v
                .evraklar
                .iter()
                .find(|e| e.id == f.id)
                .cloned()
                .unwrap_or_default();
            let e = Evrak {
                id: f.id,
                tur: f.tur.clone(),
                alinan: f.alinan,
                no: f.no.trim().into(),
                banka: if f.tur == "Çek" {
                    f.banka.trim().into()
                } else {
                    String::new()
                },
                borclu: f.borclu.trim().into(),
                cari_id: f.cari,
                tutar: sayi(&f.tutar).unwrap(),
                tarih: iso(&f.tarih).unwrap(),
                vade: iso(&f.vade).unwrap(),
                durum: f.durum.clone(),
                durum_tarih: eski.durum_tarih,
                hesap_id: eski.hesap_id,
                ciro_id: eski.ciro_id,
                aciklama: f.aciklama.trim().into(),
            };
            let r = app.db.evrak(&e);
            match app.sonuc(r, &format!("{} kaydedildi.", e.belge())) {
                Some(id) => {
                    app.evrak.secili = Some(id);
                    app.evrak.verilen = !e.alinan;
                }
                None => app.evrak.form = Some(f),
            }
        } else if !kapat {
            app.evrak.form = Some(f);
        }
    }

    if let Some(mut x) = app.evrak.islem.take() {
        let Some(e) = app.v.evraklar.iter().find(|e| e.id == x.id).cloned() else {
            return;
        };
        let mut kaydet = false;
        let baslik = match x.durum.as_str() {
            "Tahsil edildi" => "Tahsil et",
            "Ciro edildi" => "Ciro et",
            "Ödendi" => "Ödendi olarak işaretle",
            d => d,
        };
        let kapat = pencere(
            ctx,
            "evrak_islem",
            &format!("{baslik}: {}", e.belge()),
            440.0,
            |ui| {
                ui.label(
                    RichText::new(format!(
                        "{}  ·  {} TL  ·  vade {}",
                        app.v.cari_ad(e.cari_id),
                        para(e.tutar),
                        tarih(&e.vade)
                    ))
                    .color(palet().soluk),
                );
                ui.add_space(4.0);
                form_izgara(ui, "ei", |ui| {
                    if x.durum == "Tahsil edildi" || x.durum == "Ödendi" {
                        satir(
                            ui,
                            if x.durum == "Ödendi" {
                                "Çıktığı hesap"
                            } else {
                                "Girdiği hesap"
                            },
                            |ui| {
                                ara_sec(ui, "ei_h", &mut x.hesap, &hesaplar, None, 240.0);
                            },
                        );
                    }
                    if x.durum == "Ciro edildi" {
                        satir(ui, "Ciro edilen cari", |ui| {
                            ara_sec(ui, "ei_c", &mut x.ciro, &cariler, None, 260.0);
                        });
                    }
                    satir(ui, "Tarih", |ui| {
                        tarih_alani(ui, &mut x.tarih, 110.0);
                    });
                });
                if x.durum == "Karşılıksız" || x.durum == "İade edildi" {
                    ui.label(
                        RichText::new("Evrak tutarı müşterinin borcuna geri eklenir.")
                            .small()
                            .color(palet().soluk),
                    );
                }
                if x.durum == "İade alındı" {
                    ui.label(
                        RichText::new("Evrak tutarı tedarikçiye olan borca geri eklenir.")
                            .small()
                            .color(palet().soluk),
                    );
                }
                form_butonlari(ui, &mut kaydet)
            },
        );
        if kaydet {
            let t = iso(&x.tarih).filter(|t| !t.is_empty());
            let hata = if t.is_none() {
                Some("Tarih GG.AA.YYYY biçiminde olmalı.")
            } else if (x.durum == "Tahsil edildi" || x.durum == "Ödendi") && x.hesap.is_none() {
                Some("Hesap seçin.")
            } else if x.durum == "Ciro edildi" && (x.ciro.is_none() || x.ciro == e.cari_id) {
                Some("Evrakı aldığınız cariden farklı bir cari seçin.")
            } else {
                None
            };
            if let Some(m) = hata {
                app.hata(m);
                app.evrak.islem = Some(x);
                return;
            }
            let yeni = Evrak {
                durum: x.durum.clone(),
                durum_tarih: t.unwrap(),
                hesap_id: x
                    .hesap
                    .filter(|_| x.durum == "Tahsil edildi" || x.durum == "Ödendi"),
                ciro_id: x.ciro.filter(|_| x.durum == "Ciro edildi"),
                ..e.clone()
            };
            let r = app.db.evrak(&yeni);
            if app
                .sonuc(r, &format!("{}: {}.", e.belge(), kucuk(&x.durum)))
                .is_none()
            {
                app.evrak.islem = Some(x);
            }
        } else if !kapat {
            app.evrak.islem = Some(x);
        }
    }
}
