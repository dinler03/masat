// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
//! Ayarlar'daki şifreleme pencereleri: açma, parola değiştirme, yeni kurtarma kodu, kaldırma ve
//! yedeğin parolasını sorarak geri yükleme.
use super::kilit::{Is, yedek_anahtari, yeni_parola_denetle};
use super::*;
use crate::anahtar::{AnahtarDosyasi, Kdf, VeriAnahtari, kod_duzelt};
use crate::db::{Db, Sonuc};
use crate::kasa_dosya::{self, Donusum, Sifre, YedekTuru};
use crate::yetki::Yetki;
use crate::{App, Cikis};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

#[derive(Clone, PartialEq)]
pub enum Tur {
    Ac,
    ParolaDegistir,
    YeniKod,
    Kaldir,
    Yedek(PathBuf),
}
#[derive(Clone, Copy, PartialEq)]
enum Adim {
    Parola,
    KodGoster,
    KodDogrula,
}
type Hazir = (AnahtarDosyasi, VeriAnahtari, Zeroizing<String>);
enum Cevap {
    /// Kurtarma kodu üretildi; henüz hiçbir dosya değişmedi.
    Kod(Sonuc<Box<Hazir>>),
    Anahtar(Sonuc<AnahtarDosyasi>),
    /// Veritabanı iş parçacığından geri geldi.
    Dosya(Option<Box<Db>>, Sonuc<(Sifre, String)>),
}
pub struct Form {
    tur: Tur,
    adim: Adim,
    eski: Zeroizing<String>,
    yeni: Zeroizing<String>,
    tekrar: Zeroizing<String>,
    yazilan: Zeroizing<String>,
    hazir: Option<Box<Hazir>>,
    hata: String,
    is: Option<Is<Cevap>>,
    odakla: bool,
}
impl Form {
    pub fn yeni(tur: Tur) -> Self {
        Form {
            tur,
            adim: Adim::Parola,
            eski: Default::default(),
            yeni: Default::default(),
            tekrar: Default::default(),
            yazilan: Default::default(),
            hazir: None,
            hata: String::new(),
            is: None,
            odakla: true,
        }
    }
    #[cfg(test)]
    pub fn kod(&self) -> Option<String> {
        self.hazir.as_ref().map(|h| h.2.to_string())
    }
    /// Kod ekranındaki "Kodu yazdım" düğmesi.
    #[cfg(test)]
    pub fn kod_yazildi(&mut self) {
        self.adim = Adim::KodDogrula;
        self.yazilan = Default::default();
        self.hata.clear();
        self.odakla = true;
    }
    #[cfg(test)]
    pub fn hata(&self) -> &str {
        &self.hata
    }
    pub fn mesgul(&self) -> bool {
        self.is.is_some()
    }
}

const YANLIS: &str = "Parolanız yanlış.";
pub const KAYIP_UYARISI: &str =
    "Parolanızı ve kurtarma kodunuzu kaybederseniz kayıtlarınız hiçbir şekilde açılamaz.";

