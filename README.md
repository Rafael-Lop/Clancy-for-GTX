# Clancy for GTX

**A performance-focused fork of [Clancy (`ka1qux/clancy-larp`)](https://github.com/ka1qux/clancy-larp) (`v3.1.1`) enabling 1-click native gameplay and VRAM optimizations on NVIDIA GeForce GTX 16-series (Turing 4 GB / 6 GB) graphics cards.**

> **[Guia completo em Portugues (PT-BR)](README.pt-BR.md)**

> **No game files, code, or assets are included in this repository or in its releases.** You must supply your own copy of the Xbox Series title (the folder containing `game_scarlett_master.exe`). This project is not affiliated with or endorsed by the game's developer or publisher.

> **Upstream Credits & License (GPL-3.0-or-later):** Built on top of [ka1qux/clancy-larp](https://github.com/ka1qux/clancy-larp) and the Clancy Native engine (`Darner` and contributors). Full attribution and third-party notices remain in [LICENSE](LICENSE), [NOTICE](NOTICE), and [native/NOTICE.md](native/NOTICE.md).

---

## Why this fork exists

Upstream Clancy explicitly blocks all GeForce GTX GPUs in the launcher and tunes its D3D12 native renderer for cards with 8 GB+ of VRAM. However, **NVIDIA Turing GTX 16-series cards** (GTX 1650 / 1650 SUPER 4 GB and GTX 1660 / 1660 SUPER / 1660 Ti 6 GB) support all required hardware DirectX 12 features (Shader Model 6.6, Mesh Shaders, Resource Binding Tier 3, Tiled Resources Tier 2, Enhanced Barriers) — they only lack hardware ray tracing (DXR), which the native renderer can disable cleanly.

**Clancy for GTX** unlocks Turing GTX GPUs in the launcher and introduces automatic VRAM-tier optimizations in `clancy_native.dll` for 4 GB and 6 GB cards while leaving 8 GB+ cards on untouched upstream behavior.

---

## What changed vs upstream `v3.1.1`

### 1. Launcher (`Clancy Launcher.exe`)
- **Removes the artificial GTX block**: Turing GTX 16xx GPUs can click **PLAY** directly in 1 click. Older GPUs that genuinely lack D3D12 Mesh Shaders / SM 6.6 (such as Pascal GTX 10xx) are still blocked safely by hardware capability checks.
- **FSR 3.1 + FSR Frame Generation 2x + XeSS Frame Generation 2x enabled on GTX**: Removes RTX-only guards that previously stripped FSR/FG settings back to TAA on non-RTX NVIDIA GPUs, hides irrelevant DLSS/Streamline warnings, and skips downloading DLSS DLLs on GTX cards.
- **Smart auto-presets by VRAM tier**:
  - **4 GB GTX (1650 / 1650 SUPER):** `1280x720`, `FSR 3.1 Quality`, `FSR FG 2x`, `2 levels down`, `Series S`, `Ray Tracing off`, `HDR off`.
  - **6 GB GTX (1660 / 1660 SUPER / 1660 Ti):** `1920x1080`, `FSR 3.1 Balanced`, `FSR FG 2x`, `2 levels down`, `Series S`, `Ray Tracing off`, `HDR off`.
- **Extra `3 levels down` texture detail option** in the launcher and F10 menu for ultra-tight 4 GB setups.
- **Zero shader recompilation on DLL updates**: Updating `clancy_native.dll` no longer invalidates `render.pack` or your precompiled pipeline cache as long as version, `clancy-native.exe`, `game.exe`, and GPU driver match.

### 2. Native Renderer (`clancy_native.dll` — Fat LTO + `x86-64-v3` AVX2)
All memory optimizations are automatically gated by `VramTier` (`Small4Gb` <= 4.5 GiB, `Medium6Gb` <= 6.5 GiB, `Standard` > 6.5 GiB):
- **2 MiB dealt-out tile heaps (`space.rs`)**: Cuts heap granularity from 4 MiB to 2 MiB on 4/6 GB cards (overridable via `CLANCY_SPACE_HEAP_MIB=1|2|4`) and returns empty heaps aggressively when VRAM is short.
- **Most-Full Heap Packing (`space.rs`)**: Allocates new 64 KiB buffer tiles from the fullest partially-used heap first and never resurrects draining empty heaps while partial heaps have space — letting sparse heaps drain cleanly back to WDDM and packing contiguous buffers together.
- **Faster stale buffer demotion (`stale.rs`)**: Shortens idle detection windows on 4/6 GB cards and demotes unused large non-square startup/UI buffers (such as `3840x2160` 4K targets) to `D3D12_RESIDENCY_PRIORITY_MINIMUM` so WDDM evicts dead buffers before active gameplay textures.
- **Lazy Depth UAV Twins (`textures.rs`, `layouts.rs`)**: Depth-texture UAV twin copies are allocated lazily on first actual UAV view or `Layout::Written` transition instead of eagerly at texture creation.
- **4 GB / 6 GB streaming and relief margins (`card.rs`, `limit.rs`, `files.rs`, `files_card.rs`, `render/mod.rs`)**: Scales WDDM short-memory margins, texture heap sizes (`2 / 8 MiB` on 4 GB, `4 / 12 MiB` on 6 GB), snapshot capture headroom, and Card Relief thresholds down from 8-16 GB defaults.

---

## Real-world telemetry (GTX 1650 SUPER 4 GB)

Measured on **AMD Ryzen 5 7500F + 16 GB DDR5 + NVIDIA GTX 1650 SUPER 4 GB (3,117 MiB WDDM budget, no Resizable BAR)** at `1280x720`, `FSR 3.1 Quality`, `FSR FG 2x`, `2 levels down`, `Series S`:

| Metric | Stock Clancy `3.1.1` (12.8 min) | Clancy for GTX v1 (21.8 min) | Improvement |
|---|---|---|---|
| **VRAM on card (avg / p95)** | 4,130 / 4,687 MiB | **3,645 / 4,153 MiB** | **-485 MiB avg / -534 MiB p95** |
| **Evicted by Windows `MOVED OUT` (avg / p95)** | 850 / 1,333 MiB | **594 / 913 MiB** | **-256 MiB avg / -420 MiB p95** |
| **Stutters (`long frames / min`)** | 36.2 / min | **20.9 / min** | **-42% fewer stutters** |
| **Frame time spikes (`p95 max`)** | 103.7 ms | **87.4 ms** | **-16.3 ms** |
| **Minimum FPS (base / with FG 2x)** | 11.8 / 24 fps | **14.4 / 27 fps** | **+22% higher lows** |
| **Peak FPS (base / with FG 2x)** | 26.5 / 54 fps | **29.1 / 59 fps** | **+10% higher peaks** |
| **Stale buffers demoted (`go first`)** | 54 MiB med | **331 MiB med** | **6x more dead VRAM demoted** |
| **`space` empty heaps sitting idle** | 9 med | **1 med** | **Aggressive return to WDDM** |

*v2 adds the Most-Full Heap Packer in `space.rs` + Fat LTO + `x86-64-v3` (AVX2/FMA/BMI2) on top of the measured v1 build above.*

---

## Hardware compatibility

| GPU Family | Status | Recommended Preset |
|---|---|---|
| **GTX 1650 / 1650 SUPER (4 GB)** | Supported (`Small4Gb`) | `1280x720`, `FSR Quality`, `FSR FG 2x`, `2 levels down` |
| **GTX 1660 / 1660 SUPER / 1660 Ti (6 GB)** | Supported (`Medium6Gb`) | `1920x1080`, `FSR Balanced`, `FSR FG 2x`, `2 levels down` |
| **RTX 20 / 30 / 40 / 50, RX 6000+, Intel Arc** | Supported (`Standard` upstream) | Automatic by VRAM |
| **GTX 10xx (Pascal) and older** | Not supported | Hardware lacks D3D12 Mesh Shaders / Enhanced Barriers |

**CPU:** Any 64-bit x86 CPU with AVX2 (`x86-64-v3`: Intel Haswell 4th-gen+ / AMD Ryzen 1000-9000 series).
**RAM:** 16 GB RAM + Windows page file >= 32 GB recommended (40 GB+ combined commit).

---

## Install and play

### Option A: Fresh install (recommended for new users)
1. Download **`Clancy-3.1.1.zip`** from [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest) and extract to a clean folder on an SSD (e.g. `C:\Games\Clancy-GTX`).
2. **NVIDIA required step (once):** Right-click **`nvidia-shader-heap.cmd`** > **Run as administrator**. This raises the NVIDIA driver shader heap to 2048 MB and prevents `Device Lost (0x887A0005)` crashes.
3. Open **`Clancy Launcher.exe`**. On first launch, allow it to download and verify the required **DirectX 12 Agility SDK** (Microsoft) and **AMD FSR** (optional: **Intel XeSS** for XeSS Frame Generation).
4. On **Home**, click **Browse...** and select your game folder (`game_scarlett_master.exe`), then click **PLAY**.
   - First launch prepares `render.pack` and compiles shaders once (10-30 minutes depending on CPU). Every launch afterwards opens in seconds.

### Option B: Upgrade an existing Clancy `3.1.1` install (keeps all shaders and saves)
1. Download **`Clancy-for-GTX-3.1.1-Patch.zip`** from [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest).
2. Extract directly over your existing Clancy folder (replaces `Clancy Launcher.exe` and `bin\native\clancy_native.dll`).
3. Open **`Clancy Launcher.exe`** and click **PLAY** — your `render.pack`, compiled pipelines, and saves are preserved with zero recompilation.

---

## Tips for 4 GB / 6 GB cards

- **Close GPU-heavy background apps** (browsers with hardware acceleration, overlays, Discord hardware acceleration): on a 4 GB card, desktop apps easily consume 800-1,100 MiB of dedicated VRAM before the game starts. Freeing 300-500 MiB directly increases your WDDM budget and keeps more textures in GDDR6 instead of system RAM.
- **FSR FG 2x vs XeSS FG 2x:** Both work on GTX 16-series cards; switch between them in **Graphics > Frame Generation** to see which pacing you prefer.
- **Small SSD?** You can cap the DirectStorage texture cache by adding `CLANCY_DSTORAGE_CACHE_GB=6` to **Options > Extra environment variables**.
- **In-game controls:** `F10` opens the Clancy settings menu, `F9` toggles the performance overlay.

---

## Building from source

Requires Rust (`1.98.1`, see `rust-toolchain.toml`) and MSVC build tools on Windows:

```powershell
# Build Clancy Launcher (Fat LTO)
cargo build --release -p clancy-launcher

# Build clancy_native.dll (Fat LTO + AVX2/x86-64-v3)
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
cargo build --manifest-path native/Cargo.toml --release -p clancy-native --lib
```

## License

This project is licensed under **GPL-3.0-or-later**, matching upstream [ka1qux/clancy-larp](https://github.com/ka1qux/clancy-larp). See [LICENSE](LICENSE) and [NOTICE](NOTICE).
