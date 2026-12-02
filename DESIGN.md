# DESIGN.md — Star Champs Indonesia Pegboard & Cartoon Liquid-Glass Aesthetic (v2.1)

Referensi token desain lengkap tersimpan pada `.interface-design/system.md` dan diimplementasikan langsung di `ui/theme.slint` serta `ui/main.slint`. Dokumen spesifikasi produk utuh tersedia di `PRD.md`.

- **Identitas & Estetika Papan (100% Offline Permanent Desktop Wallpaper):** Papan pegboard fisik bernuansa hangat rendah silau (*low-glare*) tanpa mode gelap pada satu jendela wallpaper permanen (`HWND_BOTTOM`), dilengkapi lencana resmi **Star Champs Indonesia** (`assets/brand/logo_star_champs.png`), sudut membulat tegas (`16px–20px`), garis tepi kartun `3 px` (`#4A2E1B`), dan bayangan cetak solid (`0 4px 0 #4A2E1B`).
- **Clean Empty-by-Default:** Seluruh widget dimulai 100% bersih tanpa data sampel fiktif, menampilkan kartu *empty state* Bahasa Indonesia yang hangat, lapang, dan mudah dipahami.
- **Palet Inti & 5 Mode Wallpaper:**
  - Palet 5 Warna Star Champs: Cream Ivory (`#F8F3E6` / `#EFE7D3`), Coklat (`#5C3A21` / `#4A2E1B`), Hijau (`#3D8B40` / `#8BC34A`), Biru Muda (`#4FC3F7` / `#CFEBF9`), Kuning (`#FFD52D` / `#F4B81D`).
  - Pilihan Latar: `0 = Cream Ivory (#F8F3E6)`, `1 = Warm Mustard Pegboard (#E8B84B)`, `2 = Sky Pastel (#DCEFFB)`, `3 = Mint Therapy (#DFF2E1)`, dan `4 = Custom Image / Animated GIF` dengan opsi menyalakan/mematikan tekstur titik pegboard `26 px` (`pegboard_tile.svg`).
- **Star Champs Cartoon Liquid-Glass Dock:** Kapsul kaca buram krim hangat semi-transparan (`#FFFDF7D8`) dengan bilah kilau spekular cair di tepi atas (`#FFFFFFB8`), garis tepi kartun `3 px #4A2E1B`, bayangan solid `0 4px 0 #4A2E1B`, paku keling emas kiri-kanan simetris, efek *hover magnification & upward bounce*, pil label melayang, akses cepat (`Jurnal Observasi`, `Pengaturan Meja`, pintasan pengguna, `+`), dan 3 pilihan ukuran (`Kecil`, `Sedang`, `Besar`).
- **Tipografi Bundled Lokal:** `Oswald` (judul & sapaan kapital), `Barlow` (daftar terstruktur & pengaturan), `Permanent Marker` (catatan tempel, caption Polaroid & jurnal), dan `VT323` (jam & timer LCD) dari `assets/fonts/`.
- **Panggung Proporsional Fleksibel:** Kanvas logis `1600×960 px` di dalam `SPI_GETWORKAREA` dikalikan dengan pengali skala pilihan pengguna (`user-ui-scale` `80%–125%`) serta kendali visibilitas mandiri untuk setiap widget.
