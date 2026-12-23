// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
//! Açılıştaki parola ekranı. Şifreli veritabanı açılana kadar programın geri kalanı kurulmaz;
//! açılamazsa boş veritabanına düşülmez, ne olduğu ve yedekten dönme yolu gösterilir.
use super::*;
use crate::anahtar::{AnahtarDosyasi, Kdf, PAROLA_EN_AZ, VeriAnahtari, kod_duzelt};
use crate::db::{Db, Sonuc};
use crate::kasa_dosya::{self, Acilis, Sifre, YedekTuru};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use zeroize::Zeroizing;

/// 1.5.0'da tek parola vardır; adı ve kimliği sabittir.
pub const YONETICI: (i64, &str) = (1, "Yönetici");

/// Ayrı iş parçacığında süren uzun iş; ekran donmaz.
pub struct Is<T>(Receiver<T>);
impl<T: Send + 'static> Is<T> {
    pub fn baslat(ctx: &egui::Context, f: impl FnOnce() -> T + Send + 'static) -> Self {
        let (gonder, al) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = gonder.send(f());
            ctx.request_repaint();
        });
        Is(al)
    }
    /// Bitmediyse None; iş parçacığı çöktüyse Err.
    pub fn sonuc(&self) -> Option<Sonuc<T>> {
        match self.0.try_recv() {
            Ok(x) => Some(Ok(x)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err("İşlem beklenmedik biçimde durdu. Programı kapatıp yeniden açın; kayıtlarınız korunur.".into()))
            }
        }
    }
}

/// Yeni parola ile tekrarını denetler.
pub fn yeni_parola_denetle(yeni: &str, tekrar: &str) -> Sonuc<()> {
    if yeni.chars().count() < PAROLA_EN_AZ {
        Err(format!("Parola en az {PAROLA_EN_AZ} karakter olmalı."))
    } else if yeni != tekrar {
        Err("İki parola aynı değil.".into())
    } else {
        Ok(())
    }
}
/// Bir yedeği, alındığı günkü parola veya kurtarma koduyla açar.
pub fn yedek_anahtari(a: &AnahtarDosyasi, girilen: &str) -> Option<VeriAnahtari> {
    if kod_duzelt(girilen).is_some()
        && let Some(k) = a.kurtarma_ac(girilen)
    {
        return Some(k);
    }
    a.kullanicilar()
        .iter()
        .find_map(|(id, _)| a.parola_ac(*id, girilen))
}

