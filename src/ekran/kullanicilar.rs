// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
//! Ayarlar'dan açılan yönetici ekranları: kullanıcılar ve işlem kaydı.
use super::*;
use crate::anahtar::{AnahtarDosyasi, Kdf, VeriAnahtari};
use crate::db::Sonuc;
use crate::yetki::{self, Kullanici, Rol, Yetki};
use crate::{App, Onay};
use zeroize::Zeroizing;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Gorunum {
    /// Ayarlar'ın kendisi.
    #[default]
    Kapali,
    Kullanicilar,
    Kayit,
}
#[derive(Default)]
pub struct Durum {
    pub gorunum: Gorunum,
    pub secili: Option<i64>,
    pub form: Option<Form>,
    bas: String,
    bit: String,
    /// İşlem kaydında yalnız bu kişi (boş: herkes).
    kim: String,
    /// Kayıt uzayabilir; her karede yeniden okunmaz.
    kayit: Option<(Anahtar, Rapor, Vec<String>)>,
}
type Anahtar = (String, String, String, u64);
impl Durum {
    pub fn acik(&self) -> bool {
        self.form.is_some()
    }
    pub fn kayit_ac(&mut self) {
        self.gorunum = Gorunum::Kayit;
        self.bas = tarih(&format!("{}-01", &bugun()[..7]));
        self.bit.clear();
        self.kim.clear();
        self.kayit = None;
    }
}
#[derive(Clone, Copy, PartialEq)]
enum FormTuru {
    /// Çok kullanıcılı kullanımı başlatır; yalnız ad sorulur.
    Baslat,
    Yeni,
    Duzenle,
    /// Parola sıfırlama; pasif kullanıcıyı da yeniden etkinleştirir.
    Parola,
}
pub struct Form {
    tur: FormTuru,
    k: Kullanici,
    parola: Zeroizing<String>,
    tekrar: Zeroizing<String>,
    hata: String,
}
impl Form {
    fn yeni(tur: FormTuru, k: Kullanici) -> Self {
        Form {
            tur,
            k,
            parola: Default::default(),
            tekrar: Default::default(),
            hata: String::new(),
        }
    }
    pub fn baslat() -> Self {
        Form::yeni(FormTuru::Baslat, Default::default())
    }
}

/// Seçili görünümü çizer; Ayarlar gösterilecekse false.
pub fn goster(app: &mut App, ui: &mut Ui) -> bool {
    let gereken = match app.kul.gorunum {
        Gorunum::Kapali => return false,
        Gorunum::Kullanicilar => Yetki::KullaniciYonet,
        Gorunum::Kayit => Yetki::KayitGor,
    };
    if app.db.oturum.is_none() || !app.yapabilir(gereken) {
        app.kul = Default::default();
        return false;
    }
    match app.kul.gorunum {
        Gorunum::Kayit => kayit(app, ui),
        _ => liste_ekrani(app, ui),
    }
    true
}

fn liste_ekrani(app: &mut App, ui: &mut Ui) {
    let mut yeni = false;
    let mut geri = false;
    baslik(ui, "Kullanıcılar", |ui| {
        yeni = ui.add(birincil("Yeni kullanıcı")).clicked();
        geri = ui.button("Ayarlara dön").clicked();
    });
    if geri {
        app.kul = Default::default();
        return;
    }
    let l = match app.db.kullanicilar() {
        Ok(l) => l,
        Err(e) => {
            ui.colored_label(palet().kirmizi, e);
            return;
        }
    };
    if yeni {
        app.kul.form = Some(Form::yeni(
            FormTuru::Yeni,
            Kullanici {
                aktif: true,
                parola_degismeli: true,
                ..Default::default()
            },
        ));
    }
    ui.label(
        RichText::new("Herkes kendi parolasıyla girer ve yalnız rolünün izin verdiği işleri yapar. Ayrılan kişiyi pasifleştirin; işlem kaydındaki adı kalır.")
            .color(palet().soluk),
    );
    ui.add_space(6.0);
    let kol = [
        ("Ad".to_string(), 40.0, 'L'),
        ("Rol".to_string(), 20.0, 'L'),
        ("Durum".to_string(), 40.0, 'L'),
    ];
    let sat: Vec<Vec<String>> = l
        .iter()
        .map(|k| {
            vec![
                k.ad.clone(),
                k.rol.ad().into(),
                match (k.aktif, k.parola_degismeli) {
                    (false, _) => "Pasif, giremez",
                    (true, true) => "İlk girişte kendi parolasını koyacak",
                    (true, false) => "Etkin",
                }
                .into(),
            ]
        })
        .collect();
    let secili = l.iter().position(|k| Some(k.id) == app.kul.secili);
    let h = (ui.available_height() - 90.0).max(200.0);
    let sc = super::liste(ui, "kul_liste", &kol, &sat, &[], secili, h);
    if let Some(i) = sc.tik {
        app.kul.secili = Some(l[i].id);
    }
    let Some(k) = l.iter().find(|k| Some(k.id) == app.kul.secili) else {
        ui.label(RichText::new("Değiştirmek için bir kullanıcı seçin.").color(palet().soluk));
        return;
    };
    let ben = app.kimlik().0 == k.id;
    let mut islem = match (sc.ac, sc.sil) {
        (true, _) => 1,
        (_, true) if k.aktif && !ben => 3,
        _ => 0,
    };
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(&k.ad).family(kalin()));
        if ui.button("Ad ve rol").clicked() {
            islem = 1;
        }
        if k.aktif {
            // Kendi parolasını soldaki menüden, eski parolasını yazarak değiştirir.
            if !ben && ui.button("Parolayı sıfırla").clicked() {
                islem = 2;
            }
            if !ben && ui.button("Pasifleştir").clicked() {
                islem = 3;
            }
        } else if ui.button("Yeniden etkinleştir").clicked() {
            islem = 2;
        }
    });
    ui.label(RichText::new(k.rol.aciklama()).color(palet().soluk));
    match islem {
        1 => app.kul.form = Some(Form::yeni(FormTuru::Duzenle, k.clone())),
        2 => app.kul.form = Some(Form::yeni(FormTuru::Parola, k.clone())),
        3 => app.onayla(
            format!(
                "{} artık programa giremeyecek ve parolası silinecek. Girdiği kayıtlar ve işlem kaydındaki adı kalır. Daha sonra yeni bir parolayla yeniden etkinleştirebilirsiniz.",
                k.ad
            ),
            Onay::KullaniciPasif(k.id),
        ),
        _ => {}
    }
}
pub fn pasiflestir(app: &mut App, id: i64) {
    let r = match &mut app.sifre {
        Some((a, _)) => yetki::kullanici_pasif(&app.db, a, &app.yol, id),
        None => Err("Şifreleme kapalı.".into()),
    };
    app.sonuc(r, "Kullanıcı pasifleştirildi.");
}

