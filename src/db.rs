// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
//! SQLite depolama. Tüm veri açılışta ve her yazmadan sonra belleğe (`Veri`) yüklenir;
//! hesaplar bellekteki kopya üzerinde yapılır, yazmalar doğrudan SQLite'a gider.
use crate::anahtar::VeriAnahtari;
use crate::util::{miktar, para, zaman};
use crate::yetki::{Oturum, Yetki};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::path::Path;

pub type Sonuc<T> = Result<T, String>;
pub fn h<E: std::fmt::Display>(e: E) -> String {
    let e = e.to_string();
    if e.contains("readonly database") {
        "Veritabanı açılamadığı için kayıt kaydedilemez. Programı kapatıp yeniden açın veya Ayarlar'dan bir yedeği geri yükleyin.".into()
    } else if e.contains("file is not a database") {
        "Parola yanlış veya dosya bozuk.".into()
    } else {
        e
    }
}
/// Dosyayı açar ve anahtarı bütün diğer komutlardan önce verir. Anahtar verilmişse olmayan dosya
/// ancak `olustur` ile oluşturulur; şifreli dosya kaybolduysa yerine boşu açılmamalı.
pub fn baglan(yol: &Path, anahtar: Option<&VeriAnahtari>, olustur: bool) -> Sonuc<Connection> {
    let mut f = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    if olustur || anahtar.is_none() {
        f |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    let c = Connection::open_with_flags(yol, f).map_err(h)?;
    anahtar_ver(&c, anahtar)?;
    Ok(c)
}
fn anahtar_ver(c: &Connection, anahtar: Option<&VeriAnahtari>) -> Sonuc<()> {
    let _ = c.execute_batch("PRAGMA cipher_log_level = NONE");
    if let Some(k) = anahtar {
        // Hata metni SQL'i (anahtarı) içerebilir; dışarı verilmez.
        c.pragma_update(None, "key", k.pragma().as_str())
            .map_err(|_| "Veritabanı anahtarı verilemedi.".to_string())?;
    }
    Ok(())
}

#[derive(Clone, Default, Debug)]
pub struct Firma {
    pub unvan: String,
    pub vkn: String,
    pub vd: String,
    pub adres: String,
    pub tel: String,
    pub eposta: String,
    pub iban: String,
    pub logo: String,
}

pub const CARI_TIPLERI: [&str; 3] = ["Müşteri", "Tedarikçi", "Müşteri ve tedarikçi"];
#[derive(Clone, Default, Debug)]
pub struct Cari {
    pub id: i64,
    pub kod: String,
    pub unvan: String,
    pub tip: String,
    pub vkn: String,
    pub vd: String,
    pub adres: String,
    pub tel: String,
    pub eposta: String,
    pub vade_gun: i64,
    pub risk: f64,
}

pub const BIRIMLER: [&str; 8] = [
    "Kilogram", "Adet", "Gram", "Litre", "Koli", "Paket", "Çuval", "Metre",
];
pub const KDV_ORANLARI: [f64; 4] = [0.0, 1.0, 10.0, 20.0];
#[derive(Clone, Default, Debug)]
pub struct Urun {
    pub id: i64,
    pub kod: String,
    pub barkod: String,
    pub ad: String,
    pub kategori: String,
    pub birim: String,
    pub kdv: f64,
    pub alis: f64,
    pub satis: f64,
    pub min_stok: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tur {
    #[default]
    Satis,
    Alis,
    SatisIade,
    AlisIade,
}
impl Tur {
    pub const HEPSI: [Tur; 4] = [Tur::Satis, Tur::Alis, Tur::SatisIade, Tur::AlisIade];
    pub fn kod(self) -> &'static str {
        match self {
            Tur::Satis => "satis",
            Tur::Alis => "alis",
            Tur::SatisIade => "satis_iade",
            Tur::AlisIade => "alis_iade",
        }
    }
    pub fn coz(s: &str) -> Tur {
        Tur::HEPSI
            .into_iter()
            .find(|t| t.kod() == s)
            .unwrap_or_default()
    }
    pub fn ad(self) -> &'static str {
        match self {
            Tur::Satis => "Satış faturası",
            Tur::Alis => "Alış faturası",
            Tur::SatisIade => "Satış iadesi",
            Tur::AlisIade => "Alış iadesi",
        }
    }
    pub fn kisa(self) -> &'static str {
        match self {
            Tur::Satis => "Satış",
            Tur::Alis => "Alış",
            Tur::SatisIade => "Satış iadesi",
            Tur::AlisIade => "Alış iadesi",
        }
    }
    pub fn onek(self) -> &'static str {
        match self {
            Tur::Satis => "STF",
            Tur::Alis => "ALF",
            Tur::SatisIade => "SIF",
            Tur::AlisIade => "AIF",
        }
    }
    pub fn satis_mi(self) -> bool {
        matches!(self, Tur::Satis | Tur::SatisIade)
    }
    /// Bu türde fatura yazmak için gereken yetki.
    pub fn yetki(self) -> Yetki {
        if self.satis_mi() {
            Yetki::SatisYaz
        } else {
            Yetki::AlisYaz
        }
    }
    /// Stoğa etkisi: +1 giriş, -1 çıkış.
    pub fn stok(self) -> f64 {
        match self {
            Tur::Alis | Tur::SatisIade => 1.0,
            _ => -1.0,
        }
    }
    /// Cari bakiyeye ve kasaya etkisi: +1 = bize para/alacak gelir (satış, alış iadesi).
    pub fn yon(self) -> f64 {
        match self {
            Tur::Satis | Tur::AlisIade => 1.0,
            _ => -1.0,
        }
    }
}

#[derive(Clone, Default, Debug)]
pub struct Satir {
    pub urun_id: i64,
    pub miktar: f64,
    pub fiyat: f64,
    pub isk: f64,
    pub kdv: f64,
}
impl Satir {
    /// İskonto sonrası, KDV hariç tutar.
    pub fn net(&self) -> f64 {
        self.miktar * self.fiyat * (1.0 - self.isk / 100.0)
    }
    pub fn kdv_tutar(&self) -> f64 {
        self.net() * self.kdv / 100.0
    }
}
#[derive(Clone, Default, Debug)]
pub struct Fatura {
    pub id: i64,
    pub no: String,
    pub tur: Tur,
    pub cari_id: Option<i64>,
    pub tarih: String,
    pub vade: String,
    pub aciklama: String,
    pub hesap_id: Option<i64>,
    pub satirlar: Vec<Satir>,
}
impl Fatura {
    pub fn ara(&self) -> f64 {
        self.satirlar.iter().map(|s| s.net()).sum()
    }
    pub fn kdv(&self) -> f64 {
        self.satirlar.iter().map(|s| s.kdv_tutar()).sum()
    }
    pub fn toplam(&self) -> f64 {
        self.ara() + self.kdv()
    }
}

pub const HESAP_TURLERI: [&str; 3] = ["Kasa", "Banka", "POS"];
#[derive(Clone, Default, Debug)]
pub struct Hesap {
    pub id: i64,
    pub ad: String,
    pub tur: String,
    pub iban: String,
    pub acilis: f64,
}