/// Yedeği geri yükler. Şifreli yedekte önce geçerli anahtar denenir; uymazsa parolası sorulur.
pub fn yedek_yukle(app: &mut App, ctx: &egui::Context, p: &Path) {
    if let Err(e) = app.db.izin(Yetki::GeriYukle) {
        return app.hata(&e);
    }
    let mut f = Form::yeni(Tur::Yedek(p.into()));
    match kasa_dosya::yedek_oku(p) {
        Err(e) => return app.hata(&format!("Geri yükleme yapılmadı: {e}")),
        Ok(YedekTuru::Sifreli(_)) if app.sifre.is_none() => {}
        Ok(_) => {
            yedek_baslat(app, ctx, &mut f, None);
            if !f.mesgul() {
                return app.hata(&f.hata);
            }
        }
    }
    app.ayar.sifre = Some(f);
}
fn yedek_baslat(
    app: &mut App,
    ctx: &egui::Context,
    f: &mut Form,
    parola: Option<Zeroizing<String>>,
) {
    let Tur::Yedek(p) = f.tur.clone() else { return };
    let gecici = app.db.gecici;
    let guvenlik = ayarlar::yedek_yolu(
        &app.yol,
        if gecici {
            "_acilamayan"
        } else {
            "_geri_yukleme_oncesi"
        },
        app.sifre.is_some() && !gecici,
    );
    let guvenlik = match guvenlik {
        Ok(g) => g,
        Err(e) => {
            f.hata = e;
            return;
        }
    };
    let ilk = parola.is_none();
    let (yol, sifre) = (app.yol.clone(), app.sifre.clone());
    dosya_isi(app, ctx, f, move |mut db| {
        let acan = match (&parola, kasa_dosya::yedek_oku(&p)) {
            (_, Err(e)) => return (Some(db), Err(e)),
            (_, Ok(YedekTuru::Duz)) => None,
            (None, _) => sifre.as_ref().map(|s| s.1.clone()),
            (Some(g), Ok(YedekTuru::Sifreli(a))) => match yedek_anahtari(&a, g) {
                Some(k) => Some(k),
                None => return (Some(db), Err("Yedeğin parolası yanlış.".into())),
            },
        };
        let r = kasa_dosya::geri_yukle(&mut db, &yol, &p, &guvenlik, acan.as_ref(), &sifre);
        // Geçerli anahtar uymadıysa hata değil, yedeğin parolası sorulacak demektir.
        let r = r.map_err(|e| {
            if ilk && acan.is_some() && e.contains("Parola yanlış") {
                String::new()
            } else {
                e
            }
        });
        let r = r.map(|yeni| {
            let m = if yeni.is_some() && sifre.is_none() {
                "Yedek geri yüklendi. Yedek şifreliydi; program artık bu yedeğin parolasıyla açılacak."
            } else {
                "Yedek geri yüklendi."
            };
            (yeni, m.to_string())
        });
        (Some(db), r)
    });
}
/// Veritabanını iş parçacığına verir; iş bitene kadar programda boş, salt okunur bir veritabanı durur.
fn dosya_isi(
    app: &mut App,
    ctx: &egui::Context,
    f: &mut Form,
    is: impl FnOnce(Db) -> (Option<Db>, Sonuc<(Sifre, String)>) + Send + 'static,
) {
    let bos = match Db::gecici() {
        Ok(b) => b,
        Err(e) => {
            f.hata = e;
            return;
        }
    };
    let db = std::mem::replace(&mut app.db, bos);
    f.is = Some(Is::baslat(ctx, move || {
        let (db, r) = is(db);
        Cevap::Dosya(db.map(Box::new), r)
    }));
}
fn donusum(d: Donusum, sifre: Sifre, m: &str) -> (Option<Db>, Sonuc<(Sifre, String)>) {
    match d {
        Ok(db) => (Some(db), Ok((sifre, m.into()))),
        Err(e) => (e.0, Err(e.1)),
    }
}