/// Açılan veritabanı, anahtarları ve gösterilecek ileti.
pub struct Acilan {
    pub db: Db,
    pub sifre: Sifre,
    pub mesaj: String,
}
pub enum Hata {
    /// Kullanıcı düzeltebilir (yanlış parola gibi).
    Giris(String),
    /// Dosya açılamıyor.
    Dosya(String),
}
pub enum Cevap {
    Acildi(Box<Acilan>),
    KodDogru(VeriAnahtari),
    Hata(Hata),
}
fn dosyayi_ac(yol: &Path, a: AnahtarDosyasi, k: VeriAnahtari, mesaj: &str) -> Cevap {
    let ac = || -> Sonuc<Db> {
        let d = Db::ac(yol, Some(&k))?;
        d.yukle()?;
        Ok(d)
    };
    match ac() {
        Ok(db) => {
            kasa_dosya::temizle(yol, true);
            a.onar(&kasa_dosya::anahtar_yolu(yol));
            Cevap::Acildi(Box::new(Acilan {
                db,
                sifre: Some((a, k)),
                mesaj: mesaj.into(),
            }))
        }
        Err(e) => Cevap::Hata(Hata::Dosya(format!(
            "Parola doğru, ama veritabanı açılamadı: {e}"
        ))),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Adim {
    Giris,
    Kod,
    YeniParola,
    Sorun,
    /// Program başka bir pencerede açık.
    ZatenAcik,
}
pub struct Durum {
    yol: PathBuf,
    adim: Adim,
    dosya: AnahtarDosyasi,
    sorun: String,
    parola: Zeroizing<String>,
    kod: Zeroizing<String>,
    yeni: Zeroizing<String>,
    tekrar: Zeroizing<String>,
    anahtar: Option<VeriAnahtari>,
    /// Sorun ekranında seçilen şifreli yedek.
    yedek: Option<PathBuf>,
    hata: String,
    is: Option<Is<Cevap>>,
    odakla: bool,
}
impl Durum {
    /// Yalnızca `Sifreli` ve `Sorun` için ekran gerekir.
    pub fn yeni(yol: &Path, a: Acilis) -> Option<Self> {
        let (adim, dosya, sorun) = match a {
            Acilis::Sifreli(a) => (Adim::Giris, a, String::new()),
            Acilis::Sorun(s) => (Adim::Sorun, Default::default(), s),
            Acilis::Yeni | Acilis::Duz => return None,
        };
        Some(Durum {
            yol: yol.into(),
            adim,
            dosya,
            sorun,
            parola: Default::default(),
            kod: Default::default(),
            yeni: Default::default(),
            tekrar: Default::default(),
            anahtar: None,
            yedek: None,
            hata: String::new(),
            is: None,
            odakla: true,
        })
    }
    pub fn zaten_acik(yol: &Path) -> Self {
        let mut d = Durum::yeni(yol, Acilis::Sorun(String::new())).expect("sorun ekranı");
        d.adim = Adim::ZatenAcik;
        d
    }
    pub fn yol(&self) -> PathBuf {
        self.yol.clone()
    }
    #[cfg(test)]
    pub fn kod_ekrani(&mut self) {
        self.git(Adim::Kod);
    }
    #[cfg(test)]
    pub fn yeni_parola_mi(&self) -> bool {
        self.adim == Adim::YeniParola
    }
    #[cfg(test)]
    pub fn hata(&self) -> &str {
        &self.hata
    }
    pub fn mesgul(&self) -> bool {
        self.is.is_some()
    }
    fn git(&mut self, a: Adim) {
        self.adim = a;
        self.hata.clear();
        self.odakla = true;
    }
    fn cevap(&mut self, c: Cevap) -> Option<Acilan> {
        match c {
            Cevap::Acildi(a) => return Some(*a),
            Cevap::KodDogru(k) => {
                self.anahtar = Some(k);
                self.kod = Default::default();
                self.git(Adim::YeniParola);
            }
            Cevap::Hata(Hata::Giris(e)) => {
                self.parola = Default::default();
                self.hata = e;
                self.odakla = true;
            }
            Cevap::Hata(Hata::Dosya(e)) => {
                self.sorun = e;
                self.yedek = None;
                self.parola = Default::default();
                self.git(Adim::Sorun);
            }
        }
        None
    }
}

/// Kilit ekranını çizer; veritabanı açılınca onu döndürür.
pub fn goster(d: &mut Durum, ui: &mut Ui) -> Option<Acilan> {
    let ctx = ui.ctx().clone();
    if let Some(r) = d.is.as_ref().and_then(Is::sonuc) {
        d.is = None;
        let c = r.unwrap_or_else(|e| Cevap::Hata(Hata::Giris(e)));
        if let Some(a) = d.cevap(c) {
            return Some(a);
        }
    }
    let mesgul = d.mesgul();
    let mut onay = false; // birincil düğme veya Enter
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(palet().menu))
        .show(ui, |ui| {
            let ust = (ui.available_height() * 0.16).max(16.0);
            ui.vertical_centered(|ui| {
                ui.add_space(ust);
                ui.label(
                    RichText::new("Masat")
                        .size(34.0)
                        .family(kalin())
                        .color(egui::Color32::WHITE),
                );
                ui.add_space(14.0);
                egui::Frame::new()
                    .fill(palet().pencere)
                    .corner_radius(10)
                    .inner_margin(24)
                    .show(ui, |ui| {
                        ui.set_width(if d.adim == Adim::Sorun { 560.0 } else { 360.0 });
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.add_enabled_ui(!mesgul, |ui| match d.adim {
                                Adim::Giris => onay = giris(d, ui),
                                Adim::Kod => onay = kod(d, ui),
                                Adim::YeniParola => onay = yeni_parola(d, ui),
                                Adim::Sorun => onay = sorun(d, ui),
                                Adim::ZatenAcik => {
                                    alt_baslik(ui, "Masat zaten açık");
                                    ui.label("Program başka bir pencerede çalışıyor. Kayıtlarınız karışmasın diye aynı anda yalnızca bir pencere açılabilir. Açık olan pencereyi kullanın.");
                                    ui.add_space(8.0);
                                    if ui.add(birincil("Bu pencereyi kapat")).clicked() {
                                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                }
                            });
                            if mesgul {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label("Açılıyor…");
                                });
                            } else if !d.hata.is_empty() {
                                ui.label(RichText::new(&d.hata).color(palet().kirmizi));
                            }
                        });
                    });
            });
        });
    if onay && !mesgul {
        d.hata.clear();
        uygula(d, &ctx);
    }
    None
}
/// Parola alanı; ekran açılınca odağı alır, Enter ile onaylanır.
fn alan(ui: &mut Ui, etiket: &str, s: &mut String, odakla: bool) -> bool {
    ui.label(RichText::new(etiket).color(palet().soluk));
    let r = parola_alani(ui, s, 270.0);
    if odakla {
        r.request_focus();
    }
    r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}
