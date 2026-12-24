# Sürüm geçmişi

Bu dosyadaki tüm önemli değişiklikler burada listelenir. Biçim [Keep a Changelog](https://keepachangelog.com/tr-TR/1.1.0/) önerisine, sürüm numaraları [Anlamsal Sürümleme](https://semver.org/lang/tr/) kurallarına uyar.

## [Yayımlanmamış]

## [1.5.0] - 2026-12-24

### Değişti
- **Linux programı artık glibc 2.35 veya üstünü ister:** Ubuntu 22.04 LTS, Linux Mint 21, Debian 12 ve sonrası. Ubuntu 20.04, Debian 11 ve RHEL 8/9 üzerinde açılmaz.
- Bütün bağımlılıklar son sürümlerine güncellendi: arayüz (egui 0.38.1) ve şifreleme (SQLCipher 4.21.0). Var olan veritabanları ve yedekler, şifreli olanlar dahil, olduğu gibi açılır.
- Kaynaktan derlemek için Rust 1.96 veya üzeri gerekir.

## [1.4.1] - 2026-12-23

### Düzeltildi
- Windows programı artık Visual C++ çalışma dosyalarını (`VCRUNTIME140.dll`) içinde taşır; bu dosyaların kurulu olmadığı bilgisayarlarda da açılır.

## [1.4.0] - 2026-12-23

### Eklendi

#### Personel
- Personel ekranı (F6): personel kartı, aylık net maaş, avans, ödeme ve iade; personele kalan borç.
- "Ayın maaşlarını yaz": çalışan personelin maaşlarını tek seferde yazar. Aynı ayın maaşı ikinci kez yazılamaz; işe giriş ve ayrılış ayında tutar 30 gün üzerinden önerilir ve değiştirilebilir.
- Avans, ödeme ve iade makbuzu, personel ekstresi PDF'i ve "Personel durumu" raporu.
- Maaşlar kâr/zarar ve gider raporunda ait oldukları ayın gideri olur. Avans ve ödemeler yalnızca kasa veya bankayı etkiler, ayrıca gider yazılmaz.

#### Şifreleme
- İsteğe bağlı şifreleme (Ayarlar → Şifreleme): veritabanı ve yeni yedekler şifrelenir, program her açılışta parola sorar. Kapalıyken program eskisi gibi çalışır.
- Kurtarma kodu: şifreleme açılırken verilen 28 karakterlik kod, parola unutulduğunda kayıtları açar ve yeni parola belirletir. **Parola ve kurtarma kodu birlikte kaybolursa kayıtlar açılamaz.**
- Parola değiştirme, yeni kurtarma kodu alma ve şifrelemeyi kaldırma.
- Şifreli yedekler tek bir `.masat` dosyasıdır; başka bir bilgisayarda, alındıkları günkü parola veya kurtarma koduyla açılır. Eski `.db` yedekleri de geri yüklenebilir.
- Şifreleme açıldıktan sonra kalan şifresiz yedekler listelenir ve onayla silinebilir.

#### Kullanıcılar
- Kullanıcılar (Ayarlar → Kullanıcıları aç): herkes kendi adı ve parolasıyla girer. İsteğe bağlıdır ve şifrelemenin açık olmasını gerektirir; açılmazsa program eskisi gibi tek kişiliktir.
- Üç rol: Yönetici, Muhasebe ve Satış. Satış rolü alış faturalarını ve fiyatlarını, maliyeti, kârı, kasayı ve borçları görmez, kayıt silemez.
- İşlem kaydı: kimin, ne zaman, neyi eklediği, değiştirdiği veya sildiği; değişen alanların eski ve yeni halleriyle. Yalnızca yönetici görür; PDF ve Excel olarak alınabilir.
- Ekran kilidi: menüdeki "Kilitle" veya seçilen süre boyunca (5, 10, 30 dakika) boşta kalma. Aynı kişi dönünce yarım kalan formu yerindedir, başkası girerse form silinir.
- Yönetici parola sıfırlayabilir ve ayrılan kişiyi pasifleştirebilir. Geçici parolayla giren kişi önce kendi parolasını koyar.

### Değişti
- "Giderler"de "Personel" kategorisi SGK, yemek gibi masraflar içindir; maaş ve avans Personel ekranından girilir. Daha önce gider olarak girilmiş maaşlar olduğu gibi kalır.
- Kullanıcılar tanımlıysa geri yükleme bu bilgisayardaki kullanıcıları ve işlem kaydını eskiye döndürmez; geri yüklemeden sonra yeniden giriş yapılır.
- Daha yeni bir Masat sürümünün veritabanı veya yedeği açılmaz, programın güncellenmesi istenir.
- Bu sürüme geçtikten sonra eski sürüme dönmeyin: 1.3.1 ve öncesi şifreli veritabanını ve `.masat` yedeklerini açamaz; şifresiz veritabanını uyarı vermeden açar ama personel kayıtlarını hesaba katmaz.

### Güvenlik
- Şifreleme açılırken ve kaldırılırken kayıtlar önce yeni dosyaya yazılıp denetlenir, asıl dosya ondan sonra değişir. İşlem yarıda kesilirse program açılışta sağlam dosyayla devam eder.
- Veritabanı veya anahtar dosyası kaybolduysa boş bir veritabanı oluşturulmaz; ne olduğu ve yedekten dönme yolu gösterilir.
- Aynı veritabanını aynı anda yalnızca bir Masat penceresi açabilir; ikinci pencere uyarı gösterir.
- Anahtar dosyası bozulursa yedek eşi kullanılır ve dosya onarılır. Anahtar dosyaları kaybolursa şifreli bir yedekten geri alınabilir; kayıtlar güncel halleriyle kalır, anahtar yazılamazsa da eski yedeğe dönülmez.

### Düzeltildi
- Windows'ta virüs programı bir dosyayı kısa süre tuttuğunda şifreleme, yedek alma ve geri yükleme hemen hata vermez; 2 saniyeye kadar yeniden denenir.
- Linux programı daha eski dağıtımlar için derlenir (glibc 2.28: Ubuntu 20.04, Debian 10, RHEL 8 ve sonrası); 1.3.1 yalnızca çok yeni dağıtımlarda açılıyordu.
- Veritabanı açılamadığında yedek geri yüklenirse, açılamayan dosya artık `Yedekler` klasöründe `_acilamayan` ekiyle saklanır; eskiden üzerine yazılıyordu.
- Veritabanı açılamadığında kayıt girilemez; eskiden girilen kayıtlar program kapanınca kayboluyordu.
- Geri yükleme yarım kalır veya başarısız olursa mevcut veritabanı, henüz dosyaya işlenmemiş son kayıtlarıyla (`masat.db-wal`) birlikte korunur.
- 31.02.2026 gibi takvimde olmayan tarihler kabul edilmez.

## [1.3.1] - 2026-12-17

### Eklendi
- Sol menüde "Hakkında" düğmesi: sürüm, lisans ve proje sayfasının bağlantısı (kaynak kod, yeni sürümler, hata bildirimi). Aynı bilgiler Ayarlar'da da bulunur. Bağlantı yalnızca tıklanınca tarayıcıda açılır; program kendisi internete bağlanmaz.

## [1.3.0] - 2026-12-11

### Güvenlik
- Windows'ta PDF ve Excel dosyaları `explorer.exe` tam yoluyla açılır; programın yanına bırakılmış sahte bir `explorer.exe` çalışamaz.
- Linux'ta veri klasörü (veritabanı, yedekler, PDF'ler) yalnızca bu kullanıcıya açıktır.
- Yedek geri yüklenmeden önce denetlenir: bozuk dosyalar, başka programların veritabanları ve tetikleyici ya da görünüm içeren dosyalar reddedilir.
- Geliştiricileri tarafından geri çekilmiş kütüphane sürümleri (serde, owned_ttf_parser; uyum için ab_glyph da) güncellendi.

