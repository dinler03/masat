// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
use super::*;
use crate::db::*;
use crate::yetki::Yetki;
use crate::{App, Onay};
use egui_extras::{Size, StripBuilder};

#[derive(Default)]
pub struct Durum {
    klavye: u8,
    ara: String,
    kategori: String,
    pub secili: Option<i64>,
    bas: String,
    bit: String,
    form: Option<Form>,
    duzelt: Option<DuzeltForm>,
}
impl Durum {
    pub fn acik(&self) -> bool {
        self.form.is_some() || self.duzelt.is_some()
    }
}
#[derive(Default, Clone)]
struct Form {
    id: i64,
    kod: String,
    barkod: String,
    ad: String,
    kategori: String,
    birim: String,
    kdv: f64,
    alis: String,
    satis: String,
    min: String,
    acilis: String,
}
#[derive(Default, Clone)]
struct DuzeltForm {
    urun: i64,
    tur: usize,
    miktar: String,
    maliyet: String,
    tarih: String,
    aciklama: String,
}
const DUZELT_TURLERI: [&str; 4] = [
    "Sayım fazlası / giriş",
    "Sayım eksiği / çıkış",
    "Fire / zayi",
    "Açılış stoğu",
];

pub fn goster(app: &mut App, ui: &mut Ui) {
    let mut yeni = false;
    let (maliyet_gorur, yazabilir) = (
        app.yapabilir(Yetki::MaliyetGor),
        app.yapabilir(Yetki::StokYaz),
    );
    baslik(ui, "Stok", |ui| {
        if yazabilir && ui.add(birincil("Yeni ürün")).clicked() {
            yeni = true;
        }
    });
    if yeni {
        let kod = Veri::sonraki_kod("U", app.v.urunler.iter().map(|u| u.kod.clone()));
        app.stok.form = Some(Form {
            kod,
            birim: BIRIMLER[0].into(),
            kdv: 1.0,
            ..Default::default()
        });
    }
    let v = &app.v;
    let oz = &app.oz;
    let deger: f64 = v.urunler.iter().map(|u| oz.deger(u.id)).sum();
    let azalan = v
        .urunler
        .iter()
        .filter(|u| u.min_stok > 0.0 && oz.miktar(u.id) <= u.min_stok)
        .count();
    let mut k = vec![("Ürün sayısı", v.urunler.len().to_string(), palet().ink)];
    if maliyet_gorur {
        k.push((
            "Stok değeri (maliyet)",
            format!("{} TL", para(deger)),
            palet().ink,
        ));
    }
    k.push((
        "Stoğu azalan",
        azalan.to_string(),
        if azalan > 0 {
            palet().kirmizi
        } else {
            palet().ink
        },
    ));
    kartlar(ui, &k);
    ui.add_space(4.0);
    let mut kategoriler: Vec<String> = v
        .urunler
        .iter()
        .map(|u| u.kategori.clone())
        .filter(|k| !k.is_empty())
        .collect();
    kategoriler.sort();
    kategoriler.dedup();
    ui.horizontal(|ui| {
        arama(ui, &mut app.stok.ara, 240.0, "Ürün veya kod ara (Ctrl+F)");
        egui::ComboBox::from_id_salt("s_kat")
            .selected_text(if app.stok.kategori.is_empty() {
                "Tüm kategoriler"
            } else {
                &app.stok.kategori
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut app.stok.kategori, String::new(), "Tüm kategoriler");
                for k in &kategoriler {
                    ui.selectable_value(&mut app.stok.kategori, k.clone(), k);
                }
            });
    });
    let ara = kucuk(app.stok.ara.trim());
    let ul: Vec<&Urun> = v
        .urunler
        .iter()
        .filter(|u| {
            (app.stok.kategori.is_empty() || u.kategori == app.stok.kategori)
                && (ara.is_empty()
                    || [&u.ad, &u.kod, &u.barkod]
                        .iter()
                        .any(|x| kucuk(x).contains(&ara)))
        })
        .collect();
    let mut kol: Vec<(String, f64, char)> = [
        ("Kod", 13.0, 'L'),
        ("Ürün", 33.0, 'L'),
        ("Mevcut", 20.0, 'R'),
        ("Maliyet", 17.0, 'R'),
        ("Satış", 17.0, 'R'),
    ]
    .iter()
    .map(|k| (k.0.to_string(), k.1, k.2))
    .collect();
    let mut sat: Vec<Vec<String>> = ul
        .iter()
        .map(|u| {
            vec![
                u.kod.clone(),
                u.ad.clone(),
                format!("{} {}", miktar(oz.miktar(u.id)), kb(&u.birim)),
                para(oz.ort(u.id)),
                para(u.satis),
            ]
        })
        .collect();
    if !maliyet_gorur {
        kol.remove(3);
        for s in &mut sat {
            s.remove(3);
        }
    }
    let vurgu: Vec<u8> = ul
        .iter()
        .map(|u| {
            if u.min_stok > 0.0 && oz.miktar(u.id) <= u.min_stok {
                1
            } else {
                0
            }
        })
        .collect();
    let sec_i = ul.iter().position(|u| Some(u.id) == app.stok.secili);
    let ids: Vec<i64> = ul.iter().map(|u| u.id).collect();
    let h = ui.available_height();
    let mut tik = None;
    let mut kl = 0;
    StripBuilder::new(ui)
        .size(Size::relative(0.40))
        .size(Size::exact(16.0))
        .size(Size::remainder())
        .horizontal(|mut s| {
            s.cell(|ui| {
                let sc = liste(ui, "s_liste", &kol, &sat, &vurgu, sec_i, h - 20.0);
                tik = sc.tik;
                kl = if sc.ac {
                    3
                } else if sc.sil {
                    4
                } else {
                    0
                };
                if sat.is_empty() {
                    ui.label(
                        RichText::new("Kayıtlı ürün yok. “Yeni ürün” düğmesiyle stok kartı açın.")
                            .color(palet().soluk),
                    );
                }
            });
            s.empty();
            s.cell(|ui| detay(app, ui));
        });
    if let Some(i) = tik {
        app.stok.secili = Some(ids[i]);
    }
    if kl > 0 {
        app.stok.klavye = kl;
    }
}