fn giris(d: &mut Durum, ui: &mut Ui) -> bool {
    alt_baslik(ui, "Parolanızı girin");
    let odakla = std::mem::take(&mut d.odakla);
    let mut onay = alan(ui, "Parola", &mut d.parola, odakla);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        onay |= ui.add(birincil("Aç")).clicked();
        if ui.button("Parolamı unuttum").clicked() {
            d.git(Adim::Kod);
        }
    });
    onay
}
fn kod(d: &mut Durum, ui: &mut Ui) -> bool {
    alt_baslik(ui, "Kurtarma kodu");
    ui.label("Şifrelemeyi açarken verilen 28 karakterlik kodu yazın. Tireleri yazmanız gerekmez.");
    let r = metin(ui, &mut d.kod, 340.0, "XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX");
    if std::mem::take(&mut d.odakla) {
        r.request_focus();
    }
    let mut onay = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        onay |= ui.add(birincil("Devam")).clicked();
        if ui.button("Geri").clicked() {
            d.git(Adim::Giris);
        }
    });
    onay
}
fn yeni_parola(d: &mut Durum, ui: &mut Ui) -> bool {
    alt_baslik(ui, "Yeni parola belirleyin");
    ui.label("Kurtarma kodunuz doğru. Kod geçerli kalır; yeni parolanızı yazın.");
    let odakla = std::mem::take(&mut d.odakla);
    alan(ui, "Yeni parola (en az 8 karakter)", &mut d.yeni, odakla);
    let mut onay = alan(ui, "Yeni parola, tekrar", &mut d.tekrar, false);
    ui.add_space(8.0);
    onay |= ui.add(birincil("Kaydet ve aç")).clicked();
    onay
}
fn sorun(d: &mut Durum, ui: &mut Ui) -> bool {
    alt_baslik(ui, "Veritabanı açılamadı");
    ui.label(RichText::new(&d.sorun).color(palet().kirmizi));
    ui.label("Dosyalarınız silinmedi ve boş bir veritabanı oluşturulmadı. Aşağıdaki yedeklerden birine dönebilirsiniz; şimdiki dosyalar Yedekler klasöründe saklanır. USB bellekteki bir yedeği kullanmak için önce Yedekler klasörüne kopyalayın.");
    ui.horizontal(|ui| {
        if ui.button("Veri klasörünü aç").clicked() {
            ac(&veri_dir());
        }
        if ui.button("Yeniden dene").clicked() {
            match Durum::yeni(&d.yol, kasa_dosya::baslangic(&d.yol)) {
                Some(y) => *d = y,
                None => d.hata = "Programı kapatıp yeniden açın.".into(),
            }
        }
    });
    ui.add_space(8.0);
    if let Some(p) = d.yedek.clone() {
        ui.label(format!(
            "{} şifreli. Yedeğin alındığı günkü parolayı veya kurtarma kodunu yazın.",
            ayarlar::dosya_adi_metni(&p)
        ));
        let odakla = std::mem::take(&mut d.odakla);
        let mut onay = alan(ui, "Yedeğin parolası", &mut d.parola, odakla);
        ui.horizontal(|ui| {
            onay |= ui.add(birincil("Bu yedeğe dön")).clicked();
            if ui.button("Başka yedek seç").clicked() {
                d.yedek = None;
                d.hata.clear();
            }
        });
        return onay;
    }
    let mut sec = None;
    egui::ScrollArea::vertical()
        .max_height(200.0)
        .show(ui, |ui| {
            let liste = ayarlar::yedekler(&d.yol);
            if liste.is_empty() {
                ui.label(RichText::new("Yedekler klasöründe yedek yok.").color(palet().soluk));
            }
            for p in liste.into_iter().take(50) {
                ui.horizontal(|ui| {
                    if ui.small_button("Bu yedeğe dön").clicked() {
                        sec = Some(p.clone());
                    }
                    ui.label(ayarlar::dosya_adi_metni(&p));
                });
            }
        });
    let Some(p) = sec else { return false };
    d.hata.clear();
    match kasa_dosya::yedek_oku(&p) {
        Err(e) => d.hata = e,
        Ok(t) => {
            d.odakla = true;
            d.yedek = Some(p);
            return matches!(t, YedekTuru::Duz);
        }
    }
    false
}

