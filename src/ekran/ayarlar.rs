// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
use super::*;
use crate::db::Firma;
use crate::kasa_dosya::{self, YedekTuru};
use crate::yetki::Yetki;
use crate::{App, Onay};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Durum {
    f: Firma,
    /// Açık şifreleme veya geri yükleme penceresi.
    pub sifre: Option<sifre::Form>,
    /// Şifresiz yedeklerin listesi; her karede dosyalar yeniden okunmasın diye tutulur.
    duz: Option<Vec<PathBuf>>,
}
impl Durum {
    pub fn acik(&self) -> bool {
        self.sifre.is_some()
    }
    pub fn firma_yukle(&mut self, f: &Firma) {
        self.f = f.clone();
        self.duz = None;
    }
}

/// Yedekler klasörü veritabanının yanındadır.
fn yedek_dir(yol: &Path) -> PathBuf {
    yol.with_file_name("Yedekler")
}
/// Yeni yedeğin yolu; klasörü de hazırlar. Şifreli yedekler `.masat` uzantılıdır.
pub fn yedek_yolu(yol: &Path, ek: &str, sifreli: bool) -> crate::db::Sonuc<PathBuf> {
    std::fs::create_dir_all(yedek_dir(yol))
        .map_err(|e| format!("Yedekler klasörü oluşturulamadı: {e}"))?;
    let s = simdi() + 3 * 3600;
    let g = gunden((s / 86400) as i64);
    Ok(yedek_dir(yol).join(format!(
        "masat_{}_{:02}{:02}{:02}{ek}.{}",
        g,
        (s % 86400) / 3600,
        (s % 3600) / 60,
        s % 60,
        if sifreli { "masat" } else { "db" }
    )))
}
pub fn dosya_adi_metni(p: &Path) -> String {
    p.file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}
