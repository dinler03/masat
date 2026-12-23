// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod anahtar;
mod db;
#[cfg(debug_assertions)]
mod demo;
mod ekran;
mod hesap;
mod kasa_dosya;
mod pdf;
mod rapor;
#[cfg(test)]
mod testler;
mod util;
mod yetki;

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
    Personel,
    Rapor,
    Ayar,
}
/// Ctrl+1 ... Ctrl+9 sırası (menüdeki sırayla aynı). Personel F6'dır: Ctrl+0 yakınlaştırmayı sıfırlar.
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
    DuzYedekSil(Vec<PathBuf>),
}

/// Program ya parola ekranındadır ya da veritabanı açılmıştır.
/// Program açık kaldıkça tutulur; ikinci pencere aynı veritabanını açamaz.
static PENCERE_KILIDI: std::sync::OnceLock<Option<std::fs::File>> = std::sync::OnceLock::new();
enum Kok {
    Kilit(Box<kilit::Durum>),
    Acik(Box<App>),
}
impl Kok {
    fn new(cc: &eframe::CreationContext) -> Self {
        stil(&cc.egui_ctx);
        let dir = util::veri_dir();
        let _ = std::fs::create_dir_all(&dir);
        util::klasoru_kilitle(&dir);
        let yol = dir.join("masat.db");
        match kasa_dosya::tek_pencere(&yol) {
            Ok(k) => drop(PENCERE_KILIDI.set(k)),
            Err(()) => return Kok::Kilit(Box::new(kilit::Durum::zaten_acik(&yol))),
        }
        match kilit::Durum::yeni(&yol, kasa_dosya::baslangic(&yol)) {
            Some(k) => Kok::Kilit(Box::new(k)),
            None => Kok::Acik(Box::new(App::duz_ac(yol))),
        }
    }
}
impl eframe::App for Kok {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mesgul = match self {
            Kok::Kilit(k) => k.mesgul(),
            Kok::Acik(a) => a.ayar.sifre.as_ref().is_some_and(|f| f.mesgul()),
        };
        // Dosya değişirken pencere kapatılamaz (elektrik kesilse bile kayıtlar korunur).
        if mesgul && ui.ctx().input(|i| i.viewport().close_requested()) {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        match self {
            Kok::Acik(a) => a.ciz(ui),
            Kok::Kilit(k) => {
                if let Some(a) = kilit::goster(k, ui) {
                    let mut app = App::kur(a.db, k.yol(), a.sifre);
                    if !a.mesaj.is_empty() {
                        app.bilgi(&a.mesaj);
                    }
                    *self = Kok::Acik(Box::new(app));
                    ui.ctx().request_repaint();
                }
            }
        }
    }
}

pub struct App {
    pub db: Db,
    /// Şifreleme açıksa anahtar yuvaları ve veri anahtarı.
    pub sifre: kasa_dosya::Sifre,
    pub v: Veri,
    pub oz: Ozet,
    /// Veri her yeniden yüklendiğinde artar; önbellekler (ör. raporlar) bunu anahtar olarak kullanır.
    pub surum: u64,
    pub yol: PathBuf,
    pub ekran: Ekran,
    mesaj: Option<(String, bool, f64)>,
    onay: Option<(String, Onay)>,
    /// Hakkında penceresi açık mı.
    pub hakkinda: bool,
    /// (kullanıcının Ctrl ve +/- ile seçtiği yakınlaştırma, programın en son uyguladığı)
    zum: (f32, f32),
    /// Çizilen kare sayısı (ilk karelerde ölçek düzeltilir).
    kare: u32,
    pub fat: fatura::Durum,
    pub cari: cari::Durum,
    pub stok: stok::Durum,
    pub kasa: finans::Durum,
    pub gider: finans::GiderDurum,
    pub evrak: evrak::Durum,
    pub personel: personel::Durum,
    pub rap: raporlar::Durum,
    pub ayar: ayarlar::Durum,
    #[cfg(debug_assertions)]
    pub cekim: Option<demo::Cekim>,
}

