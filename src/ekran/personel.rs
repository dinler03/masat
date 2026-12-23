// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
//! Personel: kart, aylık maaş, avans, ödeme ve iade.
use super::*;
use crate::db::*;
use crate::hesap::{onerilen_maas, personel_olaylar};
use crate::{App, Onay};
use egui_extras::{Size, StripBuilder};

#[derive(Default)]
pub struct Durum {
    secili: Option<i64>,
    ayrilanlar: bool,
    bas: String,
    bit: String,
    har_sec: Option<i64>,
    form: Option<PersonelForm>,
    har_form: Option<HareketForm>,
    maas_form: Option<MaasForm>,
}
impl Durum {
    pub fn acik(&self) -> bool {
        self.form.is_some() || self.har_form.is_some() || self.maas_form.is_some()
    }
}

#[derive(Default, Clone)]
pub struct PersonelForm {
    pub id: i64,
    pub ad: String,
    pub gorev: String,
    pub tel: String,
    pub iban: String,
    pub giris: String,
    pub cikis: String,
    pub maas: String,
    pub aciklama: String,
}
impl PersonelForm {
    fn yeni(p: &Personel) -> Self {
        PersonelForm {
            id: p.id,
            ad: p.ad.clone(),
            gorev: p.gorev.clone(),
            tel: p.tel.clone(),
            iban: p.iban.clone(),
            giris: tarih(&p.giris),
            cikis: tarih(&p.cikis),
            maas: alan(p.maas),
            aciklama: p.aciklama.clone(),
        }
    }
    pub fn coz(&self) -> Result<Personel, &'static str> {
        if self.ad.trim().is_empty() {
            return Err("Ad soyad boş olamaz.");
        }
        let maas = sayi(&self.maas)
            .filter(|m| *m >= 0.0)
            .ok_or("Aylık maaş sayı olmalı.")?;
        let (Some(giris), Some(cikis)) = (iso(&self.giris), iso(&self.cikis)) else {
            return Err("Tarihler GG.AA.YYYY olmalı.");
        };
        if !cikis.is_empty() && cikis < giris {
            return Err("İşten ayrılış, işe girişten önce olamaz.");
        }
        Ok(Personel {
            id: self.id,
            ad: self.ad.trim().into(),
            gorev: self.gorev.trim().into(),
            tel: self.tel.trim().into(),
            iban: self.iban.trim().into(),
            giris,
            cikis,
            maas,
            aciklama: self.aciklama.trim().into(),
        })
    }
}

#[derive(Default, Clone)]
pub struct HareketForm {
    pub id: i64,
    pub personel: Option<i64>,
    pub tur: String,
    pub tarih: String,
    pub donem: String,
    pub tutar: String,
    pub hesap: Option<i64>,
    pub aciklama: String,
    pub makbuz: bool,
}
impl HareketForm {
    pub fn coz(&self) -> Result<PersonelHareket, &'static str> {
        let maas = self.tur == "Maaş";
        let personel_id = self.personel.ok_or("Personel seçin.")?;
        let tutar = sayi(&self.tutar)
            .filter(|t| *t > 0.0)
            .ok_or("Tutar sıfırdan büyük olmalı.")?;
        let tarih = iso(&self.tarih)
            .filter(|t| !t.is_empty())
            .ok_or("Tarih GG.AA.YYYY olmalı.")?;
        if !maas && self.hesap.is_none() {
            return Err("Hesap seçin.");
        }
        Ok(PersonelHareket {
            id: self.id,
            personel_id,
            tur: self.tur.clone(),
            tarih,
            donem: self.donem.clone(),
            tutar,
            hesap_id: self.hesap.filter(|_| !maas),
            aciklama: self.aciklama.trim().into(),
        })
    }
}