/// Yedekler klasöründeki şifrelenmemiş yedekler.
fn duz_yedekler(yol: &Path) -> Vec<PathBuf> {
    yedekler(yol)
        .into_iter()
        .filter(|p| matches!(kasa_dosya::yedek_oku(p), Ok(YedekTuru::Duz)))
        .collect()
}
pub fn duz_yedekleri_sil(app: &mut App, liste: &[PathBuf]) {
    let kalan = liste
        .iter()
        .filter(|p| {
            // Açılamayan veritabanının yanında saklanan günlük de kayıt içerir.
            for ek in ["-wal", "-journal"] {
                let _ = std::fs::remove_file(crate::anahtar::ekli(p, ek));
            }
            std::fs::remove_file(p).is_err()
        })
        .count();
    app.ayar.duz = None;
    let _ = app.db.olay(
        "Şifresiz yedekler silindi",
        &format!("{} dosya", liste.len() - kalan),
    );
    if kalan > 0 {
        app.hata(&format!("{kalan} yedek silinemedi."));
    } else {
        app.bilgi("Şifresiz yedekler silindi. USB bellekteki kopyaları da silmeyi unutmayın.");
    }
}
pub fn yedekler(yol: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(yedek_dir(yol))
        .map(|d| {
            d.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|e| e == "db" || e == "masat"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v.reverse();
    v
}

/// Lisans metinleri programın içindedir; program tek dosya olarak verilse de yanında gider.
pub const LISANS: &str = include_str!("../../LICENSE");
pub const UCUNCU_TARAF: &str = include_str!("../../UCUNCU-TARAF-LISANSLAR.md");
/// Metni veri klasörüne yazıp varsayılan metin programında açar.
fn lisans_ac(app: &mut App, ad: &str, metin: &str) {
    let p = veri_dir().join(ad);
    match std::fs::write(&p, metin) {
        Ok(_) => {
            app.bilgi(&format!("Lisans metni açılıyor: {}", p.display()));
            ac(&p);
        }
        Err(e) => app.hata(&format!("Lisans metni yazılamadı: {e}")),
    }
}

/// Sürüm, telif, lisans ve proje sayfası. Tıklanan lisans düğmesini döndürür (7 GPL, 8 üçüncü taraf, 0 yok).
fn hakkinda_icerik(ui: &mut Ui) -> i32 {
    let mut islem = 0;
    ui.label(
        RichText::new(format!(
            "Masat ön muhasebe, sürüm {}",
            env!("CARGO_PKG_VERSION")
        ))
        .family(kalin()),
    );
    ui.label(RichText::new("Çevrimdışı çalışır; verileriniz yalnızca bu bilgisayarda tutulur. Üretilen PDF faturalar bilgi amaçlıdır, e-Fatura / e-Arşiv yerine geçmez.").color(palet().soluk));
    ui.label(RichText::new("Telif hakkı © 2026 dinler03. Bu program özgür yazılımdır; GNU Genel Kamu Lisansı (GPL) sürüm 3 veya sonraki bir sürümü koşullarıyla dağıtabilir ve değiştirebilirsiniz. Hiçbir garanti verilmez.").small().color(palet().soluk));
    ui.add_space(4.0);
    ui.label("Kaynak kod, yeni sürümler ve hata bildirimi:");
    ui.hyperlink_to(
        RichText::new("github.com/dinler03/masat")
            .family(kalin())
            .color(palet().baslik)
            .underline(),
        env!("CARGO_PKG_REPOSITORY"),
    )
    .on_hover_text("Tarayıcıda açar");
    ui.horizontal(|ui| {
        if ui.button("Proje sayfasını aç").clicked() {
            ui.ctx()
                .open_url(egui::OpenUrl::new_tab(env!("CARGO_PKG_REPOSITORY")));
        }
        if ui.button("Lisans (GPL)").clicked() {
            islem = 7;
        }
        if ui.button("Üçüncü taraf lisansları").clicked() {
            islem = 8;
        }
    });
    islem
}
fn lisans_goster(app: &mut App, islem: i32) {
    match islem {
        7 => lisans_ac(app, "LISANS.txt", LISANS),
        8 => lisans_ac(app, "UCUNCU-TARAF-LISANSLAR.txt", UCUNCU_TARAF),
        _ => {}
    }
}
/// Sol menüdeki "Hakkında" düğmesinin penceresi.
pub fn hakkinda(app: &mut App, ctx: &egui::Context) {
    if !app.hakkinda {
        return;
    }
    let mut islem = 0;
    let kapat = pencere(ctx, "hakkinda", "Hakkında", 460.0, |ui| {
        islem = hakkinda_icerik(ui);
        ui.add_space(10.0);
        ui.add(birincil("Kapat")).clicked()
    });
    lisans_goster(app, islem);
    app.hakkinda = !kapat;
}

pub fn goster(app: &mut App, ui: &mut Ui) {
    if kullanicilar::goster(app, ui) {
        return;
    }
    baslik(ui, "Ayarlar", |_| {});
    let mut islem = 0;
    let mut vade_takibi = app.v.ayar.vade_takibi;
    let mut koyu_tema = app.v.ayar.koyu_tema;
    let mut geri: Option<PathBuf> = None;
    let mut sifre_formu = None;
    let sifreli = app.sifre.is_some();
    let coklu = app.db.oturum.is_some();
    let (sifre_yonetir, geri_yukler) = (
        app.yapabilir(Yetki::SifreYonet),
        app.yapabilir(Yetki::GeriYukle),
    );
    let mut kilit_dk = app.v.ayar.kilit_dk;
    let duz = if sifreli && sifre_yonetir {
        app.ayar
            .duz
            .get_or_insert_with(|| duz_yedekler(&app.yol))
            .clone()
    } else {
        app.ayar.duz = None;
        vec![]
    };
    egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
        ui.set_max_width(ui.available_width() - 14.0); // kaydırma çubuğu yazıların üstüne gelmesin
        ui.columns(2, |c| {
            let ui = &mut c[0];
            alt_baslik(ui, "Firma bilgileri");
            ui.label(RichText::new("Fatura, makbuz ve raporların üst bilgisinde görünür.").color(palet().soluk));
            ui.add_space(4.0);
            let f = &mut app.ayar.f;
            form_izgara(ui, "firma", |ui| {
                satir(ui, "Unvan", |ui| { metin(ui, &mut f.unvan, 320.0, "Örnek Et Ürünleri Ltd. Şti."); });
                satir(ui, "VKN / TCKN", |ui| { bicimli(ui, &mut f.vkn, 160.0, "", rakam_bicimi); });
                satir(ui, "Vergi dairesi", |ui| { metin(ui, &mut f.vd, 220.0, ""); });
                satir(ui, "Adres", |ui| { ui.add(egui::TextEdit::multiline(&mut f.adres).desired_width(320.0).desired_rows(2)); });
                satir(ui, "Telefon", |ui| { bicimli(ui, &mut f.tel, 180.0, "0232 000 00 00", telefon_bicimi); });
                satir(ui, "E-posta", |ui| { metin(ui, &mut f.eposta, 240.0, ""); });
                satir(ui, "IBAN", |ui| { bicimli(ui, &mut f.iban, 280.0, "Faturanın altında yazar", iban_bicimi); });
                satir(ui, "Logo (JPEG)", |ui| {
                    ui.vertical(|ui| {
                        metin(ui, &mut f.logo, 320.0, "Dosyanın tam yolu, örn. /home/ad/logo.jpg");
                        let l = f.logo.trim();
                        if !l.is_empty() {
                            let ok = std::fs::read(l).is_ok_and(|b| b.starts_with(&[0xFF, 0xD8]));
                            ui.label(RichText::new(if ok { "Logo bulundu." } else { "Dosya bulunamadı veya JPEG değil." }).small().color(if ok { palet().yesil } else { palet().kirmizi }));
                        }
                    });
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| { if ui.add(birincil("Firma bilgilerini kaydet")).clicked() { islem = 1; } });

            ui.add_space(20.0);
            alt_baslik(ui, "Hakkında");
            let h = hakkinda_icerik(ui);
            if h > 0 {
                islem = h;
            }

            let ui = &mut c[1];
            alt_baslik(ui, "Genel ayarlar");
            ui.horizontal(|ui| {
                ui.label("Tema");
                let a = ui.radio_value(&mut koyu_tema, false, "Aydınlık").changed();
                let k = ui.radio_value(&mut koyu_tema, true, "Karanlık").changed();
                if a || k {
                    islem = 5;
                }
            });
            if ui.checkbox(&mut vade_takibi, "Vade takibini kullan").changed() {
                islem = 4;
            }
            ui.label(
                RichText::new(
                    "Kapatıldığında faturada vade seçimi, vadesi geçen uyarıları, ana paneldeki vade listeleri ve yaşlandırma raporları gizlenir; yeni faturalar vadesi belirsiz olarak kaydedilir. Kayıtlı vadeler silinmez; ayar yeniden açıldığında geri gelir.",
                )
                .small()
                .color(palet().soluk),
            );
            if coklu {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Boşta kalınca ekranı kilitle");
                    for (ad, dk) in [("5 dk", 5), ("10 dk", 10), ("30 dk", 30), ("Kapalı", 0)] {
                        if ui.radio_value(&mut kilit_dk, dk, ad).changed() {
                            islem = 10;
                        }
                    }
                });
            }
            ui.add_space(14.0);
            alt_baslik(ui, "Kullanıcılar");
            if coklu && sifre_yonetir {
                ui.label(RichText::new("Herkes kendi adı ve parolasıyla girer; yaptığı işlemler kayda geçer.").color(palet().soluk));
                ui.horizontal(|ui| {
                    if ui.button("Kullanıcılar").clicked() { islem = 11; }
                    if ui.button("İşlem kaydı").clicked() { islem = 12; }
                });
            } else if coklu {
                ui.label(RichText::new("Kullanıcıları ve işlem kaydını yönetici görür.").color(palet().soluk));
            } else {
                ui.label(RichText::new("Bu bilgisayarı birkaç kişi kullanıyorsa her birine ayrı parola ve rol (yönetici, muhasebe, satış) verebilirsiniz.").color(palet().soluk));
                ui.horizontal(|ui| {
                    if ui.add_enabled(sifreli && !app.db.gecici, egui::Button::new("Kullanıcıları aç")).clicked() { islem = 13; }
                    if !sifreli {
                        ui.label(RichText::new("Önce şifrelemeyi açın.").small().color(palet().soluk));
                    }
                });
            }
            ui.add_space(14.0);
            alt_baslik(ui, "Şifreleme");
            if sifreli {
                ui.label(RichText::new("Açık. Veritabanı ve yeni yedekler şifreli; program parolayla açılır.").color(palet().yesil));
                ui.horizontal_wrapped(|ui| {
                    for (ad, t) in [
                        ("Parolayı değiştir", sifre::Tur::ParolaDegistir),
                        ("Yeni kurtarma kodu", sifre::Tur::YeniKod),
                        ("Şifrelemeyi kaldır", sifre::Tur::Kaldir),
                    ] {
                        let acik = sifre_yonetir || t == sifre::Tur::ParolaDegistir;
                        if acik && ui.button(ad).clicked() {
                            sifre_formu = Some(t);
                        }
                    }
                });
            } else {
                ui.label(RichText::new("Kapalı. Bilgisayarınıza veya yedeklerinize erişen biri kayıtları okuyabilir.").color(palet().soluk));
                ui.horizontal(|ui| {
                    if ui.add_enabled(!app.db.gecici, egui::Button::new("Şifrelemeyi aç")).clicked() {
                        sifre_formu = Some(sifre::Tur::Ac);
                    }
                });
            }
            ui.label(RichText::new("PDF ve Excel dosyaları şifrelenmez.").small().color(palet().soluk));
            if !duz.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(format!("{} eski yedek şifresiz duruyor:", duz.len())).color(palet().kirmizi));
                for p in duz.iter().take(5) {
                    ui.label(RichText::new(dosya_adi_metni(p)).small());
                }
                if duz.len() > 5 {
                    ui.label(RichText::new(format!("ve {} dosya daha", duz.len() - 5)).small());
                }
                ui.horizontal(|ui| { if ui.button("Şifresiz yedekleri sil").clicked() { islem = 9; } });
            }
            ui.add_space(14.0);
            alt_baslik(ui, "Yedekleme");
            ui.label(RichText::new("Yedekler veri klasöründeki Yedekler dizinine kaydedilir. Düzenli olarak bir USB belleğe de kopyalayın.").color(palet().soluk));
            ui.horizontal(|ui| {
                if ui.add(birincil("Şimdi yedek al")).clicked() { islem = 2; }
                if ui.button("Veri klasörünü aç").clicked() { islem = 3; }
            });
            ui.add_space(6.0);
            let liste = yedekler(&app.yol);
            if liste.is_empty() { ui.label(RichText::new("Henüz yedek yok.").color(palet().soluk)); }
            for p in liste.iter().take(15) {
                ui.horizontal(|ui| {
                    let ad = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    let kb = std::fs::metadata(p).map(|m| m.len() / 1024).unwrap_or(0);
                    ui.label(format!("{ad}  ({kb} KB)"));
                    if geri_yukler && ui.small_button("Geri yükle").clicked() { geri = Some(p.clone()); }
                });
            }
            ui.add_space(14.0);
            #[cfg(target_os = "linux")]
            {
                alt_baslik(ui, "Uygulama menüsü");
                ui.label(RichText::new("Masat'ı ikonuyla birlikte uygulama menüsüne ekler. Program dosyasını başka bir klasöre taşırsanız yeniden ekleyin.").color(palet().soluk));
                ui.horizontal(|ui| { if ui.button("Uygulama menüsüne ekle").clicked() { islem = 6; } });
                ui.add_space(14.0);
            }
            alt_baslik(ui, "Veri konumu");
            ui.label(RichText::new(app.yol.display().to_string()).color(palet().soluk).small());
        });
    });
    match islem {
        1 => {
            let f = app.ayar.f.clone();
            let r = app.db.firma(&f);
            app.sonuc(r, "Firma bilgileri kaydedildi.");
        }
        2 => {
            let r = yedek_yolu(&app.yol, "", sifreli).and_then(|p| {
                kasa_dosya::yedek_yaz(&app.db, app.sifre.as_ref().map(|s| &s.0), &p).map(|_| p)
            });
            if let Some(p) = app.sonuc(r, "") {
                let _ = app.db.olay("Yedek alındı", &dosya_adi_metni(&p));
                app.bilgi(&format!("Yedek alındı: {}", p.display()));
            }
        }
        3 => ac(&veri_dir()),
        4 => {
            let r = app.db.ayar(&crate::db::Ayar {
                vade_takibi,
                ..app.v.ayar.clone()
            });
            app.sonuc(
                r,
                if vade_takibi {
                    "Vade takibi açıldı."
                } else {
                    "Vade takibi kapatıldı."
                },
            );
        }
        5 => app.tema_sec(koyu_tema),
        10 => {
            let r = app.db.ayar(&crate::db::Ayar {
                kilit_dk,
                ..app.v.ayar.clone()
            });
            app.sonuc(r, "Kilit süresi kaydedildi.");
        }
        11 => app.kul.gorunum = kullanicilar::Gorunum::Kullanicilar,
        12 => app.kul.kayit_ac(),
        13 => app.kul.form = Some(kullanicilar::Form::baslat()),
        9 => app.onayla(
            format!("Yedekler klasöründeki {} şifresiz yedek kalıcı olarak silinecek ve geri getirilemez. Önce \"Şimdi yedek al\" ile şifreli bir yedek almanız önerilir. USB bellekteki veya başka yerdeki kopyalar silinmez.", duz.len()),
            Onay::DuzYedekSil(duz),
        ),
        7 | 8 => lisans_goster(app, islem),
        #[cfg(target_os = "linux")]
        6 => match menuye_ekle(crate::IKON) {
            Ok(_) => app.bilgi("Masat uygulama menüsüne eklendi."),
            Err(e) => app.hata(&format!("Uygulama menüsüne eklenemedi: {e}")),
        },
        _ => {}
    }
    if let Some(t) = sifre_formu {
        app.ayar.sifre = Some(sifre::Form::yeni(t));
    }
    if let Some(p) = geri {
        app.onayla(format!("{} yedeği geri yüklenecek. Şu anki veriler bu yedekteki halleriyle değiştirilir (öncesinde otomatik bir güvenlik yedeği alınır).",
            p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()), Onay::GeriYukle(p));
    }
}
