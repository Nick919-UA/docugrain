# DocuGrain

> **100% Offline PDF & Image Scanner Simulator** — turn crisp digital PDFs or images into realistic office-scanned PDFs locally on your device. Lightweight native Windows app (~6–9 MB, instant startup via Tauri v2) + standalone 2 MB offline HTML file. No servers, no cloud uploads, no telemetry.
>
> **100% офлайн симулятор сканера PDF та зображень** — перетворює цифрові PDF або фото на реалістичні «відскановані» PDF прямо на вашому комп'ютері. Легкий Windows-додаток (~6–9 МБ, миттєвий запуск на Tauri v2) + автономний HTML-файл на 2 МБ. Жодних серверів, хмар чи передачі файлів.

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform: Windows 10/11](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D6.svg)](#download--installation)
[![Powered by: Tauri v2](https://img.shields.io/badge/Desktop-Tauri%20v2-24C8DB.svg)](#build-from-source--збірка-з-вихідного-коду)
[![Languages: UA / EN](https://img.shields.io/badge/UI-UA%20%7C%20EN-green.svg)](#features--можливості)

---

## Features / Можливості

- **100% Offline & Private** — all rendering and PDF assembly happen locally via embedded `pdf.js` and `pdf-lib`.
- **Ultra-Lightweight & Fast** — ~6–9 MB Windows `.exe` powered by Tauri v2 + native Edge WebView2 (instant startup, no Chromium bundle bloat).
- **Multi-page PDF & Image Input** — drag & drop any PDF document or combine multiple PNG / JPG / WebP images into a single scanned PDF.
- **Interactive Watermarks, Stamps & Signatures (with Stamp-Only Mode)** — add one or more PNG/JPG/WebP/SVG overlays, drag directly on the page, resize from the corner handle, adjust opacity & rotation, choose **Normal** or **Ink (Multiply)** blend mode, and apply to *current page*, *all pages*, or *last page*. Toggle **Scan simulation** off to stamp/sign a clean PDF without any scan distortion, or keep it on so overlays inherit realistic skew, blur, paper texture, lighting, and grain.
- **6 Built-in Scanner Presets** — *Office Color*, *Office Grayscale*, *Xerox / Vintage*, *Phone Photo*, *Subtle Scan*, and *Crisp B&W*.
- **Fine-Grained Realism Controls**:
  - Per-page deterministic random skew & shift (±0° to ±3.0°) + **Reroll** button
  - Color mode (*Color / Grayscale / High-contrast B&W*) & paper tint (*White / Warm / Cool / Aged*)
  - Sensor grain / noise, optical softness (blur), uneven lamp lighting & spine shadow, contrast & brightness
  - Realistic black toner lift (avoids unnatural `#000000`), subtle scanner lid / page edge, glass dust specks & ADF roller streaks
- **Live Interactive Preview** — switch between **Scan**, **Original**, and draggable **Before / After Compare** curtain, plus page navigation and 100% zoom.
- **Export Options** — save full multi-page `<name>_scan.pdf` (120–300 DPI, configurable JPEG quality) or export the current page as `.jpg` via native Windows Save As dialog.
- **Bilingual UI (UA / EN)** + automatic **Light / Dark theme** with manual override.

---

## Download & Installation / Завантаження та запуск

Download from the [**Releases**](../../releases) page:

- **`DocuGrain-1.2.0-Portable.exe`** (~3.8 MB) — single portable executable, double-click and run immediately (no extraction delay, Windows 10/11).
- **`DocuGrain-1.2.0-Setup.exe`** (~1.7 MB) — lightweight Windows installer with Start Menu / Desktop shortcuts.
- **`docugrain.html`** (~2 MB) — zero-install offline HTML file; open directly in Chrome, Edge, or Firefox on any OS.

---

## Build from Source / Збірка з вихідного коду

### Offline HTML only (Node.js 20+)
```bash
npm install
npm run build:html
```

### Windows `.exe` via Tauri v2 (Node.js 20+ & Rust stable)
```bash
npm install
npm run build:win
```

### Automated GitHub Releases (No local Rust required)
Pushing a version tag (e.g., `git tag v1.2.0 && git push origin v1.2.0`) — or clicking **Run workflow** in the **Actions** tab — runs `.github/workflows/release.yml` on `windows-latest`, builds both Tauri `.exe` files + `docugrain.html`, and publishes a GitHub Release automatically.

---

## Project Structure / Структура проєкту

```text
├── src/template.html            # Source HTML/CSS/JS (UI, i18n UA/EN, watermarks, scan pipeline)
├── build.js                     # Bundles pdfjs-dist + pdf-lib into docugrain.html & dist-web/
├── scripts/generate-icon.js     # Generates RGBA PNG + ICO icons in src-tauri/icons/
├── src-tauri/                   # Tauri v2 Rust shell (native Save As dialog & CLI file open)
├── .github/workflows/release.yml# Automated Windows Tauri build & GitHub Release workflow
├── LICENSE                      # MIT License
└── README.md
```

---

## Privacy / Приватність

- Strict offline Content Security Policy (`connect-src 'self' ipc: blob: data:`) — zero external network requests.
- Your documents never leave your device.

## License

[MIT](LICENSE) © 2026 Nick919-UA
