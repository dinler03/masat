# Güvenlik

## Desteklenen sürümler

Güvenlik düzeltmeleri yalnızca en son sürüm için yayımlanır. Lütfen [Releases](https://github.com/dinler03/masat/releases) sayfasındaki güncel sürümü kullanın.

## Güvenlik açığı bildirme

Bir güvenlik açığı bulduysanız **herkese açık bir Issue açmayın.** GitHub'ın özel bildirim özelliğini kullanın: deponun **Security** sekmesinde [**Report a vulnerability**](https://github.com/dinler03/masat/security/advisories/new) düğmesi (GitHub hesabıyla giriş gerekir). Düğme görünmüyorsa açığı depo sahibine ([github.com/dinler03](https://github.com/dinler03)) özel olarak iletin.

Bildiriminize şunları ekleyin:

- Açığın kısa açıklaması ve olası etkisi
- Sorunu yeniden oluşturma adımları
- Etkilenen sürüm ve işletim sistemi

## Programın güvenlik modeli

- Program çevrimdışı çalışır; ağ bağlantısı kurmaz ve veri göndermez.
- Tüm veriler, müşteri bilgileri ile personelin maaş, telefon ve IBAN bilgileri dahil, kullanıcının kendi bilgisayarındaki veritabanı dosyasında tutulur.
- **Şifreleme isteğe bağlıdır ve başlangıçta kapalıdır.** Kapalıyken veri klasörüne veya yedeklere erişen herkes kayıtları okuyabilir.
- Şifreleme açıkken veritabanı ve yeni yedekler SQLCipher (AES-256) ile şifrelenir. Rastgele üretilen veri anahtarı, paroladan ve kurtarma kodundan Argon2id ile türetilen anahtarlarla sarılıp `masat.anahtar` dosyasında saklanır.
- Şifrelemenin korumadığı durumlar: program açıkken bilgisayara erişen biri; bilgisayardaki zararlı yazılım; PDF ve Excel çıktıları; şifrelemeden önce alınmış yedekler ve şifreleme açılırken programın kendiliğinden aldığı şifresiz güvenlik yedeği (`…_sifreleme_oncesi.db`; Ayarlar'dan silinebilir). Silinen şifresiz dosyaların diskten kurtarılamayacağı garanti edilmez.
- Eski bir yedek, alındığı günkü parola ve kurtarma koduyla açılmaya devam eder. Parolanızın başkasının eline geçtiğini düşünüyorsanız parolayı değiştirmek eski kopyaları korumaz.
- Parola ve kurtarma kodu birlikte kaybolursa kayıtlar kurtarılamaz; arka kapı yoktur.
- Kullanıcılar isteğe bağlıdır ve şifreleme gerektirir. Tanımlı değilse programı açabilen herkes tüm kayıtları görebilir ve değiştirebilir.
- Kullanıcı tanımlıyken roller (Yönetici, Muhasebe, Satış) hem ekranda hem kayıt yazılırken denetlenir; eklenen, değiştirilen ve silinen kayıtlar aynı anda işlem kaydına yazılır.
- **Roller yalnızca program içinde geçerlidir.** Her kullanıcının parolası aynı veri anahtarını açar; teknik bilgisi olan bir kullanıcı kendi parolasıyla dosyayı program dışında çözebilir, okuyabilir ve işlem kaydı dahil değiştirebilir.
- Giriş ekranındaki kullanıcı adları `masat.anahtar` ve `masat.anahtar.yedek` dosyalarında ve `.masat` yedeklerinin başında şifresiz durur.
- Pasifleştirilen bir kullanıcının önceden kopyaladığı dosyalar, onun eski parolasıyla açılmaya devam eder.