fn uygula(app: &mut App, ctx: &egui::Context, f: &mut Form) {
    f.hata.clear();
    let eski = f.eski.clone();
    let yeni = f.yeni.clone();
    let sifre = app.sifre.clone();
    let (kimlik, kisi) = app.kimlik();
    let gereken = match f.tur {
        Tur::ParolaDegistir => None, // herkes kendi parolasını değiştirir
        Tur::Yedek(_) => Some(Yetki::GeriYukle),
        Tur::Ac | Tur::YeniKod | Tur::Kaldir => Some(Yetki::SifreYonet),
    };
    if let Some(Err(e)) = gereken.map(|y| app.db.izin(y)) {
        f.hata = e;
        return;
    }
    if matches!(f.tur, Tur::Ac | Tur::ParolaDegistir)
        && f.adim == Adim::Parola
        && let Err(e) = yeni_parola_denetle(&f.yeni, &f.tekrar)
    {
        f.hata = e;
        return;
    }
    match (f.tur.clone(), f.adim) {
        (Tur::Yedek(_), _) => yedek_baslat(app, ctx, f, Some(eski)),
        (Tur::Ac, Adim::Parola) => {
            f.is = Some(Is::baslat(ctx, move || {
                Cevap::Kod((|| {
                    let k = VeriAnahtari::yeni()?;
                    let mut a = AnahtarDosyasi::default();
                    a.parola_yaz(kimlik, &kisi, &yeni, &k, Kdf::GUCLU)?;
                    let kod = a.kurtarma_yaz(&k, Kdf::GUCLU)?;
                    Ok(Box::new((a, k, kod)))
                })())
            }));
        }
        (Tur::YeniKod, Adim::Parola) => {
            let Some((mut a, _)) = sifre else { return };
            f.is = Some(Is::baslat(ctx, move || {
                Cevap::Kod((|| {
                    let k = a.parola_ac(kimlik, &eski).ok_or(YANLIS)?;
                    let kod = a.kurtarma_yaz(&k, Kdf::GUCLU)?;
                    Ok(Box::new((a, k, kod)))
                })())
            }));
        }
        (Tur::ParolaDegistir, _) => {
            let Some((mut a, _)) = sifre else { return };
            let yol = app.yol.clone();
            f.is = Some(Is::baslat(ctx, move || {
                Cevap::Anahtar((|| {
                    let k = a.parola_ac(kimlik, &eski).ok_or(YANLIS)?;
                    a.parola_yaz(kimlik, &kisi, &yeni, &k, Kdf::GUCLU)?;
                    a.kaydet(&kasa_dosya::anahtar_yolu(&yol))?;
                    Ok(a)
                })())
            }));
        }
        (Tur::Kaldir, _) => {
            let Some((a, k)) = sifre else { return };
            let yol = app.yol.clone();
            dosya_isi(app, ctx, f, move |db| {
                if a.parola_ac(kimlik, &eski).is_none() {
                    return (Some(db), Err(YANLIS.into()));
                }
                let g = ayarlar::yedek_yolu(&yol, "_sifre_kaldirma_oncesi", true)
                    .and_then(|g| kasa_dosya::yedek_yaz(&db, Some(&a), &g));
                if let Err(e) = g {
                    return (Some(db), Err(format!("Güvenlik yedeği alınamadı: {e}")));
                }
                donusum(
                    kasa_dosya::sifreyi_kaldir(db, &yol, &k),
                    None,
                    "Şifreleme kaldırıldı. Veritabanınız ve yeni yedekler artık şifresiz.",
                )
            });
        }
        (_, Adim::KodGoster) => {
            f.adim = Adim::KodDogrula;
            f.odakla = true;
        }
        (t, Adim::KodDogrula) => {
            let Some(h) = f.hazir.clone() else { return };
            let (a, k, kod) = *h;
            if kod_duzelt(&f.yazilan) != kod_duzelt(&kod) {
                f.hata = "Yazdığınız kod aynı değil. Kâğıttaki kodu kontrol edin.".into();
                return;
            }
            let yol = app.yol.clone();
            if t == Tur::YeniKod {
                // Pencere açıkken ekran kilitlenip parola yenilenmiş olabilir: yalnız kod alınır.
                let mut a = a;
                if let Some((simdiki, _)) = &app.sifre {
                    let mut s = simdiki.clone();
                    s.kurtarma_al(&a);
                    a = s;
                }
                match a.kaydet(&kasa_dosya::anahtar_yolu(&yol)) {
                    Ok(_) => {
                        app.sifre = Some((a, k));
                        let _ = app.db.olay("Yeni kurtarma kodu alındı", "");
                        app.bilgi("Yeni kurtarma kodu geçerli. Eski kodu yırtıp atın.");
                        f.adim = Adim::Parola;
                        f.hazir = None; // pencere kapanır
                    }
                    Err(e) => f.hata = e,
                }
                return;
            }
            dosya_isi(app, ctx, f, move |db| {
                let g = ayarlar::yedek_yolu(&yol, "_sifreleme_oncesi", false)
                    .and_then(|g| kasa_dosya::yedek_yaz(&db, None, &g));
                if let Err(e) = g {
                    return (Some(db), Err(format!("Güvenlik yedeği alınamadı: {e}")));
                }
                let s = Some((a.clone(), k.clone()));
                donusum(
                    kasa_dosya::sifrele(db, &yol, &a, &k),
                    s,
                    "Veritabanınız şifrelendi. Program artık parolanızla açılır.",
                )
            });
        }
    }
}
/// İş parçacığının cevabını işler; pencere kapanacaksa true.
fn cevapla(app: &mut App, f: &mut Form, c: Cevap) -> bool {
    match c {
        Cevap::Kod(Ok(h)) => {
            f.hazir = Some(h);
            f.adim = Adim::KodGoster;
            f.eski = Default::default();
        }
        Cevap::Kod(Err(e)) | Cevap::Anahtar(Err(e)) => f.hata = e,
        Cevap::Anahtar(Ok(a)) => {
            if let Some(s) = &mut app.sifre {
                s.0 = a;
            }
            let _ = app.db.olay("Parola değişti", &app.kimlik().1);
            app.bilgi("Parolanız değişti. Eski yedekler, alındıkları günkü parolayla açılır.");
            return true;
        }
        Cevap::Dosya(db, r) => {
            let acik = db.is_some();
            if let Some(db) = db {
                app.db = *db;
            }
            match r {
                Ok((s, m)) => {
                    app.sifre = s;
                    app.yenile();
                    let firma = app.v.firma.clone();
                    app.ayar.firma_yukle(&firma);
                    // Geri yükleme oturumu kapatır; kullanıcı tanımlıysa giriş ekranına dönülür.
                    if app.db.kullanici_var().unwrap_or(true) {
                        app.cikis = Some(Cikis::Giris(m));
                        return true;
                    }
                    if crate::anahtar::ekli(&app.yol, ".eski").exists() {
                        app.hata(&format!("{m} Eski kopya (masat.db.eski) silinemedi; programı kapatıp açınca yeniden denenir."));
                    } else {
                        app.bilgi(&m);
                    }
                    return true;
                }
                Err(e) if !acik => {
                    app.yenile();
                    app.hata(&format!(
                        "{e} Dosyalarınız silinmedi. Programı kapatıp yeniden açın."
                    ));
                    return true;
                }
                Err(e) if sifresiz_yedek(f) => {
                    app.yenile();
                    app.hata(&e);
                    return true;
                }
                Err(e) => {
                    app.yenile();
                    f.hata = e;
                }
            }
        }
    }
    f.odakla = true;
    false
}