#[derive(Clone)]
pub struct MaasSatir {
    pub personel_id: i64,
    pub ad: String,
    pub sec: bool,
    pub tutar: String,
    pub yazilmis: bool,
}
/// Bir ayın maaşlarını topluca yazma formu.
#[derive(Clone)]
pub struct MaasForm {
    pub donem: String,
    pub satirlar: Vec<MaasSatir>,
    /// Formda bakılan diğer aylar; dönülünce yazılanlar durur.
    diger: std::collections::HashMap<String, Vec<MaasSatir>>,
}
impl MaasForm {
    pub fn hazirla(v: &Veri, donem: &str) -> Self {
        let satirlar = v
            .personeller
            .iter()
            .filter_map(|p| {
                let yazilan = v
                    .personel_hareketleri
                    .iter()
                    .find(|h| h.personel_id == p.id && h.tur == "Maaş" && h.donem == donem);
                let calisti = (p.giris.is_empty() || p.giris <= ay_sonu(donem))
                    && (p.cikis.is_empty() || p.cikis >= format!("{donem}-01"));
                if yazilan.is_none() && !calisti {
                    return None;
                }
                let t = yazilan.map_or_else(|| onerilen_maas(p, donem), |h| h.tutar);
                Some(MaasSatir {
                    personel_id: p.id,
                    ad: p.ad.clone(),
                    sec: yazilan.is_none() && t > 0.0,
                    tutar: if t > 0.0 { alan(t) } else { String::new() },
                    yazilmis: yazilan.is_some(),
                })
            })
            .collect();
        MaasForm {
            donem: donem.into(),
            satirlar,
            diger: Default::default(),
        }
    }
    pub fn ay_degistir(&mut self, v: &Veri, donem: &str) {
        let yeni = self
            .diger
            .remove(donem)
            .unwrap_or_else(|| Self::hazirla(v, donem).satirlar);
        let eski = std::mem::replace(&mut self.satirlar, yeni);
        self.diger
            .insert(std::mem::replace(&mut self.donem, donem.into()), eski);
    }
    fn secilenler(&self) -> impl Iterator<Item = &MaasSatir> {
        self.satirlar.iter().filter(|s| s.sec && !s.yazilmis)
    }
    pub fn coz(&self) -> Result<Vec<PersonelHareket>, String> {
        let l = self
            .secilenler()
            .map(|s| {
                let tutar = sayi(&s.tutar)
                    .filter(|t| *t > 0.0)
                    .ok_or(format!("{}: tutar sıfırdan büyük olmalı.", s.ad))?;
                Ok(PersonelHareket {
                    personel_id: s.personel_id,
                    tur: "Maaş".into(),
                    tarih: bugun(),
                    donem: self.donem.clone(),
                    tutar,
                    ..Default::default()
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        if l.is_empty() {
            return Err("Maaşı yazılacak personel seçin.".into());
        }
        Ok(l)
    }
}

fn hareket_formu(app: &App) -> HareketForm {
    HareketForm {
        personel: app.personel.secili,
        tur: PERSONEL_ISLEM[0].into(),
        tarih: tarih(&bugun()),
        hesap: app.v.hesaplar.first().map(|h| h.id),
        makbuz: true,
        ..Default::default()
    }
}

/// Listede görünen personel. Seçili kişi ayrılmış olsa da görünür; yoksa seçim başkasına kayar
/// ve ödeme yanlış kişiye yazılabilirdi.
pub fn gorunenler<'a>(
    v: &'a Veri,
    ayrilanlar: bool,
    secili: Option<i64>,
    bugun: &str,
) -> Vec<&'a Personel> {
    v.personeller
        .iter()
        .filter(|p| {
            ayrilanlar || p.cikis.is_empty() || p.cikis.as_str() >= bugun || Some(p.id) == secili
        })
        .collect()
}

pub fn goster(app: &mut App, ui: &mut Ui) {
    let mut islem = 0;
    baslik(ui, "Personel", |ui| {
        if ui.button("Ayın maaşlarını yaz").clicked() {
            islem = 3;
        }
        if ui.button("Avans / ödeme").clicked() {
            islem = 2;
        }
        if ui.add(birincil("Yeni personel")).clicked() {
            islem = 1;
        }
    });
    if app.v.personeller.is_empty() {
        ui.label(
            RichText::new("Henüz personel yok. \"Yeni personel\" ile kartını açın; sonra avans, aylık maaş ve ödemelerini buradan izleyin.")
                .color(palet().soluk),
        );
    } else {
        let d = &app.personel;
        let gorunen = gorunenler(&app.v, d.ayrilanlar, d.secili, &bugun());
        let sat: Vec<Vec<String>> = gorunen
            .iter()
            .map(|p| {
                vec![
                    p.ad.clone(),
                    p.gorev.clone(),
                    para(app.oz.personel_kalan(p.id)),
                ]
            })
            .collect();
        let ids: Vec<i64> = gorunen.iter().map(|p| p.id).collect();
        // Gizlenen ayrılmış personelin de alacağı kalmış olabilir; toplam hepsini kapsar.
        let (borc, fazla) = app.oz.personel_toplam();
        if d.secili.is_none_or(|s| !ids.contains(&s)) {
            app.personel.secili = ids.first().copied();
        }
        let sec_i = ids.iter().position(|i| Some(*i) == app.personel.secili);
        let kol: Vec<(String, f64, char)> = vec![
            ("Ad soyad".into(), 40.0, 'L'),
            ("Görev".into(), 26.0, 'L'),
            ("Kalan".into(), 28.0, 'R'),
        ];
        let h = ui.available_height();
        let mut tik = None;
        StripBuilder::new(ui)
            .size(Size::relative(0.36))
            .size(Size::exact(16.0))
            .size(Size::remainder())
            .horizontal(|mut s| {
                s.cell(|ui| {
                    tik = tablo_renkli(
                        ui,
                        "prs_liste",
                        &kol,
                        &sat,
                        &[],
                        sec_i,
                        h - 126.0,
                        &|_, j, m| (j == 2).then(|| bakiye_rengi(-sayi(m).unwrap_or(0.0))),
                    );
                    ui.add_space(6.0);
                    ui.checkbox(&mut app.personel.ayrilanlar, "Ayrılanları da göster");
                    ui.label(
                        RichText::new(format!("Personele kalan borç: {} TL", para(borc)))
                            .family(kalin())
                            .size(16.0),
                    );
                    if fazla > 0.005 {
                        ui.label(
                            RichText::new(format!("Fazla ödenen: {} TL", para(fazla)))
                                .color(palet().soluk),
                        );
                    }
                });
                s.empty();
                s.cell(|ui| detay(app, ui));
            });
        if let Some(i) = tik {
            app.personel.secili = Some(ids[i]);
            app.personel.har_sec = None;
        }
    }
    match islem {
        1 => app.personel.form = Some(PersonelForm::default()),
        2 if app.v.personeller.is_empty() => app.hata("Önce personel ekleyin."),
        2 => app.personel.har_form = Some(hareket_formu(app)),
        3 if app.v.personeller.is_empty() => app.hata("Önce personel ekleyin."),
        3 => app.personel.maas_form = Some(MaasForm::hazirla(&app.v, &bugun()[..7])),
        _ => {}
    }
}

fn detay(app: &mut App, ui: &mut Ui) {
    let Some(p) = app
        .personel
        .secili
        .and_then(|id| app.v.personel(id))
        .cloned()
    else {
        return;
    };
    let mut islem = 0;
    ui.horizontal(|ui| {
        ui.label(RichText::new(&p.ad).size(20.0).family(kalin()));
        let mut bilgi = vec![];
        if !p.gorev.is_empty() {
            bilgi.push(p.gorev.clone());
        }
        bilgi.push(format!("maaş {} TL", para(p.maas)));
        if !p.giris.is_empty() {
            bilgi.push(format!("giriş {}", tarih(&p.giris)));
        }
        if !p.cikis.is_empty() {
            bilgi.push(format!("ayrılış {}", tarih(&p.cikis)));
        }
        ui.label(RichText::new(bilgi.join("  ·  ")).color(palet().soluk));
    });
    ui.horizontal(|ui| {
        if ui.button("Ekstre PDF").clicked() {
            islem = 1;
        }
        if ui.button("Kartı düzenle").clicked() {
            islem = 2;
        }
        if ui.button("Personeli sil").clicked() {
            islem = 3;
        }
    });
    let olaylar = personel_olaylar(&app.v, p.id);
    let ay = &bugun()[..7];
    let bu_ay = |tur: &str| -> f64 {
        olaylar
            .iter()
            .filter(|o| o.tur == tur && o.tarih.starts_with(ay))
            .map(|o| o.tutar.abs())
            .sum()
    };
    let kalan = app.oz.personel_kalan(p.id);
    kartlar(
        ui,
        &[
            (
                if kalan < -0.005 {
                    "Fazla ödenen"
                } else {
                    "Kalan borcumuz"
                },
                format!("{} TL", para(kalan.abs())),
                if kalan > 0.005 {
                    palet().kirmizi
                } else {
                    palet().ink
                },
            ),
            (
                "Bu ay avans",
                format!("{} TL", para(bu_ay("Avans"))),
                palet().ink,
            ),
            (
                "Bu ay ödenen",
                format!("{} TL", para(bu_ay("Ödeme"))),
                palet().ink,
            ),
        ],
    );
    tarih_araligi(ui, &mut app.personel.bas, &mut app.personel.bit);
    if let Some((bas, bit)) = aralik(&app.personel.bas, &app.personel.bit) {
        let v = &app.v;
        let l: Vec<(&crate::hesap::PersonelOlay, &PersonelHareket)> = olaylar
            .iter()
            .rev()
            .filter(|o| aralikta(&o.tarih, &bas, &bit))
            .filter_map(|o| Some((o, v.personel_hareketleri.iter().find(|h| h.id == o.id)?)))
            .collect();
        let kol: Vec<(String, f64, char)> = vec![
            ("Tarih".into(), 15.0, 'L'),
            ("İşlem".into(), 12.0, 'L'),
            ("Açıklama".into(), 32.0, 'L'),
            ("Hesap".into(), 22.0, 'L'),
            ("Tutar".into(), 19.0, 'R'),
        ];
        let sat: Vec<Vec<String>> = l
            .iter()
            .map(|(o, x)| {
                vec![
                    tarih(&o.tarih),
                    o.tur.clone(),
                    o.aciklama.clone(),
                    x.hesap_id.map(|h| v.hesap_ad(h)).unwrap_or_default(),
                    para(o.tutar),
                ]
            })
            .collect();
        let sec_i = l
            .iter()
            .position(|(o, _)| Some(o.id) == app.personel.har_sec);
        let yh = ui.available_height() - 50.0;
        let sc = liste(ui, "prs_har", &kol, &sat, &[], sec_i, yh);
        if let Some(i) = sc.tik {
            app.personel.har_sec = Some(l[i].0.id);
        }
        if l.is_empty() {
            ui.label(RichText::new("Bu aralıkta hareket yok.").color(palet().soluk));
        }
        if sc.ac {
            islem = 5;
        } else if sc.sil {
            islem = 6;
        }
        // Tarih aralığı dışında kalan seçim düzenlenmez ve silinmez.
        let sec = l
            .iter()
            .find(|(o, _)| Some(o.id) == app.personel.har_sec)
            .map(|(_, x)| (*x).clone());
        if let Some(x) = sec {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Seçili: {} {} TL", x.tur, para(x.tutar)))
                        .family(kalin()),
                );
                if x.tur != "Maaş" && ui.button("Makbuz PDF").clicked() {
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
                    let b = crate::pdf::personel_makbuz(&x, &app.v);
                    app.pdf(&format!("personel_makbuz_{}", x.id), b);
                }
                5 => {
                    app.personel.har_form = Some(HareketForm {
                        id: x.id,
                        personel: Some(x.personel_id),
                        tur: x.tur,
                        tarih: tarih(&x.tarih),
                        donem: x.donem,
                        tutar: alan(x.tutar),
                        hesap: x.hesap_id,
                        aciklama: x.aciklama,
                        makbuz: false,
                    })
                }
                6 => app.onayla(
                    format!(
                        "{} için {} TL tutarındaki {} kaydı silinecek. Bu işlem geri alınamaz.",
                        p.ad,
                        para(x.tutar),
                        kucuk(&x.tur)
                    ),
                    Onay::Sil("personel_hareket", x.id),
                ),
                _ => {}
            }
        }
        if islem == 1 {
            let e = crate::rapor::personel_ekstre_pdf(&app.v, p.id, &bas, &bit);
            let b = crate::pdf::ekstre(&e, &app.v.firma);
            app.pdf(&format!("personel_{}", p.ad), b);
        }
    } else {
        ui.colored_label(palet().kirmizi, "Tarih GG.AA.YYYY biçiminde olmalı.");
    }
    match islem {
        2 => app.personel.form = Some(PersonelForm::yeni(&p)),
        3 => app.onayla(
            format!("{} silinecek. Hareketi olan personel silinemez; ayrılan personelin kartına ayrılış tarihi girin. Bu işlem geri alınamaz.", p.ad),
            Onay::Sil("personel", p.id),
        ),
        _ => {}
    }
}

