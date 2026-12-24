<img src="assets/ikon/masat.svg" alt="Masat ikonu" width="96">

# Masat

<p align="center">
  <a href="https://github.com/dinler03/masat/releases/latest/download/masat-linux"><img src="docs/dugmeler/indir-linux.svg" alt="Linux için indir" width="300" height="70"></a>
  <a href="https://github.com/dinler03/masat/releases/latest/download/masat.exe"><img src="docs/dugmeler/indir-windows.svg" alt="Windows için indir" width="300" height="70"></a>
</p>

**Mezbaha ve genel ticaret için çevrimdışı ön muhasebe programı.** Adını kasabın bıçak bileme çeliği *masat*tan alır. Fatura, cari hesap, stok, kasa-banka, çek-senet, personel ve raporlar tek bir programda toplanır. Linux ve Windows'ta çalışır, kurulum ve internet gerektirmez; verileriniz yalnızca kendi bilgisayarınızda tutulur.

[![Lisans: GPL v3](https://img.shields.io/badge/lisans-GPLv3-blue.svg)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20Windows-lightgrey)
![Rust](https://img.shields.io/badge/Rust-2024-orange)

> [!CAUTION]
> **Üretilen fatura PDF'leri bilgi amaçlıdır; e-Fatura / e-Arşiv fatura yerine geçmez.**

![Ana panel](docs/ekran/ana-panel.png)

## İçindekiler

- [Özellikler](#özellikler)
- [Ekran görüntüleri](#ekran-görüntüleri)
- [Programı indirme ve çalıştırma](#programı-indirme-ve-çalıştırma)
- [Klavye kısayolları](#klavye-kısayolları)
- [Hesaplama kuralları](#hesaplama-kuralları)
- [Veriler ve yedekleme](#veriler-ve-yedekleme)
- [Kaynaktan derleme](#kaynaktan-derleme)
- [Yol haritası](#yol-haritası)
- [Katkıda bulunma](#katkıda-bulunma)
- [Lisans](#lisans)

## Özellikler

| Bölüm | Neler yapılır |
|---|---|
| **Ana panel** | Bugünkü satış, kasa, banka, toplam alacak ve borç; vadesi geçmiş ve 7 gün içinde vadesi gelecek tahsilat, ödeme ve çekler; azalan stoklar; son faturalar |
| **Faturalar** | Satış, alış ve iade faturaları. Çok satırlı, satır iskontolu, KDV'li (%0, %1, %10, %20). Peşin (kasa, banka veya POS) ya da açık hesap; vade "Yok", "Belirsiz" veya "… gün" olarak seçilir. Stok yetersizliği ve risk limiti uyarısı. Firma bilgisi ve logolu PDF |
| **Cariler** | Müşteri ve tedarikçi kartı (VKN/TCKN, vergi dairesi, adres, vade günü, risk limiti). Bakiye, vadesi geçen tutar, cari ekstre (faturaların altında kalemleriyle), müşteriye gönderilebilecek ekstre PDF'i, tahsilat ve ödeme |
| **Stok** | Stok kartı (kod, barkod, kategori, birim, KDV, alış/satış fiyatı, minimum stok). Mevcut stok, hareketli ortalama maliyet, stok değeri, hareket dökümü. Sayım farkı, fire ve açılış stoğu |
| **Kasa ve banka** | Kasa, banka ve POS hesapları. Tahsilat, ödeme, hesaplar arası virman, makbuz PDF'i, hesap ekstresi |
| **Çek ve senet** | Alınan ve verilen evrak portföyü, vade takibi. Tahsil, tedarikçiye ciro, karşılıksız, iade, verilen evrakın ödenmesi; bakiyeler otomatik güncellenir |
| **Giderler** | Kategorili giderler, KDV dahil tutar, ödendiği hesap |
| **Personel** | Personel kartı, aylık net maaş, avans, ödeme ve iade; personele kalan borç. Ayın maaşlarını topluca yazma, makbuz ve personel ekstresi PDF'i. Resmî bordro değildir; SGK ve vergi hesaplamaz |
| **Raporlar** | Kâr/zarar, KDV, ürün ve cari bazında satış, alacak ve borç yaşlandırma, stok durumu, stok hareketleri, çek-senet listesi, giderler, personel durumu. Hepsi PDF ve Excel (CSV) |
| **Ayarlar** | Firma bilgileri ve logo (JPEG dosyasının tam yolu), aydınlık veya karanlık tema, vade takibini açma/kapatma, veritabanı ve yedek şifreleme, kullanıcılar ve işlem kaydı, yedek alma ve geri yükleme |

Tutar, miktar ve tarih alanları yazarken kendiliğinden biçimlenir (`10000` → `10.000`, `11122026` → `11.12.2026`). Cari bakiyeleri alacaklıysanız yeşil, borçluysanız kırmızı görünür.

Sık yapılan işler klavyeyle de yapılabilir: listelerde ok tuşlarıyla gezinme, Enter ile açma, kısayol tuşlarıyla fatura, tahsilat ve ödeme.

## Ekran görüntüleri

Görüntüler örnek veriyle hazırlanmıştır.

| Fatura girişi | Cari hesaplar |
|---|---|
| ![Fatura girişi](docs/ekran/fatura.png) | ![Cariler](docs/ekran/cariler.png) |
| **Stok** | **Çek ve senet** |
| ![Stok](docs/ekran/stok.png) | ![Çek ve senet](docs/ekran/cek-senet.png) |
| **Personel** | **Raporlar** |
| ![Personel](docs/ekran/personel.png) | ![Raporlar](docs/ekran/raporlar.png) |
| **Giriş** (kullanıcılar açıksa) | **Kullanıcılar ve roller** |
| ![Giriş](docs/ekran/giris.png) | ![Kullanıcılar](docs/ekran/kullanicilar.png) |

Karanlık tema (sol menüden veya Ayarlar'dan açılır):

![Karanlık tema](docs/ekran/karanlik-tema.png)

## Programı indirme ve çalıştırma

Hazır programları **[Releases](https://github.com/dinler03/masat/releases)** sayfasından indirin:

- **Windows:** 64 bit Windows 10 veya üstü gerekir. `masat.exe` dosyasını çift tıklayın. Program dijital olarak imzalı olmadığı için Windows "bilinmeyen yayıncı" uyarısı gösterebilir; **Ek bilgi → Yine de çalıştır** ile açabilirsiniz.
- **Linux:** `masat-linux` dosyasına çalıştırma izni verip açın:
  ```bash
  chmod +x masat-linux
  ./masat-linux
  ```
  Program Ubuntu 22.04 LTS, Linux Mint 21, Debian 12 ve daha yeni 64 bit (x86-64) dağıtımlar için derlenir; glibc 2.35 veya üstü gerekir. Ubuntu 20.04, Debian 11 ve RHEL 8/9 üzerinde açılmaz. Eski sürümlerin hazır programları artık indirilemez; kaynak kodları sürüm etiketlerinde durur.

  Programı ikonuyla uygulama menüsünde görmek için **Ayarlar → Uygulama menüsüne ekle** düğmesine basın.

Kurulum gerekmez. İlk iş olarak **Ayarlar → Firma bilgileri**'ni doldurun; fatura, makbuz ve raporların üst bilgisinde görünür.

## Klavye kısayolları

| Tuş | İşlev |
|---|---|
| F2 / F3 | Satış / alış faturası |
| F4 / F5 | Tahsilat / ödeme |
| F6 | Personel ekranı |
| Ctrl+1 … Ctrl+9 | Menüdeki ekranlar (sırasıyla; Personel atlanır, onun tuşu F6'dır) |
| Yukarı / aşağı ok | Listede gezin |
| Page Up / Page Down | 10 satır atla |
| Home / End | Listenin başı / sonu |
| Enter veya çift tık | Seçili kaydı aç |
| Delete | Seçili kaydı sil (onay sorar) |
| Ctrl+F | Arama kutusuna git |
| Tab / Shift+Tab | Sonraki / önceki alan |
| Ctrl+S | Formu veya faturayı kaydet |
| Esc | Pencereyi kapat |
| Ctrl++ / Ctrl+- | Arayüzü büyüt / küçült |
| Ctrl+0 | Yakınlaştırmayı sıfırla |

## Hesaplama kuralları

- **Maliyet:** hareketli ortalama. Satış anındaki ortalama alış fiyatı maliyet sayılır. Örnek: 100 kg 300 TL ve 100 kg 400 TL alış → ortalama 350 TL; 50 kg 500 TL'ye satılırsa brüt kâr 7.500 TL. Kâr hesabında tutarlar KDV hariçtir.
- **Cari bakiye:** `+` cari bize borçlu, `−` biz borçluyuz.
- **Vadesi geçenler:** ödemeler en eski vadeli belgeden başlayarak kapatılır; kalan ve vadesi geçen tutarlar kırmızı gösterilir. Vadesi "Belirsiz" olan faturalar hiçbir zaman gecikmiş sayılmaz; yaşlandırma raporunda ayrı sütunda görünür.
- **Vade takibi:** Ayarlar'dan kapatılabilir. Kapalıyken faturalardaki ve carilerdeki vade alanları, vadesi geçen uyarıları ve yaşlandırma raporları gizlenir; ana panelde vade listeleri yerine en yüksek alacak ve borç bakiyeleri gösterilir. Çek ve senet ekranındaki vadeler görünmeye devam eder. Kayıtlı vadeler silinmez; kapalıyken girilen açık hesap faturaları vadesi "Belirsiz" olarak kaydedilir.
- **KDV:** hesaplanan (satış) − indirilecek (alış ve gider) = ödenecek ya da devreden KDV.
- **Çek/senet:** alınan evrak girildiğinde müşteri borcu düşer, tahsil edilince para hesaba girer; ciro edilince tedarikçi borcu düşer; karşılıksız veya iade olursa müşteri borcu geri gelir. Verilen evrak tedarikçi borcunu düşürür, ödendiğinde para hesaptan çıkar.
- **Personel:** kalan = maaş + iade − avans − ödeme. Avans ve ödeme kasadan veya bankadan çıkar ama gider sayılmaz; gider, maaşın kendisidir ve ait olduğu aya yazılır. İşe giriş ve ayrılış ayında maaş 30 gün üzerinden önerilir, tutar değiştirilebilir.
- **Biçimler:** tarih `GG.AA.YYYY`, sayı `1.234,50` veya `1234.5`.

## Veriler ve yedekleme

| Sistem | Veri klasörü |
|---|---|
| Linux | `~/.local/share/Masat/` |
| Windows | `%APPDATA%\Masat\` |

Klasörde `masat.db` (tüm kayıtlar, SQLite), `PDF/`, `Excel/` ve `Yedekler/` bulunur. **Ayarlar → Şimdi yedek al** ile yedek alın ve yedekleri düzenli olarak başka bir diske de kopyalayın. Geri yüklemek için **Ayarlar → Yedekleme** listesinde yedeğin yanındaki **Geri yükle** düğmesine basın; listede `Yedekler` klasöründeki en yeni 15 yedek görünür. Başka bir diskteki veya bilgisayardaki yedeği önce veri klasöründeki `Yedekler` klasörüne kopyalayın (klasör yoksa oluşturun). Geri yükleme öncesinde program otomatik bir güvenlik yedeği alır.

### Şifreleme

**Ayarlar → Şifrelemeyi aç** ile veritabanı ve sonraki yedekler parolayla şifrelenir. İsteğe bağlıdır; açılmazsa dosyalar şifresiz kalır.

- Açarken 28 karakterlik bir **kurtarma kodu** verilir. Kâğıda yazıp güvenli bir yerde saklayın; parolanızı unutursanız kayıtlarınızı yalnızca bu kod açar.
- **Parolanızı ve kurtarma kodunuzu birlikte kaybederseniz kayıtlarınız hiçbir şekilde açılamaz.**
- Şifreli yedekler `.masat` uzantılıdır ve alındıkları günkü parola veya kurtarma koduyla açılır. Eski `.db` yedekleri de geri yüklenebilir.
- Veri klasöründeki `masat.anahtar` ve `masat.anahtar.yedek` dosyalarını silmeyin; veritabanı onlarsız açılamaz.
- PDF ve Excel dosyaları ile şifrelemeden önce alınmış yedekler şifresizdir. Şifreleme açılırken program da `Yedekler` klasörüne şifresiz bir güvenlik yedeği (`…_sifreleme_oncesi.db`) koyar. Programın şifreli açıldığını gördükten sonra bunları **Ayarlar → Şifresiz yedekleri sil** ile silin; USB bellekteki kopyaları kendiniz silmelisiniz.

### Kullanıcılar

Aynı bilgisayarı birkaç kişi sırayla kullanıyorsa **Ayarlar → Kullanıcıları aç** ile herkese ayrı parola ve rol verilebilir. İsteğe bağlıdır; şifreleme açık olmalıdır.

| | Yönetici | Muhasebe | Satış |
|---|:-:|:-:|:-:|
| Satış ve satış iadesi faturası, cari kartı, tahsilat | ✓ | ✓ | ✓ |
| Alış, ödeme, virman, çek-senet, gider, personel, stok kartı ve stok düzeltme | ✓ | ✓ | |
| Kayıt silme | ✓ | ✓ | |
| Maliyet, kâr, kasa bakiyesi, raporlar | ✓ | ✓ | |
| Firma bilgileri, genel ayarlar, yedek alma | ✓ | ✓ | |
| Kullanıcılar, işlem kaydı, geri yükleme, şifreleme | ✓ | | |

- Kullanıcıları açan kişi ilk yönetici olur; parolası ve kurtarma kodu değişmez. Aynı anda en fazla 31 etkin kullanıcı olabilir.
- Program boşta kalınca kilitlenir (başlangıçta 10 dakika; Ayarlar'dan değişir). Aynı kişi dönünce yarım formu yerindedir; arada başkası girerse kaydedilmemiş form silinir.
- Satış rolü ürünün stok hareketlerinde alış tarihini ve miktarını görür; tedarikçiyi, faturayı ve fiyatı görmez.
- İşlem kaydı kimin, ne zaman, neyi eklediğini, değiştirdiğini veya sildiğini gösterir; değişen alanların eski ve yeni hallerini de yazar.
- Parolasını unutan kişiye yönetici geçici parola verir. Yönetici unutursa kurtarma kodunu kullanır.
- Rollerin neyi korumadığı [SECURITY.md](SECURITY.md) dosyasında yazar.

## Kaynaktan derleme

Gereken: [Rust](https://rustup.rs) 1.96 veya üzeri, C derleyicisi, Perl ve (Linux'ta) make. Son üçü, şifreleme için kullanılan OpenSSL'i derler.

```bash
git clone https://github.com/dinler03/masat.git
cd masat
cargo run --release
```

| Komut | Açıklama |
|---|---|
| `cargo test` | Testleri çalıştırır |
| `cargo build --release` | Bu sistem için program üretir (`target/release/`) |
| `cargo build --release --target x86_64-pc-windows-gnu` | Linux'ta Windows programı üretir (mingw-w64 ve `rustup target add x86_64-pc-windows-gnu` gerekir) |

Linux'ta derlerken X11/Wayland geliştirme paketleri gerekebilir (Debian/Ubuntu: `libxkbcommon-dev libwayland-dev`).

Teknik yapı: [Rust](https://www.rust-lang.org), arayüz için [egui/eframe](https://github.com/emilk/egui), veritabanı için gömülü [SQLite](https://www.sqlite.org) ve şifreleme için [SQLCipher](https://www.zetetic.net/sqlcipher/) ([rusqlite](https://github.com/rusqlite/rusqlite)). PDF'ler harici kütüphane olmadan üretilir. Kaynak kodun düzeni:

```
src/
├── main.rs      uygulama, menü, kısayollar
├── db.rs        veritabanı şeması ve kayıt işlemleri
├── anahtar.rs   parola, kurtarma kodu ve şifreleme anahtarı
├── kasa_dosya.rs şifreleme, yedek ve geri yüklemede güvenli dosya değişimi
├── yetki.rs     kullanıcılar, roller ve yetkiler
├── hesap.rs     stok, maliyet, bakiye, vade ve KDV hesapları
├── rapor.rs     raporlar (ekran, PDF ve Excel aynı yapıyı kullanır)
├── pdf.rs       PDF üretimi (fatura, makbuz, rapor)
├── util.rs      tarih, sayı ve metin yardımcıları
├── testler.rs   testler
├── demo.rs      örnek veri ve ekran görüntüsü kipi (yalnızca geliştirme sürümünde)
└── ekran/       her ekran ayrı dosyada
```

## Yol haritası

- [x] Fatura, cari, stok, kasa-banka, gider ve raporlar
- [x] Çek ve senet portföyü
- [x] Klavyeyle kullanım
- [ ] Kesim-parçalama ve fire oranı takibi
- [ ] Lot ve son kullanma tarihi
- [ ] Teklif → sipariş → irsaliye → fatura akışı
- [ ] Döviz ile işlem
- [ ] Mutabakat mektubu
- [x] Personel avans ve maaş
- [x] Veritabanı ve yedek şifreleme
- [x] Çok kullanıcılı giriş (tek bilgisayarda, sırayla)
- [ ] e-Fatura / e-Arşiv (bir GİB entegratörü hesabı gerektirir)

## Katkıda bulunma

Hata bildirimi ve önerileriniz için [Issues](https://github.com/dinler03/masat/issues) bölümünü kullanabilirsiniz. Kod katkısı için önce [CONTRIBUTING.md](CONTRIBUTING.md) dosyasını okuyun. Sürüm geçmişi [CHANGELOG.md](CHANGELOG.md) dosyasındadır.

## Lisans

Telif hakkı © 2026 dinler03

Bu program özgür yazılımdır: Free Software Foundation tarafından yayımlanan **GNU Genel Kamu Lisansı (GPL) sürüm 3** veya (tercihinize göre) sonraki herhangi bir sürümünün koşulları altında dağıtabilir ve/veya değiştirebilirsiniz. Program faydalı olacağı umuduyla, ancak **hiçbir garanti olmaksızın** dağıtılmaktadır. Ayrıntılar için [LICENSE](LICENSE) dosyasına bakın.

Arayüzde kullanılan Open Sans yazı tipi Apache Lisansı 2.0 ile dağıtılır ([lisans metni](assets/yazi/LICENSE-OpenSans.txt)).

Programın içindeki diğer açık kaynak yazılımların ve yazı tiplerinin listesi ile lisans metinleri [UCUNCU-TARAF-LISANSLAR.md](UCUNCU-TARAF-LISANSLAR.md) dosyasındadır. Bütün lisans metinleri programda **Ayarlar → Hakkında** bölümünden de açılır.