fn kayit(app: &mut App, ui: &mut Ui) {
    let (mut geri, mut pdf, mut excel) = (false, false, false);
    baslik(ui, "İşlem kaydı", |ui| {
        pdf = ui.add(birincil("PDF")).clicked();
        excel = ui.button("Excel").clicked();
        geri = ui.button("Ayarlara dön").clicked();
    });
    if geri {
        app.kul = Default::default();
        return;
    }
    let d = &mut app.kul;
    ui.horizontal(|ui| {
        let adlar = d.kayit.as_ref().map(|k| k.2.clone()).unwrap_or_default();
        egui::ComboBox::from_id_salt("kayit_kim")
            .selected_text(if d.kim.is_empty() { "Herkes" } else { &d.kim })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut d.kim, String::new(), "Herkes");
                for a in adlar {
                    ui.selectable_value(&mut d.kim, a.clone(), a);
                }
            });
        ui.add_space(10.0);
        tarih_araligi(ui, &mut d.bas, &mut d.bit);
    });
    let Some((bas, bit)) = aralik(&d.bas, &d.bit) else {
        ui.colored_label(palet().kirmizi, "Tarih GG.AA.YYYY biçiminde olmalı.");
        return;
    };
    let anahtar = (bas, bit, d.kim.clone(), app.surum);
    if d.kayit.as_ref().is_none_or(|k| k.0 != anahtar) {
        match app.db.islem_kayitlari(&anahtar.0, &anahtar.1) {
            Ok(mut l) => {
                let mut adlar: Vec<String> = l.iter().map(|k| k.kullanici.clone()).collect();
                adlar.sort();
                adlar.dedup();
                l.retain(|k| d.kim.is_empty() || k.kullanici == d.kim);
                let r = crate::rapor::islem_raporu(&l, &anahtar.0, &anahtar.1);
                d.kayit = Some((anahtar, r, adlar));
            }
            Err(e) => {
                ui.colored_label(palet().kirmizi, e);
                return;
            }
        }
    }
    let Some((_, r, _)) = &d.kayit else { return };
    let h = ui.available_height() - 6.0;
    rapor_goster(ui, "kayit_tablo", r, h);
    if pdf || excel {
        let r = r.clone();
        if pdf {
            let b = crate::pdf::rapor(&r, &app.v.firma);
            app.pdf("islem_kaydi", b);
        } else {
            app.csv(&r);
        }
    }
}

