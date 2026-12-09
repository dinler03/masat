# Sürüm geçmişi

Bu dosyadaki tüm önemli değişiklikler burada listelenir. Biçim [Keep a Changelog](https://keepachangelog.com/tr-TR/1.1.0/) önerisine, sürüm numaraları [Anlamsal Sürümleme](https://semver.org/lang/tr/) kurallarına uyar.

## [Yayımlanmamış]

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

[Yayımlanmamış]: https://github.com/dinler03/masat/compare/v1.1.0...HEAD
[1.1.0]: https://github.com/dinler03/masat/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/dinler03/masat/releases/tag/v1.0.0
