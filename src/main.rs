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
use std::time::{Duration, Instant};
use yetki::Yetki;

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
    KullaniciPasif(i64),
}
/// Ekranın bu kareden sonra giriş ekranına dönmesi.
pub enum Cikis {
    /// Aynı kişi dönünce açık formlarıyla kaldığı yerden sürer.
    Kilitle,
    /// Oturum kapanır, program baştan kurulur (geri yükleme). Giriş ekranında ileti görünür.
    Giris(String),
}

/// Program açık kaldıkça tutulur; ikinci pencere aynı veritabanını açamaz.
static PENCERE_KILIDI: std::sync::OnceLock<Option<std::fs::File>> = std::sync::OnceLock::new();
/// Program ya giriş ekranındadır (`kilit`) ya da veritabanı açılmıştır (`app`). Ekran
/// kilitlendiğinde ikisi birden doludur: `app`, aynı kişi dönene kadar bekler.
#[derive(Default)]
struct Kok {
    kilit: Option<Box<kilit::Durum>>,
    app: Option<Box<App>>,
}
impl Kok {
    fn new(cc: &eframe::CreationContext) -> Self {
        stil(&cc.egui_ctx);
        let dir = util::veri_dir();
        let _ = std::fs::create_dir_all(&dir);
        util::klasoru_kilitle(&dir);
        let yol = dir.join("masat.db");
        let kilitli = |k| Kok {
            kilit: Some(Box::new(k)),
            app: None,
        };
        match kasa_dosya::tek_pencere(&yol) {
            Ok(k) => drop(PENCERE_KILIDI.set(k)),
            Err(()) => return kilitli(kilit::Durum::zaten_acik(&yol)),
        }
        match kilit::Durum::yeni(&yol, kasa_dosya::baslangic(&yol)) {
            Some(k) => kilitli(k),
            None => Kok {
                kilit: None,
                app: Some(Box::new(App::duz_ac(yol))),
            },
        }
    }
    /// Giriş ekranına geçer.
    fn kilitle(&mut self, ctx: &egui::Context, c: Cikis) {
        let Some(a) = &mut self.app else { return };
        a.cikis = None;
        let Some((dosya, _)) = &a.sifre else { return };
        let kim = a.db.oturum.as_ref().map(|o| o.kullanici_id);
        let mesaj = match (&c, &a.db.oturum) {
            (Cikis::Giris(m), _) => m.clone(),
            (_, Some(o)) if a.modal_var() || a.fat.ed.is_some() => format!(
                "{} kaydedilmemiş bir form bıraktı. Başka biri girerse o form silinir.",
                o.ad
            ),
            _ => String::new(),
        };
        // Dar pencere için küçültülen ölçek, sonraki kişinin seçimi sanılmasın.
        ctx.set_zoom_factor(a.zum.0);
        let k = kilit::Durum::giris(&a.yol, dosya.clone(), kim, &mesaj);
        self.kilit = Some(Box::new(k));
        if matches!(c, Cikis::Giris(_)) {
            self.app = None;
        }
        unut(ctx);
    }
    /// Girişten sonra: bekleyen program aynı kişininse kaldığı yerden sürer, değilse atılır ve
    /// program baştan kurulur.
    fn ac(&mut self, ctx: &egui::Context, yol: PathBuf, acilan: kilit::Acilan) {
        let kim = |d: &Db| d.oturum.as_ref().map(|o| o.kullanici_id);
        let mut app = match self.app.take() {
            Some(mut a) if kim(&a.db).is_some() && kim(&a.db) == kim(&acilan.db) => {
                a.db = acilan.db;
                a.sifre = acilan.sifre;
                a.girdi = (Instant::now(), util::simdi());
                a.yenile();
                a
            }
            _ => Box::new(App::kur(acilan.db, yol, acilan.sifre)),
        };
        if !acilan.mesaj.is_empty() {
            app.bilgi(&acilan.mesaj);
        }
        self.app = Some(app);
        self.kilit = None;
        unut(ctx);
        ctx.request_repaint();
    }
}
/// Arayüzün yazı alanları için tuttuğu geçmişi (Ctrl+Z ile geri gelen metinler, açık bırakılmış
/// "Göster" düğmesi) siler; sıradaki kişi öncekinin yazdığını görmemeli.
fn unut(ctx: &egui::Context) {
    ctx.data_mut(|d| d.clear());
}
impl eframe::App for Kok {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.kare(ui);
    }
}
impl Kok {
    fn kare(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mesgul = match (&self.kilit, &self.app) {
            (Some(k), _) => k.mesgul(),
            (None, Some(a)) => a.ayar.sifre.as_ref().is_some_and(|f| f.mesgul()),
            _ => false,
        };
        // Dosya değişirken pencere kapatılamaz (elektrik kesilse bile kayıtlar korunur).
        if mesgul && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if let Some(k) = &mut self.kilit {
            if let Some(a) = kilit::goster(k, ui) {
                let yol = k.yol();
                self.ac(&ctx, yol, a);
            } else if k.sorunlu() {
                // Yedeğe dönülürse bekleyen formlar eski kayıtlara ait olurdu; dosya da serbest kalır.
                self.app = None;
            }
        } else if let Some(a) = &mut self.app {
            // Çizmeden önce bakılır: uzun süre sonra gelen ilk fare hareketi ekranı göstermemeli.
            if a.bosta_kaldi(&ctx) {
                a.cikis = Some(Cikis::Kilitle);
            } else {
                a.ciz(ui);
            }
            if let Some(c) = a.cikis.take() {
                self.kilitle(&ctx, c);
                ctx.request_repaint();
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
    pub kul: kullanicilar::Durum,
    pub cikis: Option<Cikis>,
    /// Son fare veya klavye girdisi. İki saat birden tutulur: bilgisayar uykudayken biri durabilir.
    girdi: (Instant, u64),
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
            kul: Default::default(),
            cikis: None,
            girdi: (Instant::now(), util::simdi()),
            #[cfg(debug_assertions)]
            cekim,
        };
        app.ayar.firma_yukle(&app.v.firma);
        app
    }
    /// Programı kullanan kişi bu işi yapabilir mi (tek kişilik kullanımda hep evet).
    pub fn yapabilir(&self, y: Yetki) -> bool {
        self.db
            .oturum
            .as_ref()
            .is_none_or(|o| yetki::yapabilir(o.rol, y))
    }
    /// Kişinin rolü bu ekranı görebilir mi. Menü, kısayollar ve ekran geçişleri buna bakar.
    pub fn ekran_acik(&self, e: Ekran) -> bool {
        let y = match e {
            Ekran::Panel | Ekran::Fatura | Ekran::Cari | Ekran::Stok => return true,
            Ekran::Kasa => Yetki::KasaGor,
            Ekran::Evrak => Yetki::EvrakYaz,
            Ekran::Gider => Yetki::GiderYaz,
            Ekran::Personel => Yetki::PersonelYaz,
            Ekran::Rapor => Yetki::RaporGor,
            Ekran::Ayar => Yetki::AyarYaz,
        };
        self.yapabilir(y)
    }
    /// Alış tarafını (alış faturaları, borçlarımız, tedarikçi ekstresi) görebilir mi.
    pub fn alis_gorur(&self) -> bool {
        self.yapabilir(Yetki::AlisYaz)
    }
    /// Cari bakiyesi; alış tarafını görmeyen kişiye borcumuz gösterilmez, yalnız alacağımız.
    pub fn gorunen_bakiye(&self, cari: i64) -> f64 {
        let b = self.oz.bakiye(cari);
        if self.alis_gorur() { b } else { b.max(0.0) }
    }
    /// Ekstresi bu kişiye açık mı: alış veya ödeme hareketi olan cari satış rolüne kapalıdır.
    pub fn ekstre_acik(&self, cari: i64) -> bool {
        self.alis_gorur() || !hesap::alis_hareketi_var(&self.v, cari)
    }
    /// Parola yuvasının kimliği ve adı.
    pub fn kimlik(&self) -> (i64, String) {
        match &self.db.oturum {
            Some(o) => (o.kullanici_id, o.ad.clone()),
            None => (kilit::YONETICI.0, kilit::YONETICI.1.into()),
        }
    }
    /// Çok kullanıcılı kullanımda ayarlanan süre boyunca girdi yoksa true.
    fn bosta_kaldi(&mut self, ctx: &egui::Context) -> bool {
        let sinir = self.v.ayar.kilit_dk as u64 * 60;
        if self.db.oturum.is_none() || sinir == 0 {
            self.girdi = (Instant::now(), util::simdi());
            return false;
        }
        let gecen = self
            .girdi
            .0
            .elapsed()
            .as_secs()
            .max(util::simdi().saturating_sub(self.girdi.1));
        if gecen >= sinir {
            return true;
        }
        use egui::Event::*;
        let var = ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    Key { .. }
                        | Text(_)
                        | Paste(_)
                        | Copy
                        | Cut
                        | Ime(_)
                        | PointerMoved(_)
                        | PointerButton { .. }
                        | MouseWheel { .. }
                        | Touch { .. }
                        | Zoom(_)
                )
            })
        });
        if var {
            self.girdi = (Instant::now(), util::simdi());
        }
        ctx.request_repaint_after(Duration::from_secs(if var { sinir } else { sinir - gecen }));
        false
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
            Onay::KullaniciPasif(id) => kullanicilar::pasiflestir(self, id),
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
        if let Some(o) = &self.db.oturum {
            let ad = format!("{} · {}", o.ad, o.rol.ad());
            let mut parola = false;
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.small_button("Kilitle").clicked() {
                    self.cikis = Some(Cikis::Kilitle);
                }
                parola = ui
                    .small_button("Parolam")
                    .on_hover_text("Kendi parolanızı değiştirin")
                    .clicked();
            });
            ui.add(egui::Label::new(RichText::new(ad).small().color(palet().menu_yazi)).truncate());
            if parola {
                self.ayar.sifre = Some(sifre::Form::yeni(sifre::Tur::ParolaDegistir));
            }
        }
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
            if !liste.iter().any(|(e, _)| self.ekran_acik(*e)) {
                continue;
            }
            ui.add_space(8.0);
            ui.label(RichText::new(g).color(palet().menu_yazi).size(13.0));
            for (e, ad) in liste {
                if self.ekran_acik(*e) {
                    menu_ogesi(ui, &mut self.ekran, *e, ad);
                }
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
            if self.ekran_acik(Ekran::Ayar) {
                menu_ogesi(ui, &mut self.ekran, Ekran::Ayar, "Ayarlar");
            }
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
            let (kisayollar, ozet) = if self.alis_gorur() {
                (
                    KISAYOLLAR.to_string(),
                    "F2 satış · F3 alış · F4 tahsilat · F5 ödeme",
                )
            } else {
                (satis_kisayollari(), "F2 satış · F4 tahsilat")
            };
            ui.add_space(4.0);
            ui.label(
                RichText::new("Klavye kısayolları")
                    .small()
                    .color(palet().menu_yazi),
            )
            .on_hover_text(&kisayollar);
            ui.label(RichText::new(ozet).small().color(palet().menu_yazi))
                .on_hover_text(kisayollar);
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
            || self.kul.acik()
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

/// Satış rolünde kapalı işlerin kısayolları yazılmaz.
fn satis_kisayollari() -> String {
    KISAYOLLAR
        .lines()
        .filter(|l| {
            !["F3", "F5", "F6", "Delete"]
                .iter()
                .any(|k| l.starts_with(k))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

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
        // Bütün geçişler (menü, kısayol, panel) burada süzülür.
        if !self.ekran_acik(self.ekran) {
            self.ekran = Ekran::Panel;
        }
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
        kullanicilar::formlar(self, &ctx);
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
