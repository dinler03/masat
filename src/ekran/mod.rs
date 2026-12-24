// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
//! Ekranlar ve ortak arayüz parçaları. Tasarım (Çini): kobalt sol menü, turkuaz özet şeridi,
//! domates kırmızısı ana düğmeler; aydınlık ve karanlık tema.
pub mod ayarlar;
pub mod cari;
pub mod evrak;
pub mod fatura;
pub mod finans;
pub mod kilit;
pub mod kullanicilar;
pub mod panel;
pub mod personel;
pub mod raporlar;
pub mod sifre;
pub mod stok;

use crate::rapor::Rapor;
use crate::util::*;
use eframe::egui::{self, Color32, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use std::sync::atomic::{AtomicBool, Ordering};

/// Temanın renkleri. Ekranlar rengi her karede `palet()` üzerinden okur; sabit renk kullanılmaz.
pub struct Palet {
    pub zemin: Color32,
    pub zemin_2: Color32,
    /// Açılır pencere ve listelerin zemini.
    pub pencere: Color32,
    /// Yazı alanlarının zemini.
    pub alan: Color32,
    pub ink: Color32,
    pub soluk: Color32,
    pub cizgi: Color32,
    /// Düğme ve yazı alanı çerçevesi.
    pub cerceve: Color32,
    /// Tablo başlıkları ve seçili öğe yazısı.
    pub baslik: Color32,
    pub secim: Color32,
    pub birincil: Color32,
    pub birincil_yazi: Color32,
    pub kirmizi: Color32,
    pub kirmizi_zemin: Color32,
    pub yesil: Color32,
    pub yesil_zemin: Color32,
    pub menu: Color32,
    pub menu_uzeri: Color32,
    pub menu_yazi: Color32,
    pub menu_secili: Color32,
    pub menu_secili_yazi: Color32,
}
const fn r(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}
/// Özet şeridi iki temada da aynıdır: turkuaz üstüne lacivert yazı, olumsuz değerler koyu kırmızı.
const SERIT: Color32 = r(0x19C5BC);
const SERIT_YAZI: Color32 = r(0x06213F);
const SERIT_KIRMIZI: Color32 = r(0x7A0A10);
const SERIT_YESIL: Color32 = r(0x064722);
const SERIT_CIZGI: Color32 = r(0x139A97);
static AYDINLIK: Palet = Palet {
    zemin: r(0xFFFFFF),
    zemin_2: r(0xEEF3FF),
    pencere: r(0xFFFFFF),
    alan: r(0xFFFFFF),
    ink: r(0x0C1B4D),
    soluk: r(0x55618C),
    cizgi: r(0xD3DCF7),
    cerceve: r(0xAEBBE6),
    baslik: r(0x1238B8),
    secim: r(0xC4F1EE),
    birincil: r(0xD92B24),
    birincil_yazi: r(0xFFFFFF),
    kirmizi: r(0xC81E1E),
    kirmizi_zemin: r(0xFFE6E4),
    yesil: r(0x136B33),
    yesil_zemin: r(0xD3F6F3),
    menu: r(0x1238B8),
    menu_uzeri: r(0x2C52D0),
    menu_yazi: r(0xDCE5FF),
    menu_secili: r(0xFFFFFF),
    menu_secili_yazi: r(0x1238B8),
};
static KARANLIK: Palet = Palet {
    zemin: r(0x0A1233),
    zemin_2: r(0x141F50),
    pencere: r(0x111A45),
    alan: r(0x070D28),
    ink: r(0xEAF0FF),
    soluk: r(0x9DABDA),
    cizgi: r(0x26336E),
    cerceve: r(0x4456A0),
    baslik: r(0x5FE3DA),
    secim: r(0x1B3A86),
    birincil: r(0xFF5A4F),
    birincil_yazi: r(0x2A0503),
    kirmizi: r(0xFF9A91),
    kirmizi_zemin: r(0x4A1426),
    yesil: r(0x5BD98A),
    yesil_zemin: r(0x0B3F4A),
    menu: r(0x0F2C96),
    menu_uzeri: r(0x2445B8),
    menu_yazi: r(0xCBD8FF),
    menu_secili: r(0x19C5BC),
    menu_secili_yazi: r(0x06213F),
};
static KOYU: AtomicBool = AtomicBool::new(false);
pub fn palet() -> &'static Palet {
    if KOYU.load(Ordering::Relaxed) {
        &KARANLIK
    } else {
        &AYDINLIK
    }
}
/// Başlık ve tutarlarda kullanılan yarı kalın yazı tipi.
pub fn kalin() -> egui::FontFamily {
    egui::FontFamily::Name("kalin".into())
}
/// Yazı tipleri programın içindedir; Linux ve Windows'ta aynı görünür. Rakamlar eşit genişliktedir.
fn yazi_tipleri(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    for (ad, veri) in [
        (
            "acik_sans",
            &include_bytes!("../../assets/yazi/OpenSans-Regular.ttf")[..],
        ),
        (
            "acik_sans_kalin",
            &include_bytes!("../../assets/yazi/OpenSans-Semibold.ttf")[..],
        ),
    ] {
        f.font_data
            .insert(ad.into(), egui::FontData::from_static(veri).into());
    }
    let yedek = f
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for (aile, ad) in [
        (egui::FontFamily::Proportional, "acik_sans"),
        (kalin(), "acik_sans_kalin"),
    ] {
        let mut l = vec![ad.to_string()];
        l.extend(yedek.iter().cloned());
        f.families.insert(aile, l);
    }
    ctx.set_fonts(f);
}
/// Temayı değiştirir; pencere çerçevesine de bildirir.
pub fn tema_uygula(ctx: &egui::Context, koyu: bool) {
    if KOYU.load(Ordering::Relaxed) == koyu {
        return;
    }
    KOYU.store(koyu, Ordering::Relaxed);
    renkler(ctx);
}
fn renkler(ctx: &egui::Context) {
    use egui::{CornerRadius, Stroke};
    let p = palet();
    let koyu = KOYU.load(Ordering::Relaxed);
    let (tema, sistem, mut v) = if koyu {
        (
            egui::Theme::Dark,
            egui::SystemTheme::Dark,
            egui::Visuals::dark(),
        )
    } else {
        (
            egui::Theme::Light,
            egui::SystemTheme::Light,
            egui::Visuals::light(),
        )
    };
    v.panel_fill = p.zemin;
    v.window_fill = p.pencere;
    v.extreme_bg_color = p.alan;
    v.text_edit_bg_color = Some(p.alan);
    v.faint_bg_color = p.zemin_2;
    v.override_text_color = Some(p.ink);
    v.weak_text_color = Some(p.soluk);
    v.selection.bg_fill = p.secim;
    v.selection.stroke = Stroke::new(1.0, p.baslik);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.cizgi);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(5);
        w.bg_fill = p.alan;
        w.weak_bg_fill = p.pencere;
        w.bg_stroke = Stroke::new(1.0, p.baslik);
        w.fg_stroke = Stroke::new(1.5, p.baslik);
    }
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.cerceve);
    v.widgets.hovered.weak_bg_fill = p.zemin_2;
    v.widgets.active.weak_bg_fill = p.secim;
    v.widgets.active.fg_stroke = Stroke::new(1.5, p.ink);
    v.window_stroke = Stroke::new(1.0, p.cizgi);
    v.grid.striped = true;
    v.table.striped = true;
    v.table.cell_margin = egui::Margin::symmetric(4, 4);
    // Sistem teması değişse de programın kendi seçimi geçerli kalır.
    ctx.set_theme(tema);
    ctx.set_visuals_of(tema, v);
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(sistem));
}