impl App {
    /// Şifresiz (veya yeni) veritabanıyla açılış.
    fn duz_ac(yol: PathBuf) -> Self {
        let mut ilk_mesaj = None;
        let db = match Db::ac(&yol, None).and_then(|d| d.yukle().map(|_| d)) {
            Ok(d) => {
                kasa_dosya::temizle(&yol, false);
                d
            }
            Err(e) => {
                ilk_mesaj = Some((
                    format!(
                        "Veritabanı açılamadı: {}. Dosyanıza dokunulmadı; ekranlar bu yüzden boş ve kayıt girilemez.",
                        e.trim_end_matches('.')
                    ),
                    true,
                ));
                Db::gecici().expect("bellek veritabanı")
            }
        };
        let mut app = App::kur(db, yol, None);
        if let Some((m, h)) = ilk_mesaj {
            app.mesaj = Some((m, h, f64::MAX));
        }
        app
    }
    fn kur(db: Db, yol: PathBuf, sifre: kasa_dosya::Sifre) -> Self {
        #[cfg(debug_assertions)]
        let cekim = std::env::var("MASAT_EKRAN")
            .ok()
            .map(|d| demo::Cekim::yeni(d.into()));
        #[cfg(debug_assertions)]
        let mut db = db;
        #[cfg(debug_assertions)]
        if cekim.is_some()
            && db.bos_mu()
            && let Err(e) = demo::doldur(&mut db).and_then(|_| {
                if std::env::var("MASAT_TITREME").is_ok() {
                    demo::kalabalik(&mut db)
                } else {
                    Ok(())
                }
            })
        {
            eprintln!("demo: {e}");
        }
        #[cfg(debug_assertions)]
        if cekim.is_some() {
            let _ = db.ayar(&db::Ayar {
                koyu_tema: std::env::var("MASAT_KOYU").is_ok(),
                ..Default::default()
            });
        }
        let v = db.yukle().unwrap_or_default();
        let mut app = App {
            oz: Ozet::hesapla(&v),
            surum: 0,
            v,
            db,
            sifre,
            yol,
            ekran: Ekran::Panel,
            mesaj: None,
            onay: None,
            hakkinda: false,
            zum: (1.0, 1.0),
            kare: 0,
            fat: Default::default(),
            cari: Default::default(),
            stok: Default::default(),
            kasa: Default::default(),
            gider: Default::default(),
            evrak: Default::default(),
            personel: Default::default(),
            rap: Default::default(),
            ayar: Default::default(),
            #[cfg(debug_assertions)]
            cekim,
        };
        app.ayar.firma_yukle(&app.v.firma);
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
    fn onay_uygula(&mut self, ctx: &egui::Context, o: Onay) {
        match o {
            Onay::Sil(tablo, id) => {
                let r = self.db.sil(tablo, id);
                self.sonuc(r, "Silindi.");
            }
            Onay::GeriYukle(p) => sifre::yedek_yukle(self, ctx, &p),
            Onay::DuzYedekSil(l) => ayarlar::duz_yedekleri_sil(self, &l),
        }
    }
    pub fn tema_sec(&mut self, koyu_tema: bool) {
        let a = db::Ayar {
            koyu_tema,
            ..self.v.ayar.clone()
        };
        let r = self.db.ayar(&a);
        self.sonuc(r, "");
    }
    fn menu(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.add_space(4.0);
        ui.label(
            RichText::new("Masat")
                .size(26.0)
                .family(kalin())
                .color(Color32::WHITE),
        );
        ui.label(
            RichText::new(if self.v.firma.unvan.is_empty() {
                "Ön muhasebe"
            } else {
                &self.v.firma.unvan
            })
            .color(palet().menu_yazi)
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
                    (Ekran::Personel, "Personel"),
                ],
            ),
            ("Analiz", &[(Ekran::Rapor, "Raporlar")]),
        ];
        for (g, liste) in gruplar {
            ui.add_space(8.0);
            ui.label(RichText::new(g).color(palet().menu_yazi).size(13.0));
            for (e, ad) in liste {
                menu_ogesi(ui, &mut self.ekran, *e, ad);
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(6.0);
            let p = palet();
            if menu_dugmesi(
                ui,
                "Hakkında",
                false,
                (p.menu_yazi, p.menu_yazi),
                (p.menu_uzeri, p.menu_uzeri),
                egui::vec2(ui.available_width(), 32.0),
            ) {
                self.hakkinda = true;
            }
            menu_ogesi(ui, &mut self.ekran, Ekran::Ayar, "Ayarlar");
            let koyu = self.v.ayar.koyu_tema;
            if menu_dugmesi(
                ui,
                if koyu {
                    "Aydınlık temaya geç"
                } else {
                    "Karanlık temaya geç"
                },
                false,
                (p.menu_yazi, p.menu_yazi),
                (p.menu_uzeri, p.menu_uzeri),
                egui::vec2(ui.available_width(), 32.0),
            ) {
                self.tema_sec(!koyu);
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Klavye kısayolları")
                    .small()
                    .color(palet().menu_yazi),
            )
            .on_hover_text(KISAYOLLAR);
            ui.label(
                RichText::new("F2 satış · F3 alış · F4 tahsilat · F5 ödeme")
                    .small()
                    .color(palet().menu_yazi),
            )
            .on_hover_text(KISAYOLLAR);
        });
    }
    /// Açık bir form veya onay penceresi var mı (varken ekran kısayolları çalışmaz).
    fn modal_var(&self) -> bool {
        self.onay.is_some()
            || self.hakkinda
            || self.cari.acik()
            || self.stok.acik()
            || self.kasa.acik()
            || self.gider.acik()
            || self.evrak.acik()
            || self.personel.acik()
            || self.ayar.acik()
    }
    /// Ekranlar EN_AZ_GENISLIK'e göre yerleştirilir; pencere daha darsa arayüz sığacak kadar küçültülür.
    /// Ölçek değiştiyse true döner (yeni ölçek sonraki karede geçerli olur).
    fn sigdir(&mut self, ctx: &egui::Context) -> bool {
        #[cfg(debug_assertions)]
        if self.cekim.is_some() && std::env::var("MASAT_KUCUK").is_err() {
            return false; // çekim kipi ölçeği kendisi ayarlar
        }
        let simdiki = ctx.zoom_factor();
        if (simdiki - self.zum.1).abs() > 0.001 {
            self.zum.0 = simdiki;
        }
        let pencere = ctx.content_rect().width() * simdiki;
        let hedef = sigan_zum(self.zum.0, pencere);
        self.zum.1 = hedef;
        let degisti = (hedef - simdiki).abs() > 0.001;
        if degisti {
            ctx.set_zoom_factor(hedef);
        }
        degisti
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
        if ctx.input(|i| i.key_pressed(egui::Key::F6)) {
            self.ekran = Ekran::Personel;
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

const EN_AZ_GENISLIK: f32 = 1200.0;
/// Kullanıcı bilerek büyüttüyse (> 1) seçimine dokunulmaz.
fn sigan_zum(kullanici: f32, pencere: f32) -> f32 {
    if kullanici > 1.0 {
        kullanici
    } else {
        kullanici.min((pencere / EN_AZ_GENISLIK).max(0.6))
    }
}

const KISAYOLLAR: &str = "F2  Satış faturası\nF3  Alış faturası\nF4  Tahsilat\nF5  Ödeme\nF6  Personel\nCtrl+1 ... Ctrl+9  Menüdeki ekranlar\nYukarı / aşağı ok  Listede gezin\nPage Up / Page Down  10 satır atla\nHome / End  Listenin başı / sonu\nEnter (veya çift tık)  Seçili kaydı aç\nDelete  Seçili kaydı sil (onay sorar)\nCtrl+F  Arama kutusuna git\nTab / Shift+Tab  Sonraki / önceki alan\nCtrl+S  Formu kaydet\nEsc  Pencereyi kapat";

fn menu_ogesi(ui: &mut egui::Ui, sec: &mut Ekran, e: Ekran, ad: &str) {
    let p = palet();
    if menu_dugmesi(
        ui,
        ad,
        *sec == e,
        (p.menu_yazi, p.menu_secili_yazi),
        (p.menu_uzeri, p.menu_secili),
        egui::vec2(ui.available_width(), 32.0),
    ) {
        *sec = e;
    }
}

impl App {
    fn ciz(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        tema_uygula(&ctx, self.v.ayar.koyu_tema);
        #[cfg(debug_assertions)]
        demo::adim(self, &ctx);
        #[cfg(debug_assertions)]
        if let Some(k) = self.cekim.as_mut().and_then(|c| c.kilit.as_mut()) {
            kilit::goster(k, ui);
            return;
        }
        self.kare = self.kare.saturating_add(1);
        // Açılışta yanlış ölçekle çizilen ilk kare tablo sütunlarını geniş bırakıyordu; o kare çizilmez.
        if self.sigdir(&ctx) && self.kare < 5 {
            ctx.request_repaint();
            return;
        }
        self.kisayollar(&ctx);
        modal_ayarla(&ctx, self.modal_var());
        egui::Panel::left("menu")
            .resizable(false)
            .exact_size(196.0)
            .frame(
                egui::Frame::new()
                    .fill(palet().menu)
                    .inner_margin(egui::Margin::symmetric(12, 14)),
            )
            .show(ui, |ui| self.menu(ui));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palet().zemin)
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
                Ekran::Personel => personel::goster(self, ui),
                Ekran::Rapor => raporlar::goster(self, ui),
                Ekran::Ayar => ayarlar::goster(self, ui),
            });
        // Açılır pencereler (formlar), ekranlardan bağımsız.
        cari::formlar(self, &ctx);
        stok::formlar(self, &ctx);
        finans::formlar(self, &ctx);
        evrak::formlar(self, &ctx);
        personel::formlar(self, &ctx);
        sifre::formlar(self, &ctx);
        ayarlar::hakkinda(self, &ctx);
        // Silme onayı
        if let Some((soru, o)) = self.onay.clone() {
            let mut kapat = false;
            egui::Modal::new(egui::Id::unique("onay"))
                .frame(pencere_cercevesi(&ctx))
                .show(&ctx, |ui| {
                    ui.set_width(380.0);
                    ui.label(RichText::new("Emin misiniz?").size(18.0).family(kalin()));
                    ui.add_space(4.0);
                    ui.label(&soru);
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.add(birincil("Evet, devam et")).clicked() {
                            self.onay_uygula(&ctx, o.clone());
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
                                palet().kirmizi_zemin
                            } else {
                                palet().yesil_zemin
                            })
                            .stroke(egui::Stroke::new(
                                1.0,
                                if hata { palet().kirmizi } else { palet().yesil },
                            ))
                            .corner_radius(8)
                            .inner_margin(12)
                            .show(ui, |ui| {
                                ui.set_max_width(460.0);
                                if ui
                                    .add(
                                        egui::Label::new(RichText::new(m).color(if hata {
                                            palet().kirmizi
                                        } else {
                                            palet().yesil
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

const IKON: &[u8] = include_bytes!("../assets/ikon/masat.png");
fn ikon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(IKON).unwrap_or_default()
}

fn main() -> eframe::Result {
    let o = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([1000.0, 640.0])
            .with_title("Masat - Ön muhasebe")
            .with_app_id("masat") // Linux: masat.desktop kaydıyla eşleşir (menü ve görev çubuğu ikonu)
            .with_icon(ikon()),
        ..Default::default()
    };
    eframe::run_native("Masat", o, Box::new(|cc| Ok(Box::new(Kok::new(cc)))))
}