pub fn formlar(app: &mut App, ctx: &egui::Context) {
    if let Some(mut f) = app.personel.form.take() {
        let mut kaydet = false;
        let baslik = if f.id == 0 {
            "Yeni personel"
        } else {
            "Personel kartı"
        };
        let kapat = pencere(ctx, "prs_form", baslik, 480.0, |ui| {
            form_izgara(ui, "pf", |ui| {
                satir(ui, "Ad soyad", |ui| {
                    metin(ui, &mut f.ad, 280.0, "");
                });
                satir(ui, "Görev", |ui| {
                    metin(ui, &mut f.gorev, 200.0, "Kasap, şoför...");
                });
                satir(ui, "Aylık net maaş (TL)", |ui| {
                    para_alani(ui, &mut f.maas, 140.0, "0,00");
                });
                satir(ui, "İşe giriş", |ui| {
                    tarih_alani(ui, &mut f.giris, 110.0);
                });
                satir(ui, "İşten ayrılış", |ui| {
                    ui.horizontal(|ui| {
                        tarih_alani(ui, &mut f.cikis, 110.0);
                        ui.label(
                            RichText::new("Çalışıyorsa boş bırakın")
                                .small()
                                .color(palet().soluk),
                        );
                    });
                });
                satir(ui, "Telefon", |ui| {
                    bicimli(ui, &mut f.tel, 180.0, "0532 000 00 00", telefon_bicimi);
                });
                satir(ui, "IBAN", |ui| {
                    bicimli(ui, &mut f.iban, 280.0, "TR00 0000 ...", iban_bicimi);
                });
                satir(ui, "Not", |ui| {
                    metin(ui, &mut f.aciklama, 280.0, "");
                });
            });
            form_butonlari(ui, &mut kaydet)
        });
        if kaydet {
            match f.coz() {
                Ok(p) => {
                    let r = app.db.personel(&p);
                    if let Some(id) = app.sonuc(r, "Personel kaydedildi.") {
                        app.personel.secili = Some(id);
                    } else {
                        app.personel.form = Some(f);
                    }
                }
                Err(e) => {
                    app.hata(e);
                    app.personel.form = Some(f);
                }
            }
        } else if !kapat {
            app.personel.form = Some(f);
        }
    }

    if let Some(mut f) = app.personel.har_form.take() {
        let personeller: Vec<(i64, String)> = app
            .v
            .personeller
            .iter()
            .map(|p| (p.id, p.ad.clone()))
            .collect();
        let hesaplar: Vec<(i64, String)> = app
            .v
            .hesaplar
            .iter()
            .map(|h| (h.id, format!("{} ({})", h.ad, h.tur)))
            .collect();
        let maas = f.tur == "Maaş";
        let mut kaydet = false;
        let baslik = if maas {
            format!("{} maaşı", ay_adi(&f.donem))
        } else {
            "Personel avans / ödeme".into()
        };
        let kapat = pencere(ctx, "prs_har_form", &baslik, 480.0, |ui| {
            form_izgara(ui, "phf", |ui| {
                satir(ui, "Personel", |ui| {
                    ui.vertical(|ui| {
                        if maas {
                            ui.label(app.v.personel_ad(f.personel.unwrap_or(0)));
                        } else {
                            ara_sec(ui, "phf_p", &mut f.personel, &personeller, None, 280.0);
                        }
                        if let Some(p) = f.personel {
                            let k = app.oz.personel_kalan(p);
                            ui.label(
                                RichText::new(if k < -0.005 {
                                    format!("Fazla ödenen: {} TL", para(-k))
                                } else {
                                    format!("Kalan borcumuz: {} TL", para(k))
                                })
                                .small()
                                .color(bakiye_rengi(-k)),
                            );
                        }
                    });
                });
                if !maas {
                    satir(ui, "İşlem", |ui| {
                        ui.horizontal(|ui| {
                            for t in PERSONEL_ISLEM {
                                ui.selectable_value(&mut f.tur, t.to_string(), t);
                            }
                        });
                    });
                }
                satir(ui, "Tutar (TL)", |ui| {
                    para_alani(ui, &mut f.tutar, 140.0, "0,00");
                });
                if !maas {
                    satir(
                        ui,
                        if f.tur == "İade" {
                            "Giren hesap"
                        } else {
                            "Çıkan hesap"
                        },
                        |ui| {
                            ara_sec(ui, "phf_h", &mut f.hesap, &hesaplar, None, 260.0);
                        },
                    );
                    satir(ui, "Tarih", |ui| {
                        tarih_alani(ui, &mut f.tarih, 110.0);
                    });
                }
                satir(ui, "Açıklama", |ui| {
                    metin(ui, &mut f.aciklama, 280.0, "");
                });
                if !maas {
                    satir(ui, "", |ui| {
                        ui.checkbox(&mut f.makbuz, "Kaydettikten sonra makbuzu aç");
                    });
                }
            });
            form_butonlari(ui, &mut kaydet)
        });
        if kaydet {
            match f.coz() {
                Ok(x) => {
                    let r = app.db.personel_hareket(&x);
                    if let Some(id) = app.sonuc(r, &format!("{} kaydedildi.", x.tur)) {
                        if f.makbuz && !maas {
                            let x = PersonelHareket { id, ..x.clone() };
                            let b = crate::pdf::personel_makbuz(&x, &app.v);
                            app.pdf(&format!("personel_makbuz_{id}"), b);
                        }
                        app.personel.secili = Some(x.personel_id);
                        app.personel.har_sec = Some(id);
                    } else {
                        app.personel.har_form = Some(f);
                    }
                }
                Err(e) => {
                    app.hata(e);
                    app.personel.har_form = Some(f);
                }
            }
        } else if !kapat {
            app.personel.har_form = Some(f);
        }
    }

    if let Some(mut f) = app.personel.maas_form.take() {
        let mut kaydet = false;
        let mut ay = None;
        let kapat = pencere(
            ctx,
            "prs_maas_form",
            "Ayın maaşlarını yaz",
            520.0,
            |ui| {
                ui.horizontal(|ui| {
                    let ilk = format!("{}-01", f.donem);
                    if ui.button("Önceki ay").clicked() {
                        ay = Some(gun_ekle(&ilk, -1)[..7].to_string());
                    }
                    ui.label(RichText::new(ay_adi(&f.donem)).family(kalin()).size(17.0));
                    if ui.button("Sonraki ay").clicked() {
                        ay = Some(gun_ekle(&ay_sonu(&f.donem), 1)[..7].to_string());
                    }
                });
                ui.label(
                RichText::new("Maaş, bu ayın gideri olur ve personele borç yazılır; kasadan para çıkmaz. Prim veya kesinti varsa tutarı değiştirin.")
                    .small()
                    .color(palet().soluk),
            );
                ui.add_space(6.0);
                if f.satirlar.is_empty() {
                    ui.label(RichText::new("Bu ay çalışan personel yok.").color(palet().soluk));
                }
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        form_izgara(ui, "pmf", |ui| {
                            for s in &mut f.satirlar {
                                if s.yazilmis {
                                    ui.label(RichText::new(&s.ad).color(palet().soluk));
                                    ui.label(
                                        RichText::new(format!("{} TL, yazıldı", s.tutar))
                                            .color(palet().soluk),
                                    );
                                } else {
                                    ui.checkbox(&mut s.sec, &s.ad);
                                    para_alani(ui, &mut s.tutar, 140.0, "0,00");
                                }
                                ui.end_row();
                            }
                        });
                    });
                let toplam: f64 = f.secilenler().filter_map(|s| sayi(&s.tutar)).sum();
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "Seçilen {} personel, toplam {} TL",
                        f.secilenler().count(),
                        para(toplam)
                    ))
                    .family(kalin()),
                );
                form_butonlari(ui, &mut kaydet)
            },
        );
        if let Some(d) = ay {
            f.ay_degistir(&app.v, &d);
            app.personel.maas_form = Some(f);
        } else if kaydet {
            match f.coz() {
                Ok(l) => {
                    let r = app.db.maaslari_yaz(&l);
                    let m = format!("{} maaşları yazıldı.", ay_adi(&f.donem));
                    if app.sonuc(r, &m).is_none() {
                        app.personel.maas_form = Some(f);
                    }
                }
                Err(e) => {
                    app.hata(&e);
                    app.personel.maas_form = Some(f);
                }
            }
        } else if !kapat {
            app.personel.maas_form = Some(f);
        }
    }
}

/// Ekran görüntüsü kipi: 0 kart, 1 avans, 2 aylık maaş formu.
#[cfg(debug_assertions)]
pub fn cekim_formu(app: &mut App, n: usize) {
    let (kart, har) = (
        app.v.personeller.first().map(PersonelForm::yeni),
        hareket_formu(app),
    );
    let maas = MaasForm::hazirla(&app.v, &bugun()[..7]);
    app.personel.form = kart.filter(|_| n == 0);
    app.personel.har_form = (n == 1).then_some(har);
    app.personel.maas_form = (n == 2).then_some(maas);
}
