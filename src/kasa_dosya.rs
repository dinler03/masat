// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
//! Veritabanı dosyasının güvenli değiştirilmesi: şifreleme, şifreyi kaldırma, yedek ve geri yükleme.
//!
//! Kural: asıl dosya ancak yenisi tamamen yazılıp denetlendikten sonra değiştirilir. Sıra hep
//! aynıdır: `.yeni` hazırlanır → asıl dosya `.eski` olur → `.yeni` yerine geçer → açılıp okunur →
//! artıklar silinir. Nerede kesilirse kesilsin `baslangic` sağlam dosyayı bulur.
use crate::anahtar::{AnahtarDosyasi, EN_BUYUK, VeriAnahtari, ekli};
use crate::db::{Db, SEMA, SEMA_SURUM, Sonuc, h};
use crate::yetki::Yetki;
use rusqlite::Connection;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Şifreleme açıkken bellekte tutulan anahtarlar.
pub type Sifre = Option<(AnahtarDosyasi, VeriAnahtari)>;

const DUZ_BASLIK: &[u8] = b"SQLite format 3\0";
const KAP_BASLIK: &[u8] = b"MASATYEDEK1\n";

pub fn anahtar_yolu(yol: &Path) -> PathBuf {
    yol.with_file_name("masat.anahtar")
}
#[derive(Clone, Copy, PartialEq)]
enum Icerik {
    Bos,
    Duz,
    /// Şifreli veya bozuk.
    Kapali,
}
fn icerik(p: &Path) -> std::io::Result<Icerik> {
    let mut b = Vec::new();
    inatla(|| File::open(p))?.take(16).read_to_end(&mut b)?;
    Ok(if b.is_empty() {
        Icerik::Bos
    } else if b == DUZ_BASLIK {
        Icerik::Duz
    } else {
        Icerik::Kapali
    })
}