pub fn stil(ctx: &egui::Context) {
    use egui::{FontId, TextStyle};
    yazi_tipleri(ctx);
    renkler(ctx);
    ctx.all_styles_mut(|s| {
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.5));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.5));
        s.text_styles
            .insert(TextStyle::Heading, FontId::new(24.0, kalin()));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(12.0));
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 5.0);
        s.spacing.interact_size.y = 30.0;
    });
}

pub fn birincil(t: &str) -> egui::Button<'_> {
    egui::Button::new(
        RichText::new(t)
            .color(palet().birincil_yazi)
            .family(kalin()),
    )
    .fill(palet().birincil)
    .stroke(egui::Stroke::NONE)
}
/// Sayfa başlığı; sağ tarafa düğmeler eklenir.
pub fn baslik(ui: &mut Ui, t: &str, sag: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.heading(t);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), sag);
    });
    ui.add_space(6.0);
}
/// Özet şeridi: değerler tek turkuaz bantta, eşit genişlikte ve ince çizgilerle ayrılmış durur.
/// Renk olarak palet().kirmizi verilen değerler koyu kırmızı, diğerleri lacivert yazılır.
pub fn kartlar(ui: &mut Ui, k: &[(&str, String, Color32)]) {
    let n = k.len().max(1) as f32;
    let (alan, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 64.0), egui::Sense::hover());
    ui.painter().rect_filled(alan, 6, SERIT);
    let w = alan.width() / n;
    for (i, (etiket, deger, renk)) in k.iter().enumerate() {
        let x = alan.left() + w * i as f32;
        if i > 0 {
            ui.painter().vline(
                x,
                alan.top() + 12.0..=alan.bottom() - 12.0,
                egui::Stroke::new(1.0, SERIT_CIZGI),
            );
        }
        let ic = egui::Rect::from_min_max(
            egui::pos2(x + 14.0, alan.top() + 9.0),
            egui::pos2(x + w - 8.0, alan.bottom() - 6.0),
        );
        // Ayrı çocuk alan: şeridin altındaki yerleşimi (imleci) etkilemez.
        let mut cocuk = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(ic)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        {
            let ui = &mut cocuk;
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add(
                egui::Label::new(RichText::new(*etiket).color(SERIT_YAZI).size(12.5)).truncate(),
            );
            let yazi = if *renk == palet().kirmizi {
                SERIT_KIRMIZI
            } else if *renk == palet().yesil {
                SERIT_YESIL
            } else {
                SERIT_YAZI
            };
            ui.add(
                egui::Label::new(
                    RichText::new(deger)
                        .size(if w < 150.0 { 16.0 } else { 19.0 })
                        .family(kalin())
                        .color(yazi),
                )
                .truncate(),
            );
        }
    }
    ui.add_space(4.0);
}
/// Sola yaslı menü öğesi (sol menü ve rapor listesi).
pub fn menu_dugmesi(
    ui: &mut Ui,
    ad: &str,
    secili: bool,
    (yazi, secili_yazi): (Color32, Color32),
    (uzeri, secili_zemin): (Color32, Color32),
    boyut: egui::Vec2,
) -> bool {
    ui.allocate_ui_with_layout(
        boyut,
        egui::Layout::top_down_justified(egui::Align::Min),
        |ui| {
            let w = &mut ui.visuals_mut().widgets;
            w.inactive.weak_bg_fill = Color32::TRANSPARENT;
            w.inactive.bg_stroke = egui::Stroke::NONE;
            w.hovered.weak_bg_fill = uzeri;
            w.hovered.bg_stroke = egui::Stroke::NONE;
            w.active.weak_bg_fill = uzeri;
            w.active.bg_stroke = egui::Stroke::new(1.0, yazi);
            let t = RichText::new(ad).color(if secili { secili_yazi } else { yazi });
            let mut b = egui::Button::new(if secili { t.family(kalin()) } else { t })
                .min_size(egui::vec2(0.0, boyut.y));
            if secili {
                b = b.fill(secili_zemin);
            }
            ui.add(b).clicked()
        },
    )
    .inner
}
pub fn alt_baslik(ui: &mut Ui, t: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(t).family(kalin()).size(16.0));
}

