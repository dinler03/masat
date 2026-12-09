#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod db;
#[cfg(debug_assertions)]
mod demo;
mod ekran;
mod hesap;
mod pdf;
mod rapor;
#[cfg(test)]
mod testler;
mod util;

use db::*;
use eframe::egui::{self, Color32, RichText};
use ekran::*;
use hesap::Ozet;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ekran {
    Panel,
    Fatura,
    Cari,
    Stok,
    Kasa,
    Evrak,
    Gider,
    Rapor,
    Ayar,
}
/// Ctrl+1 ... Ctrl+9 sırası (menüdeki sırayla aynı).
const EKRAN_SIRASI: [Ekran; 9] = [
    Ekran::Panel,
    Ekran::Fatura,
    Ekran::Cari,
    Ekran::Stok,
    Ekran::Kasa,
    Ekran::Evrak,
    Ekran::Gider,
    Ekran::Rapor,
    Ekran::Ayar,
];

/// Onay gerektiren (geri alınamaz) işlemler.
#[derive(Clone)]
pub enum Onay {
    Sil(&'static str, i64),
    GeriYukle(PathBuf),
}

pub struct App {
    pub db: Db,
    pub v: Veri,
    pub oz: Ozet,
    /// Veri her yeniden yüklendiğinde artar; önbellekler (ör. raporlar) bunu anahtar olarak kullanır.
    pub surum: u64,
    pub yol: PathBuf,
    pub ekran: Ekran,
    mesaj: Option<(String, bool, f64)>,
    onay: Option<(String, Onay)>,
    pub fat: fatura::Durum,
    pub cari: cari::Durum,
    pub stok: stok::Durum,
    pub kasa: finans::Durum,
    pub gider: finans::GiderDurum,
    pub evrak: evrak::Durum,
    pub rap: raporlar::Durum,
    pub ayar: ayarlar::Durum,
    #[cfg(debug_assertions)]
    pub cekim: Option<demo::Cekim>,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        stil(&cc.egui_ctx);
        let dir = util::veri_dir();
        let _ = std::fs::create_dir_all(&dir);
        let yol = dir.join("masat.db");
        let mut ilk_mesaj = None;
        let db = match Db::ac(&yol) {
            Ok(d) => d,
            Err(e) => {
                ilk_mesaj = Some((
                    format!(
                        "Veritabanı açılamadı ({e}). Geçici bellekte çalışılıyor; kayıtlar saklanmayacak."
                    ),
                    true,
                ));
                Db::ac(std::path::Path::new(":memory:")).expect("bellek veritabanı")
            }
        };
        #[cfg(debug_assertions)]
        let cekim = std::env::var("MASAT_EKRAN")
            .ok()
            .map(|d| demo::Cekim::yeni(d.into()));
        #[cfg(debug_assertions)]
        let mut db = db;
        #[cfg(debug_assertions)]
        if cekim.is_some() && db.bos_mu() {
            if let Err(e) = demo::doldur(&mut db).and_then(|_| {
                if std::env::var("MASAT_TITREME").is_ok() {
                    demo::kalabalik(&mut db)
                } else {
                    Ok(())
                }
            }) {
                eprintln!("demo: {e}");
            }
        }
        let v = db.yukle().unwrap_or_default();
        let mut app = App {
            oz: Ozet::hesapla(&v),
            surum: 0,
            v,
            db,
            yol,
            ekran: Ekran::Panel,
            mesaj: None,
            onay: None,
            fat: Default::default(),
            cari: Default::default(),
            stok: Default::default(),
            kasa: Default::default(),
            gider: Default::default(),
            evrak: Default::default(),
            rap: Default::default(),
            ayar: Default::default(),
            #[cfg(debug_assertions)]
            cekim,
        };
        app.ayar.firma_yukle(&app.v.firma);
        if let Some((m, h)) = ilk_mesaj {
            app.mesaj = Some((m, h, f64::MAX));
        }
        app
    }
    pub fn yenile(&mut self) {
        match self.db.yukle() {
            Ok(v) => {
                self.oz = Ozet::hesapla(&v);
                self.v = v;
                self.surum += 1;
            }
            Err(e) => self.hata(&format!("Veriler okunamadı: {e}")),
        }
    }
    pub fn bilgi(&mut self, s: &str) {
        self.mesaj = Some((s.into(), false, 0.0));
    }
    pub fn hata(&mut self, s: &str) {
        self.mesaj = Some((s.into(), true, 0.0));
    }
    /// Yazma sonucunu işler: başarılıysa veriyi yeniler ve bilgi verir.
    pub fn sonuc<T>(&mut self, r: Sonuc<T>, ok: &str) -> Option<T> {
        match r {
            Ok(x) => {
                self.yenile();
                if !ok.is_empty() {
                    self.bilgi(ok);
                }
                Some(x)
            }
            Err(e) => {
                self.hata(&e);
                None
            }
        }
    }
    pub fn onayla(&mut self, soru: String, o: Onay) {
        self.onay = Some((soru, o));
    }
    pub fn pdf(&mut self, ad: &str, b: Vec<u8>) {
        let d = util::veri_dir().join("PDF");
        let _ = std::fs::create_dir_all(&d);
        let p = d.join(format!("{}_{}.pdf", util::dosya_adi(ad), util::simdi()));
        match std::fs::write(&p, b) {
            Ok(_) => {
                self.bilgi(&format!("PDF kaydedildi: {}", p.display()));
                util::ac(&p);
            }
            Err(e) => self.hata(&format!("PDF yazılamadı: {e}")),
        }
    }
    pub fn csv(&mut self, r: &rapor::Rapor) {
        let d = util::veri_dir().join("Excel");
        let _ = std::fs::create_dir_all(&d);
        let p = d.join(format!(
            "{}_{}.csv",
            util::dosya_adi(&r.baslik),
            util::simdi()
        ));
        let hucre = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        let mut out = String::from("\u{feff}");
        out += &r
            .kolonlar
            .iter()
            .map(|k| hucre(&k.0))
            .collect::<Vec<_>>()
            .join(";");
        for s in &r.satirlar {
            out += "\r\n";
            out += &s.iter().map(|x| hucre(x)).collect::<Vec<_>>().join(";");
        }
        for (a, b) in &r.ozet {
            out += &format!("\r\n{};{}", hucre(a), hucre(b));
        }
        match std::fs::write(&p, out) {
            Ok(_) => {
                self.bilgi(&format!("Excel dosyası kaydedildi: {}", p.display()));
                util::ac(&p);
            }
            Err(e) => self.hata(&format!("Dosya yazılamadı: {e}")),
        }
    }
    fn onay_uygula(&mut self, o: Onay) {
        match o {
            Onay::Sil(tablo, id) => {
                let r = self.db.sil(tablo, id);
                self.sonuc(r, "Silindi.");
            }
            Onay::GeriYukle(p) => ayarlar::geri_yukle(self, &p),
        }
    }
    fn menu(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.label(RichText::new("Masat").size(24.0).strong().color(BORDO));
        ui.label(
            RichText::new(if self.v.firma.unvan.is_empty() {
                "Ön muhasebe"
            } else {
                &self.v.firma.unvan
            })
            .color(SOLUK)
            .small(),
        );
        ui.add_space(10.0);
        let gruplar: [(&str, &[(Ekran, &str)]); 4] = [
            ("Genel", &[(Ekran::Panel, "Ana panel")]),
            (
                "Satış ve alış",
                &[
                    (Ekran::Fatura, "Faturalar"),
                    (Ekran::Cari, "Cariler"),
                    (Ekran::Stok, "Stok"),
                ],
            ),
            (
                "Finans",
                &[
                    (Ekran::Kasa, "Kasa ve banka"),
                    (Ekran::Evrak, "Çek ve senet"),
                    (Ekran::Gider, "Giderler"),
                ],
            ),
            ("Analiz", &[(Ekran::Rapor, "Raporlar")]),
        ];
        for (g, liste) in gruplar {
            ui.add_space(8.0);
            ui.label(RichText::new(g).color(SOLUK).size(13.0));
            for (e, ad) in liste {
                menu_ogesi(ui, &mut self.ekran, *e, ad);
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(6.0);
            menu_ogesi(ui, &mut self.ekran, Ekran::Ayar, "Ayarlar");
            ui.label(RichText::new("Klavye kısayolları").small().color(SOLUK))
                .on_hover_text(KISAYOLLAR);
            ui.label(
                RichText::new("F2 satış · F3 alış · F4 tahsilat · F5 ödeme")
                    .small()
                    .color(SOLUK),
            )
            .on_hover_text(KISAYOLLAR);
        });
    }
    /// Açık bir form veya onay penceresi var mı (varken ekran kısayolları çalışmaz).
    fn modal_var(&self) -> bool {
        self.onay.is_some()
            || self.cari.acik()
            || self.stok.acik()
            || self.kasa.acik()
            || self.gider.acik()
            || self.evrak.acik()
    }
    fn kisayollar(&mut self, ctx: &egui::Context) {
        if self.modal_var() {
            return;
        }
        let sayilar = [
            egui::Key::Num1,
            egui::Key::Num2,
            egui::Key::Num3,
            egui::Key::Num4,
            egui::Key::Num5,
            egui::Key::Num6,
            egui::Key::Num7,
            egui::Key::Num8,
            egui::Key::Num9,
        ];
        if let Some(i) = ctx.input(|i| {
            if i.modifiers.command {
                sayilar.iter().position(|k| i.key_pressed(*k))
            } else {
                None
            }
        }) {
            self.ekran = EKRAN_SIRASI[i];
        }
        let (f2, f3, f4, f5) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::F2),
                i.key_pressed(egui::Key::F3),
                i.key_pressed(egui::Key::F4),
                i.key_pressed(egui::Key::F5),
            )
        });
        if f2 {
            fatura::yeni(self, Tur::Satis);
        }
        if f3 {
            fatura::yeni(self, Tur::Alis);
        }
        if f4 {
            finans::fin_ac(self, "Tahsilat", None);
        }
        if f5 {
            finans::fin_ac(self, "Tediye", None);
        }
    }
}