### Eklendi
- Alanlar yazarken kendiliğinden biçimlenir: tutar ve miktarda binlik nokta (`10000` → `10.000`; yazılan nokta ondalık virgüle çevrilir), tarihte noktalar (`11122026` → `11.12.2026`, `1.5.26` → `01.05.2026`), IBAN dörderli gruplar ve büyük harf, telefon `0532 100 00 00` düzeni; VKN ve gün alanları yalnızca rakam alır.
- Cari bakiyeleri renkli: alacaklıysak (cari bize borçlu) yeşil, borçluysak kırmızı. Cari listesinde, cari kartında, cari ekstresinde, fatura ve tahsilat/ödeme ekranında, vade takibi kapalıyken ana paneldeki bakiye listelerinde.

### Değişti
- Cari listesinde vadesi geçen carinin bütün satırı yerine yalnızca "Vadesi geçen" tutarı kırmızı yazılır; bakiye kendi rengini alır.
- `1.250` gibi binlik düzenindeki sayılar bin iki yüz elli olarak okunur (eskiden 1,25 okunuyordu); `12.5` hâlâ on iki buçuktur.

## [1.2.1] - 2026-12-10

### Eklendi
- Programın içindeki açık kaynak yazılımların ve yazı tiplerinin lisans metinleri (`UCUNCU-TARAF-LISANSLAR.md`). GPL metniyle birlikte Ayarlar → Hakkında bölümünden açılır.

