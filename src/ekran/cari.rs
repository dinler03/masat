// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
use super::*;
use crate::db::*;
use crate::hesap::*;
use crate::yetki::Yetki;
use crate::{App, Onay};
use egui_extras::{Size, StripBuilder};

#[derive(Default)]
pub struct Durum {
    klavye: u8,
    ara: String,
    tip: String,
    pub secili: Option<i64>,
    bas: String,
    bit: String,
    pub(crate) form: Option<Form>,
    /// Ekstrede fatura kalemleri gizlensin mi (varsayılan: gösterilir).
    kalemsiz: bool,
}
impl Durum {
    pub fn acik(&self) -> bool {
        self.form.is_some()
    }
}
#[derive(Default, Clone)]
pub(crate) struct Form {
    id: i64,
    kod: String,
    unvan: String,
    tip: String,
    vkn: String,
    vd: String,
    adres: String,
    tel: String,
    eposta: String,
    vade: String,
    risk: String,
}

pub fn yeni_form(app: &mut App) {
    let kod = Veri::sonraki_kod("C", app.v.cariler.iter().map(|c| c.kod.clone()));
    app.cari.form = Some(Form {
        kod,
        tip: CARI_TIPLERI[0].into(),
        ..Default::default()
    });
}

pub fn goster(app: &mut App, ui: &mut Ui) {
    let mut yeni = false;
    baslik(ui, "Cariler", |ui| {
        if ui.add(birincil("Yeni cari")).clicked() {
            yeni = true;
        }
    });
    if yeni {
        yeni_form(app);
    }
    ui.horizontal(|ui| {
        arama(ui, &mut app.cari.ara, 240.0, "Cari ara (Ctrl+F)");
        egui::ComboBox::from_id_salt("c_tip")
            .selected_text(if app.cari.tip.is_empty() {
                "Tüm cariler"
            } else {
                &app.cari.tip
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut app.cari.tip, String::new(), "Tüm cariler");
                for t in CARI_TIPLERI {
                    ui.selectable_value(&mut app.cari.tip, t.to_string(), t);
                }
            });
    });
    let v = &app.v;
    let ara = kucuk(app.cari.ara.trim());
    let vadeli_takip = v.ayar.vade_takibi;
    let alis_gorur = app.alis_gorur();
    let gecikmis: std::collections::HashMap<i64, f64> = tum_acik_kalemler(v)
        .into_iter()
        .filter(|_| vadeli_takip)
        .filter(|k| gecikme(&k.vade) > 0 && (alis_gorur || (k.alacak && !k.alis)))
        .fold(Default::default(), |mut m, k| {
            *m.entry(k.cari_id).or_default() += if k.alacak { k.kalan } else { -k.kalan };
            m
        });
    let cl: Vec<&Cari> = v
        .cariler
        .iter()
        .filter(|c| {
            (app.cari.tip.is_empty() || c.tip == app.cari.tip)
                && (ara.is_empty()
                    || [&c.unvan, &c.kod, &c.tel, &c.vkn]
                        .iter()
                        .any(|x| kucuk(x).contains(&ara)))
        })
        .collect();
    let kol: Vec<(String, f64, char)> = [
        ("Kod", 14.0, 'L'),
        ("Unvan", 38.0, 'L'),
        (if alis_gorur { "Bakiye" } else { "Alacak" }, 24.0, 'R'),
        ("Vadesi geçen", 24.0, 'R'),
    ]
    .iter()
    .take(if vadeli_takip { 4 } else { 3 })
    .map(|k| (k.0.to_string(), k.1, k.2))
    .collect();
    let sat: Vec<Vec<String>> = cl
        .iter()
        .map(|c| {
            vec![
                c.kod.clone(),
                c.unvan.clone(),
                para(app.gorunen_bakiye(c.id)),
                gecikmis.get(&c.id).map(|x| para(*x)).unwrap_or_default(),
            ]
        })
        .collect();
    // Satırlar renklenmez; bakiye işaretine göre (alacak yeşil, borç kırmızı), vadesi geçen tutar kırmızı yazılır.
    let vurgu: Vec<u8> = vec![0; cl.len()];
    let renk = |_: usize, j: usize, s: &str| match j {
        2 => bakiye_hucresi(s),
        3 if !s.is_empty() => Some(palet().kirmizi),
        _ => None,
    };
    let secili_i = cl.iter().position(|c| Some(c.id) == app.cari.secili);
    let ids: Vec<i64> = cl.iter().map(|c| c.id).collect();
    let h = ui.available_height();
    let mut tik = None;
    let mut kl = 0;
    StripBuilder::new(ui).size(Size::relative(0.38)).size(Size::exact(16.0)).size(Size::remainder()).horizontal(|mut s| {
        s.cell(|ui| {
            let sc = liste_renkli(ui, "c_liste", &kol, &sat, &vurgu, secili_i, h - 20.0, &renk);
            tik = sc.tik;
            kl = if sc.ac { 4 } else if sc.sil { 5 } else { 0 };
            if sat.is_empty() { ui.label(RichText::new("Kayıtlı cari yok. “Yeni cari” düğmesiyle müşteri veya tedarikçi ekleyin.").color(palet().soluk)); }
        });
        s.empty();
        s.cell(|ui| detay(app, ui));
    });
    if let Some(i) = tik {
        app.cari.secili = Some(ids[i]);
    }
    if kl > 0 {
        app.cari.klavye = kl;
    }
}

