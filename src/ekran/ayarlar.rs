// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
use super::*;
use crate::db::{Db, Firma};
use crate::{App, Onay};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Durum {
    f: Firma,
}
impl Durum {
    pub fn firma_yukle(&mut self, f: &Firma) {
        self.f = f.clone();
    }
}

fn yedek_dir() -> PathBuf {
    veri_dir().join("Yedekler")
}
fn yedek_yolu(ek: &str) -> PathBuf {
    let s = simdi() + 3 * 3600;
    let g = gunden((s / 86400) as i64);
    yedek_dir().join(format!(
        "masat_{}_{:02}{:02}{:02}{ek}.db",
        g,
        (s % 86400) / 3600,
        (s % 3600) / 60,
        s % 60
    ))
}
fn yedekler() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(yedek_dir())
        .map(|d| {
            d.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|e| e == "db"))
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
    baslik(ui, "Ayarlar", |_| {});
    let mut islem = 0;
    let mut vade_takibi = app.v.ayar.vade_takibi;
    let mut koyu_tema = app.v.ayar.koyu_tema;
    let mut geri: Option<PathBuf> = None;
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
            ui.add_space(14.0);
            alt_baslik(ui, "Yedekleme");
            ui.label(RichText::new("Yedekler veri klasöründeki Yedekler dizinine kaydedilir. Düzenli olarak bir USB belleğe de kopyalayın.").color(palet().soluk));
            ui.horizontal(|ui| {
                if ui.add(birincil("Şimdi yedek al")).clicked() { islem = 2; }
                if ui.button("Veri klasörünü aç").clicked() { islem = 3; }
            });
            ui.add_space(6.0);
            let liste = yedekler();
            if liste.is_empty() { ui.label(RichText::new("Henüz yedek yok.").color(palet().soluk)); }
            for p in liste.iter().take(15) {
                ui.horizontal(|ui| {
                    let ad = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    let kb = std::fs::metadata(p).map(|m| m.len() / 1024).unwrap_or(0);
                    ui.label(format!("{ad}  ({kb} KB)"));
                    if ui.small_button("Geri yükle").clicked() { geri = Some(p.clone()); }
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
            let p = yedek_yolu("");
            let _ = std::fs::create_dir_all(yedek_dir());
            let r = app.db.yedekle(&p);
            app.sonuc(r, &format!("Yedek alındı: {}", p.display()));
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
        7 | 8 => lisans_goster(app, islem),
        #[cfg(target_os = "linux")]
        6 => match menuye_ekle(crate::IKON) {
            Ok(_) => app.bilgi("Masat uygulama menüsüne eklendi."),
            Err(e) => app.hata(&format!("Uygulama menüsüne eklenemedi: {e}")),
        },
        _ => {}
    }
    if let Some(p) = geri {
        app.onayla(format!("{} yedeği geri yüklenecek. Şu anki veriler bu yedekteki halleriyle değiştirilir (öncesinde otomatik bir güvenlik yedeği alınır).",
            p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()), Onay::GeriYukle(p));
    }
}

pub fn geri_yukle(app: &mut App, p: &Path) {
    if !std::fs::read(p).is_ok_and(|b| b.starts_with(b"SQLite format 3\0")) {
        app.hata("Seçilen dosya geçerli bir Masat yedeği değil.");
        return;
    }
    if let Err(e) = Db::yedek_denetle(p) {
        app.hata(&format!("Geri yükleme yapılmadı: {e}"));
        return;
    }
    let _ = std::fs::create_dir_all(yedek_dir());
    let guvenlik = yedek_yolu(if app.db.gecici {
        "_acilamayan"
    } else {
        "_geri_yukleme_oncesi"
    });
    let r = geri_yukle_dosya(&mut app.db, &app.yol, p, &guvenlik);
    app.yenile();
    let f = app.v.firma.clone();
    app.ayar.firma_yukle(&f);
    match r {
        Ok(_) => app.bilgi("Yedek geri yüklendi."),
        Err(e) => app.hata(&e),
    }
}
/// Denetlenmiş yedeği asıl dosyanın yerine koyar. Önce şimdiki veriyi `guvenlik` dosyasına saklar:
/// veritabanı açıksa yedeğini alır, hiç açılamadıysa dosyayı olduğu gibi kopyalar.
pub fn geri_yukle_dosya(db: &mut Db, yol: &Path, p: &Path, guvenlik: &Path) -> Result<(), String> {
    let ekli = |y: &Path, ek: &str| PathBuf::from(format!("{}{ek}", y.display()));
    let sakla = || -> Result<(), String> {
        if !db.gecici {
            return db.yedekle(guvenlik);
        }
        for ek in ["", "-wal"] {
            let kaynak = ekli(yol, ek);
            if kaynak.exists() {
                std::fs::copy(kaynak, ekli(guvenlik, ek)).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    };
    sakla().map_err(|e| format!("Güvenlik yedeği alınamadı, geri yükleme yapılmadı: {e}"))?;
    // Yarım kopya asıl dosyayı bozmasın diye önce yanına kopyalanır, sonra yerine geçirilir.
    let yeni = ekli(yol, ".yeni");
    std::fs::copy(p, &yeni)
        .map_err(|e| format!("Yedek kopyalanamadı, geri yükleme yapılmadı: {e}"))?;
    // Dosyayı değiştirmeden önce bağlantıyı kapat (Windows açık dosyanın üzerine yazdırmaz).
    drop(std::mem::replace(db, Db::gecici()?));
    for ek in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(ekli(yol, ek));
    }
    let kondu = std::fs::rename(&yeni, yol);
    *db = Db::ac(yol).map_err(|e| format!("Veritabanı yeniden açılamadı: {e}"))?;
    kondu.map_err(|e| {
        let _ = std::fs::remove_file(&yeni);
        format!("Yedek yerine konamadı, kayıtlarınız değişmedi: {e}")
    })
}
