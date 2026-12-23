#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 dinler03
"""UCUNCU-TARAF-LISANSLAR.md dosyasını üretir.

Yayımlanan Linux ve Windows programlarına giren bütün paketlerin lisans metinlerini toplar.
Bağımlılıklar değişince proje kökünde çalıştırın:  python3 araclar/lisanslar.py
"""
import json
import pathlib
import re
import subprocess
import sys

KOK = pathlib.Path(__file__).resolve().parent.parent
HEDEFLER = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu"]
DOSYA = re.compile(r"^(licen[sc]e|copying|copyright|notice|unlicense)", re.I)

MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE."""
C_KITAPLIK = [
    ("openssl-src", "OpenSSL", "Apache-2.0", "https://www.openssl.org", "openssl/LICENSE.txt"),
    ("sqlcipher-src", "SQLCipher", "BSD-3-Clause", "https://www.zetetic.net/sqlcipher/", "sqlcipher/LICENSE-sqlcipher"),
]
BASLIK = """# Üçüncü taraf lisansları

Masat'ın kendisi © 2026 dinler03 ve [GNU GPL sürüm 3 veya sonrası](LICENSE) ile lisanslanmıştır. Bu dosya, yayımlanan Linux ve Windows programlarının içinde yer alan başkalarına ait açık kaynak yazılımları, yazı tiplerini ve lisans metinlerini içerir. Lisans metinleri özgün dilinde bırakılmıştır. Birden çok lisans seçeneği sunan paketlerde, varsa MIT seçeneğinin metni verilmiştir.

