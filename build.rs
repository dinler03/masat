// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 dinler03
//! Windows programına ikon ve dosya bilgilerini gömer (Linux'ta bir şey yapmaz).
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/ikon/masat.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // OpenSSL'in rastgele sayı üreteci bcrypt.dll'i ister; MinGW bunu kendiliğinden bağlamaz.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        println!("cargo:rustc-link-arg=-lbcrypt");
    }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/ikon/masat.ico")
        .set_language(0x041F) // Türkçe
        .set("ProductName", "Masat")
        .set("FileDescription", "Masat ön muhasebe")
        .set("OriginalFilename", "masat.exe")
        .set("LegalCopyright", "© 2026 dinler03, GPL-3.0-or-later");
    if let Err(e) = r.compile() {
        panic!("Windows ikonu eklenemedi: {e}");
    }
}