fn sifresiz_yedek(f: &Form) -> bool {
    matches!(&f.tur, Tur::Yedek(p) if matches!(kasa_dosya::yedek_oku(p), Ok(YedekTuru::Duz)))
}

/// Açık şifreleme penceresini çizer.
pub fn formlar(app: &mut App, ctx: &egui::Context) {
    let Some(mut f) = app.ayar.sifre.take() else {
        return;
    };
    if let Some(r) = f.is.as_ref().and_then(Is::sonuc) {
        f.is = None;
        match r {
            Ok(c) => {
                if cevapla(app, &mut f, c) {
                    return;
                }
            }
            Err(e) => return app.hata(&e), // iş parçacığı çöktü; veritabanı salt okunur kalır
        }
    }
    let mesgul = f.mesgul();
    let (mut onay, mut vazgec) = (false, false);
    let ad = match &f.tur {
        Tur::Ac => "Şifrelemeyi aç",
        Tur::ParolaDegistir => "Parolayı değiştir",
        Tur::YeniKod => "Yeni kurtarma kodu",
        Tur::Kaldir => "Şifrelemeyi kaldır",
        Tur::Yedek(_) => "Yedeği geri yükle",
    };
    let coklu = app.db.oturum.is_some();
    let kapat = pencere(ctx, "sifre", ad, 460.0, |ui| {
        if coklu && f.tur == Tur::Kaldir {
            ui.label(RichText::new("Kullanıcılar ve parolaları da kaldırılır; program tek kişilik kullanıma döner. İşlem kaydı silinmez.").color(palet().kirmizi));
        }
        ui.add_enabled_ui(!mesgul, |ui| icerik(&mut f, ui, &mut onay, &mut vazgec));
        if mesgul {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(if dosya_degisiyor(&f) {
                    "Dönüştürülüyor, programı kapatmayın…"
                } else {
                    "Hazırlanıyor…"
                });
            });
        } else if !f.hata.is_empty() {
            ui.label(RichText::new(&f.hata).color(palet().kirmizi));
        }
        false
    });
    if mesgul {
        app.ayar.sifre = Some(f);
        return;
    }
    if kapat || vazgec {
        return;
    }
    if onay {
        let dogruluyordu = f.adim == Adim::KodDogrula;
        uygula(app, ctx, &mut f);
        if dogruluyordu && f.hazir.is_none() {
            return;
        }
    }
    app.ayar.sifre = Some(f);
}
fn dosya_degisiyor(f: &Form) -> bool {
    matches!(f.tur, Tur::Kaldir | Tur::Yedek(_)) || f.adim == Adim::KodDogrula
}
fn icerik(f: &mut Form, ui: &mut Ui, onay: &mut bool, vazgec: &mut bool) {
    let mut odakla = std::mem::take(&mut f.odakla);
    let mut enter = false;
    let mut alan = |ui: &mut Ui, etiket: &str, s: &mut String| {
        ui.label(RichText::new(etiket).color(palet().soluk));
        let r = parola_alani(ui, s, 270.0);
        if std::mem::take(&mut odakla) {
            r.request_focus();
        }
        enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    };
    let dugme = match (&f.tur, f.adim) {
        (_, Adim::KodGoster) => {
            ui.label("Bu kodu bir kâğıda yazın ve güvenli bir yerde saklayın. Parolanızı unutursanız kayıtlarınızı yalnızca bu kod açar. Kod bir daha gösterilmez.");
            ui.add_space(8.0);
            if let Some(h) = &f.hazir {
                egui::Frame::new()
                    .fill(palet().zemin_2)
                    .corner_radius(8)
                    .inner_margin(14)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(h.2.as_str())
                                .family(egui::FontFamily::Monospace)
                                .size(19.0),
                        );
                    });
            }
            ui.add_space(6.0);
            ui.label(RichText::new(KAYIP_UYARISI).color(palet().kirmizi));
            "Kodu yazdım, devam et"
        }
        (t, Adim::KodDogrula) => {
            ui.label(
                "Kâğıda yazdığınız kodu buraya yazın. Böylece doğru kaydettiğinizden emin oluruz.",
            );
            let r = metin(
                ui,
                &mut f.yazilan,
                400.0,
                "XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX",
            );
            if std::mem::take(&mut odakla) {
                r.request_focus();
            }
            enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if *t == Tur::Ac {
                "Veritabanını şifrele"
            } else {
                "Kaydet"
            }
        }
        (Tur::Ac, _) => {
            ui.label("Veritabanınız ve bundan sonraki yedekler şifrelenir; program her açılışta parola sorar. Önce otomatik bir güvenlik yedeği alınır.");
            ui.label(RichText::new(KAYIP_UYARISI).color(palet().kirmizi));
            alan(ui, "Parola (en az 8 karakter)", &mut f.yeni);
            alan(ui, "Parola, tekrar", &mut f.tekrar);
            "Devam"
        }
        (Tur::ParolaDegistir, _) => {
            alan(ui, "Şimdiki parola", &mut f.eski);
            alan(ui, "Yeni parola (en az 8 karakter)", &mut f.yeni);
            alan(ui, "Yeni parola, tekrar", &mut f.tekrar);
            "Parolayı değiştir"
        }
        (Tur::YeniKod, _) => {
            ui.label("Yeni kod verilince eskisi geçmez. Daha önce alınmış yedekler eski kodlarıyla açılmaya devam eder.");
            alan(ui, "Parola", &mut f.eski);
            "Devam"
        }
        (Tur::Kaldir, _) => {
            ui.label("Veritabanınız şifresiz hale gelir; bu bilgisayara veya dosyaya erişen herkes kayıtları okuyabilir.");
            alan(ui, "Parola", &mut f.eski);
            "Şifrelemeyi kaldır"
        }
        (Tur::Yedek(p), _) if f.is.is_some() => {
            ui.label(format!("{} geri yükleniyor.", ayarlar::dosya_adi_metni(p)));
            "Geri yükle"
        }
        (Tur::Yedek(p), _) => {
            ui.label(format!(
                "{}: bu yedek şifreli. Alındığı günkü parolayı veya kurtarma kodunu yazın.",
                ayarlar::dosya_adi_metni(p)
            ));
            alan(ui, "Yedeğin parolası", &mut f.eski);
            "Geri yükle"
        }
    };
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        *onay = ui.add(birincil(dugme)).clicked() || enter;
        *vazgec = ui.button("Vazgeç").on_hover_text("Esc").clicked();
        if f.adim == Adim::KodDogrula && ui.button("Kodu yeniden göster").clicked() {
            f.adim = Adim::KodGoster;
            f.hata.clear();
        }
    });
}

/// Ekran görüntüsü kipi: sahte kodla pencereler.
#[cfg(debug_assertions)]
pub fn cekim_formu(app: &mut App, kod: bool) {
    let mut f = Form::yeni(Tur::Ac);
    if kod && let Ok(k) = VeriAnahtari::yeni() {
        f.adim = Adim::KodGoster;
        f.hazir = Some(Box::new((
            Default::default(),
            k,
            Zeroizing::new("0RNK-K0D0-GERC-EKDE-G1XD-1RXX-0000".into()),
        )));
    }
    app.ayar.sifre = Some(f);
}
