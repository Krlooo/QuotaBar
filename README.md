<p align="center">
  <img src="docs/banner.jpg" alt="QuotaBar — Native Windows 11 AI Quota Monitor" width="100%" />
</p>

<h1 align="center">QuotaBar</h1>

<p align="center">
  <strong>Ultra-lightweight native taskbar &amp; notch monitor for AI quotas (~1.6 MB RAM) — modular by provider, built in Rust.</strong>
</p>

<p align="center">
  <a href="https://github.com/Krlooo/QuotaBar/releases/latest">
    <img src="https://img.shields.io/github/v/release/Krlooo/QuotaBar?style=flat-square&color=4E8CFF" alt="Latest Release" />
  </a>
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?style=flat-square" alt="Windows 10/11" />
  <img src="https://img.shields.io/badge/macOS%20%26%20Linux-Planned-6B7280?style=flat-square" alt="macOS & Linux Planned" />
  <img src="https://img.shields.io/badge/RAM-~1.6%20MB-28C86E?style=flat-square" alt="1.6 MB RAM" />
  <img src="https://img.shields.io/badge/built%20with-Rust-D97757?style=flat-square" alt="Rust" />
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/license-MIT-gray?style=flat-square" alt="MIT License" />
  </a>
</p>

---

**QuotaBar** embeds live AI usage quotas directly into your desktop taskbar (or top notch) with zero Electron, zero WebView, and zero GPU bloat.

- **Today:** Native **Windows 10 / 11** backend (Win32 + Direct2D + DirectComposition) with **Claude**, **Gemini / Antigravity**, and **custom local JSON** sources out of the box.
- **Modular core:** Provider sync, config, and auto-update logic are platform-agnostic Rust — designed to expand across **more AI providers** (OpenAI/Codex, Cursor, Copilot, OpenRouter, Ollama) and **macOS / Linux** native frontends.

## Quick Install

1. Download **`quotabar.exe`** from the [latest GitHub Release](https://github.com/Krlooo/QuotaBar/releases/latest).
2. Run the native per-user installer (no admin rights required):
   ```powershell
   .\quotabar.exe --install
   ```
3. Launch **QuotaBar** from the Start Menu. It embeds into your taskbar immediately and appears in **Windows Settings → Installed Apps** for one-click uninstall.

## Highlights

| Feature | Implementation |
| :--- | :--- |
| **Ultra-low footprint** | **~1.6 MB** active RAM, **~2 MB** single `.exe`, 0% idle CPU. |
| **True taskbar integration** | Embedded as a `WS_CHILD` of `Shell_TrayWnd` via **DirectComposition + WARP** — never disappears behind the Start Menu and auto-hides in fullscreen. |
| **Windows 11 Fluent UI** | Solid Quick Settings-style flyout with **auto Light/Dark theme** tracking (`SystemUsesLightTheme` &amp; `AppsUseLightTheme`). |
| **Silent auto-updates** | Checks GitHub Releases in the background, updates automatically, and shows a native Windows balloon summarizing what's new. |
| **Zero-friction setup** | Reads existing authenticated **Claude Code** (`~/.claude/.credentials.json`) and **Antigravity** (`agy usage --json`) sessions with zero extra quota spent. |

## How It Works

```mermaid
flowchart LR
    A["Claude OAuth / agy CLI"] -->|"Periodic sync (1m–10m)"| B["QuotaBar (Rust)"]
    B -->|"DirectComposition (WARP)"| C["Taskbar Pill (WS_CHILD in Shell_TrayWnd)"]
    B -->|"Software Direct2D + DirectWrite"| D["Fluent Flyout & Settings"]
    E["GitHub Releases"] -->|"Auto-check every 6h"| B
    B -->|"Silent swap + tray balloon"| F["Updated to vX.Y.Z"]
```

- **Hover** the taskbar pill to peek at 5-hour and 7-day quota bars + reset countdowns.
- **Left-click** to pin/unpin the flyout; **middle-click** to force an immediate sync.
- **Right-click** the pill or system tray icon to open **Settings** (Start with Windows, Taskbar/Notch mode, Auto/Dark/Light theme, S/M/L size, sync interval, providers, optional AI news).

## Providers & Platform Roadmap

| Area | Status | Notes |
| :--- | :--- | :--- |
| **Claude (5h &amp; 7d)** | Supported | Reads local authenticated Claude Code session (`~/.claude/.credentials.json`). |
| **Gemini / Antigravity** | Supported | Reads live quota via `agy usage --json`. |
| **Custom JSON source** | Supported | Point `DataSource::LocalFile` in `config.json` to any script or local quota file. |
| **OpenAI / Cursor / Copilot / Ollama** | Planned | Modular `DataSource` enum in `src/providers.rs` &amp; `src/sync.rs` — PRs welcome. |
| **Windows 10 / 11** | Supported | Native Win32 + Direct2D + DirectComposition (`WS_CHILD` in taskbar). |
| **macOS &amp; Linux** | Planned | Core modules (`providers`, `sync`, `updater`) are already cross-platform; native menu bar / Wayland frontends next. |

## Build from Source

Requires [Rust](https://rustup.rs/) (MSVC toolchain on Windows 10/11):

```powershell
git clone https://github.com/Krlooo/QuotaBar.git
cd QuotaBar
cargo build --release
.\target\release\quotabar.exe --install
```

## Uninstall

Uninstall directly from **Windows Settings → Apps → Installed Apps → QuotaBar**, or run:

```powershell
"$env:LOCALAPPDATA\QuotaBar\quotabar.exe" --uninstall
```

## Releases & Auto-Update

Every push to `main` with a bumped `version` in `Cargo.toml` triggers `.github/workflows/release.yml`, which builds `quotabar.exe` on `windows-latest`, publishes a GitHub Release with `SHA256SUMS.txt`, and delivers it silently to installed clients.

## License

[MIT](LICENSE)
