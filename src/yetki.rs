// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
//! Kullanıcılar, roller ve yetki kuralları. `yapabilir` tek kural kaynağıdır: `Db` yazmadan önce,
//! ekranlar çizilirken aynı işlevi sorar. Kullanıcı tanımlı değilse program tek kişiliktir ve her
//! şey serbesttir.
//!
//! Parola veritabanında durmaz; her kullanıcının `masat.anahtar` dosyasında kendi yuvası vardır
//! (yuvanın kimliği = `kullanici.id`). Kullanıcı ve yuvası birlikte yazılır.
use crate::anahtar::{AnahtarDosyasi, Kdf, VeriAnahtari};
use crate::db::{Db, Sonuc, h};
use crate::kasa_dosya::anahtar_yolu;
use crate::util::kucuk;
use rusqlite::params;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Rol {
    Yonetici,
    Muhasebe,
    /// Tanınmayan rol de budur: en az yetki.
    #[default]
    Satis,
}
impl Rol {
    pub const HEPSI: [Rol; 3] = [Rol::Yonetici, Rol::Muhasebe, Rol::Satis];
    pub fn kod(self) -> &'static str {
        match self {
            Rol::Yonetici => "yonetici",
            Rol::Muhasebe => "muhasebe",
            Rol::Satis => "satis",
        }
    }
    pub fn coz(s: &str) -> Rol {
        Rol::HEPSI
            .into_iter()
            .find(|r| r.kod() == s)
            .unwrap_or_default()
    }
    pub fn ad(self) -> &'static str {
        match self {
            Rol::Yonetici => "Yönetici",
            Rol::Muhasebe => "Muhasebe",
            Rol::Satis => "Satış",
        }
    }
    pub fn aciklama(self) -> &'static str {
        match self {
            Rol::Yonetici => "Her şeyi görür ve yapar; kullanıcıları yönetir.",
            Rol::Muhasebe => {
                "Bütün kayıtları görür ve girer. Kullanıcılar, işlem kaydı, geri yükleme ve şifreleme kapalıdır."
            }
            Rol::Satis => {
                "Satış ve satış iadesi faturası, cari kartı ve tahsilat girer. Alış faturalarını ve fiyatlarını, maliyeti, kârı ve kasayı görmez, kayıt silemez."
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Yetki {
    SatisYaz,
    AlisYaz,
    CariYaz,
    TahsilatYaz,
    /// Ödeme, virman ve hesap kartları.
    FinansYaz,
    EvrakYaz,
    GiderYaz,
    PersonelYaz,
    StokYaz,
    Sil,
    MaliyetGor,
    KasaGor,
    RaporGor,
    FirmaYaz,
    AyarYaz,
    YedekAl,
    GeriYukle,
    KullaniciYonet,
    KayitGor,
    SifreYonet,
}
pub fn yapabilir(rol: Rol, y: Yetki) -> bool {
    use Yetki::*;
    match rol {
        Rol::Yonetici => true,
        Rol::Muhasebe => !matches!(y, GeriYukle | KullaniciYonet | KayitGor | SifreYonet),
        Rol::Satis => matches!(y, SatisYaz | CariYaz | TahsilatYaz),
    }
}

/// Programı o anda kullanan kişi.
#[derive(Clone, Debug)]
pub struct Oturum {
    pub kullanici_id: i64,
    pub ad: String,
    pub rol: Rol,
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Kullanici {
    pub id: i64,
    pub ad: String,
    pub rol: Rol,
    pub aktif: bool,
    /// Parolayı yönetici koydu; kişi ilk girişte kendi parolasını belirler.
    pub parola_degismeli: bool,
}

impl Db {
    pub fn izin(&self, y: Yetki) -> Sonuc<()> {
        let olur = match &self.oturum {
            Some(o) => yapabilir(o.rol, y),
            // Kullanıcı tanımlıyken oturumsuz iş yapılamaz.
            None => !self.kullanici_var()?,
        };
        if olur {
            Ok(())
        } else {
            Err("Bu işlem için yetkiniz yok.".into())
        }
    }
    pub fn kullanici_var(&self) -> Sonuc<bool> {
        self.c
            .query_row("SELECT EXISTS(SELECT 1 FROM kullanici)", [], |r| r.get(0))
            .map_err(h)
    }
    pub fn kullanicilar(&self) -> Sonuc<Vec<Kullanici>> {
        let mut st = self
            .c
            .prepare("SELECT id, ad, rol, aktif, parola_degismeli FROM kullanici ORDER BY id")
            .map_err(h)?;
        let v = st
            .query_map([], |r| {
                Ok(Kullanici {
                    id: r.get(0)?,
                    ad: r.get(1)?,
                    rol: Rol::coz(&r.get::<_, String>(2)?),
                    aktif: r.get(3)?,
                    parola_degismeli: r.get(4)?,
                })
            })
            .map_err(h)?
            .collect::<Result<_, _>>()
            .map_err(h)?;
        Ok(v)
    }
    /// Kullanıcı satırını yazar. Parola yuvası da değişecekse `kullanici_yaz` kullanılır.
    pub fn kullanici(&self, k: &Kullanici) -> Sonuc<i64> {
        self.izin(Yetki::KullaniciYonet)?;
        let ad = k.ad.split_whitespace().collect::<Vec<_>>().join(" ");
        if ad.is_empty() || ad.chars().count() > 40 {
            return Err("Kullanıcı adı boş olamaz, en çok 40 karakter olabilir.".into());
        }
        let hepsi = self.kullanicilar()?;
        // SQLite'ın NOCASE'i Türkçe harfleri bilmez.
        if hepsi
            .iter()
            .any(|x| x.id != k.id && kucuk(&x.ad) == kucuk(&ad))
        {
            return Err(format!("{ad} adında bir kullanıcı zaten var."));
        }
        self.islemde(|| {
            let id = if k.id == 0 {
                self.c
                    .execute(
                        "INSERT INTO kullanici(ad, rol, aktif, parola_degismeli) VALUES(?,?,?,?)",
                        params![ad, k.rol.kod(), k.aktif, k.parola_degismeli],
                    )
                    .map_err(h)?;
                self.c.last_insert_rowid()
            } else {
                let n = self
                    .c
                    .execute(
                        "UPDATE kullanici SET ad=?, rol=?, aktif=?, parola_degismeli=? WHERE id=?",
                        params![ad, k.rol.kod(), k.aktif, k.parola_degismeli, k.id],
                    )
                    .map_err(h)?;
                if n == 0 {
                    return Err("Kullanıcı bulunamadı.".into());
                }
                k.id
            };
            if !self
                .kullanicilar()?
                .iter()
                .any(|x| x.aktif && x.rol == Rol::Yonetici)
            {
                return Err("En az bir etkin yönetici kalmalı.".into());
            }
            let ozet = format!("{ad} · {}", k.rol.ad());
            let islem = match hepsi.iter().find(|x| x.id == id) {
                None => "Kullanıcı eklendi",
                Some(e) if e.aktif && !k.aktif => "Kullanıcı pasifleştirildi",
                Some(e) if !e.aktif && k.aktif => "Kullanıcı etkinleştirildi",
                Some(_) => "Kullanıcı değiştirildi",
            };
            self.olay(islem, &ozet)?;
            Ok(id)
        })
    }
    /// Parolası doğrulanmış kişinin oturumunu açar. true: kendi parolasını koyması gerekir.
    /// Kullanıcı tanımlı değilse tek kişilik kullanım sürer (oturum None).
    pub fn giris(&mut self, id: i64) -> Sonuc<bool> {
        self.oturum = None;
        let l = self.kullanicilar()?;
        if l.is_empty() {
            // Kullanıcısız veritabanını yalnız tek parolanın sahibi açar.
            return if id == crate::ekran::kilit::YONETICI.0 {
                Ok(false)
            } else {
                Err("Bu kullanıcı veritabanında yok. Yöneticinize danışın.".into())
            };
        }
        let k = l
            .into_iter()
            .find(|k| k.id == id && k.aktif)
            .ok_or("Bu kullanıcı artık etkin değil. Yöneticinize danışın.")?;
        self.oturum = Some(Oturum {
            kullanici_id: k.id,
            ad: k.ad,
            rol: k.rol,
        });
        Ok(k.parola_degismeli)
    }
    /// Kişinin adı veya rolü değiştiyse açık oturuma yansıtır.
    pub fn oturum_yenile(&mut self) -> Sonuc<()> {
        match self.oturum.as_ref().map(|o| o.kullanici_id) {
            Some(id) => self.giris(id).map(|_| ()),
            None => Ok(()),
        }
    }
}

/// Veritabanı ve anahtar dosyası değişikliğini birlikte yapar: transaction → anahtar dosyası →
/// commit. Dosya yazılamazsa veritabanı geri alınır; commit olmazsa eski dosya geri yazılır.
fn birlikte<T>(
    db: &Db,
    a: &mut AnahtarDosyasi,
    yol: &Path,
    f: impl FnOnce(&mut AnahtarDosyasi) -> Sonuc<T>,
) -> Sonuc<T> {
    let tx = db.c.unchecked_transaction().map_err(h)?;
    let mut yeni = a.clone();
    let r = f(&mut yeni)?;
    let dosya = anahtar_yolu(yol);
    if let Err(e) = yeni.kaydet(&dosya).and_then(|_| tx.commit().map_err(h)) {
        let _ = a.kaydet(&dosya);
        return Err(e);
    }
    *a = yeni;
    Ok(r)
}
/// Çok kullanıcılı kullanımı başlatır: şimdiki parolanın sahibi ilk yönetici olur.
pub fn coklu_ac(db: &mut Db, a: &mut AnahtarDosyasi, yol: &Path, ad: &str) -> Sonuc<()> {
    if db.kullanici_var()? {
        return Err("Kullanıcılar zaten açık.".into());
    }
    let kimlik = crate::ekran::kilit::YONETICI.0;
    if !a.kullanicilar().iter().any(|k| k.0 == kimlik) {
        return Err("Kullanıcı eklemek için önce şifrelemeyi açın.".into());
    }
    birlikte(db, a, yol, |a| {
        let id = db.kullanici(&Kullanici {
            ad: ad.into(),
            rol: Rol::Yonetici,
            aktif: true,
            ..Default::default()
        })?;
        if id != kimlik {
            return Err("Kullanıcı tablosu beklenen durumda değil.".into());
        }
        a.yalniz(kimlik);
        ad_esitle(db, a, id)
    })?;
    db.giris(kimlik)?;
    db.olay("Kullanıcılar açıldı", ad.trim())
}
/// Giriş ekranı adları anahtar dosyasından okur; veritabanındakiyle aynı tutulur.
fn ad_esitle(db: &Db, a: &mut AnahtarDosyasi, id: i64) -> Sonuc<()> {
    if let Some(k) = db.kullanicilar()?.iter().find(|k| k.id == id) {
        a.ad_yaz(id, &k.ad);
    }
    Ok(())
}
/// Kullanıcı ekler veya değiştirir. `parola` verilirse yuvası yeniden yazılır (sıfırlama).
pub fn kullanici_yaz(
    db: &Db,
    a: &mut AnahtarDosyasi,
    yol: &Path,
    k: &Kullanici,
    parola: Option<&str>,
    va: &VeriAnahtari,
    kdf: Kdf,
) -> Sonuc<i64> {
    db.izin(Yetki::KullaniciYonet)?;
    birlikte(db, a, yol, |a| {
        let id = db.kullanici(k)?;
        if let Some(p) = parola {
            a.parola_yaz(id, &k.ad, p, va, kdf)?;
            if k.id != 0 {
                db.olay("Parola sıfırlandı", k.ad.trim())?;
            }
        }
        if !k.aktif {
            a.sil(id);
        } else if !a.kullanicilar().iter().any(|x| x.0 == id) {
            return Err("Bu kullanıcı için bir parola belirleyin.".into());
        }
        ad_esitle(db, a, id)?;
        Ok(id)
    })
}
/// Kullanıcı silinmez (işlem kaydında adı geçer); parolası silinir ve bir daha giremez.
pub fn kullanici_pasif(db: &Db, a: &mut AnahtarDosyasi, yol: &Path, id: i64) -> Sonuc<()> {
    db.izin(Yetki::KullaniciYonet)?;
    if db.oturum.as_ref().is_some_and(|o| o.kullanici_id == id) {
        return Err("Kendi kullanıcınızı pasifleştiremezsiniz.".into());
    }
    let k = db
        .kullanicilar()?
        .into_iter()
        .find(|k| k.id == id)
        .ok_or("Kullanıcı bulunamadı.")?;
    birlikte(db, a, yol, |a| {
        db.kullanici(&Kullanici { aktif: false, ..k })?;
        a.sil(id);
        Ok(())
    })
}
/// Kişinin kendi parolasını değiştirmesi; eski parolasını çağıran doğrulamış olmalı.
#[allow(clippy::too_many_arguments)]
pub fn parola_yenile(
    db: &Db,
    a: &mut AnahtarDosyasi,
    yol: &Path,
    id: i64,
    ad: &str,
    parola: &str,
    va: &VeriAnahtari,
    kdf: Kdf,
) -> Sonuc<()> {
    if db.oturum.as_ref().is_none_or(|o| o.kullanici_id != id) {
        db.izin(Yetki::KullaniciYonet)?;
    }
    birlikte(db, a, yol, |a| {
        a.parola_yaz(id, ad, parola, va, kdf)?;
        db.c.execute("UPDATE kullanici SET parola_degismeli=0 WHERE id=?", [id])
            .map_err(h)?;
        db.olay("Parola değişti", ad)
    })
}
/// Kurtarma koduyla girilince parolası yenilenebilecek kullanıcılar: etkin yöneticiler. Kullanıcı
/// tanımlı değilse tek parolanın sahibi.
pub fn kurtarilabilir(db: &Db) -> Sonuc<Vec<(i64, String)>> {
    let l = db.kullanicilar()?;
    if l.is_empty() {
        let (id, ad) = crate::ekran::kilit::YONETICI;
        return Ok(vec![(id, ad.into())]);
    }
    Ok(l.into_iter()
        .filter(|k| k.aktif && k.rol == Rol::Yonetici)
        .map(|k| (k.id, k.ad))
        .collect())
}
/// Kurtarma kodunu bilen kişi bir yöneticinin parolasını yeniler ve onun oturumunu açar.
pub fn kurtar(
    db: &mut Db,
    a: &mut AnahtarDosyasi,
    yol: &Path,
    id: i64,
    parola: &str,
    va: &VeriAnahtari,
    kdf: Kdf,
) -> Sonuc<()> {
    let ad = kurtarilabilir(db)?
        .into_iter()
        .find(|k| k.0 == id)
        .ok_or("Yönetici bulunamadı.")?
        .1;
    db.giris(id)?;
    parola_yenile(db, a, yol, id, &ad, parola, va, kdf)?;
    db.olay("Kurtarma koduyla giriş", &ad)
}