/// Kasa/banka hareketi. Tahsilat: cariden hesaba para girer. Tediye: hesaptan cariye para çıkar.
/// Virman: hesap_id'den hedef_id'ye aktarım.
#[derive(Clone, Default, Debug)]
pub struct Fin {
    pub id: i64,
    pub tarih: String,
    pub tur: String,
    pub hesap_id: i64,
    pub hedef_id: Option<i64>,
    pub cari_id: Option<i64>,
    pub tutar: f64,
    pub aciklama: String,
}

pub const GIDER_KATEGORILERI: [&str; 9] = [
    "Kira",
    "Elektrik",
    "Su",
    "Doğal gaz",
    "Personel",
    "Yakıt",
    "Nakliye",
    "Vergi ve harç",
    "Diğer",
];
/// Gider tutarı KDV dahildir.
#[derive(Clone, Default, Debug)]
pub struct Gider {
    pub id: i64,
    pub tarih: String,
    pub kategori: String,
    pub aciklama: String,
    pub tutar: f64,
    pub kdv: f64,
    pub hesap_id: i64,
}
impl Gider {
    pub fn kdv_tutar(&self) -> f64 {
        self.tutar - self.tutar / (1.0 + self.kdv / 100.0)
    }
}

/// Fatura dışı stok değişimi: açılış, sayım farkı, fire. maliyet yalnızca girişte kullanılır.
#[derive(Clone, Default, Debug)]
pub struct Duzelt {
    pub id: i64,
    pub urun_id: i64,
    pub tarih: String,
    pub miktar: f64,
    pub maliyet: f64,
    pub aciklama: String,
}

pub const EVRAK_TURLERI: [&str; 2] = ["Çek", "Senet"];
/// Alınan evrak durumları; ilki başlangıç durumudur.
pub const ALINAN_DURUM: [&str; 5] = [
    "Portföyde",
    "Tahsil edildi",
    "Ciro edildi",
    "Karşılıksız",
    "İade edildi",
];
/// Verilen (kendi) evrak durumları; ilki başlangıç durumudur.
pub const VERILEN_DURUM: [&str; 3] = ["Ödenecek", "Ödendi", "İade alındı"];
/// Çek veya senet. Alınan: müşteriden alınır (cari alacağı düşer), sonra tahsil edilir (hesaba girer),
/// bir tedarikçiye ciro edilir (onun borcu düşer) ya da karşılıksız çıkar / iade edilir (alacak geri gelir).
/// Verilen: tedarikçiye verilir (borç düşer), vadesinde hesaptan ödenir ya da iade alınır.
#[derive(Clone, Default, Debug)]
pub struct Evrak {
    pub id: i64,
    pub tur: String,
    pub alinan: bool,
    pub no: String,
    pub banka: String,
    pub borclu: String,
    pub cari_id: Option<i64>,
    pub tutar: f64,
    pub tarih: String,
    pub vade: String,
    pub durum: String,
    pub durum_tarih: String,
    pub hesap_id: Option<i64>,
    pub ciro_id: Option<i64>,
    pub aciklama: String,
}
impl Evrak {
    pub fn acik(&self) -> bool {
        self.durum == "Portföyde" || self.durum == "Ödenecek"
    }
    pub fn belge(&self) -> String {
        format!("{} {}", self.tur, self.no)
    }
}

/// Kasa veya bankadan geçen personel işlemleri. Bunların dışındaki tek tür `Maaş`tır (ayın hak edişi).
pub const PERSONEL_ISLEM: [&str; 3] = ["Avans", "Ödeme", "İade"];
#[derive(Clone, Default, Debug)]
pub struct Personel {
    pub id: i64,
    pub ad: String,
    pub gorev: String,
    pub tel: String,
    pub iban: String,
    pub giris: String,
    /// Boşsa çalışmaya devam ediyor.
    pub cikis: String,
    /// Aylık net maaş.
    pub maas: f64,
    pub aciklama: String,
}
#[derive(Clone, Default, Debug)]
pub struct PersonelHareket {
    pub id: i64,
    pub personel_id: i64,
    pub tur: String,
    pub tarih: String,
    /// Maaşın ait olduğu ay ("YYYY-AA"); diğer türlerde boştur.
    pub donem: String,
    pub tutar: f64,
    /// Maaş dışındaki hareketlerde zorunludur.
    pub hesap_id: Option<i64>,
    pub aciklama: String,
}

/// Programın genel ayarları (ayar tablosunda anahtar/değer olarak saklanır).
#[derive(Clone, Debug)]
pub struct Ayar {
    /// Kapalıyken vade alanları, vadesi geçen uyarıları ve yaşlandırma raporları gizlenir;
    /// yeni faturalar vadesi belirsiz olarak kaydedilir.
    pub vade_takibi: bool,
    /// Karanlık tema (varsayılan: aydınlık).
    pub koyu_tema: bool,
    /// Çok kullanıcılı kullanımda kaç dakika boşta kalınca ekran kilitlenir (0: kapalı).
    pub kilit_dk: u32,
}
impl Default for Ayar {
    fn default() -> Self {
        Ayar {
            vade_takibi: true,
            koyu_tema: false,
            kilit_dk: 10,
        }
    }
}