## [1.2.0] - 2026-12-10

### Eklendi
- Program ikonu: pencerede ve Windows'ta `masat.exe` dosyasında görünür. Linux'ta Ayarlar → Uygulama menüsü'nden menüye eklenebilir.
- Aydınlık ve karanlık tema. Sol menünün altındaki düğmeyle veya Ayarlar → Genel ayarlar'dan değiştirilir; seçim hatırlanır.
- Pencere daraltıldığında arayüz sığacak kadar küçülür; alanlar pencerenin dışına taşmaz.

### Değişti
- Yeni görünüm: kobalt mavisi sol menü, turkuaz özet şeridi, kırmızı ana düğmeler ve daha okunaklı yazı tipi (Open Sans).
- Cari ve kasa/banka ekstre PDF'i yeniden tasarlandı: üstte firma ve cari bilgileri ile bakiye kutusu (varsa vadesi geçen tutar), kalemler hizalı sütunlarda ve KDV satırıyla, altta dönem toplamı ve ödeme için IBAN. Çok sayfalı ekstrelerde her sayfa devreden bakiyeyle başlar.
- Bütün PDF'lerde sayfa numarası toplamla birlikte yazılır ("Sayfa 1 / 3").
- PDF belgelerindeki başlık rengi bordo yerine kobalt mavisi.
- Ana panelde son faturalar listesi boş alanı kullanır; tabloların arası açıldı.

### Düzeltildi
- Pencere küçültüldüğünde tabloların son sütunu daralmıyor, ana paneldeki tablolar üst üste biniyordu.
- Tarih aralığı seçilen cari ekstrede devreden bakiye özette gösterilmiyor, dönemde hareket yoksa hiç görünmüyordu.
- PDF'lerde kalın yazılan tutarlar sağ kenarda tam hizalanmıyordu.

## [1.1.0] - 2026-12-09