/// Aynı veritabanını ikinci bir pencerenin açmasını önler. İkinci pencere, dosya değişirken eski
/// dosyaya yazabilir veya gerekli anahtarı silebilirdi. Kilit, dönen dosya kapanınca kalkar.
/// `Err`: başka bir pencere açık. `Ok(None)`: dosya sistemi kilitlemeyi desteklemiyor.
pub fn tek_pencere(yol: &Path) -> Result<Option<File>, ()> {
    let Ok(f) = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(yol.with_file_name("masat.kilit"))
    else {
        return Ok(None);
    };
    match f.try_lock() {
        Ok(()) => Ok(Some(f)),
        Err(std::fs::TryLockError::WouldBlock) => Err(()),
        Err(std::fs::TryLockError::Error(_)) => Ok(None),
    }
}
/// SQLite'ın yan dosyaları. Eski dosyanın günlüğü yeni dosyaya uygulanırsa veri bozulur.
fn yan_dosyalari_sil(p: &Path) -> std::io::Result<()> {
    for ek in ["-wal", "-shm", "-journal"] {
        varsa_sil(&ekli(p, ek))?;
    }
    Ok(())
}
/// Henüz dosyaya işlenmemiş kayıtlar bunlarda durabilir; ait oldukları dosyayla birlikte taşınır.
const GUNLUKLER: [&str; 2] = ["-wal", "-journal"];
fn gunluk_var(p: &Path) -> bool {
    GUNLUKLER.iter().any(|ek| ekli(p, ek).exists())
}
fn gunlugu_tasi(kimden: &Path, kime: &Path) -> std::io::Result<()> {
    for ek in GUNLUKLER {
        let g = ekli(kimden, ek);
        if g.exists() {
            adini_degistir(&g, &ekli(kime, ek))?;
        }
    }
    // Paylaşım dosyasında kayıt yoktur; SQLite yeniden oluşturur.
    varsa_sil(&ekli(kimden, "-shm"))?;
    varsa_sil(&ekli(kime, "-shm"))
}
/// `.eski` dosyayı günlüğüyle birlikte asıl yerine koyar. Günlük önce gelir: arada kesilirse
/// `masat.db` yoktur ve `baslangic` işi tamamlar.
fn eskiyi_koy(yol: &Path) -> std::io::Result<()> {
    let eski = ekli(yol, ".eski");
    if gunluk_var(&eski) {
        yan_dosyalari_sil(yol)?;
        varsa_sil(yol)?;
        gunlugu_tasi(&eski, yol)?;
    } else if yol.exists() {
        yan_dosyalari_sil(yol)?;
    }
    // Asıl dosya yoksa yanındaki günlük `.eski` dosyanındır: taşıma yarıda kesilmiştir.
    adini_degistir(&eski, yol)
}
/// Windows'ta virüs programı veya dizin oluşturucu bir dosyayı kısa süre tutabilir. Böyle bir
/// hatada işlem 2 saniyeye kadar yeniden denenir; diğer hatalar hemen döner.
pub fn inatla<T>(mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let bas = std::time::Instant::now();
    loop {
        match f() {
            // Erişim engellendi, paylaşma ihlali, kilit ihlali.
            Err(e)
                if cfg!(windows)
                    && matches!(e.raw_os_error(), Some(5 | 32 | 33))
                    && bas.elapsed().as_millis() < 2000 =>
            {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            r => return r,
        }
    }
}
pub fn adini_degistir(kimden: &Path, kime: &Path) -> std::io::Result<()> {
    inatla(|| std::fs::rename(kimden, kime))
}
pub fn varsa_sil(p: &Path) -> std::io::Result<()> {
    match inatla(|| std::fs::remove_file(p)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
/// Ad değişikliklerinin diske inmesini bekler (Windows'ta klasör için gerekmez).
pub fn klasoru_indir(_yol: &Path) {
    #[cfg(unix)]
    if let Some(d) = _yol.parent() {
        let _ = File::open(d).and_then(|f| f.sync_all());
    }
}

pub enum Acilis {
    Yeni,
    Duz,
    Sifreli(AnahtarDosyasi),
    Sorun(String),
}
/// Açılışta yarım kalmış dosya değişimini tamamlar ve veritabanının durumunu söyler.
/// Hiçbir dosyayı silmez; artıklar veritabanı açıldıktan sonra `temizle` ile silinir.
pub fn baslangic(yol: &Path) -> Acilis {
    let (yeni, eski, anahtar) = (ekli(yol, ".yeni"), ekli(yol, ".eski"), anahtar_yolu(yol));
    let anahtar_var = anahtar.exists() || ekli(&anahtar, ".yedek").exists();
    // Boş (0 bayt) dosyada kayıt yoktur; varlığı sağlam bir kopyayı gölgelememeli.
    let dolu = |p: &Path| p.exists() && !icerik(p).is_ok_and(|i| i == Icerik::Bos);
    if !dolu(yol) {
        // `.eski` ancak `.yeni` tamamlandıktan sonra oluşur.
        let kaynak = match (dolu(&yeni), eski.exists()) {
            (true, true) => &yeni,
            (false, true) if dolu(&eski) => &eski,
            (false, false)
                if !anahtar_var
                    && !yeni.exists()
                    && crate::ekran::ayarlar::yedekler(yol).is_empty() =>
            {
                return if yol.exists() {
                    Acilis::Duz
                } else {
                    Acilis::Yeni
                };
            }
            _ => {
                return Acilis::Sorun(
                    "Veritabanı dosyası (masat.db) bulunamadı veya boş, ama önceki kullanımdan kalan dosyalar ya da yedekler var."
                        .into(),
                );
            }
        };
        let koy = || -> std::io::Result<()> {
            if kaynak == &eski {
                return eskiyi_koy(yol);
            }
            // Asıl dosya `.eski` olmuş ama günlüğü henüz taşınmamış.
            if !yol.exists() && gunluk_var(yol) && !gunluk_var(&eski) {
                gunlugu_tasi(yol, &eski)?;
            }
            yan_dosyalari_sil(yol)?;
            adini_degistir(kaynak, yol)
        };
        if let Err(e) = koy() {
            return Acilis::Sorun(format!("Yarım kalan dosya değişimi tamamlanamadı: {e}"));
        }
        klasoru_indir(yol);
    }
    match icerik(yol) {
        Err(e) => Acilis::Sorun(format!("Veritabanı dosyası okunamadı: {e}")),
        Ok(Icerik::Duz | Icerik::Bos) => Acilis::Duz,
        Ok(Icerik::Kapali) => match AnahtarDosyasi::oku(&anahtar) {
            Ok(a) => Acilis::Sifreli(a),
            Err(e) => Acilis::Sorun(format!("Veritabanı şifreli veya bozuk. {e}")),
        },
    }
}
/// Veritabanı açılıp okunduktan sonra çağrılır: önceki değişimden kalanları siler. Diskteki dosya
/// beklenen türde değilse hiçbir şeye dokunmaz; anahtar veya sağlam kopya silinmemeli.
pub fn temizle(yol: &Path, sifreli: bool) {
    let beklenen = if sifreli { Icerik::Kapali } else { Icerik::Duz };
    if !icerik(yol).is_ok_and(|i| i == beklenen) {
        return;
    }
    for ek in [".yeni", ".eski", ".gelen"] {
        let p = ekli(yol, ek);
        let _ = varsa_sil(&p);
        let _ = yan_dosyalari_sil(&p);
    }
    if !sifreli {
        let a = anahtar_yolu(yol);
        let _ = varsa_sil(&a);
        let _ = varsa_sil(&ekli(&a, ".yedek"));
    }
}

fn say(c: &Connection, sema: &str) -> Sonuc<Vec<(String, i64)>> {
    let mut st = c
        .prepare(&format!(
            "SELECT name FROM {sema}.sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name"
        ))
        .map_err(h)?;
    let adlar = st
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(h)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(h)?;
    adlar
        .into_iter()
        .map(|t| {
            let n = c
                .query_row(
                    &format!("SELECT COUNT(*) FROM {sema}.\"{}\"", t.replace('"', "\"\"")),
                    [],
                    |r| r.get(0),
                )
                .map_err(h)?;
            Ok((t, n))
        })
        .collect()
}
/// Veritabanını başka bir anahtarla (veya anahtarsız) yeni dosyaya yazar ve kopyayı denetler.
pub fn kopyala(
    kaynak: &Path,
    ka: Option<&VeriAnahtari>,
    hedef: &Path,
    ha: Option<&VeriAnahtari>,
) -> Sonuc<()> {
    if !kaynak.exists() {
        return Err("Kopyalanacak veritabanı bulunamadı.".into());
    }
    varsa_sil(hedef)
        .and_then(|_| yan_dosyalari_sil(hedef))
        .map_err(|e| format!("Yeni dosya hazırlanamadı: {e}"))?;
    let yaz = || -> Sonuc<()> {
        let c = crate::db::baglan(hedef, ha, true)?;
        c.execute_batch("PRAGMA foreign_keys=OFF; PRAGMA journal_mode=DELETE;")
            .map_err(h)?;
        let anahtar = ka.map(|k| k.pragma()).unwrap_or_default();
        c.execute(
            "ATTACH ? AS kaynak KEY ?",
            [&*kaynak.to_string_lossy(), anahtar.as_str()],
        )
        .map_err(h)?;
        let surum: i64 = c
            .query_row("PRAGMA kaynak.user_version", [], |r| r.get(0))
            .map_err(h)?;
        c.query_row("SELECT sqlcipher_export('main', 'kaynak')", [], |_| Ok(()))
            .map_err(h)?;
        c.pragma_update(None, "user_version", surum).map_err(h)?;
        let sonuc: String = c
            .query_row("PRAGMA main.quick_check", [], |r| r.get(0))
            .map_err(h)?;
        if sonuc != "ok" || say(&c, "main")? != say(&c, "kaynak")? {
            return Err("Kopya, kaynakla aynı çıkmadı.".into());
        }
        c.execute_batch("DETACH kaynak").map_err(h)?;
        if ha.is_some() {
            let mut st = c.prepare("PRAGMA cipher_integrity_check").map_err(h)?;
            if st.exists([]).map_err(h)? {
                return Err("Şifreli kopya doğrulanamadı.".into());
            }
        }
        c.close().map_err(|e| h(e.1))?;
        // Şifreli olması gereken dosya düz yazılmış olamaz (ve tersi).
        let beklenen = if ha.is_some() {
            Icerik::Kapali
        } else {
            Icerik::Duz
        };
        if icerik(hedef).map_err(|e| e.to_string())? != beklenen {
            return Err("Kopya beklenen biçimde yazılmadı.".into());
        }
        diske_indir(hedef).map_err(|e| e.to_string())
    };
    yaz().inspect_err(|_| {
        let _ = varsa_sil(hedef);
        let _ = yan_dosyalari_sil(hedef);
    })
}
fn diske_indir(p: &Path) -> std::io::Result<()> {
    inatla(|| std::fs::OpenOptions::new().write(true).open(p))?.sync_all()
}

/// Dosya değişimi olmadı: ileti ve asıl dosyanın yerinde olup olmadığı. `yerinde` false ise
/// `masat.db` yoktur veya yeni dosyadır; eski kayıtlar sanılıp açılmamalı.
#[derive(Debug)]
pub struct Olmadi {
    pub ileti: String,
    pub yerinde: bool,
}
/// Hazırlanıp denetlenmiş `<yol>.yeni` dosyasını asıl dosyanın yerine koyar. Olmazsa eskisini geri
/// getirir. Asıl dosya bu çağrıda `.eski` olduysa true döner (`geri_al` ancak o zaman çağrılır;
/// daha önceden kalmış bir `.eski` sağlam dosyanın üzerine konmamalı).
fn yerine_koy(yol: &Path) -> Result<bool, Olmadi> {
    let (yeni, eski) = (ekli(yol, ".yeni"), ekli(yol, ".eski"));
    let mut tasindi = false;
    let mut koy = || -> std::io::Result<()> {
        varsa_sil(&eski)?;
        yan_dosyalari_sil(&eski)?;
        if yol.exists() {
            adini_degistir(yol, &eski)?;
            tasindi = true;
            gunlugu_tasi(yol, &eski)?;
        }
        yan_dosyalari_sil(yol)?;
        adini_degistir(&yeni, yol)?;
        klasoru_indir(yol);
        Ok(())
    };
    let r = koy();
    r.map(|_| tasindi).map_err(|e| {
        let yerinde = !tasindi || geri_al(yol);
        if !yerinde {
            // Açılış `.yeni` dosyasını seçip olmadı denen işi tamamlamasın; `.eski`yi bulsun.
            let _ = varsa_sil(&yeni);
        }
        let durum = if yerinde {
            "kayıtlarınız değişmedi"
        } else {
            "kayıtlarınız program yeniden açılınca geri gelir"
        };
        Olmadi {
            ileti: format!("Yeni dosya yerine konamadı, {durum}: {e}"),
            yerinde,
        }
    })
}
/// `.yeni` dosyasını yerine koyar, açar ve okur. Açılamazsa asıl dosyaya döner.
pub fn koy_ve_ac(yol: &Path, k: Option<&VeriAnahtari>) -> Result<Db, Olmadi> {
    let tasindi = yerine_koy(yol)?;
    Db::ac(yol, k)
        .and_then(|d| d.yukle().map(|_| d))
        .map_err(|ileti| Olmadi {
            ileti,
            yerinde: !tasindi || geri_al(yol),
        })
}
/// Asıl dosyayı `.eski`den geri getirir. Windows'ta virüs programı dosyayı kısa süre tutabildiği
/// için birkaç kez denenir. Dosya yerine döndüyse true.
fn geri_al(yol: &Path) -> bool {
    let bas = std::time::Instant::now();
    for deneme in 0..10 {
        if deneme > 0 {
            // Adımlar kendi içinde de bekler; kalıcı bir engelde ekran dakikalarca durmasın.
            if bas.elapsed().as_secs() >= 5 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if eskiyi_koy(yol).is_ok() {
            klasoru_indir(yol);
            return true;
        }
    }
    false
}
/// Günlüğü dosyaya işleyip kapatır. Dosya başka bir pencerede de açıksa hata verir; yoksa o
/// pencerede girilen kayıtlar eski dosyada kalıp kaybolurdu.
fn tek_basina(db: &Db) -> Sonuc<()> {
    let kip =
        db.c.query_row("PRAGMA journal_mode=DELETE", [], |r| r.get::<_, String>(0));
    if kip.is_ok_and(|k| k == "delete") {
        return Ok(());
    }
    gunlugu_ac(db);
    Err("Veritabanı başka bir pencerede veya programda da açık. Diğer Masat pencerelerini kapatıp yeniden deneyin.".into())
}
fn gunlugu_ac(db: &Db) {
    let _ =
        db.c.query_row("PRAGMA journal_mode=WAL", [], |r| r.get::<_, String>(0));
}

/// Hata olursa (varsa) hâlâ çalışan veritabanı ile iletiyi döndürür.
pub type Donusum = Result<Db, Box<(Option<Db>, String)>>;

fn degistir(
    db: Db,
    yol: &Path,
    simdiki: Option<&VeriAnahtari>,
    yeni: Option<(&AnahtarDosyasi, &VeriAnahtari)>,
) -> Donusum {
    let yeni_k = yeni.map(|y| y.1);
    let hazirla = || -> Sonuc<()> {
        if db.gecici {
            return Err("Veritabanı açık değil.".into());
        }
        db.izin(Yetki::SifreYonet)?;
        tek_basina(&db)?;
        kopyala(yol, simdiki, &ekli(yol, ".yeni"), yeni_k)?;
        // Kullanıcılar parolalarıyla vardır: şifre kalkınca onlar da kalkar, işlem kaydı kalır.
        yeniyi_duzenle(yol, yeni_k, |c| {
            c.execute("DELETE FROM kullanici", []).map_err(h)?;
            match &db.oturum {
                Some(o) => kayit_ekle(c, &o.ad, "Şifreleme kaldırıldı", ""),
                None => Ok(()),
            }
        })?;
        match yeni {
            Some((a, _)) => a.kaydet(&anahtar_yolu(yol)),
            None => Ok(()),
        }
    };
    let vazgec = || {
        let _ = varsa_sil(&ekli(yol, ".yeni"));
        if simdiki.is_none() {
            temizle(yol, false); // asıl dosya düz kaldı; yazılan anahtar dosyası da kalkar
        }
    };
    if let Err(e) = hazirla() {
        vazgec();
        gunlugu_ac(&db);
        return Err(Box::new((Some(db), e)));
    }
    let oturum = db.oturum.clone();
    drop(db);
    match koy_ve_ac(yol, yeni_k) {
        Ok(d) => {
            temizle(yol, yeni.is_some());
            Ok(d)
        }
        Err(e) => {
            let d = e
                .yerinde
                .then(|| Db::ac(yol, simdiki).ok())
                .flatten()
                .map(|d| Db { oturum, ..d });
            if d.is_some() {
                vazgec();
            }
            Err(Box::new((d, e.ileti)))
        }
    }
}
/// Yerine konacak `.yeni` dosyasında son düzenlemeyi tek transaction'da yapar ve diske indirir.
fn yeniyi_duzenle(
    yol: &Path,
    k: Option<&VeriAnahtari>,
    f: impl FnOnce(&Connection) -> Sonuc<()>,
) -> Sonuc<()> {
    let yeni = ekli(yol, ".yeni");
    let c = crate::db::baglan(&yeni, k, false)?;
    let tx = c.unchecked_transaction().map_err(h)?;
    // Eski sürümün yedeğinde kullanıcı ve işlem kaydı tabloları yoktur.
    c.execute_batch(SEMA).map_err(h)?;
    c.pragma_update(None, "user_version", SEMA_SURUM)
        .map_err(h)?;
    f(&c)?;
    tx.commit().map_err(h)?;
    c.close().map_err(|e| h(e.1))?;
    diske_indir(&yeni).map_err(|e| e.to_string())
}
/// Tablonun bütün satırlarını hedefteki satırların yerine yazar.
fn tablo_tasi(kaynak: &Connection, hedef: &Connection, tablo: &str, sutun: &str) -> Sonuc<()> {
    hedef
        .execute(&format!("DELETE FROM {tablo}"), [])
        .map_err(h)?;
    let n = sutun.split(',').count();
    let mut al = kaynak
        .prepare(&format!("SELECT {sutun} FROM {tablo} ORDER BY id"))
        .map_err(h)?;
    let mut koy = hedef
        .prepare(&format!(
            "INSERT INTO {tablo}({sutun}) VALUES({})",
            vec!["?"; n].join(",")
        ))
        .map_err(h)?;
    let mut satirlar = al.query([]).map_err(h)?;
    while let Some(r) = satirlar.next().map_err(h)? {
        let d = (0..n)
            .map(|i| r.get::<_, rusqlite::types::Value>(i))
            .collect::<Result<Vec<_>, _>>()
            .map_err(h)?;
        koy.execute(rusqlite::params_from_iter(d)).map_err(h)?;
    }
    Ok(())
}
fn kayit_ekle(c: &Connection, kim: &str, islem: &str, ozet: &str) -> Sonuc<()> {
    c.execute(
        "INSERT INTO islem_kaydi(zaman, kullanici, islem, tablo, kayit_id, ozet) VALUES(?, ?, ?, '', 0, ?)",
        [&crate::util::zaman(), kim, islem, ozet],
    )
    .map(|_| ())
    .map_err(h)
}
/// Geri yükleme kullanıcıları ve işlem kaydını geriye almaz. `kullanicilar` false ise (yedeğin
/// anahtar dosyası benimsendi) yedekteki kullanıcılar kalır. Geri yükleme de kayda geçer.
fn kisileri_koru(db: &Db, hedef: &Connection, kullanicilar: bool, yedek: &str) -> Sonuc<()> {
    if kullanicilar {
        let sutun = "id,ad,rol,aktif,parola_degismeli";
        tablo_tasi(&db.c, hedef, "kullanici", sutun)?;
    }
    let var = |c: &Connection, t: &str| -> Sonuc<bool> {
        c.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {t})"), [], |r| {
            r.get(0)
        })
        .map_err(h)
    };
    if var(&db.c, "islem_kaydi")? {
        let sutun = "id,zaman,kullanici,islem,tablo,kayit_id,ozet";
        tablo_tasi(&db.c, hedef, "islem_kaydi", sutun)?;
    }
    if var(hedef, "kullanici")? {
        let kim = db.oturum.as_ref().map_or("Açılış ekranı", |o| &o.ad);
        kayit_ekle(hedef, kim, "Yedek geri yüklendi", yedek)?;
    }
    Ok(())
}
/// Düz veritabanını şifreler.
pub fn sifrele(db: Db, yol: &Path, a: &AnahtarDosyasi, k: &VeriAnahtari) -> Donusum {
    degistir(db, yol, None, Some((a, k)))
}
/// Şifreli veritabanını düz dosyaya çevirir; anahtar dosyası en son silinir.
pub fn sifreyi_kaldir(db: Db, yol: &Path, k: &VeriAnahtari) -> Donusum {
    degistir(db, yol, Some(k), None)
}

/// Şifreleme açıksa `.masat` kabına (anahtar yuvaları + şifreli veritabanı), değilse düz `.db` yazar.
pub fn yedek_yaz(db: &Db, a: Option<&AnahtarDosyasi>, hedef: &Path) -> Sonuc<()> {
    let Some(a) = a else {
        db.yedekle(hedef)?;
        return diske_indir(hedef).map_err(|e| format!("Yedek diske yazılamadı: {e}"));
    };
    let ic = ekli(hedef, ".ic");
    let yaz = || -> Sonuc<()> {
        db.yedekle(&ic)?; // VACUUM INTO aynı anahtarla şifreli yazar
        if icerik(&ic).map_err(|e| e.to_string())? != Icerik::Kapali {
            return Err("Yedek şifrelenemedi.".into());
        }
        kap_yaz(a, &ic, hedef).map_err(|e| format!("Yedek yazılamadı: {e}"))
    };
    let r = yaz();
    let _ = varsa_sil(&ic);
    r
}
/// Anahtar yuvalarını ve şifreli veritabanını tek dosyada birleştirir.
fn kap_yaz(a: &AnahtarDosyasi, veritabani: &Path, hedef: &Path) -> std::io::Result<()> {
    let tmp = ekli(hedef, ".tmp");
    let metin = a.metin();
    let yaz = || -> std::io::Result<()> {
        let mut f = inatla(|| File::create(&tmp))?;
        f.write_all(KAP_BASLIK)?;
        f.write_all(&(metin.len() as u32).to_le_bytes())?;
        f.write_all(metin.as_bytes())?;
        std::io::copy(&mut inatla(|| File::open(veritabani))?, &mut f)?;
        f.sync_all()?;
        drop(f);
        adini_degistir(&tmp, hedef)
    };
    yaz().inspect_err(|_| {
        let _ = varsa_sil(&tmp);
    })
}

pub enum YedekTuru {
    Duz,
    Sifreli(AnahtarDosyasi),
}
/// Kabın başını okur; dosya veritabanının başladığı yerde kalır.
fn kap_ac(p: &Path) -> Sonuc<(YedekTuru, File)> {
    let bozuk = || "Seçilen dosya geçerli bir Masat yedeği değil.".to_string();
    let mut f = File::open(p).map_err(|e| format!("Yedek dosyası okunamadı: {e}"))?;
    let mut bas = [0u8; 16];
    f.read_exact(&mut bas).map_err(|_| bozuk())?;
    if bas == DUZ_BASLIK {
        return Ok((YedekTuru::Duz, f));
    }
    let (imza, boy) = bas.split_at(KAP_BASLIK.len());
    let boy = u32::from_le_bytes(boy.try_into().map_err(|_| bozuk())?) as u64;
    if imza != KAP_BASLIK || boy > EN_BUYUK {
        return Err(bozuk());
    }
    let mut metin = String::new();
    (&mut f)
        .take(boy)
        .read_to_string(&mut metin)
        .map_err(|_| bozuk())?;
    if metin.len() as u64 != boy {
        return Err(bozuk());
    }
    Ok((YedekTuru::Sifreli(AnahtarDosyasi::coz(&metin)?), f))
}
pub fn yedek_oku(p: &Path) -> Sonuc<YedekTuru> {
    kap_ac(p).map(|x| x.0)
}
/// Yedeği denetler ve `gecerli` anahtarla `<yol>.yeni` dosyasına yazar. Asıl dosyaya dokunmaz.
pub fn yedek_hazirla(
    p: &Path,
    acan: Option<&VeriAnahtari>,
    yol: &Path,
    gecerli: Option<&VeriAnahtari>,
) -> Sonuc<()> {
    let yeni = ekli(yol, ".yeni");
    let (tur, mut f) = kap_ac(p)?;
    if matches!(tur, YedekTuru::Duz) {
        Db::yedek_denetle(p, None)?;
        return kopyala(p, None, &yeni, gecerli);
    }
    let acan = acan.ok_or("Bu yedek şifreli; parolası gerekiyor.")?;
    let gelen = ekli(yol, ".gelen");
    // Açılamayan dosyadan saklanan yedeğin son kayıtları yanındaki günlükte olabilir.
    let gunlukler = || -> std::io::Result<()> {
        for ek in GUNLUKLER {
            let g = ekli(p, ek);
            if g.exists() {
                std::fs::copy(g, ekli(&gelen, ek))?;
            }
        }
        Ok(())
    };
    let r = yan_dosyalari_sil(&gelen)
        .and_then(|_| File::create(&gelen))
        .and_then(|mut h| std::io::copy(&mut f, &mut h))
        .and_then(|_| gunlukler())
        .map_err(|e| format!("Yedek kopyalanamadı: {e}"))
        .and_then(|_| Db::yedek_denetle(&gelen, Some(acan)))
        .and_then(|_| kopyala(&gelen, Some(acan), &yeni, gecerli));
    let _ = varsa_sil(&gelen);
    let _ = yan_dosyalari_sil(&gelen);
    r
}

/// Yarım kalmış değişimden kalan dosyayı geri yüklenebilir yedek olarak saklar: düzse `.db`,
/// şifreliyse anahtar dosyasıyla birlikte `.masat`.
fn kalinti_sakla(kaynak: &Path, anahtar: &Path, guvenlik: &Path, ad: &str) -> Sonuc<()> {
    if !kaynak.exists() {
        return Ok(());
    }
    let kok = guvenlik
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let hedef = |uzanti: &str| guvenlik.with_file_name(format!("{kok}{ad}.{uzanti}"));
    let kapali = icerik(kaynak).map_err(|e| e.to_string())? == Icerik::Kapali;
    let kopya = |kaynak: &Path, h: &Path| std::fs::copy(kaynak, h).and_then(|_| diske_indir(h));
    let yaz = || -> std::io::Result<()> {
        let h = match AnahtarDosyasi::oku(anahtar) {
            Ok(a) if kapali => {
                let h = hedef("masat");
                kap_yaz(&a, kaynak, &h)?;
                h
            }
            _ => {
                let h = hedef("db");
                kopya(kaynak, &h)?;
                h
            }
        };
        for ek in GUNLUKLER {
            let g = ekli(kaynak, ek);
            if g.exists() {
                kopya(&g, &ekli(&h, ek))?;
            }
        }
        Ok(())
    };
    yaz().map_err(|e| e.to_string())
}

/// Yedeği asıl dosyanın yerine koyar. Önce şimdiki veriyi `guvenlik` dosyasına saklar: veritabanı
/// açıksa yedeğini alır, hiç açılamadıysa dosyaları olduğu gibi kopyalar.
///
/// Program şifreliyse gelen veri geçerli anahtarla yazılır. Program şifresizken şifreli yedek
/// gelirse yedeğin parolası benimsenir. Yeni şifre durumunu döndürür; dönen veritabanında oturum
/// kapalıdır, kullanıcı tanımlıysa yeniden giriş gerekir.
pub fn geri_yukle(
    db: &mut Db,
    yol: &Path,
    p: &Path,
    guvenlik: &Path,
    acan: Option<&VeriAnahtari>,
    sifre: &Sifre,
) -> Sonuc<Sifre> {
    if !db.gecici {
        db.izin(Yetki::GeriYukle)?;
    } else if sifre.is_some() {
        // Kullanıcı tanımlı mı, okunamıyor; açılış ekranı bu durumu yedekle birlikte çözer.
        return Err(
            "Programı kapatıp yeniden açın; yedeğe açılış ekranından dönebilirsiniz.".into(),
        );
    }
    let yeni_sifre: Sifre = match (sifre, yedek_oku(p)?, acan) {
        (Some(s), _, _) => Some(s.clone()),
        (None, YedekTuru::Sifreli(a), Some(k)) => Some((a, k.clone())),
        _ => None,
    };
    let yeni_k = yeni_sifre.as_ref().map(|s| &s.1);
    if db.gecici {
        // Asıl dosya açılamadı: kayıtların sağlam kopyası kalıntılarda olabilir. Hazırlık
        // `.yeni` dosyasını sildiği için önce saklanır.
        let eski = ekli(yol, ".eski");
        if !yol.exists() && eski.exists() && gunluk_var(yol) && !gunluk_var(&eski) {
            // Yarıda kesilen taşıma: asıl adın yanındaki günlük `.eski` dosyanındır.
            gunlugu_tasi(yol, &eski)
                .map_err(|e| format!("Güvenlik yedeği alınamadı, geri yükleme yapılmadı: {e}"))?;
        }
        for (ek, ad) in [(".eski", "_eski"), (".yeni", "_yeni")] {
            kalinti_sakla(&ekli(yol, ek), &anahtar_yolu(yol), guvenlik, ad)
                .map_err(|e| format!("Güvenlik yedeği alınamadı, geri yükleme yapılmadı: {e}"))?;
        }
    }
    let benimsenen = yeni_sifre.as_ref().filter(|_| sifre.is_none());
    let ad = p.file_name().unwrap_or_default().to_string_lossy();
    yedek_hazirla(p, acan, yol, yeni_k)
        .and_then(|_| {
            yeniyi_duzenle(yol, yeni_k, |c| {
                kisileri_koru(db, c, benimsenen.is_none(), &ad)
            })
        })
        .map_err(|e| {
            let _ = varsa_sil(&ekli(yol, ".yeni"));
            format!("Geri yükleme yapılmadı: {e}")
        })?;
    let a = anahtar_yolu(yol);
    let eski_anahtar = [a.clone(), ekli(&a, ".yedek")].map(|p| (std::fs::read(&p).ok(), p));
    let sakla = || -> Sonuc<()> {
        if !db.gecici {
            yedek_yaz(db, sifre.as_ref().map(|s| &s.0), guvenlik)?;
            tek_basina(db)?;
        } else {
            let a = anahtar_yolu(yol);
            for (kaynak, ek) in [
                (yol.to_path_buf(), ""),
                (ekli(yol, "-wal"), "-wal"),
                (ekli(yol, "-journal"), "-journal"),
                (ekli(&a, ".yedek"), ".anahtar.yedek"),
                (a, ".anahtar"),
            ] {
                if kaynak.exists() {
                    let hedef = ekli(guvenlik, ek);
                    std::fs::copy(kaynak, &hedef)
                        .and_then(|_| diske_indir(&hedef))
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        match benimsenen {
            Some((a, _)) => a.kaydet(&anahtar_yolu(yol)),
            None => Ok(()),
        }
    };
    let anahtari_geri_koy = || {
        for (icerik, p) in &eski_anahtar {
            let _ = match icerik {
                Some(b) => std::fs::write(p, b),
                None => varsa_sil(p),
            };
        }
    };
    if let Err(e) = sakla() {
        let _ = varsa_sil(&ekli(yol, ".yeni"));
        if db.gecici {
            anahtari_geri_koy();
        } else {
            if sifre.is_none() {
                temizle(yol, false);
            }
            gunlugu_ac(db);
        }
        return Err(format!(
            "Güvenlik yedeği alınamadı, geri yükleme yapılmadı: {e}"
        ));
    }
    let gecici = db.gecici;
    let oturum = db.oturum.clone();
    // Dosyayı değiştirmeden önce bağlantıyı kapat (Windows açık dosyanın üzerine yazdırmaz).
    drop(std::mem::replace(db, Db::gecici()?));
    match koy_ve_ac(yol, yeni_k) {
        Ok(d) => {
            *db = d;
            temizle(yol, yeni_sifre.is_some());
            Ok(yeni_sifre)
        }
        Err(e) => {
            if gecici {
                // Açılamayan dosya da anahtarı da ilk haliyle kalır.
                let _ = varsa_sil(&ekli(yol, ".yeni"));
                anahtari_geri_koy();
            } else if e.yerinde
                && let Ok(d) = Db::ac(yol, sifre.as_ref().map(|s| &s.1))
            {
                *db = Db { oturum, ..d };
                temizle(yol, sifre.is_some());
            }
            let devam = if db.gecici && !gecici {
                format!(
                    " Kayıtlarınız silinmedi; programı kapatıp yeniden açın. Şimdiki halleri Yedekler klasöründeki {} dosyasında da duruyor.",
                    guvenlik.file_name().unwrap_or_default().to_string_lossy()
                )
            } else {
                String::new()
            };
            Err(format!("Geri yükleme yapılamadı: {}{devam}", e.ileti))
        }
    }
}
