# Güvenlik

## Desteklenen sürümler

Güvenlik düzeltmeleri yalnızca en son sürüm için yayımlanır. Lütfen [Releases](https://github.com/dinler03/masat/releases) sayfasındaki güncel sürümü kullanın.

## Güvenlik açığı bildirme

Bir güvenlik açığı bulduysanız **herkese açık bir Issue açmayın.** Depo herkese açıksa GitHub'ın özel bildirim özelliğini kullanın: deponun **Security** sekmesinde **Report a vulnerability** düğmesi. Bu düğme görünmüyorsa açığı depo sahibine ([github.com/dinler03](https://github.com/dinler03)) özel olarak iletin.

Bildiriminize şunları ekleyin:

- Açığın kısa açıklaması ve olası etkisi
- Sorunu yeniden oluşturma adımları
- Etkilenen sürüm ve işletim sistemi

## Programın güvenlik modeli

- Program çevrimdışı çalışır; ağ bağlantısı kurmaz ve veri göndermez.
- Tüm veriler kullanıcının kendi bilgisayarındaki SQLite dosyasında, **şifrelenmeden** tutulur. Bilgisayara erişimi olan herkes bu dosyayı okuyabilir; veri klasörünü ve yedekleri buna göre koruyun.
- Kullanıcı girişi veya yetkilendirme yoktur; programı açabilen herkes tüm kayıtları görebilir ve değiştirebilir.