fn detay(app: &mut App, ui: &mut Ui) {
    let Some(u) = app.stok.secili.and_then(|id| app.v.urun(id)).cloned() else {
        ui.add_space(30.0);
        ui.label(
            RichText::new("Hareketlerini görmek için soldan bir ürün seçin.").color(palet().soluk),
        );
        return;
    };
    let oz = &app.oz;
    ui.label(RichText::new(&u.ad).size(20.0).family(kalin()));
    ui.label(
        RichText::new(format!(
            "{}   {}   {}   KDV %{}",
            u.kod,
            u.kategori,
            if u.barkod.is_empty() {
                String::new()
            } else {
                format!("Barkod {}", u.barkod)
            },
            tr(u.kdv, 3)
        ))
        .color(palet().soluk),
    );
    let m = oz.miktar(u.id);
    let (maliyet_gorur, yazabilir, silebilir) = (
        app.yapabilir(Yetki::MaliyetGor),
        app.yapabilir(Yetki::StokYaz),
        app.yapabilir(Yetki::Sil),
    );
    let mut k = vec![(
        "Mevcut stok",
        format!("{} {}", miktar(m), u.birim),
        if u.min_stok > 0.0 && m <= u.min_stok {
            palet().kirmizi
        } else {
            palet().ink
        },
    )];
    if maliyet_gorur {
        k.push((
            "Ortalama maliyet",
            format!("{} TL", para(oz.ort(u.id))),
            palet().ink,
        ));
        k.push((
            "Alış / satış",
            format!("{} / {}", para(u.alis), para(u.satis)),
            palet().ink,
        ));
    } else {
        k.push(("Satış fiyatı", format!("{} TL", para(u.satis)), palet().ink));
    }
    kartlar(ui, &k);
    let mut islem = std::mem::take(&mut app.stok.klavye);
    ui.horizontal_wrapped(|ui| {
        if yazabilir
            && ui
                .add(birincil("Stok düzelt"))
                .on_hover_text("Sayım farkı, fire veya açılış stoğu")
                .clicked()
        {
            islem = 1;
        }
        if maliyet_gorur && ui.button("Hareket dökümü (PDF)").clicked() {
            islem = 2;
        }
        if yazabilir && ui.button("Düzenle").clicked() {
            islem = 3;
        }
        if silebilir && ui.button("Sil").clicked() {
            islem = 4;
        }
    });
    tarih_araligi(ui, &mut app.stok.bas, &mut app.stok.bit);
    let Some((bas, bit)) = aralik(&app.stok.bas, &app.stok.bit) else {
        ui.colored_label(palet().kirmizi, "Tarih GG.AA.YYYY biçiminde olmalı.");
        return;
    };
    // Cari sütunu tedarikçiyi, birim fiyat alış fiyatını gösterir; satış rolünde ikisi de yoktur.
    let gizli: &[&str] = if maliyet_gorur {
        &["Ürün", "Belge", "Birim fiyat"]
    } else {
        &["Ürün", "Belge", "Birim fiyat", "Cari / açıklama"]
    };
    let r = crate::rapor::stok_ekstre(&app.v, Some(u.id), &bas, &bit).sutun_cikar(gizli);
    let h = ui.available_height() - 6.0;
    rapor_goster(ui, "s_hareket", &r, h);
    match islem {
        1 if yazabilir => {
            app.stok.duzelt = Some(DuzeltForm {
                urun: u.id,
                tarih: tarih(&bugun()),
                maliyet: alan(app.oz.ort(u.id).max(u.alis)),
                ..Default::default()
            })
        }
        2 if maliyet_gorur => {
            let r = crate::rapor::stok_ekstre(&app.v, Some(u.id), &bas, &bit);
            let b = crate::pdf::rapor(&r, &app.v.firma);
            app.pdf(&format!("stok_{}", u.ad), b);
        }
        3 if yazabilir => {
            app.stok.form = Some(Form {
                id: u.id,
                kod: u.kod,
                barkod: u.barkod,
                ad: u.ad,
                kategori: u.kategori,
                birim: u.birim,
                kdv: u.kdv,
                alis: alan(u.alis),
                satis: alan(u.satis),
                min: alan(u.min_stok),
                acilis: String::new(),
            })
        }
        4 if silebilir => app.onayla(
            format!(
                "{} ürünü silinecek. Faturalarda geçen ürün silinemez. Bu işlem geri alınamaz.",
                u.ad
            ),
            Onay::Sil("urun", u.id),
        ),
        _ => {}
    }
}