/// Ad ve rol değişikliğini yazar.
pub fn duzenle_uygula(app: &mut App, k2: &Kullanici) -> Sonuc<()> {
    let Some((a, k)) = &mut app.sifre else {
        return Err("Önce şifrelemeyi açın.".into());
    };
    yetki::kullanici_yaz(&app.db, a, &app.yol, k2, None, k, Kdf::GUCLU)?;
    let rol = app.db.oturum.as_ref().map(|o| o.rol);
    app.db.oturum_yenile()?;
    if app.db.oturum.as_ref().map(|o| o.rol) != rol {
        // Önceki yetkiyle açılmış fatura veya liste ekranda kalmasın.
        app.cikis = Some(crate::Cikis::Giris(
            "Rolünüz değişti; yeniden giriş yapın.".into(),
        ));
    }
    Ok(())
}
fn uygula(app: &mut App, f: &Form) -> Sonuc<&'static str> {
    let Some((a, k)) = &mut app.sifre else {
        return Err("Önce şifrelemeyi açın.".into());
    };
    let (a, k): (&mut AnahtarDosyasi, &VeriAnahtari) = (a, k);
    if matches!(f.tur, FormTuru::Yeni | FormTuru::Parola) {
        kilit::yeni_parola_denetle(&f.parola, &f.tekrar)?;
    }
    let mut yaz = |k2: &Kullanici, p: Option<&str>| {
        yetki::kullanici_yaz(&app.db, a, &app.yol, k2, p, k, Kdf::GUCLU)
    };
    match f.tur {
        FormTuru::Baslat => {
            yetki::coklu_ac(&mut app.db, a, &app.yol, &f.k.ad)?;
            app.kul.gorunum = Gorunum::Kullanicilar;
            Ok("Kullanıcılar açıldı. Siz yöneticisiniz; parolanız değişmedi.")
        }
        FormTuru::Yeni => {
            app.kul.secili = Some(yaz(&f.k, Some(&f.parola))?);
            Ok("Kullanıcı eklendi. Geçici parolayı kendisine söyleyin; ilk girişte değiştirecek.")
        }
        FormTuru::Duzenle => {
            duzenle_uygula(app, &f.k)?;
            Ok("Kullanıcı kaydedildi.")
        }
        FormTuru::Parola => {
            let k2 = Kullanici {
                aktif: true,
                parola_degismeli: true,
                ..f.k.clone()
            };
            yaz(&k2, Some(&f.parola))?;
            Ok("Geçici parola kaydedildi. Kişi ilk girişte kendi parolasını koyacak.")
        }
    }
}
pub fn formlar(app: &mut App, ctx: &egui::Context) {
    let Some(mut f) = app.kul.form.take() else {
        return;
    };
    let baslik = match f.tur {
        FormTuru::Baslat => "Kullanıcıları aç".into(),
        FormTuru::Yeni => "Yeni kullanıcı".into(),
        FormTuru::Duzenle => "Ad ve rol".into(),
        FormTuru::Parola => format!("{}: geçici parola", f.k.ad),
    };
    let mut kaydet = false;
    let kapat = pencere(ctx, "kul_form", &baslik, 460.0, |ui| {
        if f.tur == FormTuru::Baslat {
            ui.label("Bundan sonra herkes kendi adı ve parolasıyla girer, yaptığı işlemler kayda geçer. Siz ilk yönetici olursunuz; parolanız ve kurtarma kodunuz aynı kalır.");
            ui.label(
                RichText::new("Kullanıcı adları giriş ekranında görünür.")
                    .small()
                    .color(palet().soluk),
            );
            ui.add_space(6.0);
        }
        form_izgara(ui, "kulf", |ui| {
            if f.tur != FormTuru::Parola {
                satir(
                    ui,
                    if f.tur == FormTuru::Baslat {
                        "Adınız"
                    } else {
                        "Ad"
                    },
                    |ui| {
                        metin(ui, &mut f.k.ad, 240.0, "Ayşe");
                    },
                );
            }
            if matches!(f.tur, FormTuru::Yeni | FormTuru::Duzenle) {
                satir(ui, "Rol", |ui| {
                    ui.vertical(|ui| {
                        for r in Rol::HEPSI {
                            ui.radio_value(&mut f.k.rol, r, r.ad());
                        }
                        ui.label(
                            RichText::new(f.k.rol.aciklama())
                                .small()
                                .color(palet().soluk),
                        );
                    });
                });
            }
            if matches!(f.tur, FormTuru::Yeni | FormTuru::Parola) {
                satir(ui, "Geçici parola", |ui| {
                    parola_alani(ui, &mut f.parola, 200.0);
                });
                satir(ui, "Tekrar", |ui| {
                    parola_alani(ui, &mut f.tekrar, 200.0);
                });
            }
        });
        if !f.hata.is_empty() {
            ui.label(RichText::new(&f.hata).color(palet().kirmizi));
        }
        ui.add_space(10.0);
        form_butonlari(ui, &mut kaydet)
    });
    if kaydet {
        match uygula(app, &f) {
            Ok(m) => {
                app.sonuc(Ok(()), m);
                return;
            }
            Err(e) => f.hata = e,
        }
    } else if kapat {
        return;
    }
    app.kul.form = Some(f);
}

/// Ekran görüntüsü kipi için yeni kullanıcı formu.
#[cfg(debug_assertions)]
pub fn cekim_formu(app: &mut App) {
    app.kul.form = Some(Form::yeni(
        FormTuru::Yeni,
        Kullanici {
            ad: "Ayşe".into(),
            aktif: true,
            ..Default::default()
        },
    ));
}