/// Kolon tanımı (başlık, göreli genişlik, hizalama) ve metin satırlarıyla tablo çizer.
/// Tıklanan satırın sırasını döndürür. vurgu: 1 kırmızı, 2 yeşil.
pub fn tablo(
    ui: &mut Ui,
    id: &str,
    kol: &[(String, f64, char)],
    satirlar: &[Vec<String>],
    vurgu: &[u8],
    secili: Option<usize>,
    yukseklik: f32,
) -> Option<usize> {
    tablo_ic(ui, id, kol, satirlar, vurgu, secili, yukseklik, None, None).0
}
/// Hücre rengi: (satır, sütun, metin) -> renk. None: satırın kendi rengi.
pub type HucreRengi<'a> = &'a dyn Fn(usize, usize, &str) -> Option<Color32>;
/// `tablo` gibi, ama bazı hücreler kendi rengiyle yazılır (ör. bakiye sütunu).
#[allow(clippy::too_many_arguments)]
pub fn tablo_renkli(
    ui: &mut Ui,
    id: &str,
    kol: &[(String, f64, char)],
    satirlar: &[Vec<String>],
    vurgu: &[u8],
    secili: Option<usize>,
    yukseklik: f32,
    renk: HucreRengi,
) -> Option<usize> {
    tablo_ic(
        ui,
        id,
        kol,
        satirlar,
        vurgu,
        secili,
        yukseklik,
        None,
        Some(renk),
    )
    .0
}
/// Cari bakiyesinin rengi: alacaklıysak (cari bize borçlu, +) yeşil, borçluysak (-) kırmızı.
pub fn bakiye_rengi(b: f64) -> Color32 {
    if b > 0.005 {
        palet().yesil
    } else if b < -0.005 {
        palet().kirmizi
    } else {
        palet().ink
    }
}
/// Tablodaki bakiye metninin rengi ("-73.964,00" kırmızı); sayı değilse None.
pub fn bakiye_hucresi(s: &str) -> Option<Color32> {
    sayi(s).filter(|_| !s.trim().is_empty()).map(bakiye_rengi)
}
/// Cari bakiyesi etiketi: "Alacağımız: 4.145,60 TL" / "Borcumuz: …", bakiye rengiyle.
pub fn bakiye_etiketi(b: f64) -> RichText {
    let ad = if b > 0.005 {
        "Alacağımız"
    } else if b < -0.005 {
        "Borcumuz"
    } else {
        "Bakiye"
    };
    RichText::new(format!("{ad}: {} TL", para(b.abs()))).color(bakiye_rengi(b))
}
/// (tıklanan satır, çift tıklandı mı)
#[allow(clippy::too_many_arguments)]
fn tablo_ic(
    ui: &mut Ui,
    id: &str,
    kol: &[(String, f64, char)],
    satirlar: &[Vec<String>],
    vurgu: &[u8],
    secili: Option<usize>,
    yukseklik: f32,
    kaydir: Option<usize>,
    hucre_rengi: Option<HucreRengi>,
) -> (Option<usize>, bool) {
    let top: f64 = kol.iter().map(|k| k.1).sum::<f64>().max(1.0);
    let gnis = (ui.available_width() - 12.0).max(200.0) as f64;
    // Alt satırların (vurgu 3) metni boş sütunların üzerine taşabilir; tablonun sağ kenarında kesilir.
    let sag = ui.max_rect().right();
    // Son sütun kalan genişliği alır. Column::remainder pencere küçülünce daralmadığı için elle hesaplanır.
    let bosluk = ui.visuals().table.cell_margin.sum().x * kol.len() as f32;
    let onceki: f32 = kol
        .iter()
        .take(kol.len().saturating_sub(1))
        .map(|k| (k.1 / top * gnis) as f32 - 8.0)
        .sum();
    let son =
        (ui.available_width() - ui.spacing().scroll.allocated_width() - bosluk - onceki).max(40.0);
    let mut tik = None;
    let mut cift = false;
    let mut t = TableBuilder::new(ui)
        .id_salt(id)
        .striped(true)
        .sense(egui::Sense::click())
        .max_scroll_height(yukseklik)
        .min_scrolled_height(0.0)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center));
    if let Some(k) = kaydir {
        t = t.scroll_to_row(k, None);
    }
    for (i, k) in kol.iter().enumerate() {
        let w = (k.1 / top * gnis) as f32;
        t = t.column(if i + 1 == kol.len() {
            Column::exact(son).clip(true)
        } else {
            Column::exact(w - 8.0).clip(true)
        });
    }
    t.header(28.0, |mut h| {
        for k in kol {
            h.col(|ui| {
                hucre(
                    ui,
                    &k.0,
                    k.2,
                    RichText::new(&k.0)
                        .family(kalin())
                        .color(palet().baslik)
                        .size(12.5),
                );
            });
        }
    })
    .body(|body| {
        let yukseklikler =
            (0..satirlar.len()).map(|i| if vurgu.get(i) == Some(&3) { 20.0 } else { 28.0 });
        body.heterogeneous_rows(yukseklikler, |mut row| {
            let i = row.index();
            row.set_selected(secili == Some(i));
            let alt = vurgu.get(i) == Some(&3);
            let renk = match vurgu.get(i) {
                Some(1) => palet().kirmizi,
                Some(2) => palet().yesil,
                _ => palet().ink,
            };
            // Alt satırın metni, sağdaki hücrelerin arka planı üstüne binmesin diye en son hücrede çizilir;
            // başlangıç noktası metnin bulunduğu hücrenin sol kenarıdır.
            let mut alt_bas: Option<f32> = None;
            let alt_metin = satirlar[i]
                .iter()
                .find(|s| !s.is_empty())
                .map(|s| s.as_str())
                .unwrap_or("");
            for (j, k) in kol.iter().enumerate() {
                let s = satirlar[i].get(j).map(|s| s.as_str()).unwrap_or("");
                row.col(|ui| {
                    if alt {
                        if alt_bas.is_none() && !s.is_empty() {
                            alt_bas = Some(ui.max_rect().left());
                        }
                        if j + 1 == kol.len()
                            && let Some(x) = alt_bas
                        {
                            alt_satir(ui, alt_metin, x, sag);
                        }
                    } else {
                        let r = hucre_rengi.and_then(|f| f(i, j, s)).unwrap_or(renk);
                        hucre(ui, s, k.2, RichText::new(s).color(r).size(14.0));
                    }
                });
            }
            let r = row.response();
            if r.clicked() {
                tik = Some(i);
            }
            if r.double_clicked() {
                tik = Some(i);
                cift = true;
            }
        });
    });
    (tik, cift)
}