pub fn formlar(app: &mut App, ctx: &egui::Context) {
    if let Some(mut f) = app.stok.form.take() {
        let mut kaydet = false;
        let kategoriler: Vec<String> = {
            let mut k: Vec<String> = app
                .v
                .urunler
                .iter()
                .map(|u| u.kategori.clone())
                .filter(|k| !k.is_empty())
                .collect();
            k.sort();
            k.dedup();
            k
        };
        let kapat = pencere(
            ctx,
            "urun_form",
            if f.id == 0 {
                "Yeni ürün"
            } else {
                "Ürün kartı"
            },
            500.0,
            |ui| {
                form_izgara(ui, "uf", |ui| {
                    satir(ui, "Ürün adı", |ui| {
                        metin(ui, &mut f.ad, 320.0, "Dana kıyma");
                    });
                    satir(ui, "Stok kodu", |ui| {
                        metin(ui, &mut f.kod, 120.0, "");
                    });
                    satir(ui, "Barkod", |ui| {
                        metin(ui, &mut f.barkod, 200.0, "İsteğe bağlı");
                    });
                    satir(ui, "Kategori", |ui| {
                        ui.horizontal(|ui| {
                            metin(ui, &mut f.kategori, 180.0, "Kırmızı et");
                            if !kategoriler.is_empty() {
                                ui.menu_button("Seç", |ui| {
                                    for k in &kategoriler {
                                        if ui.button(k).clicked() {
                                            f.kategori = k.clone();
                                            ui.close();
                                        }
                                    }
                                });
                            }
                        });
                    });
                    satir(ui, "Birim", |ui| {
                        sec_metin(ui, "uf_birim", &mut f.birim, &BIRIMLER, 160.0);
                    });
                    satir(ui, "KDV oranı", |ui| {
                        ui.horizontal(|ui| {
                            for o in KDV_ORANLARI {
                                ui.selectable_value(&mut f.kdv, o, format!("%{o}"));
                            }
                        });
                    });
                    satir(ui, "Alış fiyatı (KDV hariç)", |ui| {
                        para_alani(ui, &mut f.alis, 120.0, "0,00");
                    });
                    satir(ui, "Satış fiyatı (KDV hariç)", |ui| {
                        para_alani(ui, &mut f.satis, 120.0, "0,00");
                    });
                    satir(ui, "Minimum stok", |ui| {
                        miktar_alani(ui, &mut f.min, 120.0, "Uyarı sınırı");
                    });
                    if f.id == 0 {
                        satir(ui, "Açılış stoğu", |ui| {
                            miktar_alani(ui, &mut f.acilis, 120.0, "0");
                        });
                    }
                });
                ui.add_space(10.0);
                form_butonlari(ui, &mut kaydet)
            },
        );
        if kaydet {
            let n = (sayi(&f.alis), sayi(&f.satis), sayi(&f.min), sayi(&f.acilis));
            let hata = if f.ad.trim().is_empty() {
                Some("Ürün adı boş olamaz.".to_string())
            } else if app
                .v
                .urunler
                .iter()
                .any(|u| u.id != f.id && !f.kod.trim().is_empty() && u.kod == f.kod.trim())
            {
                Some(format!("{} kodu başka üründe kullanılıyor.", f.kod.trim()))
            } else if !matches!(n, (Some(a), Some(b), Some(c), Some(d)) if a >= 0.0 && b >= 0.0 && c >= 0.0 && d >= 0.0)
            {
                Some("Fiyat ve miktarlar sıfır veya pozitif sayı olmalı.".into())
            } else {
                None
            };
            if let Some(m) = hata {
                app.hata(&m);
                app.stok.form = Some(f);
                return;
            }
            let (alis, satis, min, acilis) =
                (n.0.unwrap(), n.1.unwrap(), n.2.unwrap(), n.3.unwrap());
            let u = Urun {
                id: f.id,
                kod: f.kod.trim().into(),
                barkod: f.barkod.trim().into(),
                ad: f.ad.trim().into(),
                kategori: f.kategori.trim().into(),
                birim: f.birim.clone(),
                kdv: f.kdv,
                alis,
                satis,
                min_stok: min,
            };
            let r = app.db.urun(&u);
            if let Some(id) = app.sonuc(r, "Ürün kaydedildi.") {
                if acilis > 0.0 {
                    let r = app.db.duzelt(&Duzelt {
                        urun_id: id,
                        tarih: bugun(),
                        miktar: acilis,
                        maliyet: alis,
                        aciklama: "Açılış stoğu".into(),
                        ..Default::default()
                    });
                    app.sonuc(r, "Ürün ve açılış stoğu kaydedildi.");
                }
                app.stok.secili = Some(id);
            } else {
                app.stok.form = Some(f);
            }
        } else if !kapat {
            app.stok.form = Some(f);
        }
    }

    if let Some(mut f) = app.stok.duzelt.take() {
        let u = app.v.urun(f.urun).cloned().unwrap_or_default();
        let mut kaydet = false;
        let mut sil: Option<(i64, String)> = None;
        let eskiler: Vec<Duzelt> = app
            .v
            .duzeltler
            .iter()
            .rev()
            .filter(|d| d.urun_id == u.id)
            .take(6)
            .cloned()
            .collect();
        let kapat = pencere(
            ctx,
            "duzelt_form",
            &format!("Stok düzelt: {}", u.ad),
            460.0,
            |ui| {
                ui.label(
                    RichText::new(format!(
                        "Mevcut: {} {}",
                        miktar(app.oz.miktar(u.id)),
                        u.birim
                    ))
                    .color(palet().soluk),
                );
                form_izgara(ui, "df", |ui| {
                    satir(ui, "İşlem", |ui| {
                        ui.vertical(|ui| {
                            for (i, t) in DUZELT_TURLERI.iter().enumerate() {
                                ui.radio_value(&mut f.tur, i, *t);
                            }
                        });
                    });
                    satir(ui, &format!("Miktar ({})", u.birim), |ui| {
                        miktar_alani(ui, &mut f.miktar, 120.0, "");
                    });
                    if f.tur == 0 || f.tur == 3 {
                        satir(ui, "Birim maliyet", |ui| {
                            para_alani(ui, &mut f.maliyet, 120.0, "");
                        });
                    }
                    satir(ui, "Tarih", |ui| {
                        tarih_alani(ui, &mut f.tarih, 110.0);
                    });
                    satir(ui, "Açıklama", |ui| {
                        metin(ui, &mut f.aciklama, 260.0, "Aralık sayımı");
                    });
                });
                if !eskiler.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Önceki düzeltmeler").color(palet().soluk));
                    for d in &eskiler {
                        ui.horizontal(|ui| {
                        ui.label(format!("{}  {} {}  {}", tarih(&d.tarih), miktar(d.miktar), kb(&u.birim), d.aciklama));
                        if ui.small_button("Sil").clicked() { sil = Some((d.id, format!("{} tarihli stok düzeltmesi ({} {}) silinecek. Bu işlem geri alınamaz.", tarih(&d.tarih), miktar(d.miktar), kb(&u.birim)))); }
                    });
                    }
                }
                ui.add_space(10.0);
                form_butonlari(ui, &mut kaydet)
            },
        );
        if let Some((id, soru)) = sil {
            app.onayla(soru, Onay::Sil("duzelt", id));
            return;
        }
        if kaydet {
            match (
                sayi(&f.miktar),
                sayi(&f.maliyet),
                iso(&f.tarih).filter(|t| !t.is_empty()),
            ) {
                (Some(m), Some(ml), Some(t)) if m > 0.0 && ml >= 0.0 => {
                    let giris = f.tur == 0 || f.tur == 3;
                    let ac = if f.aciklama.trim().is_empty() {
                        DUZELT_TURLERI[f.tur].to_string()
                    } else {
                        format!("{}: {}", DUZELT_TURLERI[f.tur], f.aciklama.trim())
                    };
                    let r = app.db.duzelt(&Duzelt {
                        urun_id: u.id,
                        tarih: t,
                        miktar: if giris { m } else { -m },
                        maliyet: if giris { ml } else { 0.0 },
                        aciklama: ac,
                        ..Default::default()
                    });
                    app.sonuc(r, "Stok düzeltmesi kaydedildi.");
                    return;
                }
                _ => app.hata("Miktar sıfırdan büyük, tarih GG.AA.YYYY olmalı."),
            }
            app.stok.duzelt = Some(f);
        } else if !kapat {
            app.stok.duzelt = Some(f);
        }
    }
}
