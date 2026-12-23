// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
//! Şifreleme anahtarları. Veritabanı rastgele bir veri anahtarıyla şifrelenir; bu anahtar parola
//! ve kurtarma koduyla ayrı ayrı sarılıp `masat.anahtar` dosyasında durur. Parola değişince yalnız
//! bu dosya değişir, veritabanı yeniden şifrelenmez.
use crate::db::Sonuc;
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{Key, KeyInit, XChaCha20Poly1305, XNonce};
use std::io::Write;
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

const BASLIK: &str = "MASAT-ANAHTAR 1";
/// Karıştırılan I, L, O ve U harfleri yoktur.
const ALFABE: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const KOD_RASTGELE: usize = 26;
pub const PAROLA_EN_AZ: usize = 8;
/// Anahtar dosyası birkaç satırdır; daha büyüğü okunmaz.
pub const EN_BUYUK: u64 = 1 << 20;
/// Her yuva parola türetme süresi demektir; uydurma bir yedek programı saatlerce bekletemesin.
const EN_COK_YUVA: usize = 32;

fn rastgele<const N: usize>() -> Sonuc<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|_| "Rastgele sayı üretilemedi.".to_string())?;
    Ok(b)
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn hex_coz(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// Veritabanının asıl anahtarı. Bilerek `Debug` değildir: hiçbir çıktıya yazılmamalı.
#[derive(Clone)]
pub struct VeriAnahtari(Zeroizing<[u8; 32]>);
impl VeriAnahtari {
    pub fn yeni() -> Sonuc<Self> {
        Ok(Self(Zeroizing::new(rastgele()?)))
    }
    /// SQLCipher'ın ham anahtar yazımı: `x'…64 onaltılık…'`.
    pub fn pragma(&self) -> Zeroizing<String> {
        const H: &[u8; 16] = b"0123456789abcdef";
        // Kapasite baştan ayrılır ki büyürken bellekte silinmemiş kopya kalmasın.
        let mut s = Zeroizing::new(String::with_capacity(67));
        s.push_str("x'");
        for b in self.0.iter() {
            s.push(H[(b >> 4) as usize] as char);
            s.push(H[(b & 15) as usize] as char);
        }
        s.push('\'');
        s
    }
}

/// Argon2id ayarı: bellek (KiB), tur, iş parçacığı.
#[derive(Clone, Copy)]
pub struct Kdf {
    pub kib: u32,
    pub tur: u32,
    pub is: u32,
}
impl Kdf {
    pub const GUCLU: Kdf = Kdf {
        kib: 65536,
        tur: 3,
        is: 1,
    };
    /// Dosyadan gelen ayar programı kilitleyecek kadar büyük olamaz.
    fn gecerli(&self) -> bool {
        (1..=4).contains(&self.is)
            && (1..=10).contains(&self.tur)
            && (8 * self.is..=262_144).contains(&self.kib)
    }
    fn turet(&self, gizli: &str, tuz: &[u8]) -> Sonuc<Zeroizing<[u8; 32]>> {
        let h = |_| "Parola işlenemedi (bellek yetersiz olabilir).".to_string();
        let p = Params::new(self.kib, self.tur, self.is, Some(32)).map_err(h)?;
        let mut k = Zeroizing::new([0u8; 32]);
        Argon2::new(Algorithm::Argon2id, Version::V0x13, p)
            .hash_password_into(gizli.as_bytes(), tuz, &mut k[..])
            .map_err(h)?;
        Ok(k)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum YuvaTuru {
    Parola,
    Kurtarma,
}
impl YuvaTuru {
    fn harf(self) -> char {
        match self {
            YuvaTuru::Parola => 'P',
            YuvaTuru::Kurtarma => 'K',
        }
    }
}
/// Veri anahtarının bir parola veya kodla sarılmış hali.
#[derive(Clone)]
struct Yuva {
    tur: YuvaTuru,
    kimlik: i64,
    ad: String,
    kdf: Kdf,
    tuz: [u8; 16],
    nonce: [u8; 24],
    sarili: [u8; 48],
}
/// Yuvanın türü ve sahibi de doğrulanır; satır başka kullanıcıya taşınamaz.
fn ek_veri(tur: YuvaTuru, kimlik: i64) -> String {
    format!("masat1;{};{kimlik}", tur.harf())
}
impl Yuva {
    fn sar(
        tur: YuvaTuru,
        kimlik: i64,
        ad: &str,
        gizli: &str,
        k: &VeriAnahtari,
        kdf: Kdf,
    ) -> Sonuc<Self> {
        let (tuz, nonce) = (rastgele()?, rastgele::<24>()?);
        let kek = kdf.turet(gizli, &tuz)?;
        let sarili = XChaCha20Poly1305::new(&Key::from(*kek))
            .encrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: &k.0[..],
                    aad: ek_veri(tur, kimlik).as_bytes(),
                },
            )
            .ok()
            .and_then(|s| s.try_into().ok())
            .ok_or("Anahtar şifrelenemedi.")?;
        Ok(Yuva {
            tur,
            kimlik,
            ad: ad.into(),
            kdf,
            tuz,
            nonce,
            sarili,
        })
    }
    fn ac(&self, gizli: &str) -> Option<VeriAnahtari> {
        let kek = self.kdf.turet(gizli, &self.tuz).ok()?;
        let acik = Zeroizing::new(
            XChaCha20Poly1305::new(&Key::from(*kek))
                .decrypt(
                    &XNonce::from(self.nonce),
                    Payload {
                        msg: &self.sarili,
                        aad: ek_veri(self.tur, self.kimlik).as_bytes(),
                    },
                )
                .ok()?,
        );
        let mut k = Zeroizing::new([0u8; 32]);
        (acik.len() == 32).then(|| k.copy_from_slice(&acik))?;
        Some(VeriAnahtari(k))
    }
    fn satir(&self) -> String {
        format!(
            "{};{};{};{};{};{};{};{};{}",
            self.tur.harf(),
            self.kimlik,
            hex(self.ad.as_bytes()),
            self.kdf.kib,
            self.kdf.tur,
            self.kdf.is,
            hex(&self.tuz),
            hex(&self.nonce),
            hex(&self.sarili)
        )
    }
    fn coz(s: &str) -> Option<Self> {
        let p: Vec<&str> = s.split(';').collect();
        let [tur, kimlik, ad, kib, tur_sayisi, is, tuz, nonce, sarili] = p[..] else {
            return None;
        };
        let kdf = Kdf {
            kib: kib.parse().ok()?,
            tur: tur_sayisi.parse().ok()?,
            is: is.parse().ok()?,
        };
        kdf.gecerli().then_some(())?;
        Some(Yuva {
            tur: match tur {
                "P" => YuvaTuru::Parola,
                "K" => YuvaTuru::Kurtarma,
                _ => return None,
            },
            kimlik: kimlik.parse().ok()?,
            ad: String::from_utf8(hex_coz(ad)?).ok()?,
            kdf,
            tuz: hex_coz(tuz)?.try_into().ok()?,
            nonce: hex_coz(nonce)?.try_into().ok()?,
            sarili: hex_coz(sarili)?.try_into().ok()?,
        })
    }
}

/// `masat.anahtar` dosyasının içeriği.
#[derive(Clone, Default)]
pub struct AnahtarDosyasi {
    yuvalar: Vec<Yuva>,
}
impl AnahtarDosyasi {
    fn koy(&mut self, y: Yuva) {
        self.yuvalar
            .retain(|e| (e.tur, e.kimlik) != (y.tur, y.kimlik));
        self.yuvalar.push(y);
    }
    /// Kullanıcının parolasını yazar; varsa değiştirir.
    pub fn parola_yaz(
        &mut self,
        kimlik: i64,
        ad: &str,
        parola: &str,
        k: &VeriAnahtari,
        kdf: Kdf,
    ) -> Sonuc<()> {
        if parola.chars().count() < PAROLA_EN_AZ {
            return Err(format!("Parola en az {PAROLA_EN_AZ} karakter olmalı."));
        }
        // Biri kurtarma kodunun yeridir; sınırı aşan dosya bir daha okunamazdı.
        let digerleri = self.kullanicilar().iter().filter(|k| k.0 != kimlik).count();
        if digerleri + 1 >= EN_COK_YUVA {
            return Err(format!(
                "En çok {} etkin kullanıcı olabilir.",
                EN_COK_YUVA - 1
            ));
        }
        self.koy(Yuva::sar(YuvaTuru::Parola, kimlik, ad, parola, k, kdf)?);
        Ok(())
    }
    /// Yeni kurtarma kodu üretir; önceki kod geçersiz olur.
    pub fn kurtarma_yaz(&mut self, k: &VeriAnahtari, kdf: Kdf) -> Sonuc<Zeroizing<String>> {
        let r = Zeroizing::new(rastgele::<KOD_RASTGELE>()?);
        let d: Zeroizing<Vec<u8>> = Zeroizing::new(r.iter().map(|b| b & 31).collect());
        let mut kod = Zeroizing::new(String::with_capacity(KOD_RASTGELE + 2));
        for x in d.iter().chain(&denetim(&d)) {
            kod.push(ALFABE[*x as usize] as char);
        }
        self.koy(Yuva::sar(YuvaTuru::Kurtarma, 0, "", &kod, k, kdf)?);
        let mut gruplu = Zeroizing::new(String::with_capacity(34));
        for (i, c) in kod.chars().enumerate() {
            if i > 0 && i % 4 == 0 {
                gruplu.push('-');
            }
            gruplu.push(c);
        }
        Ok(gruplu)
    }
    /// Kurtarma kodunu başka bir kopyadan alır; parolalar bu dosyadaki halleriyle kalır.
    pub fn kurtarma_al(&mut self, kaynak: &Self) {
        for y in &kaynak.yuvalar {
            if y.tur == YuvaTuru::Kurtarma {
                self.koy(y.clone());
            }
        }
    }
    pub fn parola_ac(&self, kimlik: i64, parola: &str) -> Option<VeriAnahtari> {
        self.yuvalar
            .iter()
            .find(|y| y.tur == YuvaTuru::Parola && y.kimlik == kimlik)?
            .ac(parola)
    }
    pub fn kurtarma_ac(&self, kod: &str) -> Option<VeriAnahtari> {
        let kod = Zeroizing::new(kod_duzelt(kod)?);
        self.yuvalar
            .iter()
            .find(|y| y.tur == YuvaTuru::Kurtarma)?
            .ac(&kod)
    }
    pub fn sil(&mut self, kimlik: i64) {
        self.yuvalar
            .retain(|y| y.tur != YuvaTuru::Parola || y.kimlik != kimlik);
    }
    /// Diğer bütün kullanıcıların yuvalarını siler; kurtarma kodu kalır.
    pub fn yalniz(&mut self, kimlik: i64) {
        self.yuvalar
            .retain(|y| y.tur != YuvaTuru::Parola || y.kimlik == kimlik);
    }
    /// Yuvada görünen adı değiştirir; parola aynı kalır.
    pub fn ad_yaz(&mut self, kimlik: i64, ad: &str) {
        for y in &mut self.yuvalar {
            if y.tur == YuvaTuru::Parola && y.kimlik == kimlik {
                y.ad = ad.into();
            }
        }
    }
    pub fn kullanicilar(&self) -> Vec<(i64, String)> {
        self.yuvalar
            .iter()
            .filter(|y| y.tur == YuvaTuru::Parola)
            .map(|y| (y.kimlik, y.ad.clone()))
            .collect()
    }
    pub fn metin(&self) -> String {
        let mut s = format!("{BASLIK}\n");
        for y in &self.yuvalar {
            s += &y.satir();
            s.push('\n');
        }
        let t = saglama(&s);
        s + &t
    }
    pub fn coz(s: &str) -> Sonuc<Self> {
        let bozuk = || "Anahtar dosyası bozuk.".to_string();
        let s = s.replace('\r', "");
        // Son satır sağlamadır; tek karakter bozulsa doğru parola "yanlış" görünmesin, `.yedek` kullanılsın.
        let govde = s.rfind("S;").map(|i| &s[..i]).ok_or_else(bozuk)?;
        if saglama(govde) != s[govde.len()..] {
            return Err(bozuk());
        }
        let mut l = govde.lines();
        if l.next() != Some(BASLIK) {
            return Err(bozuk());
        }
        let yuvalar = l.map(Yuva::coz).collect::<Option<Vec<_>>>();
        match yuvalar {
            Some(y) if (1..=EN_COK_YUVA).contains(&y.len()) => Ok(Self { yuvalar: y }),
            _ => Err(bozuk()),
        }
    }
    /// Önce `.yedek` eşi, sonra asıl dosya yazılır; biri yarım kalsa öteki sağlamdır.
    pub fn kaydet(&self, yol: &Path) -> Sonuc<()> {
        for hedef in [ekli(yol, ".yedek"), yol.to_path_buf()] {
            guvenli_yaz(&hedef, self.metin().as_bytes())
                .map_err(|e| format!("Anahtar dosyası yazılamadı: {e}"))?;
        }
        crate::kasa_dosya::klasoru_indir(yol);
        Ok(())
    }
    /// Asıl dosya veya `.yedek` eşi eksik ya da bozuksa yeniden yazar.
    pub fn onar(&self, yol: &Path) {
        let m = self.metin();
        let ayni = |p: &Path| std::fs::read(p).is_ok_and(|b| b == m.as_bytes());
        if !ayni(yol) || !ayni(&ekli(yol, ".yedek")) {
            let _ = self.kaydet(yol);
        }
    }
    pub fn oku(yol: &Path) -> Sonuc<Self> {
        let tek = |p: &Path| -> Sonuc<Self> {
            let boy = std::fs::metadata(p).map_err(|e| e.to_string())?.len();
            if boy > EN_BUYUK {
                return Err("Anahtar dosyası bozuk.".into());
            }
            Self::coz(&std::fs::read_to_string(p).map_err(|e| e.to_string())?)
        };
        tek(yol)
            .or_else(|_| tek(&ekli(yol, ".yedek")))
            .map_err(|_| "Anahtar dosyası (masat.anahtar) bulunamadı veya bozuk.".into())
    }
}

/// Bozulmayı fark etmek içindir, güvenlik için değil (yuvalar zaten doğrulanarak açılır).
pub fn saglama(govde: &str) -> String {
    let h = govde.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100_0000_01b3)
    });
    format!("S;{h:016x}\n")
}
/// Dosya adının sonuna ek koyar: `masat.db` + `.yeni` → `masat.db.yeni`.
pub fn ekli(yol: &Path, ek: &str) -> PathBuf {
    let mut s = yol.as_os_str().to_owned();
    s.push(ek);
    s.into()
}
/// Yarım dosya bırakmadan yazar: önce `.tmp`, diske indirme, sonra ad değiştirme.
fn guvenli_yaz(hedef: &Path, b: &[u8]) -> std::io::Result<()> {
    let tmp = ekli(hedef, ".tmp");
    crate::kasa_dosya::varsa_sil(&tmp)?;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let yaz = || {
        let mut f = o.open(&tmp)?;
        f.write_all(b)?;
        f.sync_all()?;
        drop(f);
        crate::kasa_dosya::adini_degistir(&tmp, hedef)
    };
    yaz().inspect_err(|_| {
        let _ = crate::kasa_dosya::varsa_sil(&tmp);
    })
}

/// Denetim karakterleri: değerlerin 1…26 ağırlıklı toplamı, mod 1024.
fn denetim(d: &[u8]) -> [u8; 2] {
    let t: u32 = d
        .iter()
        .zip(1u32..)
        .map(|(x, i)| *x as u32 * i)
        .sum::<u32>()
        % 1024;
    [(t / 32) as u8, (t % 32) as u8]
}
/// Elle yazılan kurtarma kodunu düzeltir: boşluk ve tireleri atar, büyütür, denetimini sınar.
pub fn kod_duzelt(s: &str) -> Option<String> {
    let kod: String = s
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let d: Vec<u8> = kod
        .bytes()
        .map(|c| ALFABE.iter().position(|a| *a == c).map(|i| i as u8))
        .collect::<Option<_>>()?;
    (d.len() == KOD_RASTGELE + 2 && d[KOD_RASTGELE..] == denetim(&d[..KOD_RASTGELE])).then_some(kod)
}