#[cfg(debug_assertions)]
impl App {
    pub fn stok_sec(&mut self) {
        self.stok.secili = self.v.urunler.first().map(|u| u.id);
    }
    pub fn fatura_ornek(&mut self) {
        if let Some(id) = self
            .v
            .faturalar
            .iter()
            .find(|f| f.satirlar.len() == 3)
            .map(|f| f.id)
        {
            fatura::duzenle(self, id);
        }
    }
}

const KISAYOLLAR: &str = "F2  Satış faturası\nF3  Alış faturası\nF4  Tahsilat\nF5  Ödeme\nCtrl+1 ... Ctrl+9  Menüdeki ekranlar\nYukarı / aşağı ok  Listede gezin\nPage Up / Page Down  10 satır atla\nHome / End  Listenin başı / sonu\nEnter (veya çift tık)  Seçili kaydı aç\nDelete  Seçili kaydı sil (onay sorar)\nCtrl+F  Arama kutusuna git\nTab / Shift+Tab  Sonraki / önceki alan\nCtrl+S  Formu kaydet\nEsc  Pencereyi kapat";

fn menu_ogesi(ui: &mut egui::Ui, sec: &mut Ekran, e: Ekran, ad: &str) {
    let on = *sec == e;
    let b =
        egui::Button::new(
            RichText::new(ad)
                .size(15.5)
                .color(if on { BORDO_KOYU } else { INK }),
        )
        .fill(if on { BORDO_ACIK } else { Color32::TRANSPARENT })
        .stroke(egui::Stroke::NONE)
        .corner_radius(6);
    let r = ui.add_sized([ui.available_width(), 34.0], b);
    if r.clicked() {
        *sec = e;
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(debug_assertions)]
        demo::adim(self, &ctx);
        self.kisayollar(&ctx);
        modal_ayarla(&ctx, self.modal_var());
        egui::Panel::left("menu")
            .resizable(false)
            .exact_size(196.0)
            .frame(
                egui::Frame::new()
                    .fill(ZEMIN_2)
                    .stroke(egui::Stroke::new(1.0, CIZGI))
                    .inner_margin(egui::Margin::symmetric(12, 14)),
            )
            .show(ui, |ui| self.menu(ui));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::WHITE)
                    .inner_margin(egui::Margin::symmetric(24, 18)),
            )
            .show(ui, |ui| match self.ekran {
                Ekran::Panel => panel::goster(self, ui),
                Ekran::Fatura => fatura::goster(self, ui),
                Ekran::Cari => cari::goster(self, ui),
                Ekran::Stok => stok::goster(self, ui),
                Ekran::Kasa => finans::goster(self, ui),
                Ekran::Evrak => evrak::goster(self, ui),
                Ekran::Gider => finans::gider_goster(self, ui),
                Ekran::Rapor => raporlar::goster(self, ui),
                Ekran::Ayar => ayarlar::goster(self, ui),
            });
        // Açılır pencereler (formlar), ekranlardan bağımsız.
        cari::formlar(self, &ctx);
        stok::formlar(self, &ctx);
        finans::formlar(self, &ctx);
        evrak::formlar(self, &ctx);
        // Silme onayı
        if let Some((soru, o)) = self.onay.clone() {
            let mut kapat = false;
            egui::Modal::new(egui::Id::unique("onay")).show(&ctx, |ui| {
                ui.set_width(380.0);
                ui.label(RichText::new("Emin misiniz?").size(18.0).strong());
                ui.add_space(4.0);
                ui.label(&soru);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.add(birincil("Evet, devam et")).clicked() {
                        self.onay_uygula(o.clone());
                        kapat = true;
                    }
                    if ui.button("Vazgeç").clicked() {
                        kapat = true;
                    }
                });
            });
            if kapat {
                self.onay = None;
            }
        }
        // Bildirim çubuğu: 6 saniye sonra kaybolur, hata mesajları tıklanana kadar kalır.
        let t = ctx.input(|i| i.time);
        if let Some((m, hata, bas)) = &mut self.mesaj {
            if *bas == 0.0 {
                *bas = t;
            }
            if !*hata && t - *bas > 6.0 {
                self.mesaj = None;
            } else {
                let (m, hata) = (m.clone(), *hata);
                egui::Area::new(egui::Id::unique("bildirim"))
                    .anchor(egui::Align2::RIGHT_BOTTOM, [-18.0, -18.0])
                    .show(&ctx, |ui| {
                        egui::Frame::new()
                            .fill(if hata {
                                Color32::from_rgb(252, 235, 235)
                            } else {
                                Color32::from_rgb(234, 243, 222)
                            })
                            .stroke(egui::Stroke::new(1.0, if hata { KIRMIZI } else { YESIL }))
                            .corner_radius(8)
                            .inner_margin(12)
                            .show(ui, |ui| {
                                ui.set_max_width(460.0);
                                if ui
                                    .add(
                                        egui::Label::new(RichText::new(m).color(if hata {
                                            KIRMIZI
                                        } else {
                                            YESIL_KOYU
                                        }))
                                        .sense(egui::Sense::click()),
                                    )
                                    .clicked()
                                {
                                    self.mesaj = None;
                                }
                            });
                    });
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
        }
    }
}

fn main() -> eframe::Result {
    let o = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([1000.0, 640.0])
            .with_title("Masat - Ön muhasebe"),
        ..Default::default()
    };
    eframe::run_native("Masat", o, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