/// Klavyeyle gezilebilen liste sonucu: seçilen satır, açma (Enter / çift tık) ve silme (Delete) isteği.
#[derive(Default)]
pub struct Secim {
    pub tik: Option<usize>,
    pub ac: bool,
    pub sil: bool,
}

fn modal_id() -> egui::Id {
    egui::Id::unique("modal_acik")
}
/// Açık bir pencere ya da odaklanmış bir yazı alanı yoksa kısayollar çalışır.
pub fn klavye_serbest(ctx: &egui::Context) -> bool {
    !ctx.egui_wants_keyboard_input()
        && !ctx.data(|d| d.get_temp::<bool>(modal_id()).unwrap_or(false))
}
pub fn modal_ayarla(ctx: &egui::Context, acik: bool) {
    ctx.data_mut(|d| d.insert_temp(modal_id(), acik));
}

/// Ekranın ana listesi: yukarı/aşağı ok, Page Up/Down, Home/End ile gezinme; Enter açar, Delete siler.
pub fn liste(
    ui: &mut Ui,
    id: &str,
    kol: &[(String, f64, char)],
    satirlar: &[Vec<String>],
    vurgu: &[u8],
    secili: Option<usize>,
    yukseklik: f32,
) -> Secim {
    liste_renkli(
        ui,
        id,
        kol,
        satirlar,
        vurgu,
        secili,
        yukseklik,
        &|_, _, _| None,
    )
}
/// `liste` gibi, ama bazı hücreler kendi rengiyle yazılır.
#[allow(clippy::too_many_arguments)]
pub fn liste_renkli(
    ui: &mut Ui,
    id: &str,
    kol: &[(String, f64, char)],
    satirlar: &[Vec<String>],
    vurgu: &[u8],
    secili: Option<usize>,
    yukseklik: f32,
    renk: HucreRengi,
) -> Secim {
    let n = satirlar.len();
    let mut s = Secim::default();
    let mut kaydir = None;
    if n > 0 && klavye_serbest(ui.ctx()) {
        use egui::Key::*;
        let k = ui.input(|i| {
            [
                ArrowUp, ArrowDown, PageUp, PageDown, Home, End, Enter, Delete,
            ]
            .map(|k| i.key_pressed(k))
        });
        let m = secili.unwrap_or(0) as i64;
        let yeni = if secili.is_none() && (k[0] || k[1]) {
            Some(0)
        } else if k[0] {
            Some(m - 1)
        } else if k[1] {
            Some(m + 1)
        } else if k[2] {
            Some(m - 10)
        } else if k[3] {
            Some(m + 10)
        } else if k[4] {
            Some(0)
        } else if k[5] {
            Some(n as i64 - 1)
        } else {
            None
        };
        if let Some(y) = yeni {
            let y = y.clamp(0, n as i64 - 1) as usize;
            s.tik = Some(y);
            kaydir = Some(y);
        }
        if secili.is_some() {
            s.ac = k[6];
            s.sil = k[7];
        }
    }
    let (tik, cift) = tablo_ic(
        ui,
        id,
        kol,
        satirlar,
        vurgu,
        s.tik.or(secili),
        yukseklik,
        kaydir,
        Some(renk),
    );
    if tik.is_some() {
        s.tik = tik;
    }
    if cift {
        s.ac = true;
    }
    s
}
/// Arama kutusu; Ctrl+F ile odaklanır.
pub fn arama(ui: &mut Ui, s: &mut String, w: f32, ipucu: &str) {
    let r = metin(ui, s, w, ipucu);
    if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F))
        && !ui
            .ctx()
            .data(|d| d.get_temp::<bool>(modal_id()).unwrap_or(false))
    {
        r.request_focus();
    }
}
/// Ctrl+S veya Ctrl+Enter.
pub fn kaydet_tusu(ctx: &egui::Context) -> bool {
    ctx.input(|i| {
        i.modifiers.command && (i.key_pressed(egui::Key::S) || i.key_pressed(egui::Key::Enter))
    })
}
/// Formların alt düğmeleri. Kaydet'e basılırsa (ya da Ctrl+S) kaydet = true; Vazgeç'e basılırsa true döner.
pub fn form_butonlari(ui: &mut Ui, kaydet: &mut bool) -> bool {
    ui.add_space(10.0);
    let mut k = false;
    ui.horizontal(|ui| {
        if ui.add(birincil("Kaydet")).on_hover_text("Ctrl+S").clicked() || kaydet_tusu(ui.ctx()) {
            *kaydet = true;
        }
        if ui.button("Vazgeç").on_hover_text("Esc").clicked() {
            k = true;
        }
        ui.label(
            RichText::new("Ctrl+S kaydet · Esc kapat · Tab sonraki alan")
                .small()
                .color(palet().soluk),
        );
    });
    k
}
/// Alt satır metni (ör. fatura kalemi): küçük ve soluk, hücreden taşarak tablonun sağ kenarına kadar yazılır.
fn alt_satir(ui: &mut Ui, s: &str, x: f32, sag: f32) {
    if s.is_empty() {
        return;
    }
    let r = ui.max_rect();
    let cr = ui.clip_rect();
    let kirp = egui::Rect::from_min_max(egui::pos2(x, cr.top()), egui::pos2(sag, cr.bottom()));
    let g = ui.painter().layout_no_wrap(
        s.to_string(),
        egui::FontId::proportional(12.5),
        palet().soluk,
    );
    let y = r.center().y - g.size().y / 2.0;
    ui.ctx()
        .layer_painter(ui.layer_id())
        .with_clip_rect(kirp)
        .galley(egui::pos2(x + 14.0, y), g, palet().soluk);
}
fn hucre(ui: &mut Ui, _s: &str, hiza: char, rt: RichText) {
    let l = egui::Label::new(rt).truncate().selectable(false);
    match hiza {
        'R' => {
            // Sağa yaslı metin hücre kenarına dayanmasın (son harfin ucu kırpılıyordu).
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(3.0);
                ui.add(l)
            });
        }
        'C' => {
            ui.with_layout(
                egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                |ui| ui.add(l),
            );
        }
        _ => {
            ui.add(l);
        }
    }
}
/// Raporu tablo + özet satırlarıyla gösterir.
/// Raporu tablo + özet satırlarıyla gösterir. yukseklik: tablo ve özetin birlikte kaplayacağı en büyük alan;
/// özet satırlarına önce yer ayrılır, tablo kalan alanda kayar (özet hiçbir zaman ekrandan taşmaz).
pub fn rapor_goster(ui: &mut Ui, id: &str, r: &Rapor, yukseklik: f32) -> Option<usize> {
    // Özet ızgarasında her satır ~34 piksel (30 kontrol yüksekliği + 4 boşluk); son satır daha büyük yazılır.
    let ozet_h = if r.ozet.is_empty() {
        0.0
    } else {
        14.0 + r.ozet.len() as f32 * 34.0 + 6.0
    };
    let bos_h = if r.satirlar.is_empty() { 26.0 } else { 0.0 };
    let tablo_h = (yukseklik - ozet_h - bos_h - 34.0).max(60.0);
    // Cari ekstresi: "Bakiye" sütunu ve son özet satırı bakiyenin işaretine göre renklenir.
    let bakiye_sutunu = r
        .bakiye
        .and_then(|_| r.kolonlar.iter().position(|k| k.0 == "Bakiye"));
    let renk = |_: usize, j: usize, s: &str| {
        if Some(j) == bakiye_sutunu {
            bakiye_hucresi(s)
        } else {
            None
        }
    };
    let t = tablo_renkli(
        ui,
        id,
        &r.kolonlar,
        &r.satirlar,
        &r.vurgu,
        None,
        tablo_h,
        &renk,
    );
    if r.satirlar.is_empty() {
        ui.label(RichText::new("Bu aralıkta kayıt yok.").color(palet().soluk));
    }
    if !r.ozet.is_empty() {
        ui.add_space(6.0);
        egui::Grid::new((id, "ozet"))
            .num_columns(2)
            .spacing([28.0, 4.0])
            .striped(false)
            .show(ui, |ui| {
                for (i, (a, b)) in r.ozet.iter().enumerate() {
                    let son = i + 1 == r.ozet.len();
                    ui.label(
                        RichText::new(a)
                            .color(if son { palet().ink } else { palet().soluk })
                            .family(kalin()),
                    );
                    ui.label(match (son, r.bakiye) {
                        (true, Some(x)) => RichText::new(b)
                            .family(kalin())
                            .size(17.0)
                            .color(bakiye_rengi(x)),
                        (true, None) => RichText::new(b).family(kalin()).size(17.0),
                        _ => RichText::new(b),
                    });
                    ui.end_row();
                }
            });
    }
    t
}