### Eklendi
- Cari ekstrede (ekranda ve PDF'te) her alış ve satış faturasının altında kalemleri küçük yazıyla listelenir; "Fatura kalemlerini göster" seçeneğiyle kapatılabilir.
- Fatura vadesi artık üç seçenekli: "Yok" (fatura tarihinde), "Belirsiz" (vade tarihi yok) ve "… gün". Gün seçilince hesaplanan vade tarihi gösterilir.
- Ayarlar → Genel ayarlar: "Vade takibini kullan" seçeneği. Kapatıldığında vade alanları, vadesi geçen uyarıları ve yaşlandırma raporları programın tamamında gizlenir.
- Yaşlandırma raporunda "Vadesi belirsiz" sütunu.

### Düzeltildi
- Kâr/zarar ve satış raporlarında aynı tutarlı satırlar ekran her yenilendiğinde yer değiştiriyor, satırlar kaybolup geliyormuş gibi görünüyordu.
- Rapor ve cari ekstrede satır çoğalınca alttaki toplam ve bakiye satırları pencerenin dışına taşıyordu.
- Fatura girişinde uzun cari ve ürün adları alanları genişletip satırı taşırıyordu; adlar artık kısaltılarak gösterilir.
- Türkçe yazım düzeltmeleri: "Unvan" (önceden "Ünvan"), "Satış iadesi" / "Alış iadesi", "Doğal gaz", yüzde işaretli başlıklar ve çeşitli mesajlar.
- Firma adı boşken rapor PDF'lerinin alt bilgisi "·" işaretiyle başlıyordu.
- Sağa yaslı tablo başlıklarının son harfi kırpılıyordu.

## [1.0.0] - 2026-12-06

İlk sürüm.

### Eklendi

#### Genel
- Linux ve Windows'ta kurulum gerektirmeden çalışan, çevrimdışı masaüstü programı.
- Veriler kullanıcının bilgisayarında SQLite veritabanında tutulur.
- Ana panel: bugünkü satış, kasa ve banka bakiyesi, toplam alacak ve borç, vadesi geçmiş ve 7 gün içinde vadesi gelecek tahsilat, ödeme ve çekler, azalan stoklar, son faturalar.

#### Faturalar
- Satış, alış, satış iadesi ve alış iadesi faturaları.
- Çok satırlı giriş, satır iskontosu, KDV oranları (%0, %1, %10, %20).
- Peşin (kasa, banka veya POS) ya da vadeli açık hesap ödeme.
- Stok yetersizliği ve cari risk limiti uyarısı.
- Firma bilgisi ve logolu fatura PDF'i.

#### Cariler
- Müşteri ve tedarikçi kartı: VKN/TCKN, vergi dairesi, adres, telefon, e-posta, vade günü, risk limiti.
- Bakiye, vadesi geçen tutar, cari ekstre ve ekstre PDF'i.

#### Stok
- Stok kartı: kod, barkod, kategori, birim, KDV oranı, alış ve satış fiyatı, minimum stok.
- Hareketli ortalama maliyet, stok değeri, stok hareket dökümü.
- Sayım farkı, fire ve açılış stoğu düzeltmeleri.

#### Kasa, banka ve çek-senet
- Kasa, banka ve POS hesapları; tahsilat, ödeme, hesaplar arası virman, makbuz PDF'i, hesap ekstresi.
- Çek ve senet portföyü: alınan ve verilen evrak, vade takibi, tahsil, ciro, karşılıksız, iade ve ödeme işlemleri; cari ve kasa bakiyelerine otomatik yansır.

#### Giderler ve raporlar
- Kategorili gider kaydı (KDV dahil tutar, ödendiği hesap).
- Raporlar: kâr/zarar, KDV, ürün ve cari bazında satışlar, alacak ve borç yaşlandırma, stok durumu, stok hareketleri, çek ve senet listesi, giderler. Döneme bağlı raporlar tarih aralığıyla süzülür; tüm raporlar PDF ve Excel (CSV) olarak alınabilir.

#### Kullanım kolaylığı
- Klavyeyle gezinme: listelerde ok tuşları, Page Up/Down, Home/End; Enter veya çift tıkla açma, Delete ile silme.
- Kısayollar: F2 satış, F3 alış, F4 tahsilat, F5 ödeme, Ctrl+1…9 ekranlar, Ctrl+F arama, Ctrl+S kaydetme.
- Silme işlemlerinde onay penceresi.

#### Ayarlar ve güvenlik
- Firma bilgileri ve logo.
- Yedek alma ve geri yükleme; geri yükleme öncesinde otomatik güvenlik yedeği.
- Geçersiz sayı girişleri (ör. `nan`, `inf`) reddedilir.
- Veritabanı açılamazsa program uyarı verir ve dosyaya dokunmadan geçici bellekte çalışır.

[Yayımlanmamış]: https://github.com/dinler03/masat/compare/v1.5.0...HEAD
[1.5.0]: https://github.com/dinler03/masat/compare/v1.4.1...v1.5.0
[1.4.1]: https://github.com/dinler03/masat/compare/v1.4.0...v1.4.1
[1.4.0]: https://github.com/dinler03/masat/compare/v1.3.1...v1.4.0
[1.3.1]: https://github.com/dinler03/masat/compare/v1.3.0...v1.3.1
[1.3.0]: https://github.com/dinler03/masat/compare/v1.2.1...v1.3.0
[1.2.1]: https://github.com/dinler03/masat/compare/v1.2.0...v1.2.1
[1.2.0]: https://github.com/dinler03/masat/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/dinler03/masat/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/dinler03/masat/releases/tag/v1.0.0
