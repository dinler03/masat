//! Ekranlar ve ortak arayüz parçaları. Tasarım: beyaz zemin, sol menü, tek vurgu rengi (bordo).
pub mod ayarlar;
pub mod cari;
pub mod evrak;
pub mod fatura;
pub mod finans;
pub mod panel;
pub mod raporlar;
pub mod stok;

use crate::rapor::Rapor;
use crate::util::*;
use eframe::egui::{self, Color32, RichText, Ui};
use egui_extras::{Column, TableBuilder};

pub const BORDO: Color32 = Color32::from_rgb(163, 45, 45);
pub const BORDO_KOYU: Color32 = Color32::from_rgb(121, 31, 31);
pub const BORDO_ACIK: Color32 = Color32::from_rgb(252, 235, 235);
pub const INK: Color32 = Color32::from_rgb(28, 28, 32);
pub const SOLUK: Color32 = Color32::from_rgb(100, 100, 110);
pub const CIZGI: Color32 = Color32::from_rgb(226, 226, 232);
pub const ZEMIN_2: Color32 = Color32::from_rgb(249, 249, 250);
pub const KUTU: Color32 = Color32::from_rgb(244, 244, 246);
pub const KIRMIZI: Color32 = Color32::from_rgb(192, 38, 45);
pub const YESIL: Color32 = Color32::from_rgb(59, 109, 17);
pub const YESIL_KOYU: Color32 = Color32::from_rgb(39, 80, 10);

pub fn stil(ctx: &egui::Context) {
    use egui::{CornerRadius, FontId, Stroke, TextStyle};
    let mut v = egui::Visuals::light();
    v.panel_fill = Color32::WHITE;
    v.window_fill = Color32::WHITE;
    v.extreme_bg_color = Color32::WHITE;
    v.faint_bg_color = Color32::from_rgb(248, 248, 250);
    v.override_text_color = Some(INK);
    v.selection.bg_fill = BORDO_ACIK;
    v.selection.stroke = Stroke::new(1.0, BORDO_KOYU);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, CIZGI);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(6);
    }
    v.widgets.inactive.bg_fill = Color32::WHITE;
    v.widgets.inactive.weak_bg_fill = Color32::WHITE;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(205, 205, 212));
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(250, 245, 245);
    v.widgets.hovered.bg_fill = Color32::WHITE;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDO);
    v.widgets.active.weak_bg_fill = BORDO_ACIK;
    v.widgets.active.bg_stroke = Stroke::new(1.0, BORDO);
    v.widgets.open.weak_bg_fill = Color32::WHITE;
    v.window_stroke = Stroke::new(1.0, CIZGI);
    v.striped = true;
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.0));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(15.0));
        s.text_styles
            .insert(TextStyle::Heading, FontId::proportional(24.0));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(12.5));
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size.y = 30.0;
    });
}

pub fn birincil(t: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(t).color(Color32::WHITE).strong())
        .fill(BORDO)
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
/// Özet kutularını mevcut genişliğe eşit bölerek tek satırda gösterir (dar pencerede taşmaz).
pub fn kartlar(ui: &mut Ui, k: &[(&str, String, Color32)]) {
    ui.columns(k.len().max(1), |c| {
        for (ui, (a, b, r)) in c.iter_mut().zip(k) {
            kart(ui, a, b.clone(), *r);
        }
    });
    ui.add_space(4.0);
}
pub fn kart(ui: &mut Ui, etiket: &str, deger: String, renk: Color32) {
    egui::Frame::new()
        .fill(KUTU)
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(etiket).color(SOLUK).size(13.0));
            ui.add(
                egui::Label::new(RichText::new(deger).size(20.0).strong().color(renk)).truncate(),
            );
        });
}
pub fn alt_baslik(ui: &mut Ui, t: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(t).strong().size(16.0));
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
    tablo_ic(ui, id, kol, satirlar, vurgu, secili, yukseklik, None).0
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
) -> (Option<usize>, bool) {
    let top: f64 = kol.iter().map(|k| k.1).sum::<f64>().max(1.0);
    let gnis = (ui.available_width() - 12.0).max(200.0) as f64;
    // Alt satırların (vurgu 3) metni boş sütunların üzerine taşabilir; tablonun sağ kenarında kesilir.
    let sag = ui.max_rect().right();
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
            Column::remainder().at_least(40.0)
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
                    RichText::new(&k.0).strong().color(BORDO_KOYU).size(13.0),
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
                Some(1) => KIRMIZI,
                Some(2) => YESIL,
                _ => INK,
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
                        if j + 1 == kol.len() {
                            if let Some(x) = alt_bas {
                                alt_satir(ui, alt_metin, x, sag);
                            }
                        }
                    } else {
                        hucre(ui, s, k.2, RichText::new(s).color(renk).size(14.0));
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
                .color(SOLUK),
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
    let g = ui
        .painter()
        .layout_no_wrap(s.to_string(), egui::FontId::proportional(12.5), SOLUK);
    let y = r.center().y - g.size().y / 2.0;
    ui.ctx()
        .layer_painter(ui.layer_id())
        .with_clip_rect(kirp)
        .galley(egui::pos2(x + 14.0, y), g, SOLUK);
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
    let t = tablo(ui, id, &r.kolonlar, &r.satirlar, &r.vurgu, None, tablo_h);
    if r.satirlar.is_empty() {
        ui.label(RichText::new("Bu aralıkta kayıt yok.").color(SOLUK));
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
                            .color(if son { INK } else { SOLUK })
                            .strong(),
                    );
                    ui.label(if son {
                        RichText::new(b).strong().size(17.0)
                    } else {
                        RichText::new(b)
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
                if let Some(b) = bos {
                    if ui.selectable_label(sec.is_none(), b).clicked() {
                        *sec = None;
                        degisti = true;
                    }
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
pub fn metin(ui: &mut Ui, s: &mut String, w: f32, ipucu: &str) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(s)
            .desired_width(w)
            .hint_text(ipucu),
    )
}
/// Form satırı: solda etiket, sağda alan (egui::Grid içinde).
pub fn satir(ui: &mut Ui, etiket: &str, f: impl FnOnce(&mut Ui)) {
    ui.label(RichText::new(etiket).color(SOLUK));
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
        ui.label(RichText::new("Tarih").color(SOLUK));
        metin(ui, bas, 104.0, "GG.AA.YYYY");
        ui.label("–");
        metin(ui, bit, 104.0, "GG.AA.YYYY");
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
            if ui.small_button(ad).clicked() {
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
/// Formlarda kullanılan pencere; kapatılması istenirse true döner.
pub fn pencere(
    ctx: &egui::Context,
    id: &str,
    baslik: &str,
    gnis: f32,
    f: impl FnOnce(&mut Ui) -> bool,
) -> bool {
    let mut kapat = false;
    let r = egui::Modal::new(egui::Id::unique(id)).show(ctx, |ui| {
        ui.set_width(gnis);
        ui.label(RichText::new(baslik).size(19.0).strong());
        ui.add_space(8.0);
        kapat = f(ui);
    });
    kapat || r.should_close()
}
