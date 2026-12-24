# Katkıda bulunma

Masat'a katkıda bulunmak istediğiniz için teşekkürler. Bu belge, hata bildirmeyi, öneri yapmayı ve kod göndermeyi anlatır.

## Hata bildirimi ve öneriler

[Issues](https://github.com/dinler03/masat/issues) bölümünde ilgili şablonu seçin:

- **Hata bildirimi:** ne yaptığınızı, ne beklediğinizi ve ne olduğunu adım adım yazın. Mümkünse ekran görüntüsü ekleyin.
- **Özellik önerisi:** hangi işi kolaylaştıracağını ve günlük işte nasıl kullanılacağını anlatın.

Ekran görüntüsü veya örnek dosya paylaşırken gerçek müşteri adlarını, vergi numaralarını ve tutarları gizleyin.

## Geliştirme ortamı

Gereken: [Rust](https://rustup.rs) 1.96 veya üzeri, C derleyicisi, Perl ve (Linux'ta) make. Son üçü, şifreleme için kullanılan OpenSSL'i derler.

```bash
cargo run          # programı açar
cargo test         # testleri çalıştırır
cargo test kdv     # adında "kdv" geçen testleri çalıştırır
```

Linux'ta Windows programı üretmek için:

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt install mingw-w64
cargo build --release --target x86_64-pc-windows-gnu
```

### Ekranları görerek kontrol etme

Geliştirme sürümünde, örnek veriyle her ekranın görüntüsünü kaydedip kapanan bir mod vardır. Gerçek verilerinize dokunmaması için mutlaka geçici bir klasör gösterin:

```bash
mkdir -p /tmp/masat-deneme/ekran
XDG_DATA_HOME=/tmp/masat-deneme/veri MASAT_EKRAN=/tmp/masat-deneme/ekran cargo run
```

Arayüzde değişiklik yaptıysanız, çekme isteğine ilgili ekranın önce/sonra görüntüsünü ekleyin.

## Kod kuralları

- **Dil:** değişken ve fonksiyon adları, arayüz metinleri, hata mesajları ve PDF'ler Türkçedir. Yeni kod da bu düzene uymalıdır.
- **Biçim:** göndermeden önce `cargo fmt` ve `cargo clippy --all-targets -- -D warnings` çalıştırın; otomatik denetim (GitHub Actions) ikisini de kontrol eder.
- **Para ve stok mantığı:** stok ve bakiyeler hiçbir yerde saklanmaz, hareketlerden hesaplanır (`src/hesap.rs`). Bu kurallara dokunan her değişiklik `src/testler.rs` içinde test içermelidir.
- **Sayı girişi:** kullanıcıdan gelen her sayı `util::sayi()` ile okunmalıdır. Bu fonksiyon geçersiz değerleri reddeder ve veri bozulmasını önler.
- **Silme işlemleri:** kullanıcı onayı olmadan hiçbir kayıt silinmemelidir (`App::onayla`).
- **Yetki ve işlem kaydı:** veritabanına yazan her yeni işlem `src/db.rs` içinde yetkiyi denetlemeli ve aynı işlemde (transaction) işlem kaydına yazmalıdır. Yeni bir ekran veya düğme, `src/yetki.rs` içindeki rollere göre gösterilmelidir.
- **PDF metni:** Türkçe harfler dışında Latin-1'de olmayan karakterler (₺, emoji) PDF'te `?` olarak çıkar; "TL" kullanın.
- **Yeni rapor:** `src/rapor.rs` içine bir fonksiyon yazın; `src/ekran/raporlar.rs` içinde `TURLER` listesinin sonuna adını (dizi uzunluğunu da artırarak) ve `match app.rap.tur` bölümüne çağrısını ekleyin. Tarih aralığı kullanmayan raporu `tarihli` koşuluna da yazın. Ekran, PDF ve Excel çıktısı aynı yapıdan üretilir.

Kaynak kodun düzeni için README'deki [Kaynaktan derleme](README.md#kaynaktan-derleme) bölümüne bakın.

## Çekme isteği (pull request) gönderme

1. Depoyu çatallayın (fork) ve yeni bir dal açın: `git checkout -b ozellik/kisa-ad`
2. Değişikliğinizi yapın; `cargo test`, `cargo fmt --check` ve `cargo clippy --all-targets -- -D warnings` temiz geçsin.
3. Kullanıcıyı etkileyen değişiklikleri [CHANGELOG.md](CHANGELOG.md) dosyasındaki "Yayımlanmamış" başlığı altına ekleyin.
4. Çekme isteğini açın ve şablondaki soruları yanıtlayın.
5. GitHub'daki `Test (Ubuntu 22.04)` ve `Test (Windows)` denetimleri geçmeden çekme isteği birleştirilemez; biri başarısız olursa düzeltmeyi aynı dala gönderin.

## Lisans

Gönderdiğiniz katkılar, projenin lisansı olan [GNU GPL sürüm 3 veya sonrası](LICENSE) altında yayımlanır.

Bağımlılık ekler veya güncellerseniz üçüncü taraf lisans listesini yenileyin:

```bash
python3 araclar/lisanslar.py
cargo deny check
cargo audit --deny unsound --deny yanked
```

`cargo deny check` bilinen güvenlik açıklarını ve lisansları `deny.toml` kurallarına göre denetler; `cargo audit` kilit dosyasındaki bütün paketleri güvenlik açıklarına karşı tarar. Bu iki araç Rust ile birlikte gelmez; `cargo install --locked cargo-deny cargo-audit` ile kurulur. Aynı denetimler, bağımlılıklar değişince ve haftada bir GitHub'da da yapılır. Dependabot haftalık sürüm güncellemeleri ve gerektiğinde güvenlik güncellemeleri için çekme isteği açar; CodeQL kodu güvenlik açıklarına karşı tarar.