Bu dosya `araclar/lisanslar.py` ile üretilir; elle değiştirmeyin.
"""


def cargo(*a):
    return subprocess.run(["cargo", *a], cwd=KOK, check=True, capture_output=True, text=True).stdout


def oku(p):
    s = p.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").replace("\f", "")
    return "\n".join(x.rstrip() for x in s.strip("﻿\n ").split("\n"))


def giren_paketler():
    """Yalnızca programa giren (derleme ve test dışı) paketler."""
    s = set()
    for h in HEDEFLER:
        for x in cargo("tree", "--locked", "-e", "normal,no-proc-macro", "--target", h,
                       "--prefix", "none", "-f", "{p}").splitlines():
            p = x.split()
            if len(p) >= 2 and p[0] != "masat":
                s.add((p[0], p[1].lstrip("v")))
    return s


def secilen(lisans, dosyalar):
    """Seçenekli lisanslarda (A OR B) MIT, yoksa Apache metni yeterlidir; diğer dosyalar hep alınır."""
    if " AND " in lisans or not re.search(r" OR |/", lisans):
        return dosyalar
    for aranan in ("mit", "apache"):
        bulunan = [d for d in dosyalar if aranan in d.name.lower()]
        if bulunan:
            return bulunan + [d for d in dosyalar if re.match(r"notice|copyright", d.name, re.I)]
    return dosyalar


def main():
    meta = json.loads(cargo("metadata", "--locked", "--format-version", "1"))
    paket = {(p["name"], p["version"]): p for p in meta["packages"]}
    liste, gruplar, metinsiz = [], {}, []
    for k in sorted(giren_paketler()):
        p = paket[k]
        dizin = pathlib.Path(p["manifest_path"]).parent
        lisans = p["license"] or "dosyaya bakın"
        liste.append((k, lisans, p["repository"] or ""))
        dosyalar = sorted(d for d in dizin.iterdir() if d.is_file() and DOSYA.match(d.name))
        for alt in ("LICENSES", "licenses", "LICENSE"):
            if (dizin / alt).is_dir():
                dosyalar += sorted(d for d in (dizin / alt).iterdir() if d.is_file())
        dosyalar = secilen(lisans, dosyalar)
        if k[0] == "epaint_default_fonts":
            dosyalar += sorted((dizin / "fonts").glob("*.txt"))
        if not dosyalar:
            metinsiz.append((k, lisans, [re.sub(r"\s*<.*?>", "", a) for a in p["authors"]], p["repository"]))
        for d in dosyalar:
            gruplar.setdefault(oku(d), []).append(f"{k[0]} {k[1]}")
    # Programa derlenen C kitaplıkları: kaynak paketleri derleme bağımlılığı olduğundan ağaçta görünmez.
    c_kitaplik = []
    for paket_adi, ad, lisans, depo, yol in C_KITAPLIK:
        p = next((p for p in meta["packages"] if p["name"] == paket_adi), None)
        d = p and pathlib.Path(p["manifest_path"]).parent / yol
        if not d or not d.is_file():
            sys.exit(f"Lisans metni bulunamadı: {ad} ({paket_adi}/{yol})")
        surum = p["version"].split("+", 1)[-1]
        if paket_adi == "sqlcipher-src":
            surum = re.search(r"sqlcipher-([\d.]+)", surum).group(1)
        c_kitaplik.append(f"| [{ad}]({depo}) | sürüm {surum} | {lisans} |")
        gruplar.setdefault(oku(d), []).append(f"{ad} {surum}")
    # Paketinde metin bulunmayanlar: yazarları ve lisansın standart metni.
    apache = oku(KOK / "assets/yazi/LICENSE-OpenSans.txt")
    boost = next((m for m in gruplar if "Boost Software License" in m), None)
    for k, lisans, yazarlar, _ in metinsiz:
        ad = f"{k[0]} {k[1]}"
        kim = ", ".join(yazarlar) or f"{k[0]} authors"
        if "MIT" in lisans:
            gruplar.setdefault(f"Copyright (c) {kim}\n\n{MIT}", []).append(ad)
        elif lisans == "Apache-2.0":
            gruplar.setdefault(apache, []).append(f"{ad} ({kim})")
        elif lisans == "BSL-1.0" and boost:
            gruplar[boost].append(f"{ad} ({kim})")
        else:
            sys.exit(f"Lisans metni bulunamadı: {ad} ({lisans})")
    gruplar.setdefault(apache, []).append(
        "Open Sans yazı tipi (Digitized data copyright (c) 2010-2011, Google Corporation)")
    gruplar.setdefault(f"Copyright (c) The Rust Project Contributors\n\n{MIT}", []).append(
        "Rust standart kütüphanesi")

    # Yalnızca satır bölünmesi farklı olan aynı metinler birleştirilir.
    tekil = {}
    for metin, kimler in gruplar.items():
        tekil.setdefault(" ".join(metin.split()), (metin, []))[1].extend(kimler)

    o = [BASLIK, "## İçindeki yazılımlar ve yazı tipleri\n", "| Ad | Sürüm | Lisans |", "|---|---|---|"]
    for (ad, surum), lisans, depo in liste:
        o.append(f"| {f'[{ad}]({depo})' if depo else ad} | {surum} | {lisans} |")
    o += c_kitaplik + [
        "| [Open Sans](https://fonts.google.com/specimen/Open+Sans) |  | Apache-2.0 |",
        "| [Rust standart kütüphanesi](https://github.com/rust-lang/rust) |  | MIT OR Apache-2.0 |",
        "| [SQLite](https://www.sqlite.org/copyright.html) (libsqlite3-sys içinde) |  | Kamu malı |",
        "",
        "## Lisans metinleri\n",
    ]
    for metin, kimler in sorted(tekil.values(), key=lambda x: (-len(x[1]), x[1])):
        o += [f"### {', '.join(dict.fromkeys(kimler))}\n", "~~~~text", metin, "~~~~\n"]
    cikti = KOK / "UCUNCU-TARAF-LISANSLAR.md"
    cikti.write_text("\n".join(o).rstrip() + "\n", encoding="utf-8", newline="\n")
    print(f"{cikti.name}: {len(liste)} paket, {len(tekil)} lisans metni")


if __name__ == "__main__":
    main()