/// Birincil düğmenin işini iş parçacığında başlatır.
fn uygula(d: &mut Durum, ctx: &egui::Context) {
    let (yol, dosya) = (d.yol.clone(), d.dosya.clone());
    let yanlis = |s: &str| Cevap::Hata(Hata::Giris(s.into()));
    match d.adim {
        Adim::Giris => {
            let p = d.parola.clone();
            d.is = Some(Is::baslat(ctx, move || {
                match dosya.parola_ac(YONETICI.0, &p) {
                    Some(k) => dosyayi_ac(&yol, dosya, k, ""),
                    None => yanlis("Parola yanlış."),
                }
            }));
        }
        Adim::Kod => {
            if kod_duzelt(&d.kod).is_none() {
                d.hata = "Kodda yazım hatası var. Her karakteri kontrol edin.".into();
                return;
            }
            let kod = d.kod.clone();
            d.is = Some(Is::baslat(ctx, move || match dosya.kurtarma_ac(&kod) {
                Some(k) => Cevap::KodDogru(k),
                None => yanlis("Bu kod geçerli değil. Daha yeni bir kod almış olabilirsiniz."),
            }));
        }
        Adim::YeniParola => {
            if let Err(e) = yeni_parola_denetle(&d.yeni, &d.tekrar) {
                d.hata = e;
                return;
            }
            let Some(k) = d.anahtar.clone() else { return };
            let p = d.yeni.clone();
            d.is = Some(Is::baslat(ctx, move || {
                let mut a = dosya;
                match a
                    .parola_yaz(YONETICI.0, YONETICI.1, &p, &k, Kdf::GUCLU)
                    .and_then(|_| a.kaydet(&kasa_dosya::anahtar_yolu(&yol)))
                {
                    Ok(_) => dosyayi_ac(&yol, a, k, "Yeni parolanız kaydedildi."),
                    Err(e) => Cevap::Hata(Hata::Giris(e)),
                }
            }));
        }
        Adim::ZatenAcik => {}
        Adim::Sorun => {
            let Some(p) = d.yedek.clone() else { return };
            let parola = d.parola.clone();
            d.is = Some(Is::baslat(ctx, move || yedekten(&yol, &p, &parola)));
        }
    }
}
pub fn yedekten(yol: &Path, p: &Path, parola: &str) -> Cevap {
    let anahtar = match kasa_dosya::yedek_oku(p) {
        Err(e) => return Cevap::Hata(Hata::Giris(e)),
        Ok(YedekTuru::Duz) => None,
        Ok(YedekTuru::Sifreli(a)) => match yedek_anahtari(&a, parola) {
            Some(k) => {
                // Yalnız anahtar dosyası kaybolduysa kayıtlar günceldir; eski yedeğe dönülmez.
                // Okunabilen bir anahtar dosyasının üzerine yazılmaz: parolası daha yeni olabilir.
                let kayip = AnahtarDosyasi::oku(&kasa_dosya::anahtar_yolu(yol)).is_err();
                if kayip
                    && Db::yedek_denetle(yol, Some(&k)).is_ok()
                    && Db::ac(yol, Some(&k)).and_then(|d| d.yukle()).is_ok()
                    && a.kaydet(&kasa_dosya::anahtar_yolu(yol)).is_ok()
                {
                    return dosyayi_ac(
                        yol,
                        a,
                        k,
                        "Kaybolan anahtar bu yedekten alındı. Kayıtlarınız güncel halleriyle duruyor, yedekteki eski hallerine dönülmedi. Yedeğin parolası geçerli.",
                    );
                }
                Some(k)
            }
            None => return Cevap::Hata(Hata::Giris("Yedeğin parolası yanlış.".into())),
        },
    };
    let don = || -> Sonuc<Acilan> {
        let guvenlik = ayarlar::yedek_yolu(yol, "_acilamayan", false)?;
        let mut db = Db::gecici()?;
        let sifre = kasa_dosya::geri_yukle(&mut db, yol, p, &guvenlik, anahtar.as_ref(), &None)?;
        let mesaj = if sifre.is_some() {
            "Yedek geri yüklendi. Bundan sonra bu yedeğin parolası geçerli."
        } else {
            "Yedek geri yüklendi. Bu yedek şifresizdi; şifrelemeyi Ayarlar'dan yeniden açabilirsiniz."
        };
        Ok(Acilan {
            db,
            sifre,
            mesaj: mesaj.into(),
        })
    };
    match don() {
        Ok(a) => Cevap::Acildi(Box::new(a)),
        Err(e) => Cevap::Hata(Hata::Giris(e)),
    }
}

/// Ekran görüntüsü kipi için örnek kilit ekranı.
#[cfg(debug_assertions)]
pub fn cekim(ad: &str) -> Option<Durum> {
    if ad == "22_zaten_acik" {
        return Some(Durum::zaten_acik(&veri_dir().join("masat.db")));
    }
    let a = if ad == "21_acilamadi" {
        Acilis::Sorun(
            "Veritabanı şifreli veya bozuk. Anahtar dosyası (masat.anahtar) bulunamadı veya bozuk."
                .into(),
        )
    } else {
        Acilis::Sifreli(Default::default())
    };
    Durum::yeni(&veri_dir().join("masat.db"), a)
}