fn detay(app: &mut App, ui: &mut Ui) {
    let Some(c) = app.cari.secili.and_then(|id| app.v.cari(id)).cloned() else {
        ui.add_space(30.0);
        ui.label(
            RichText::new("Ekstresini ve bilgilerini görmek için soldan bir cari seçin.")
                .color(palet().soluk),
        );
        return;
    };
    let b = app.gorunen_bakiye(c.id);
    let (odeme, silebilir) = (app.yapabilir(Yetki::FinansYaz), app.yapabilir(Yetki::Sil));
    let ekstre_acik = app.ekstre_acik(c.id);
    ui.add(egui::Label::new(RichText::new(&c.unvan).size(20.0).family(kalin())).truncate());
    ui.label(
        RichText::new(
            [
                c.kod.as_str(),
                c.tip.as_str(),
                c.tel.as_str(),
                c.eposta.as_str(),
            ]
            .iter()
            .filter(|x| !x.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("   "),
        )
        .color(palet().soluk),
    );
    if !c.vkn.is_empty() || !c.adres.is_empty() {
        ui.label(
            RichText::new(format!(
                "{}  {}",
                if c.vkn.is_empty() {
                    String::new()
                } else {
                    format!("VKN/TCKN {} ({})", c.vkn, c.vd)
                },
                c.adres
            ))
            .color(palet().soluk)
            .small(),
        );
    }
    ui.add_space(4.0);
    let mut k = vec![(
        if b >= 0.0 {
            "Alacağımız"
        } else {
            "Borcumuz"
        },
        format!("{} TL", para(b.abs())),
        bakiye_rengi(b),
    )];
    if c.risk > 0.0 {
        k.push((
            "Risk limiti",
            format!("{} TL", para(c.risk)),
            if b > c.risk {
                palet().kirmizi
            } else {
                palet().ink
            },
        ));
    }
    if c.vade_gun > 0 && app.v.ayar.vade_takibi {
        k.push(("Vade", format!("{} gün", c.vade_gun), palet().ink));
    }
    kartlar(ui, &k);
    let mut islem = std::mem::take(&mut app.cari.klavye);
    ui.horizontal_wrapped(|ui| {
        if ui.add(birincil("Tahsilat al")).clicked() {
            islem = 1;
        }
        if odeme && ui.button("Ödeme yap").clicked() {
            islem = 2;
        }
        if ui.button("Satış faturası").clicked() {
            islem = 6;
        }
        if ekstre_acik && ui.button("Ekstre PDF").clicked() {
            islem = 3;
        }
        if ui.button("Düzenle").clicked() {
            islem = 4;
        }
        if silebilir && ui.button("Sil").clicked() {
            islem = 5;
        }
    });
    let (mut bas, mut bit) = Default::default();
    let mut kalemli = !app.cari.kalemsiz;
    if ekstre_acik {
        match ekstre(app, ui, c.id, &mut kalemli) {
            Some(a) => (bas, bit) = a,
            None => return,
        }
    } else {
        ui.add_space(6.0);
        ui.label(
            RichText::new("Bu cariyle alış veya ödeme hareketi de var; ekstresini yalnız muhasebe ve yönetici görebilir.")
                .color(palet().soluk),
        );
    }
    match islem {
        1 => super::finans::fin_ac(app, "Tahsilat", Some(c.id)),
        2 => super::finans::fin_ac(app, "Tediye", Some(c.id)),
        3 if ekstre_acik => { let e = crate::rapor::cari_ekstre_pdf(&app.v, c.id, &bas, &bit, kalemli); let b = crate::pdf::ekstre(&e, &app.v.firma); app.pdf(&format!("ekstre_{}", c.unvan), b); }
        4 => app.cari.form = Some(Form { id: c.id, kod: c.kod, unvan: c.unvan, tip: c.tip, vkn: c.vkn, vd: c.vd, adres: c.adres, tel: c.tel, eposta: c.eposta,
            vade: if c.vade_gun > 0 { c.vade_gun.to_string() } else { String::new() }, risk: alan(c.risk) }),
        5 if silebilir => app.onayla(format!("{} carisi silinecek. Faturası veya ödemesi olan cari silinemez. Bu işlem geri alınamaz.", c.unvan), Onay::Sil("cari", c.id)),
        6 => { super::fatura::yeni(app, Tur::Satis); if let Some(e) = &mut app.fat.ed { super::fatura::cari_ata(e, &app.v, c.id); } }
        _ => {}
    }
}

/// Tarih aralığı ve hareket tablosu; tarihler geçerliyse aralığı döndürür.
fn ekstre(app: &mut App, ui: &mut Ui, cari: i64, kalemli: &mut bool) -> Option<(String, String)> {
    tarih_araligi(ui, &mut app.cari.bas, &mut app.cari.bit);
    if ui
        .checkbox(kalemli, "Fatura kalemlerini göster")
        .on_hover_text(
            "Ekstrede ve PDF'te her faturanın kalemleri, faturanın altında küçük yazıyla listelenir.",
        )
        .changed()
    {
        app.cari.kalemsiz = !*kalemli;
    }
    let Some((bas, bit)) = aralik(&app.cari.bas, &app.cari.bit) else {
        ui.colored_label(palet().kirmizi, "Tarih GG.AA.YYYY biçiminde olmalı.");
        return None;
    };
    // Ekranda vade sütunu gösterilmez (PDF'te vardır); dar panelde açıklamaya yer kalsın.
    let mut ekran =
        crate::rapor::cari_ekstre(&app.v, cari, &bas, &bit, *kalemli).sutun_cikar(&["Vade"]);
    // Dar panelde tarih ve belge no kesilmesin; kalem metinleri zaten boş sütunlara taşabiliyor.
    for k in &mut ekran.kolonlar {
        k.1 = match k.0.as_str() {
            "Tarih" => 20.0,
            "Belge" => 19.0,
            "Açıklama" => 29.0,
            "Bakiye" => 20.0,
            _ => 18.0,
        };
    }
    let h = ui.available_height() - 6.0;
    rapor_goster(ui, "c_ekstre", &ekran, h);
    Some((bas, bit))
}

pub fn formlar(app: &mut App, ctx: &egui::Context) {
    let Some(mut f) = app.cari.form.take() else {
        return;
    };
    let vadeli_takip = app.v.ayar.vade_takibi;
    let mut kaydet = false;
    let kapat = pencere(
        ctx,
        "cari_form",
        if f.id == 0 {
            "Yeni cari"
        } else {
            "Cari kartı"
        },
        520.0,
        |ui| {
            form_izgara(ui, "cf", |ui| {
                satir(ui, "Unvan / ad soyad", |ui| {
                    metin(ui, &mut f.unvan, 340.0, "Öztürk Kasap Ltd. Şti.");
                });
                satir(ui, "Kod", |ui| {
                    metin(ui, &mut f.kod, 120.0, "");
                });
                satir(ui, "Tür", |ui| {
                    sec_metin(ui, "cf_tip", &mut f.tip, &CARI_TIPLERI, 220.0);
                });
                satir(ui, "VKN / TCKN", |ui| {
                    bicimli(ui, &mut f.vkn, 160.0, "10 veya 11 hane", rakam_bicimi);
                });
                satir(ui, "Vergi dairesi", |ui| {
                    metin(ui, &mut f.vd, 220.0, "");
                });
                satir(ui, "Adres", |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut f.adres)
                            .desired_width(340.0)
                            .desired_rows(2),
                    );
                });
                satir(ui, "Telefon", |ui| {
                    bicimli(ui, &mut f.tel, 160.0, "0532 000 00 00", telefon_bicimi);
                });
                satir(ui, "E-posta", |ui| {
                    metin(ui, &mut f.eposta, 240.0, "");
                });
                if vadeli_takip {
                    satir(ui, "Vade (gün)", |ui| {
                        bicimli(ui, &mut f.vade, 70.0, "0", rakam_bicimi);
                    });
                }
                satir(ui, "Risk limiti (TL)", |ui| {
                    para_alani(ui, &mut f.risk, 120.0, "Sınırsız");
                });
            });
            ui.add_space(10.0);
            form_butonlari(ui, &mut kaydet)
        },
    );
    if kaydet {
        let vkn = f.vkn.trim();
        let hata = if f.unvan.trim().is_empty() {
            Some("Unvan boş olamaz.")
        } else if !vkn.is_empty()
            && !(vkn.chars().all(|c| c.is_ascii_digit()) && (vkn.len() == 10 || vkn.len() == 11))
        {
            Some("VKN 10, TCKN 11 haneli olmalı ve yalnızca rakam içermeli.")
        } else if f
            .vade
            .trim()
            .parse::<i64>()
            .map_or(!f.vade.trim().is_empty(), |g| !(0..=3650).contains(&g))
        {
            Some("Vade, 0 ile 3650 arasında bir tam sayı (gün) olmalı.")
        } else if sayi(&f.risk).is_none_or(|r| r < 0.0) {
            Some("Risk limiti geçerli bir tutar olmalı.")
        } else {
            None
        };
        if let Some(m) = hata {
            app.hata(m);
            app.cari.form = Some(f);
            return;
        }
        let c = Cari {
            id: f.id,
            kod: f.kod.trim().into(),
            unvan: f.unvan.trim().into(),
            tip: f.tip.clone(),
            vkn: vkn.into(),
            vd: f.vd.trim().into(),
            adres: f.adres.trim().into(),
            tel: f.tel.trim().into(),
            eposta: f.eposta.trim().into(),
            vade_gun: f.vade.trim().parse().unwrap_or(0),
            risk: sayi(&f.risk).unwrap_or(0.0),
        };
        let r = app.db.cari(&c);
        match app.sonuc(r, "Cari kaydedildi.") {
            Some(id) => app.cari.secili = Some(id),
            None => app.cari.form = Some(f),
        }
    } else if !kapat {
        app.cari.form = Some(f);
    }
}