/// Aranabilir seçim kutusu. bos: Some("Peşin") gibi boş seçenek. Değişince true döner.
pub fn ara_sec(
    ui: &mut Ui,
    id: impl std::hash::Hash + Copy + std::fmt::Debug,
    sec: &mut Option<i64>,
    ogeler: &[(i64, String)],
    bos: Option<&str>,
    w: f32,
) -> bool {
    let metin = sec
        .and_then(|s| ogeler.iter().find(|o| o.0 == s))
        .map(|o| o.1.clone())
        .unwrap_or_else(|| bos.unwrap_or("Seçin").to_string());
    let fid = egui::Id::unique(id).with("filtre");
    let mut degisti = false;
    // Uzun adlar kutuyu genişletmesin: kutu en fazla w genişliğinde, metin "..." ile kısaltılır.
    ui.scope(|ui| {
        ui.set_max_width(w);
        egui::ComboBox::from_id_salt(id)
            .selected_text(metin)
            .truncate()
            .width(w)
            .height(320.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                let mut f: String = ui.data_mut(|d| d.get_temp::<String>(fid).unwrap_or_default());
                let r = ui.add(
                    egui::TextEdit::singleline(&mut f)
                        .hint_text("Ara")
                        .desired_width(f32::INFINITY),
                );
                if !r.has_focus() && f.is_empty() {
                    r.request_focus();
                }
                ui.data_mut(|d| d.insert_temp(fid, f.clone()));
                let fl = kucuk(f.trim());
                if let Some(b) = bos
                    && ui.selectable_label(sec.is_none(), b).clicked()
                {
                    *sec = None;
                    degisti = true;
                }
                for (k, ad) in ogeler
                    .iter()
                    .filter(|o| fl.is_empty() || kucuk(&o.1).contains(&fl))
                    .take(300)
                {
                    if ui.selectable_label(*sec == Some(*k), ad).clicked() {
                        *sec = Some(*k);
                        degisti = true;
                    }
                }
                if degisti {
                    ui.data_mut(|d| d.remove::<String>(fid));
                    ui.close();
                }
            });
    });
    degisti
}
pub fn sec_metin(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    s: &mut String,
    secenekler: &[&str],
    w: f32,
) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(s.as_str())
        .width(w)
        .show_ui(ui, |ui| {
            for o in secenekler {
                ui.selectable_value(s, o.to_string(), *o);
            }
        });
}
/// Yazarken kendiliğinden biçimlenen alan (para, miktar, tarih, IBAN, telefon). İmleç yerinde kalır.
pub fn bicimli(ui: &mut Ui, s: &mut String, w: f32, ipucu: &str, f: Bicim) -> egui::Response {
    let eski = s.clone();
    let out = egui::TextEdit::singleline(s)
        .desired_width(w)
        .hint_text(ipucu)
        .show(ui);
    let r = out.response.response;
    if r.changed() {
        let k = out
            .cursor_range
            .map(|c| usize::from(c.primary.index))
            .unwrap_or(s.chars().count());
        let (yeni, yer) = f(&eski, s, k);
        if yeni != *s {
            *s = yeni;
            let mut st = out.state;
            st.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                egui::text::CCursor::new(yer),
            )));
            st.store(ui.ctx(), r.id);
            ui.ctx().request_repaint();
        }
    }
    r
}
pub fn para_alani(ui: &mut Ui, s: &mut String, w: f32, ipucu: &str) -> egui::Response {
    bicimli(ui, s, w, ipucu, para_bicimi)
}
pub fn miktar_alani(ui: &mut Ui, s: &mut String, w: f32, ipucu: &str) -> egui::Response {
    bicimli(ui, s, w, ipucu, miktar_bicimi)
}
pub fn tarih_alani(ui: &mut Ui, s: &mut String, w: f32) -> egui::Response {
    let r = bicimli(ui, s, w, "GG.AA.YYYY", tarih_bicimi);
    if r.lost_focus()
        && let Some(t) = tarih_tamamla(s)
    {
        *s = t;
    }
    r
}
pub fn metin(ui: &mut Ui, s: &mut String, w: f32, ipucu: &str) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(s)
            .desired_width(w)
            .hint_text(ipucu),
    )
}
/// Parola kutusu; yanındaki düğme yazılanı gösterir.
pub fn parola_alani(ui: &mut Ui, s: &mut String, w: f32) -> egui::Response {
    ui.horizontal(|ui| {
        let id = ui.scope_id().with("parola_goster");
        let mut goster = ui.data(|d| d.get_temp(id)).unwrap_or(false);
        let r = ui.add(
            egui::TextEdit::singleline(s)
                .password(!goster)
                .desired_width(w),
        );
        if ui
            .small_button(if goster { "Gizle" } else { "Göster" })
            .clicked()
        {
            goster = !goster;
            ui.data_mut(|d| d.insert_temp(id, goster));
        }
        r
    })
    .inner
}
/// Form satırı: solda etiket, sağda alan (egui::Grid içinde).
pub fn satir(ui: &mut Ui, etiket: &str, f: impl FnOnce(&mut Ui)) {
    ui.label(RichText::new(etiket).color(palet().soluk));
    f(ui);
    ui.end_row();
}
pub fn form_izgara(ui: &mut Ui, id: &str, f: impl FnOnce(&mut Ui)) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing([16.0, 10.0])
        .min_col_width(110.0)
        .striped(false)
        .show(ui, f);
}
/// Başlangıç/bitiş tarih alanları ve hızlı seçim düğmeleri. Tarihler GG.AA.YYYY metni olarak tutulur.
pub fn tarih_araligi(ui: &mut Ui, bas: &mut String, bit: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new("Tarih").color(palet().soluk));
        tarih_alani(ui, bas, 104.0);
        ui.label("–");
        tarih_alani(ui, bit, 104.0);
        ui.spacing_mut().button_padding.x = 7.0;
        let b = bugun();
        let (y, m) = (&b[0..4], &b[5..7]);
        let ay_bas = format!("{y}-{m}-01");
        let gecen_bit = gun_ekle(&ay_bas, -1);
        for (ad, x, z) in [
            ("Bu ay", ay_bas.clone(), String::new()),
            (
                "Geçen ay",
                format!("{}-01", &gecen_bit[0..7]),
                gecen_bit.clone(),
            ),
            ("Bu yıl", format!("{y}-01-01"), String::new()),
            ("Tümü", String::new(), String::new()),
        ] {
            if ui.button(ad).clicked() {
                *bas = tarih(&x);
                *bit = tarih(&z);
            }
        }
    });
}
/// Form tarih metinlerini ISO'ya çevirir; hatalıysa None.
pub fn aralik(bas: &str, bit: &str) -> Option<(String, String)> {
    Some((iso(bas)?, iso(bit)?))
}
pub fn pencere_cercevesi(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::popup(&ctx.global_style())
        .inner_margin(20)
        .corner_radius(8)
}
/// Formlarda kullanılan pencere; kapatılması istenirse true döner.
pub fn pencere(
    ctx: &egui::Context,
    id: &str,
    baslik: &str,
    gnis: f32,
    f: impl FnOnce(&mut Ui) -> bool,
) -> bool {
    let mut kapat = false;
    let r = egui::Modal::new(egui::Id::unique(id))
        .frame(pencere_cercevesi(ctx))
        .show(ctx, |ui| {
            ui.set_width(gnis);
            ui.label(RichText::new(baslik).size(19.0).family(kalin()));
            ui.add_space(8.0);
            kapat = f(ui);
        });
    kapat || r.should_close()
}