#[derive(Default)]
pub struct Veri {
    pub firma: Firma,
    pub ayar: Ayar,
    pub cariler: Vec<Cari>,
    pub urunler: Vec<Urun>,
    pub faturalar: Vec<Fatura>,
    pub hesaplar: Vec<Hesap>,
    pub finler: Vec<Fin>,
    pub giderler: Vec<Gider>,
    pub duzeltler: Vec<Duzelt>,
    pub evraklar: Vec<Evrak>,
    pub personeller: Vec<Personel>,
    pub personel_hareketleri: Vec<PersonelHareket>,
}
impl Veri {
    pub fn cari(&self, id: i64) -> Option<&Cari> {
        self.cariler.iter().find(|c| c.id == id)
    }
    pub fn urun(&self, id: i64) -> Option<&Urun> {
        self.urunler.iter().find(|u| u.id == id)
    }
    pub fn hesap(&self, id: i64) -> Option<&Hesap> {
        self.hesaplar.iter().find(|x| x.id == id)
    }
    pub fn cari_ad(&self, id: Option<i64>) -> String {
        id.and_then(|i| self.cari(i))
            .map(|c| c.unvan.clone())
            .unwrap_or_else(|| "Peşin".into())
    }
    pub fn urun_ad(&self, id: i64) -> String {
        self.urun(id)
            .map(|u| u.ad.clone())
            .unwrap_or_else(|| "?".into())
    }
    pub fn hesap_ad(&self, id: i64) -> String {
        self.hesap(id)
            .map(|x| x.ad.clone())
            .unwrap_or_else(|| "?".into())
    }
    pub fn personel(&self, id: i64) -> Option<&Personel> {
        self.personeller.iter().find(|p| p.id == id)
    }
    pub fn personel_ad(&self, id: i64) -> String {
        self.personel(id)
            .map(|p| p.ad.clone())
            .unwrap_or_else(|| "?".into())
    }
    /// Türüne göre sıradaki fatura numarası (STF-0001 ...).
    pub fn sonraki_no(&self, t: Tur) -> String {
        let n = self
            .faturalar
            .iter()
            .filter(|f| f.tur == t)
            .filter_map(|f| f.no.rsplit('-').next()?.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        format!("{}-{:04}", t.onek(), n + 1)
    }
    pub fn sonraki_kod(on: &str, kodlar: impl Iterator<Item = String>) -> String {
        let n = kodlar
            .filter_map(|k| k.strip_prefix(on)?.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        format!("{on}{:03}", n + 1)
    }
}

/// Veritabanı yapısının sürümü (`PRAGMA user_version`). Yapı değişince artırılır; eski program
/// yeni dosyayı açıp anlamadığı kayıtları yok saymasın diye denetlenir.
pub const SEMA_SURUM: i64 = 2;
fn surum_denetle(c: &Connection) -> Sonuc<()> {
    let s: i64 = c
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(h)?;
    if s > SEMA_SURUM {
        return Err(
            "Bu dosya daha yeni bir Masat sürümü ile oluşturulmuş; programı güncelleyin.".into(),
        );
    }
    Ok(())
}

pub const SEMA: &str = "
CREATE TABLE IF NOT EXISTS ayar(anahtar TEXT PRIMARY KEY, deger TEXT);
CREATE TABLE IF NOT EXISTS firma(id INTEGER PRIMARY KEY CHECK(id=1), unvan TEXT, vkn TEXT, vd TEXT, adres TEXT, tel TEXT, eposta TEXT, iban TEXT, logo TEXT);
CREATE TABLE IF NOT EXISTS cari(id INTEGER PRIMARY KEY, kod TEXT, unvan TEXT NOT NULL, tip TEXT, vkn TEXT, vd TEXT, adres TEXT, tel TEXT, eposta TEXT, vade_gun INTEGER DEFAULT 0, risk REAL DEFAULT 0);
CREATE TABLE IF NOT EXISTS urun(id INTEGER PRIMARY KEY, kod TEXT, barkod TEXT, ad TEXT NOT NULL, kategori TEXT, birim TEXT, kdv REAL, alis REAL, satis REAL, min_stok REAL);
CREATE TABLE IF NOT EXISTS hesap(id INTEGER PRIMARY KEY, ad TEXT NOT NULL, tur TEXT, iban TEXT, acilis REAL DEFAULT 0);
CREATE TABLE IF NOT EXISTS fatura(id INTEGER PRIMARY KEY, no TEXT, tur TEXT NOT NULL, cari_id INTEGER REFERENCES cari(id), tarih TEXT NOT NULL, vade TEXT, aciklama TEXT, hesap_id INTEGER REFERENCES hesap(id));
CREATE TABLE IF NOT EXISTS satir(id INTEGER PRIMARY KEY, fatura_id INTEGER NOT NULL REFERENCES fatura(id) ON DELETE CASCADE, sira INTEGER, urun_id INTEGER NOT NULL REFERENCES urun(id), miktar REAL, fiyat REAL, isk REAL, kdv REAL);
CREATE TABLE IF NOT EXISTS fin(id INTEGER PRIMARY KEY, tarih TEXT NOT NULL, tur TEXT NOT NULL, hesap_id INTEGER NOT NULL REFERENCES hesap(id), hedef_id INTEGER REFERENCES hesap(id), cari_id INTEGER REFERENCES cari(id), tutar REAL, aciklama TEXT);
CREATE TABLE IF NOT EXISTS gider(id INTEGER PRIMARY KEY, tarih TEXT NOT NULL, kategori TEXT, aciklama TEXT, tutar REAL, kdv REAL, hesap_id INTEGER NOT NULL REFERENCES hesap(id));
CREATE TABLE IF NOT EXISTS duzelt(id INTEGER PRIMARY KEY, urun_id INTEGER NOT NULL REFERENCES urun(id), tarih TEXT NOT NULL, miktar REAL, maliyet REAL, aciklama TEXT);
CREATE TABLE IF NOT EXISTS evrak(id INTEGER PRIMARY KEY, tur TEXT, alinan INTEGER NOT NULL, no TEXT, banka TEXT, borclu TEXT, cari_id INTEGER REFERENCES cari(id),
    tutar REAL, tarih TEXT NOT NULL, vade TEXT NOT NULL, durum TEXT, durum_tarih TEXT, hesap_id INTEGER REFERENCES hesap(id), ciro_id INTEGER REFERENCES cari(id), aciklama TEXT);
CREATE TABLE IF NOT EXISTS personel(id INTEGER PRIMARY KEY, ad TEXT NOT NULL, gorev TEXT, tel TEXT, iban TEXT, giris TEXT, cikis TEXT, maas REAL DEFAULT 0, aciklama TEXT);
CREATE TABLE IF NOT EXISTS personel_hareket(id INTEGER PRIMARY KEY, personel_id INTEGER NOT NULL REFERENCES personel(id), tur TEXT NOT NULL, tarih TEXT NOT NULL, donem TEXT, tutar REAL, hesap_id INTEGER REFERENCES hesap(id), aciklama TEXT);
CREATE UNIQUE INDEX IF NOT EXISTS personel_maas_tek ON personel_hareket(personel_id, donem) WHERE tur = 'Maaş';
CREATE INDEX IF NOT EXISTS satir_fatura ON satir(fatura_id);
CREATE TABLE IF NOT EXISTS kullanici(id INTEGER PRIMARY KEY, ad TEXT NOT NULL UNIQUE COLLATE NOCASE, rol TEXT NOT NULL, aktif INTEGER NOT NULL DEFAULT 1, parola_degismeli INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS islem_kaydi(id INTEGER PRIMARY KEY, zaman TEXT NOT NULL, kullanici TEXT NOT NULL, islem TEXT NOT NULL, tablo TEXT, kayit_id INTEGER, ozet TEXT);
";

/// Sütunun işlem kaydında görünen adı.
fn alan_adi(sutun: &str) -> &str {
    match sutun {
        "kod" => "Kod",
        "barkod" => "Barkod",
        "unvan" => "Unvan",
        "ad" => "Ad",
        "tip" => "Tip",
        "vkn" => "VKN / TCKN",
        "vd" => "Vergi dairesi",
        "adres" => "Adres",
        "tel" => "Telefon",
        "eposta" => "E-posta",
        "iban" => "IBAN",
        "logo" => "Logo",
        "vade_gun" => "Vade günü",
        "risk" => "Risk limiti",
        "kategori" => "Kategori",
        "birim" => "Birim",
        "kdv" => "KDV",
        "alis" => "Alış fiyatı",
        "satis" => "Satış fiyatı",
        "min_stok" => "Minimum stok",
        "tur" => "Tür",
        "acilis" => "Açılış bakiyesi",
        "no" => "No",
        "cari_id" => "Cari",
        "ciro_id" => "Ciro edilen",
        "tarih" => "Tarih",
        "vade" => "Vade",
        "durum" => "Durum",
        "durum_tarih" => "Durum tarihi",
        "aciklama" => "Açıklama",
        "hesap_id" => "Hesap",
        "hedef_id" => "Hedef hesap",
        "urun_id" => "Ürün",
        "personel_id" => "Personel",
        "tutar" => "Tutar",
        "miktar" => "Miktar",
        "maliyet" => "Maliyet",
        "alinan" => "Yön",
        "banka" => "Banka",
        "borclu" => "Borçlu",
        "gorev" => "Görev",
        "giris" => "İşe giriş",
        "cikis" => "Ayrılış",
        "maas" => "Maaş",
        "donem" => "Dönem",
        _ => sutun,
    }
}

pub struct Db {
    pub c: Connection,
    /// Asıl dosya açılamadığı için boş ve salt okunur bir bellek veritabanı kullanılıyor.
    pub gecici: bool,
    /// Programı kullanan kişi. None: tek kişilik kullanım (kullanıcı tanımlı değil).
    pub oturum: Option<Oturum>,
}

/// Kimin ne zaman ne yaptığı. Asıl yazmayla aynı transaction'da kaydedilir; programda değiştirilemez.
#[derive(Clone, Default, Debug)]
pub struct IslemKaydi {
    /// "YYYY-AA-GG SS:DD:sn"
    pub zaman: String,
    pub kullanici: String,
    pub islem: String,
    pub tablo: String,
    pub kayit_id: i64,
    pub ozet: String,
}

impl Db {
    pub fn ac(yol: &Path, anahtar: Option<&VeriAnahtari>) -> Sonuc<Db> {
        // SQLite boş dosyayı her anahtarla yeni veritabanı sayar; şifreli dosya boş olamaz.
        if anahtar.is_some() && std::fs::metadata(yol).is_ok_and(|m| m.len() == 0) {
            return Err("Veritabanı dosyası boş.".into());
        }
        let c = baglan(yol, anahtar, false)?;
        surum_denetle(&c)?;
        c.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA trusted_schema=OFF;",
        )
        .map_err(h)?;
        c.execute_batch(SEMA).map_err(h)?;
        c.pragma_update(None, "user_version", SEMA_SURUM)
            .map_err(h)?;
        c.execute("INSERT OR IGNORE INTO firma(id, unvan) VALUES(1, '')", [])
            .map_err(h)?;
        if c.query_row("SELECT COUNT(*) FROM hesap", [], |r| r.get::<_, i64>(0))
            .map_err(h)?
            == 0
        {
            c.execute(
                "INSERT INTO hesap(ad, tur, iban, acilis) VALUES('Merkez kasa', 'Kasa', '', 0)",
                [],
            )
            .map_err(h)?;
        }
        Ok(Db {
            c,
            gecici: false,
            oturum: None,
        })
    }
    /// Asıl dosya açılamadığında ekranların çizilebilmesi için boş veritabanı. Yazma kapalıdır;
    /// yoksa girilen kayıtlar program kapanınca kaybolurdu.
    pub fn gecici() -> Sonuc<Db> {
        let d = Db::ac(Path::new(":memory:"), None)?;
        d.c.pragma_update(None, "query_only", true).map_err(h)?;
        Ok(Db { gecici: true, ..d })
    }

    pub fn yukle(&self) -> Sonuc<Veri> {
        let c = &self.c;
        let s = |r: &rusqlite::Row, i: usize| -> String {
            r.get::<_, Option<String>>(i)
                .ok()
                .flatten()
                .unwrap_or_default()
        };
        let firma = c
            .query_row(
                "SELECT unvan, vkn, vd, adres, tel, eposta, iban, logo FROM firma WHERE id=1",
                [],
                |r| {
                    Ok(Firma {
                        unvan: s(r, 0),
                        vkn: s(r, 1),
                        vd: s(r, 2),
                        adres: s(r, 3),
                        tel: s(r, 4),
                        eposta: s(r, 5),
                        iban: s(r, 6),
                        logo: s(r, 7),
                    })
                },
            )
            .map_err(h)?;
        macro_rules! liste {
            ($sql:expr, $f:expr) => {{
                let mut st = c.prepare($sql).map_err(h)?;
                let v = st
                    .query_map([], $f)
                    .map_err(h)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(h)?;
                v
            }};
        }
        let cariler = liste!(
            "SELECT id, kod, unvan, tip, vkn, vd, adres, tel, eposta, vade_gun, risk FROM cari ORDER BY unvan COLLATE NOCASE",
            |r| Ok(Cari {
                id: r.get(0)?,
                kod: s(r, 1),
                unvan: s(r, 2),
                tip: s(r, 3),
                vkn: s(r, 4),
                vd: s(r, 5),
                adres: s(r, 6),
                tel: s(r, 7),
                eposta: s(r, 8),
                vade_gun: r.get(9)?,
                risk: r.get(10)?
            })
        );
        let urunler = liste!(
            "SELECT id, kod, barkod, ad, kategori, birim, kdv, alis, satis, min_stok FROM urun ORDER BY ad COLLATE NOCASE",
            |r| Ok(Urun {
                id: r.get(0)?,
                kod: s(r, 1),
                barkod: s(r, 2),
                ad: s(r, 3),
                kategori: s(r, 4),
                birim: s(r, 5),
                kdv: r.get(6)?,
                alis: r.get(7)?,
                satis: r.get(8)?,
                min_stok: r.get(9)?
            })
        );
        let hesaplar = liste!(
            "SELECT id, ad, tur, iban, acilis FROM hesap ORDER BY id",
            |r| Ok(Hesap {
                id: r.get(0)?,
                ad: s(r, 1),
                tur: s(r, 2),
                iban: s(r, 3),
                acilis: r.get(4)?
            })
        );
        let mut faturalar = liste!(
            "SELECT id, no, tur, cari_id, tarih, vade, aciklama, hesap_id FROM fatura ORDER BY tarih, id",
            |r| Ok(Fatura {
                id: r.get(0)?,
                no: s(r, 1),
                tur: Tur::coz(&s(r, 2)),
                cari_id: r.get(3)?,
                tarih: s(r, 4),
                vade: s(r, 5),
                aciklama: s(r, 6),
                hesap_id: r.get(7)?,
                satirlar: vec![]
            })
        );
        let satirlar: Vec<(i64, Satir)> = liste!(
            "SELECT fatura_id, urun_id, miktar, fiyat, isk, kdv FROM satir ORDER BY fatura_id, sira",
            |r| Ok((
                r.get(0)?,
                Satir {
                    urun_id: r.get(1)?,
                    miktar: r.get(2)?,
                    fiyat: r.get(3)?,
                    isk: r.get(4)?,
                    kdv: r.get(5)?
                }
            ))
        );
        let idx: std::collections::HashMap<i64, usize> = faturalar
            .iter()
            .enumerate()
            .map(|(i, f)| (f.id, i))
            .collect();
        for (fid, st) in satirlar {
            if let Some(&i) = idx.get(&fid) {
                faturalar[i].satirlar.push(st);
            }
        }
        let finler = liste!(
            "SELECT id, tarih, tur, hesap_id, hedef_id, cari_id, tutar, aciklama FROM fin ORDER BY tarih, id",
            |r| Ok(Fin {
                id: r.get(0)?,
                tarih: s(r, 1),
                tur: s(r, 2),
                hesap_id: r.get(3)?,
                hedef_id: r.get(4)?,
                cari_id: r.get(5)?,
                tutar: r.get(6)?,
                aciklama: s(r, 7)
            })
        );
        let giderler = liste!(
            "SELECT id, tarih, kategori, aciklama, tutar, kdv, hesap_id FROM gider ORDER BY tarih, id",
            |r| Ok(Gider {
                id: r.get(0)?,
                tarih: s(r, 1),
                kategori: s(r, 2),
                aciklama: s(r, 3),
                tutar: r.get(4)?,
                kdv: r.get(5)?,
                hesap_id: r.get(6)?
            })
        );
        let duzeltler = liste!(
            "SELECT id, urun_id, tarih, miktar, maliyet, aciklama FROM duzelt ORDER BY tarih, id",
            |r| Ok(Duzelt {
                id: r.get(0)?,
                urun_id: r.get(1)?,
                tarih: s(r, 2),
                miktar: r.get(3)?,
                maliyet: r.get(4)?,
                aciklama: s(r, 5)
            })
        );
        let evraklar = liste!(
            "SELECT id, tur, alinan, no, banka, borclu, cari_id, tutar, tarih, vade, durum, durum_tarih, hesap_id, ciro_id, aciklama FROM evrak ORDER BY vade, id",
            |r| Ok(Evrak {
                id: r.get(0)?,
                tur: s(r, 1),
                alinan: r.get::<_, i64>(2)? != 0,
                no: s(r, 3),
                banka: s(r, 4),
                borclu: s(r, 5),
                cari_id: r.get(6)?,
                tutar: r.get(7)?,
                tarih: s(r, 8),
                vade: s(r, 9),
                durum: s(r, 10),
                durum_tarih: s(r, 11),
                hesap_id: r.get(12)?,
                ciro_id: r.get(13)?,
                aciklama: s(r, 14)
            })
        );
        let personeller = liste!(
            "SELECT id, ad, gorev, tel, iban, giris, cikis, maas, aciklama FROM personel ORDER BY ad COLLATE NOCASE, id",
            |r| Ok(Personel {
                id: r.get(0)?,
                ad: s(r, 1),
                gorev: s(r, 2),
                tel: s(r, 3),
                iban: s(r, 4),
                giris: s(r, 5),
                cikis: s(r, 6),
                maas: r.get(7)?,
                aciklama: s(r, 8)
            })
        );
        let personel_hareketleri = liste!(
            "SELECT id, personel_id, tur, tarih, donem, tutar, hesap_id, aciklama FROM personel_hareket ORDER BY tarih, id",
            |r| Ok(PersonelHareket {
                id: r.get(0)?,
                personel_id: r.get(1)?,
                tur: s(r, 2),
                tarih: s(r, 3),
                donem: s(r, 4),
                tutar: r.get(5)?,
                hesap_id: r.get(6)?,
                aciklama: s(r, 7)
            })
        );
        let ayar = self.ayar_oku()?;
        Ok(Veri {
            firma,
            ayar,
            cariler,
            urunler,
            faturalar,
            hesaplar,
            finler,
            giderler,
            duzeltler,
            evraklar,
            personeller,
            personel_hareketleri,
        })
    }

    /// İşi tek transaction'da yapar; hata olursa hepsi geri alınır. Zaten bir transaction
    /// içindeyse ona katılır.
    pub fn islemde<T>(&self, f: impl FnOnce() -> Sonuc<T>) -> Sonuc<T> {
        if !self.c.is_autocommit() {
            return f();
        }
        // Bırakılan (commit edilmeyen) işlem geri alınır.
        let tx = self.c.unchecked_transaction().map_err(h)?;
        let r = f()?;
        tx.commit().map_err(h)?;
        Ok(r)
    }
    /// Kayıt satırı olmayan olaylar (giriş, yedek, kullanıcı işlemleri). Oturum yoksa yazılmaz.
    pub fn olay(&self, islem: &str, ozet: &str) -> Sonuc<()> {
        self.kayda_gec(islem, "", 0, ozet)
    }
    fn kayda_gec(&self, islem: &str, tablo: &str, id: i64, ozet: &str) -> Sonuc<()> {
        let Some(o) = &self.oturum else { return Ok(()) };
        self.c
            .execute(
                "INSERT INTO islem_kaydi(zaman, kullanici, islem, tablo, kayit_id, ozet) VALUES(?,?,?,?,?,?)",
                params![zaman(), o.ad, islem, tablo, id, ozet],
            )
            .map(|_| ())
            .map_err(|e| format!("İşlem kaydı yazılamadığı için işlem yapılmadı: {}", h(e)))
    }
    /// Yeniden eskiye; boş tarih sınırsızdır, `bit` günü dahildir.
    pub fn islem_kayitlari(&self, bas: &str, bit: &str) -> Sonuc<Vec<IslemKaydi>> {
        self.izin(Yetki::KayitGor)?;
        let mut st = self
            .c
            .prepare(
                "SELECT zaman, kullanici, islem, tablo, kayit_id, ozet FROM islem_kaydi
                 WHERE (?1 = '' OR substr(zaman, 1, 10) >= ?1) AND (?2 = '' OR substr(zaman, 1, 10) <= ?2)
                 ORDER BY id DESC",
            )
            .map_err(h)?;
        let v = st
            .query_map([bas, bit], |r| {
                Ok(IslemKaydi {
                    zaman: r.get(0)?,
                    kullanici: r.get(1)?,
                    islem: r.get(2)?,
                    tablo: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                    kayit_id: r.get::<_, Option<i64>>(4)?.unwrap_or_default(),
                    ozet: r.get::<_, Option<String>>(5)?.unwrap_or_default(),
                })
            })
            .map_err(h)?
            .collect::<Result<_, _>>()
            .map_err(h)?;
        Ok(v)
    }
    /// İşlem kaydında görünen kısa anlatım: belge veya ad, taraf ve tutar.
    fn ozetle(&self, tablo: &str, id: i64) -> Sonuc<String> {
        // Sütunlar: tür, belge/ad, taraf, tutar, miktar
        let sql = match tablo {
            "fatura" => {
                "SELECT f.tur, f.no, ifnull(c.unvan, 'Peşin'), (SELECT sum(miktar * fiyat * (1 - isk / 100.0) * (1 + kdv / 100.0)) FROM satir WHERE fatura_id = f.id), NULL
                 FROM fatura f LEFT JOIN cari c ON c.id = f.cari_id WHERE f.id = ?"
            }
            "cari" => "SELECT '', kod, unvan, NULL, NULL FROM cari WHERE id = ?",
            "urun" => {
                "SELECT '', kod, ad, NULL, NULL FROM urun WHERE id = ?"
            }
            "hesap" => "SELECT tur, ad, '', NULL, NULL FROM hesap WHERE id = ?",
            "fin" => {
                "SELECT f.tur, x.ad, ifnull(c.unvan, y.ad), f.tutar, NULL FROM fin f LEFT JOIN hesap x ON x.id = f.hesap_id
                 LEFT JOIN hesap y ON y.id = f.hedef_id LEFT JOIN cari c ON c.id = f.cari_id WHERE f.id = ?"
            }
            "gider" => "SELECT kategori, aciklama, '', tutar, NULL FROM gider WHERE id = ?",
            "duzelt" => {
                "SELECT '', u.ad, d.aciklama, NULL, d.miktar FROM duzelt d LEFT JOIN urun u ON u.id = d.urun_id WHERE d.id = ?"
            }
            "evrak" => {
                "SELECT e.tur || ' ' || ifnull(e.no, ''), ifnull(c.unvan, ''), e.durum, e.tutar, NULL FROM evrak e LEFT JOIN cari c ON c.id = e.cari_id WHERE e.id = ?"
            }
            "personel" => "SELECT '', ad, gorev, NULL, NULL FROM personel WHERE id = ?",
            "personel_hareket" => {
                "SELECT x.tur, p.ad, x.donem, x.tutar, NULL FROM personel_hareket x LEFT JOIN personel p ON p.id = x.personel_id WHERE x.id = ?"
            }
            _ => return Ok(String::new()),
        };
        let r = self
            .c
            .query_row(sql, [id], |r| {
                Ok((
                    [0, 1, 2].map(|i| {
                        r.get::<_, Option<String>>(i)
                            .ok()
                            .flatten()
                            .unwrap_or_default()
                    }),
                    r.get::<_, Option<f64>>(3)?,
                    r.get::<_, Option<f64>>(4)?,
                ))
            })
            .optional()
            .map_err(h)?;
        let Some((mut m, tutar, mik)) = r else {
            return Ok(String::new());
        };
        if tablo == "fatura" {
            m[0] = Tur::coz(&m[0]).kisa().into();
        }
        let mut m: Vec<String> = m.into_iter().filter(|x| !x.trim().is_empty()).collect();
        m.extend(mik.map(miktar));
        m.extend(tutar.map(|t| format!("{} TL", para(t))));
        Ok(m.join(" · "))
    }
    /// Kaydın bütün alanları, okunur ad ve değerleriyle; değişiklikten önce ve sonra karşılaştırılır.
    fn alanlar(&self, tablo: &str, id: i64) -> Sonuc<Vec<(String, String)>> {
        if id == 0 {
            return Ok(vec![]);
        }
        let ad_bul = |tablo: &str, sutun: &str, id: i64| -> String {
            self.c
                .query_row(
                    &format!("SELECT {sutun} FROM {tablo} WHERE id = ?"),
                    [id],
                    |r| r.get(0),
                )
                .unwrap_or_default()
        };
        let mut st = self
            .c
            .prepare(&format!("SELECT * FROM {tablo} WHERE id = ?"))
            .map_err(h)?;
        let adlar: Vec<String> = st.column_names().map(|s| s.to_string()).collect();
        let mut l = st
            .query_row([id], |r| {
                let mut l = vec![];
                for (i, ad) in adlar.iter().enumerate() {
                    use rusqlite::types::ValueRef::*;
                    let ham = match r.get_ref(i)? {
                        Integer(n) => match ad.as_str() {
                            "cari_id" | "ciro_id" => ad_bul("cari", "unvan", n),
                            "hesap_id" | "hedef_id" => ad_bul("hesap", "ad", n),
                            "urun_id" => ad_bul("urun", "ad", n),
                            "personel_id" => ad_bul("personel", "ad", n),
                            "alinan" => if n == 0 { "verilen" } else { "alınan" }.into(),
                            _ => n.to_string(),
                        },
                        Real(x) if matches!(ad.as_str(), "miktar" | "min_stok" | "kdv") => {
                            miktar(x)
                        }
                        Real(x) => para(x),
                        Text(t) => {
                            let t = String::from_utf8_lossy(t);
                            match ad.as_str() {
                                "tarih" | "vade" | "durum_tarih" | "giris" | "cikis" => {
                                    crate::util::tarih(&t)
                                }
                                "tur" if tablo == "fatura" => Tur::coz(&t).kisa().into(),
                                _ => t.into_owned(),
                            }
                        }
                        _ => String::new(),
                    };
                    let ham = if ham.trim().is_empty() {
                        "boş".into()
                    } else {
                        ham
                    };
                    l.push((alan_adi(ad).to_string(), ham));
                }
                Ok(l)
            })
            .optional()
            .map_err(h)?
            .ok_or("Kayıt bulunamadı; silinmiş olabilir.")?;
        if tablo == "fatura" {
            let mut st = self
                .c
                .prepare("SELECT u.ad, s.miktar, s.fiyat, s.isk, s.kdv FROM satir s JOIN urun u ON u.id = s.urun_id WHERE s.fatura_id = ? ORDER BY s.sira")
                .map_err(h)?;
            let satirlar = st
                .query_map([id], |r| {
                    let (m, f, isk, kdv): (f64, f64, f64, f64) =
                        (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
                    let mut s = format!("{} {} × {}", r.get::<_, String>(0)?, miktar(m), para(f));
                    if isk != 0.0 {
                        s += &format!(" -%{}", miktar(isk));
                    }
                    s += &format!(" KDV %{}", miktar(kdv));
                    let t = m * f * (1.0 - isk / 100.0) * (1.0 + kdv / 100.0);
                    Ok((s, t))
                })
                .map_err(h)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(h)?;
            let toplam: f64 = satirlar.iter().map(|s| s.1).sum();
            l.push(("Toplam".into(), para(toplam)));
            let k: Vec<String> = satirlar.into_iter().map(|s| s.0).collect();
            l.push(("Kalemler".into(), format!("[{}]", k.join("; "))));
        }
        Ok(l)
    }
    /// Yazma ile işlem kaydını birlikte yapar. `id` 0 ise yeni kayıttır.
    fn yaz(&self, tablo: &str, id: i64, f: impl FnOnce() -> Sonuc<i64>) -> Sonuc<i64> {
        self.islemde(|| {
            if self.oturum.is_none() {
                return f();
            }
            let eski = self.alanlar(tablo, id)?;
            let yeni_id = f()?;
            let mut ozet = self.ozetle(tablo, yeni_id)?;
            if id != 0 {
                let fark: Vec<String> = eski
                    .iter()
                    .zip(&self.alanlar(tablo, id)?)
                    .filter(|(e, y)| e.1 != y.1)
                    .map(|(e, y)| format!("{}: {} → {}", e.0, e.1, y.1))
                    .collect();
                if !fark.is_empty() {
                    let ara = if ozet.is_empty() { "" } else { " · " };
                    ozet = format!("{ozet}{ara}{}", fark.join(", "));
                }
            }
            let islem = if id == 0 { "Eklendi" } else { "Değiştirildi" };
            self.kayda_gec(islem, tablo, yeni_id, &ozet)?;
            Ok(yeni_id)
        })
    }
    /// id == 0 ise ekler, değilse günceller. Yeni id'yi döndürür.
    fn kaydet(
        &self,
        id: i64,
        tablo: &str,
        alanlar: &[&str],
        degerler: &[&dyn rusqlite::ToSql],
    ) -> Sonuc<i64> {
        self.yaz(tablo, id, || {
            if id == 0 {
                let sql = format!(
                    "INSERT INTO {tablo}({}) VALUES({})",
                    alanlar.join(","),
                    vec!["?"; alanlar.len()].join(",")
                );
                self.c.execute(&sql, degerler).map_err(h)?;
                Ok(self.c.last_insert_rowid())
            } else {
                let sql = format!(
                    "UPDATE {tablo} SET {} WHERE id={id}",
                    alanlar
                        .iter()
                        .map(|a| format!("{a}=?"))
                        .collect::<Vec<_>>()
                        .join(",")
                );
                self.c.execute(&sql, degerler).map_err(h)?;
                Ok(id)
            }
        })
    }
    /// Değiştirilecek satırın veritabanındaki türü; tür değiştirerek yetki aşılamasın diye bakılır.
    fn eski_tur(&self, tablo: &str, id: i64) -> Sonuc<Option<String>> {
        self.c
            .query_row(&format!("SELECT tur FROM {tablo} WHERE id=?"), [id], |r| {
                r.get(0)
            })
            .optional()
            .map_err(h)
    }
    pub fn sil(&self, tablo: &str, id: i64) -> Sonuc<()> {
        self.izin(Yetki::Sil)?;
        if ["kullanici", "islem_kaydi", "firma", "ayar"].contains(&tablo) {
            return Err("Bu kayıt silinemez.".into());
        }
        self.islemde(|| {
            let ozet = self.ozetle(tablo, id)?;
            let n = self
                .c
                .execute(&format!("DELETE FROM {tablo} WHERE id=?"), [id])
                .map_err(|e| {
                    if e.to_string().contains("FOREIGN KEY") {
                        "Bu kayda bağlı işlemler var; önce onları silin.".into()
                    } else {
                        h(e)
                    }
                })?;
            if n == 0 {
                return Err("Kayıt bulunamadı; silinmiş olabilir.".into());
            }
            self.kayda_gec("Silindi", tablo, id, &ozet)
        })
    }

    /// Tema herkese açıktır ve kayda geçmez; diğer ayarlar yetki ister.
    pub fn ayar(&self, a: &Ayar) -> Sonuc<()> {
        self.islemde(|| {
            let eski = self.ayar_oku()?;
            let genel = |a: &Ayar| (a.vade_takibi, a.kilit_dk);
            if genel(&eski) != genel(a) {
                self.izin(Yetki::AyarYaz)?;
                let ozet = format!(
                    "Vade takibi: {}, kendiliğinden kilit: {}",
                    if a.vade_takibi { "açık" } else { "kapalı" },
                    if a.kilit_dk == 0 {
                        "kapalı".into()
                    } else {
                        format!("{} dk", a.kilit_dk)
                    }
                );
                self.kayda_gec("Değiştirildi", "ayar", 0, &ozet)?;
            }
            let mantik = |b: bool| if b { "1" } else { "0" }.to_string();
            for (anahtar, deger) in [
                ("vade_takibi", mantik(a.vade_takibi)),
                ("koyu_tema", mantik(a.koyu_tema)),
                ("kilit_dk", a.kilit_dk.to_string()),
            ] {
                self.c
                    .execute(
                        "INSERT INTO ayar(anahtar, deger) VALUES(?, ?) ON CONFLICT(anahtar) DO UPDATE SET deger = excluded.deger",
                        [anahtar, &deger],
                    )
                    .map_err(h)?;
            }
            Ok(())
        })
    }
    fn ayar_oku(&self) -> Sonuc<Ayar> {
        let mut st = self
            .c
            .prepare("SELECT anahtar, ifnull(deger, '') FROM ayar")
            .map_err(h)?;
        let m: std::collections::HashMap<String, String> = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(h)?
            .collect::<Result<_, _>>()
            .map_err(h)?;
        Ok(Ayar {
            vade_takibi: m.get("vade_takibi").is_none_or(|d| d != "0"),
            koyu_tema: m.get("koyu_tema").is_some_and(|d| d == "1"),
            kilit_dk: m
                .get("kilit_dk")
                .and_then(|d| d.parse().ok())
                .unwrap_or(Ayar::default().kilit_dk),
        })
    }
    pub fn firma(&self, f: &Firma) -> Sonuc<()> {
        self.izin(Yetki::FirmaYaz)?;
        self.yaz("firma", 1, || {
            self.c.execute("UPDATE firma SET unvan=?, vkn=?, vd=?, adres=?, tel=?, eposta=?, iban=?, logo=? WHERE id=1",
                params![f.unvan, f.vkn, f.vd, f.adres, f.tel, f.eposta, f.iban, f.logo]).map(|_| 1).map_err(h)
        })
        .map(|_| ())
    }
    pub fn cari(&self, x: &Cari) -> Sonuc<i64> {
        self.izin(Yetki::CariYaz)?;
        self.kaydet(
            x.id,
            "cari",
            &[
                "kod", "unvan", "tip", "vkn", "vd", "adres", "tel", "eposta", "vade_gun", "risk",
            ],
            params![
                x.kod, x.unvan, x.tip, x.vkn, x.vd, x.adres, x.tel, x.eposta, x.vade_gun, x.risk
            ],
        )
    }
    pub fn urun(&self, x: &Urun) -> Sonuc<i64> {
        self.izin(Yetki::StokYaz)?;
        self.kaydet(
            x.id,
            "urun",
            &[
                "kod", "barkod", "ad", "kategori", "birim", "kdv", "alis", "satis", "min_stok",
            ],
            params![
                x.kod, x.barkod, x.ad, x.kategori, x.birim, x.kdv, x.alis, x.satis, x.min_stok
            ],
        )
    }
    pub fn hesap(&self, x: &Hesap) -> Sonuc<i64> {
        self.izin(Yetki::FinansYaz)?;
        self.kaydet(
            x.id,
            "hesap",
            &["ad", "tur", "iban", "acilis"],
            params![x.ad, x.tur, x.iban, x.acilis],
        )
    }
    pub fn fin(&self, x: &Fin) -> Sonuc<i64> {
        for tur in [Some(x.tur.clone()), self.eski_tur("fin", x.id)?]
            .into_iter()
            .flatten()
        {
            self.izin(if tur == "Tahsilat" {
                Yetki::TahsilatYaz
            } else {
                Yetki::FinansYaz
            })?;
        }
        self.kaydet(
            x.id,
            "fin",
            &[
                "tarih", "tur", "hesap_id", "hedef_id", "cari_id", "tutar", "aciklama",
            ],
            params![
                x.tarih, x.tur, x.hesap_id, x.hedef_id, x.cari_id, x.tutar, x.aciklama
            ],
        )
    }
    pub fn gider(&self, x: &Gider) -> Sonuc<i64> {
        self.izin(Yetki::GiderYaz)?;
        self.kaydet(
            x.id,
            "gider",
            &["tarih", "kategori", "aciklama", "tutar", "kdv", "hesap_id"],
            params![x.tarih, x.kategori, x.aciklama, x.tutar, x.kdv, x.hesap_id],
        )
    }
    pub fn evrak(&self, x: &Evrak) -> Sonuc<i64> {
        self.izin(Yetki::EvrakYaz)?;
        self.kaydet(
            x.id,
            "evrak",
            &[
                "tur",
                "alinan",
                "no",
                "banka",
                "borclu",
                "cari_id",
                "tutar",
                "tarih",
                "vade",
                "durum",
                "durum_tarih",
                "hesap_id",
                "ciro_id",
                "aciklama",
            ],
            params![
                x.tur,
                x.alinan as i64,
                x.no,
                x.banka,
                x.borclu,
                x.cari_id,
                x.tutar,
                x.tarih,
                x.vade,
                x.durum,
                x.durum_tarih,
                x.hesap_id,
                x.ciro_id,
                x.aciklama
            ],
        )
    }
    pub fn personel(&self, x: &Personel) -> Sonuc<i64> {
        self.izin(Yetki::PersonelYaz)?;
        self.kaydet(
            x.id,
            "personel",
            &[
                "ad", "gorev", "tel", "iban", "giris", "cikis", "maas", "aciklama",
            ],
            params![
                x.ad, x.gorev, x.tel, x.iban, x.giris, x.cikis, x.maas, x.aciklama
            ],
        )
    }
    pub fn personel_hareket(&self, x: &PersonelHareket) -> Sonuc<i64> {
        self.izin(Yetki::PersonelYaz)?;
        self.kaydet(
            x.id,
            "personel_hareket",
            &[
                "personel_id",
                "tur",
                "tarih",
                "donem",
                "tutar",
                "hesap_id",
                "aciklama",
            ],
            params![
                x.personel_id,
                x.tur,
                x.tarih,
                x.donem,
                x.tutar,
                x.hesap_id,
                x.aciklama
            ],
        )
        .map_err(|e| {
            if e.contains("UNIQUE") {
                "Bu ayın maaşı zaten yazılmış.".into()
            } else {
                e
            }
        })
    }
    /// Birden çok personelin maaşını tek işlemde yazar: biri yazılamazsa hiçbiri yazılmaz.
    pub fn maaslari_yaz(&mut self, l: &[PersonelHareket]) -> Sonuc<usize> {
        self.islemde(|| {
            for x in l {
                self.personel_hareket(x)?;
            }
            Ok(l.len())
        })
    }
    pub fn duzelt(&self, x: &Duzelt) -> Sonuc<i64> {
        self.izin(Yetki::StokYaz)?;
        self.kaydet(
            x.id,
            "duzelt",
            &["urun_id", "tarih", "miktar", "maliyet", "aciklama"],
            params![x.urun_id, x.tarih, x.miktar, x.maliyet, x.aciklama],
        )
    }
    /// Fatura başlığı ve satırları tek işlemde (transaction) yazılır.
    pub fn fatura(&mut self, f: &Fatura) -> Sonuc<i64> {
        let eski = self.eski_tur("fatura", f.id)?.map(|t| Tur::coz(&t));
        for tur in [Some(f.tur), eski].into_iter().flatten() {
            self.izin(tur.yetki())?;
        }
        self.yaz("fatura", f.id, || {
            let c = &self.c;
            let id = if f.id == 0 {
                c.execute("INSERT INTO fatura(no, tur, cari_id, tarih, vade, aciklama, hesap_id) VALUES(?,?,?,?,?,?,?)",
                    params![f.no, f.tur.kod(), f.cari_id, f.tarih, f.vade, f.aciklama, f.hesap_id]).map_err(h)?;
                c.last_insert_rowid()
            } else {
                c.execute("UPDATE fatura SET no=?, tur=?, cari_id=?, tarih=?, vade=?, aciklama=?, hesap_id=? WHERE id=?",
                    params![f.no, f.tur.kod(), f.cari_id, f.tarih, f.vade, f.aciklama, f.hesap_id, f.id]).map_err(h)?;
                c.execute("DELETE FROM satir WHERE fatura_id=?", [f.id])
                    .map_err(h)?;
                f.id
            };
            for (i, s) in f.satirlar.iter().enumerate() {
                c.execute("INSERT INTO satir(fatura_id, sira, urun_id, miktar, fiyat, isk, kdv) VALUES(?,?,?,?,?,?,?)",
                    params![id, i as i64, s.urun_id, s.miktar, s.fiyat, s.isk, s.kdv]).map_err(h)?;
            }
            Ok(id)
        })
    }
    /// Veritabanının tutarlı bir kopyasını alır (açıkken de güvenli).
    /// Geri yüklenecek dosyayı salt okunur açıp denetler: bozuk olmamalı ve Masat'ın oluşturmadığı
    /// tetikleyici veya görünüm içermemeli (bunlar kayıt yazılırken kendiliğinden SQL çalıştırabilir).
    /// Dosya bu anahtarla okunuyor ama daha yeni bir Masat sürümünün mü?
    pub fn yeni_surum_mu(yol: &Path, anahtar: Option<&VeriAnahtari>) -> bool {
        Connection::open_with_flags(
            yol,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .is_ok_and(|c| {
            anahtar_ver(&c, anahtar).is_ok()
                && c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                    .is_ok_and(|s| s > SEMA_SURUM)
        })
    }
    pub fn yedek_denetle(yol: &Path, anahtar: Option<&VeriAnahtari>) -> Sonuc<()> {
        let c = Connection::open_with_flags(
            yol,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(h)?;
        anahtar_ver(&c, anahtar)?;
        surum_denetle(&c)?;
        let saglam: String = c
            .query_row("PRAGMA quick_check", [], |r| r.get(0))
            .map_err(h)?;
        if saglam != "ok" {
            return Err("Yedek dosyası bozuk.".into());
        }
        let yabanci: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type IN ('trigger', 'view')",
                [],
                |r| r.get(0),
            )
            .map_err(h)?;
        if yabanci > 0 {
            return Err("Yedek dosyasında Masat'a ait olmayan veritabanı nesneleri var.".into());
        }
        let firma: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('firma', 'cari', 'fatura')",
                [],
                |r| r.get(0),
            )
            .map_err(h)?;
        if firma < 3 {
            return Err("Seçilen dosya bir Masat yedeği değil.".into());
        }
        Ok(())
    }

    pub fn yedekle(&self, hedef: &Path) -> Sonuc<()> {
        self.izin(Yetki::YedekAl)?;
        if self.gecici {
            return Err("Veritabanı açılamadığı için yedek alınamaz.".into());
        }
        crate::kasa_dosya::varsa_sil(hedef)
            .map_err(|e| format!("Eski yedek dosyası silinemedi: {e}"))?;
        self.c
            .execute("VACUUM INTO ?", [hedef.to_string_lossy()])
            .map(|_| ())
            .map_err(h)
    }

    /// Örnek veri modu (yalnız geliştirme sürümü) boş veritabanını doldurmadan önce bakar.
    #[cfg(debug_assertions)]
    pub fn bos_mu(&self) -> bool {
        self.c
            .query_row(
                "SELECT (SELECT COUNT(*) FROM urun) + (SELECT COUNT(*) FROM cari)",
                [],
                |r| r.get::<_, i64>(0),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or(0)
            == 0
    }
}
