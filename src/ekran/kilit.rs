// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
//! Açılıştaki giriş ekranı; kullanıcı ekranı kilitlediğinde de bu gelir. Şifreli veritabanı açılana kadar programın geri kalanı kurulmaz;
//! açılamazsa boş veritabanına düşülmez, ne olduğu ve yedekten dönme yolu gösterilir.
use super::*;
use crate::anahtar::{AnahtarDosyasi, Kdf, PAROLA_EN_AZ, VeriAnahtari, kod_duzelt};
use crate::db::{Db, Sonuc};
use crate::kasa_dosya::{self, Acilis, Sifre, YedekTuru};
use crate::yetki;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use zeroize::Zeroizing;

/// Kullanıcı tanımlı değilken tek parolanın sahibi; kullanıcılar açılınca ilk yönetici olur.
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
    /// Parola doğru, ama yöneticinin koyduğu geçici parola; kişi kendi parolasını koymalı.
    Degismeli(Box<Acilan>),
    IlkParolaOlmadi(Box<Acilan>, String),
    /// Kurtarma kodu doğru; parolası yenilenebilecek yöneticiler.
    KodDogru(VeriAnahtari, Vec<(i64, String)>),
    /// Veritabanı hazır, ama kimin girdiği belli değil: giriş ekranı gösterilir.
    Giris(AnahtarDosyasi, String),
    Hata(Hata),
}
/// Veritabanını açar ve okur; önceki değişimden kalan artıkları temizler.
fn dosyayi_ac(yol: &Path, a: &AnahtarDosyasi, k: &VeriAnahtari) -> Result<Db, Cevap> {
    let d = Db::ac(yol, Some(k))
        .and_then(|d| d.yukle().map(|_| d))
        .map_err(|e| {
            Cevap::Hata(Hata::Dosya(format!(
                "Parola doğru, ama veritabanı açılamadı: {e}"
            )))
        })?;
    kasa_dosya::temizle(yol, true);
    a.onar(&kasa_dosya::anahtar_yolu(yol));
    Ok(d)
}
/// Parolası doğrulanan kişinin oturumuyla açar.
fn girisle(yol: &Path, a: AnahtarDosyasi, k: VeriAnahtari, kim: i64) -> Cevap {
    let mut db = match dosyayi_ac(yol, &a, &k) {
        Ok(d) => d,
        Err(c) => return c,
    };
    let degismeli = match db.giris(kim) {
        Ok(d) => d,
        Err(e) => return Cevap::Hata(Hata::Giris(e)),
    };
    if !degismeli {
        let _ = db.olay("Giriş", "");
    }
    let acilan = Box::new(Acilan {
        db,
        sifre: Some((a, k)),
        mesaj: String::new(),
    });
    if degismeli {
        Cevap::Degismeli(acilan)
    } else {
        Cevap::Acildi(acilan)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Adim {
    Giris,
    Kod,
    YeniParola,
    /// Geçici parolayla girildi.
    IlkParola,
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
    /// Giriş yapan veya parolası yenilenecek kullanıcı.
    kim: i64,
    yoneticiler: Vec<(i64, String)>,
    /// Geçici parolayla açılan veritabanı; yeni parola konunca verilir.
    ilk: Option<Box<Acilan>>,
    /// Giriş ekranının üstünde görünen bilgi.
    mesaj: String,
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
        let kim = dosya.kullanicilar().first().map_or(YONETICI.0, |k| k.0);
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
            kim,
            yoneticiler: vec![],
            ilk: None,
            mesaj: String::new(),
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
    /// Program açıkken kilitlenince veya oturum kapanınca gelen giriş ekranı.
    pub fn giris(yol: &Path, a: AnahtarDosyasi, kim: Option<i64>, mesaj: &str) -> Self {
        let mut d = Durum::yeni(yol, Acilis::Sifreli(a)).expect("giriş ekranı");
        if let Some(k) = kim {
            d.kim = k;
        }
        d.mesaj = mesaj.into();
        d
    }
    #[cfg(test)]
    pub fn mesaj(&self) -> &str {
        &self.mesaj
    }
    #[cfg(test)]
    pub fn sorun_goster(&mut self, e: &str) {
        self.cevap(Cevap::Hata(Hata::Dosya(e.into())));
    }
    #[cfg(test)]
    pub fn sec(&mut self, kim: i64) {
        self.kim = kim;
    }
    #[cfg(test)]
    pub fn temizle_parolalar(&mut self) {
        self.yeni = Default::default();
        self.tekrar = Default::default();
        self.hata.clear();
        self.odakla = true;
    }
    #[cfg(test)]
    pub fn ilk_parola_mi(&self) -> bool {
        self.adim == Adim::IlkParola
    }
    /// Veritabanı açılamadı; yedeğe dönülebilir.
    pub fn sorunlu(&self) -> bool {
        self.adim == Adim::Sorun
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
            Cevap::Degismeli(a) => {
                self.ilk = Some(a);
                self.yeni = Default::default();
                self.tekrar = Default::default();
                self.git(Adim::IlkParola);
            }
            Cevap::IlkParolaOlmadi(a, e) => {
                self.ilk = Some(a);
                self.hata = e;
                self.odakla = true;
            }
            Cevap::Giris(a, m) => *self = Durum::giris(&self.yol, a, None, &m),
            Cevap::KodDogru(k, y) => {
                self.kim = y.first().map_or(YONETICI.0, |k| k.0);
                self.yoneticiler = y;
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
                                Adim::IlkParola => onay = ilk_parola(d, ui),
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
    if !d.mesaj.is_empty() {
        ui.label(RichText::new(&d.mesaj).color(palet().yesil));
        ui.add_space(6.0);
    }
    let kisiler = d.dosya.kullanicilar();
    if kisiler.len() > 1 {
        alt_baslik(ui, "Kim giriyor?");
        if kisi_sec(ui, &kisiler, &mut d.kim) {
            d.parola = Default::default();
            d.hata.clear();
            d.odakla = true;
        }
        ui.add_space(8.0);
    } else {
        alt_baslik(ui, "Parolanızı girin");
    }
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
/// Tıklanabilir ad listesi; seçim değişince true.
fn kisi_sec(ui: &mut Ui, kisiler: &[(i64, String)], kim: &mut i64) -> bool {
    let mut degisti = false;
    egui::ScrollArea::vertical()
        .max_height(190.0)
        .show(ui, |ui| {
            for (id, ad) in kisiler {
                let p = palet();
                if menu_dugmesi(
                    ui,
                    ad,
                    *id == *kim,
                    (p.ink, p.ink),
                    (p.zemin_2, p.secim),
                    egui::vec2(ui.available_width() - 12.0, 32.0),
                ) {
                    *kim = *id;
                    degisti = true;
                }
            }
        });
    degisti
}
fn ilk_parola(d: &mut Durum, ui: &mut Ui) -> bool {
    alt_baslik(ui, "Kendi parolanızı belirleyin");
    ui.label("Girdiğiniz parolayı yöneticiniz koydu. Devam etmek için yalnız sizin bileceğiniz bir parola yazın.");
    let odakla = std::mem::take(&mut d.odakla);
    alan(ui, "Yeni parola (en az 8 karakter)", &mut d.yeni, odakla);
    let mut onay = alan(ui, "Yeni parola, tekrar", &mut d.tekrar, false);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        onay |= ui.add(birincil("Kaydet ve gir")).clicked();
        if ui.button("Vazgeç").clicked() {
            d.ilk = None;
            d.parola = Default::default();
            d.git(Adim::Giris);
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
    if d.yoneticiler.len() > 1 {
        ui.label(RichText::new("Hangi yöneticinin parolası yenilensin?").color(palet().soluk));
        d.odakla |= kisi_sec(ui, &d.yoneticiler, &mut d.kim);
    } else if let Some((_, ad)) = d.yoneticiler.first() {
        ui.label(format!("Kullanıcı: {ad}"));
    }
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
            let (p, kim) = (d.parola.clone(), d.kim);
            d.is = Some(Is::baslat(ctx, move || match dosya.parola_ac(kim, &p) {
                Some(k) => girisle(&yol, dosya, k, kim),
                None => yanlis("Parola yanlış."),
            }));
        }
        Adim::IlkParola => {
            let denet = if *d.yeni == *d.parola {
                Err("Yöneticinin koyduğundan farklı bir parola yazın.".into())
            } else {
                yeni_parola_denetle(&d.yeni, &d.tekrar)
            };
            if let Err(e) = denet {
                d.hata = e;
                return;
            }
            let Some(mut ilk) = d.ilk.take() else { return };
            let p = d.yeni.clone();
            d.is = Some(Is::baslat(ctx, move || {
                let r = match (&ilk.db.oturum, &mut ilk.sifre) {
                    (Some(o), Some((a, k))) => yetki::parola_yenile(
                        &ilk.db,
                        a,
                        &yol,
                        o.kullanici_id,
                        &o.ad,
                        &p,
                        k,
                        Kdf::GUCLU,
                    ),
                    _ => Err("Oturum açık değil.".into()),
                };
                match r {
                    Ok(()) => {
                        let _ = ilk.db.olay("Giriş", "");
                        ilk.mesaj = "Yeni parolanız kaydedildi.".into();
                        Cevap::Acildi(ilk)
                    }
                    Err(e) => Cevap::IlkParolaOlmadi(ilk, e),
                }
            }));
        }
        Adim::Kod => {
            if kod_duzelt(&d.kod).is_none() {
                d.hata = "Kodda yazım hatası var. Her karakteri kontrol edin.".into();
                return;
            }
            let kod = d.kod.clone();
            d.is = Some(Is::baslat(ctx, move || {
                let Some(k) = dosya.kurtarma_ac(&kod) else {
                    return yanlis("Bu kod geçerli değil. Daha yeni bir kod almış olabilirsiniz.");
                };
                match dosyayi_ac(&yol, &dosya, &k) {
                    Ok(db) => match yetki::kurtarilabilir(&db) {
                        Ok(y) => Cevap::KodDogru(k, y),
                        Err(e) => Cevap::Hata(Hata::Dosya(e)),
                    },
                    Err(c) => c,
                }
            }));
        }
        Adim::YeniParola => {
            if let Err(e) = yeni_parola_denetle(&d.yeni, &d.tekrar) {
                d.hata = e;
                return;
            }
            let Some(k) = d.anahtar.clone() else { return };
            let (p, kim) = (d.yeni.clone(), d.kim);
            d.is = Some(Is::baslat(ctx, move || {
                let mut a = dosya;
                let mut db = match dosyayi_ac(&yol, &a, &k) {
                    Ok(d) => d,
                    Err(c) => return c,
                };
                match yetki::kurtar(&mut db, &mut a, &yol, kim, &p, &k, Kdf::GUCLU) {
                    Ok(()) => Cevap::Acildi(Box::new(Acilan {
                        db,
                        sifre: Some((a, k)),
                        mesaj: "Yeni parolanız kaydedildi.".into(),
                    })),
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
/// Yedeğin parolası kimin olduğunu söylemez: kullanıcı tanımlıysa giriş ekranına geçilir.
fn gir_veya_sor(yol: &Path, a: AnahtarDosyasi, k: VeriAnahtari, mesaj: &str) -> Cevap {
    let db = match dosyayi_ac(yol, &a, &k) {
        Ok(d) => d,
        Err(c) => return c,
    };
    if db.kullanici_var().unwrap_or(true) {
        return Cevap::Giris(a, mesaj.into());
    }
    Cevap::Acildi(Box::new(Acilan {
        db,
        sifre: Some((a, k)),
        mesaj: mesaj.into(),
    }))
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
                if kayip && Db::yeni_surum_mu(yol, Some(&k)) {
                    return Cevap::Hata(Hata::Giris(
                        "Kayıtlarınız duruyor, ama daha yeni bir Masat sürümüyle kaydedilmiş; yedeğe dönülmedi. Programı güncelleyip yeniden deneyin.".into(),
                    ));
                }
                let guncel = if kayip && Db::yedek_denetle(yol, Some(&k)).is_ok() {
                    match Db::ac(yol, Some(&k)).and_then(|d| d.yukle().map(|_| d)) {
                        Ok(d) => Some(d),
                        // Kayıtlar sağlam; geçici bir engel yüzünden eski yedeğe dönülmez.
                        Err(e) => {
                            return Cevap::Hata(Hata::Giris(format!(
                                "Kayıtlarınız sağlam görünüyor, ama veritabanı açılamadı: {e} Yedeğe dönülmedi. Biraz bekleyip yeniden deneyin."
                            )));
                        }
                    }
                } else {
                    None
                };
                if let Some(db) = &guncel {
                    // Eski yedekte şimdiki yöneticilerin hiçbiri yoksa kimse giremezdi.
                    let yuvalar = a.kullanicilar();
                    let girebilir = db.kullanici_var().is_ok_and(|var| !var)
                        || yetki::kurtarilabilir(db)
                            .is_ok_and(|y| y.iter().any(|y| yuvalar.iter().any(|k| k.0 == y.0)));
                    if !girebilir {
                        return Cevap::Hata(Hata::Giris(
                            "Bu yedekte şimdiki yöneticilerin parolası yok. Kayıtlarınız duruyor; daha yeni bir yedek seçin.".into(),
                        ));
                    }
                }
                if guncel.is_some() {
                    drop(guncel);
                    let ay = kasa_dosya::anahtar_yolu(yol);
                    // İki eşten biri yazıldıysa anahtar kurtulmuştur; öteki sonraki açılışta onarılır.
                    if let Err(e) = a.kaydet(&ay)
                        && AnahtarDosyasi::oku(&ay).is_err()
                    {
                        return Cevap::Hata(Hata::Giris(format!(
                            "{e}. Kayıtlarınız güncel halleriyle duruyor, yedeğe dönülmedi. Biraz bekleyip yeniden deneyin."
                        )));
                    }
                    return gir_veya_sor(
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
        let mesaj = if db.kullanici_var()? {
            "Yedek geri yüklendi. Kullanıcılar ve parolaları bu yedekteki halleridir; giriş yapın."
        } else if sifre.is_some() {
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
        Ok(Acilan {
            db,
            sifre: Some((a, _)),
            mesaj,
        }) if db.kullanici_var().unwrap_or(true) => Cevap::Giris(a, mesaj),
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
    if ad == "23_giris" {
        let mut a = AnahtarDosyasi::default();
        let (k, kdf) = (
            VeriAnahtari::yeni().ok()?,
            Kdf {
                kib: 64,
                tur: 1,
                is: 1,
            },
        );
        for (i, ad) in ["Ahmet", "Zeynep (muhasebe)", "Tezgâh"].iter().enumerate() {
            a.parola_yaz(i as i64 + 1, ad, "örnek parola", &k, kdf)
                .ok()?;
        }
        return Some(Durum::giris(&veri_dir().join("masat.db"), a, Some(3), ""));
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
