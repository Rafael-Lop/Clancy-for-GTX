# Clancy for GTX

**[Português (PT-BR)](#português-pt-br) | [English](#english)**

Fork focado em desempenho do [Clancy (`ka1qux/clancy-larp`)](https://github.com/ka1qux/clancy-larp) (base **`v3.1.2`**) com suporte em 1 clique e otimizações reais de VRAM para placas **NVIDIA GeForce GTX série 16 (Turing de 4 GB e 6 GB)** — mantendo placas de 8 GB+ no comportamento original do projeto.

> **Aviso legal / Disclaimer:** Nenhum arquivo, código ou asset do jogo está incluído neste repositório nem nos releases. Você precisa fornecer a sua própria cópia do jogo de Xbox Series (a pasta que contém `game_scarlett_master.exe`). / *No game files, code, or assets are included in this repository or its releases. You must supply your own copy of the Xbox Series title.*

> **Créditos e Licença (GPL-3.0-or-later):** Baseado no projeto [ka1qux/clancy-larp](https://github.com/ka1qux/clancy-larp) e no motor Clancy Native (`Darner` e colaboradores). Todos os avisos e licenças originais estão preservados em [LICENSE](LICENSE), [NOTICE](NOTICE) e [native/NOTICE.md](native/NOTICE.md).

---

## Português (PT-BR)

### Por que este fork existe

O Clancy original bloqueia artificialmente todas as placas GeForce GTX no launcher e calibra o renderizador D3D12 nativo para placas com 8 GB ou mais de VRAM. Porém, as placas **NVIDIA Turing GTX série 16** (GTX 1650 / 1650 SUPER de 4 GB e GTX 1660 / 1660 SUPER / 1660 Ti de 6 GB) possuem suporte de hardware completo aos recursos exigidos pelo DirectX 12 (Shader Model 6.6, Mesh Shaders, Resource Binding Tier 3, Tiled Resources Tier 2 e Enhanced Barriers) — faltando apenas Ray Tracing em hardware (DXR), que o motor nativo desativa de forma limpa.

O **Clancy for GTX** desbloqueia as GTX Turing direto no launcher, adiciona painéis de configurações recomendadas dentro da própria interface e aplica otimizações de memória exclusivas na `clancy_native.dll` para 4 GB e 6 GB de VRAM.

### Novidades desta versão (`v3.1.2`)

#### Base upstream Clancy `v3.1.2` integrada
- **Dados de quadro na VRAM sem Resizable BAR:** em placas sem ReBAR (todas as GTX 16xx), os dados de cada quadro e as páginas preenchidas pela CPU agora têm espelho direto na memória GDDR6 da placa, reduzindo gargalos no barramento PCIe.
- **Proteção de texturas UAV na VRAM:** texturas escritas por compute shaders (como névoa, volumétricos e volumes de luz) ficam com prioridade alta na placa para não serem despejadas antes das texturas comuns.
- **Limites de 25 e 50 FPS:** ótimo para cravar **25 FPS base = 50 FPS constantes** com Frame Generation 2x em placas de 4 GB.
- **Estabilidade geral:** checagem de memória cheia com histerese mais suave, FSR/XeSS Frame Generation aguardando os primeiros 120 quadros após telas de carregamento, bloqueio das Teclas de Aderência do Windows (5x Shift) durante o jogo e gravação atômica do `launcher.ini` (protegida contra quedas de energia/telas azuis).

#### Recursos exclusivos do Clancy for GTX
1. **Launcher desbloqueado e guiado (`Clancy Launcher.exe`):**
   - **Desbloqueio das GTX série 16:** clique em **JOGAR** direto em 1 clique. Placas mais antigas sem suporte real de D3D12 (como GTX 10xx Pascal, sem Mesh Shaders) continuam barradas pela verificação de hardware.
   - **Painel "Recomendado para GTX 16xx" dentro do Launcher:** exibe na aba **Início** e na aba **Gráficos** as configurações ideais para **GTX 4 GB** e **GTX 6 GB**, o perfil nativo ativo (`Small4Gb` ou `Medium6Gb`) e botões de 1 clique (**Aplicar GTX 4 GB** / **Aplicar GTX 6 GB**).
   - **FSR 3.1 + FSR Frame Generation 2x + XeSS Frame Generation 2x liberados na GTX:** sem resetar para TAA, sem avisos falsos de DLSS/VRAM e sem baixar DLLs desnecessárias de DLSS.
   - **Opção extra `3 níveis abaixo`** no detalhe de texturas para placas de 4 GB no limite.
   - **Zero recompilação ao atualizar a DLL:** trocar a `clancy_native.dll` ou atualizar dentro da série `3.1.x` preserva seu `render.pack`, seus pipelines pré-compilados e todos os saves.
2. **Renderizador Nativo otimizado (`clancy_native.dll` — Fat LTO + `x86-64-v3` AVX2):**
   - Ativação automática por capacidade de VRAM (`Small4Gb` <= 4,5 GiB, `Medium6Gb` <= 6,5 GiB, `Standard` > 6,5 GiB intacto).
   - **Heaps de 2 MiB + Most-Full Heap Packing (`space.rs`):** reduz blocos de 4 MiB para 2 MiB (ajustável via `CLANCY_SPACE_HEAP_MIB=1|2|4`), empacota novos tiles sempre no heap parcialmente cheio mais lotado e nunca ressuscita heaps vazios prestes a voltar ao Windows.
   - **Demotion rápido de buffers 4K parados (`stale.rs`):** rebaixa rapidamente alvos antigos e buffers `3840x2160` sem uso para `D3D12_RESIDENCY_PRIORITY_MINIMUM`.
   - **Depth UAV Twins sob demanda (`textures.rs`, `layouts.rs`):** só cria cópias UAV de depth quando um shader realmente escreve nelas, já protegidas com prioridade alta na VRAM.
   - **Margens de streaming e Card Relief calibradas para 4 GB e 6 GB** (`card.rs`, `limit.rs`, `files.rs`, `files_card.rs`, `render/mod.rs`).

### Resultados medidos na prática (GTX 1650 SUPER 4 GB)

Testado em **AMD Ryzen 5 7500F + 16 GB DDR5 + NVIDIA GTX 1650 SUPER 4 GB** (orçamento WDDM de 3.117 MiB, sem Resizable BAR) em `1280x720`, `FSR 3.1 Qualidade`, `FSR FG 2x`, `2 níveis abaixo` e `Series S`:

| Métrica | Clancy Original `3.1.1` (12,8 min) | Clancy for GTX v1 (21,8 min) | Ganho |
|---|---|---|---|
| **VRAM na placa (média / p95)** | 4.130 / 4.687 MiB | **3.645 / 4.153 MiB** | **-485 MiB média / -534 MiB p95** |
| **VRAM despejada (`MOVED OUT`)** | 850 / 1.333 MiB | **594 / 913 MiB** | **-256 MiB média / -420 MiB p95** |
| **Travamentos (`long frames / min`)** | 36,2 / min | **20,9 / min** | **-42% menos stutters** |
| **Picos de frametime (`p95 max`)** | 103,7 ms | **87,4 ms** | **-16,3 ms** |
| **FPS mínimo (base / com FG 2x)** | 11,8 / 24 fps | **14,4 / 27 fps** | **+22% nas mínimas** |
| **FPS máximo (base / com FG 2x)** | 26,5 / 54 fps | **29,1 / 59 fps** | **+10% nas máximas** |
| **Buffers mortos rebaixados (`go first`)** | 54 MiB med | **331 MiB med** | **6x mais limpeza de VRAM** |

*A build `v3.1.2` soma ainda o Most-Full Heap Packing, espelho de dados de quadro em VRAM sem ReBAR, proteção UAV, Fat LTO e AVX2 (`x86-64-v3`) sobre a medição acima.*

### Compatibilidade e presets recomendados

| Placa de vídeo | Status / Perfil | Preset recomendado |
|---|---|---|
| **GTX 1650 / 1650 SUPER (4 GB)** | Suportada (`Small4Gb`) | `1280x720`, `FSR 3.1 Qualidade`, `FSR/XeSS FG 2x`, `2 níveis abaixo`, `Series S`, `30 FPS` (ou `25`), `HDR/RT off` |
| **GTX 1660 / 1660 SUPER / 1660 Ti (6 GB)** | Suportada (`Medium6Gb`) | `1920x1080`, `FSR 3.1 Equilibrado`, `FSR/XeSS FG 2x`, `2 níveis abaixo`, `Series S`, `30 FPS` (ou `25`), `HDR/RT off` |
| **RTX 20/30/40/50, RX 6000+, Intel Arc** | Suportada (`Standard`) | Comportamento original preservado |
| **GTX 10xx (Pascal) e anteriores** | Não suportada | Limite de hardware (sem Mesh Shaders / Enhanced Barriers) |

- **Processador:** qualquer CPU x86-64 com AVX2 (`x86-64-v3`: Intel 4ª geração+ / AMD Ryzen 1000–9000).
- **Memória:** 16 GB de RAM + arquivo de paginação do Windows de 32 GB ou mais (40 GB+ combinados).

### Como instalar e jogar

#### Opção A: Instalação limpa do zero (ideal para enviar a amigos)
1. Baixe **`Clancy-3.1.2.zip`** em [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest) e extraia em uma pasta limpa no SSD (ex.: `C:\Jogos\Clancy-GTX`).
2. **Obrigatório em placas NVIDIA (uma única vez):** clique com o botão direito em **`nvidia-shader-heap.cmd`** > **Executar como administrador**. Isso aumenta o heap de shaders do driver para 2048 MB e evita crashes `Device Lost (0x887A0005)`.
3. Abra **`Clancy Launcher.exe`**. Na primeira abertura, clique em **Sim** para baixar e verificar o **DirectX 12 Agility SDK** (Microsoft) e o **AMD FSR** (opcional: **Intel XeSS** para XeSS Frame Generation).
4. Em **Início**, selecione a pasta do seu jogo (`game_scarlett_master.exe`), clique em **Aplicar GTX 4 GB** ou **Aplicar GTX 6 GB** se desejar o preset pronto e aperte **JOGAR**.
   - A primeira execução prepara o `render.pack` e compila os shaders uma única vez (10 a 30 minutos). Depois disso, o jogo abre em segundos.

#### Opção B: Atualizar quem já tem Clancy `3.1.1` ou `3.1.2` (mantém shaders e saves)
1. Baixe **`Clancy-for-GTX-3.1.2-Patch.zip`** em [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest).
2. Extraia por cima da sua pasta atual do Clancy (substitui `Clancy Launcher.exe` e `bin\native\clancy_native.dll`).
3. Abra **`Clancy Launcher.exe`** e clique em **JOGAR** — seu `render.pack`, pipelines compilados e saves são preservados.

### Dicas extras para 4 GB e 6 GB
- **Feche apps que consomem VRAM em segundo plano:** navegadores com aceleração de hardware e o Discord costumam ocupar de 800 a 1.100 MiB antes mesmo do jogo abrir. Fechar o navegador ou desativar a aceleração por hardware do Discord libera facilmente 300 a 500 MiB extras de VRAM.
- **FSR FG 2x vs XeSS FG 2x:** ambos funcionam nas GTX série 16; alterne em **Gráficos > Geração de quadros** para escolher qual pacing prefere.
- **SSD com pouco espaço?** Adicione `CLANCY_DSTORAGE_CACHE_GB=6` em **Suporte > Mais variáveis** para limitar o cache de texturas no SSD.
- **Atalhos no jogo:** `F10` abre o menu do Clancy e `F9` mostra o painel de desempenho.

---

## English

### Why this fork exists

Upstream Clancy blocks all GeForce GTX GPUs in the launcher and tunes its native D3D12 renderer for cards with 8 GB+ of VRAM. However, **NVIDIA Turing GTX 16-series cards** (GTX 1650 / 1650 SUPER 4 GB and GTX 1660 / 1660 SUPER / 1660 Ti 6 GB) support every required hardware DirectX 12 feature (Shader Model 6.6, Mesh Shaders, Resource Binding Tier 3, Tiled Resources Tier 2, and Enhanced Barriers) — they only lack hardware ray tracing (DXR), which the native engine disables cleanly.

**Clancy for GTX** unlocks Turing GTX GPUs in the launcher, adds built-in GTX 16xx recommended preset panels directly inside the UI, and introduces automatic 4 GB and 6 GB VRAM optimizations in `clancy_native.dll` while keeping 8 GB+ cards on untouched upstream behavior.

### What is new in `v3.1.2`

#### Merged from upstream Clancy `v3.1.2`
- **Frame data mirrored in VRAM without Resizable BAR:** on non-ReBAR cards (every GTX 16xx), per-frame data and filled arena pages are mirrored to GDDR6 VRAM instead of being read across PCIe on every draw.
- **UAV texture residency protection:** compute-written textures (fog, volumetrics, light volumes) now receive high residency priority so WDDM does not evict them alongside ordinary textures.
- **25 and 50 FPS frame rate caps:** ideal for locking **25 base FPS = steady 50 FPS** with 2x Frame Generation on 4 GB cards.
- **Stability & QoL:** steadier full-card hysteresis, FSR/XeSS Frame Generation waiting for the first 120 frames after loading screens, Windows Sticky Keys (5x Shift) suppressed while playing, and atomic `launcher.ini` writes that survive power cuts or BSODs.

#### Exclusive Clancy for GTX changes
1. **Unlocked & guided Launcher (`Clancy Launcher.exe`):**
   - **1-click GTX 16xx launch:** removes the artificial GTX block while preserving hardware D3D12 capability checks (Pascal GTX 10xx and older without Mesh Shaders remain safely blocked).
   - **Built-in "Recommended for GTX 16xx" panels:** displays recommended settings for **GTX 4 GB** and **GTX 6 GB**, active native tier (`Small4Gb` / `Medium6Gb`), and 1-click **Apply GTX 4 GB** / **Apply GTX 6 GB** buttons on both **Home** and **Graphics**.
   - **FSR 3.1 + FSR Frame Generation 2x + XeSS Frame Generation 2x on GTX:** removes RTX-only overrides, suppresses irrelevant DLSS/VRAM warnings on validated GTX presets, and skips DLSS downloads on GTX cards.
   - **Extra `3 levels down` texture detail option** for ultra-tight 4 GB VRAM setups.
   - **No shader recompilation on DLL updates:** updating `clancy_native.dll` or patching within the `3.1.x` series preserves `render.pack`, compiled pipelines, and saves.
2. **Optimized Native Renderer (`clancy_native.dll` — Fat LTO + `x86-64-v3` AVX2):**
   - Automatic `VramTier` gating (`Small4Gb` <= 4.5 GiB, `Medium6Gb` <= 6.5 GiB, `Standard` > 6.5 GiB untouched).
   - **2 MiB tile heaps + Most-Full Heap Packing (`space.rs`):** shrinks heap granularity from 4 MiB to 2 MiB (overridable via `CLANCY_SPACE_HEAP_MIB=1|2|4`), packs new tiles into the fullest partial heap first, and never resurrects draining empty heaps so sparse heaps return cleanly to WDDM.
   - **Faster stale 4K buffer demotion (`stale.rs`):** demotes unused large non-square targets (such as `3840x2160` startup/UI buffers) to `D3D12_RESIDENCY_PRIORITY_MINIMUM`.
   - **Lazy Depth UAV Twins (`textures.rs`, `layouts.rs`):** allocates depth UAV twin copies only when actually written by shaders, keeping materialized twins at high residency priority.
   - **4 GB / 6 GB streaming and Card Relief margins** (`card.rs`, `limit.rs`, `files.rs`, `files_card.rs`, `render/mod.rs`).

### Real-world telemetry (GTX 1650 SUPER 4 GB)

Measured on **AMD Ryzen 5 7500F + 16 GB DDR5 + NVIDIA GTX 1650 SUPER 4 GB** (3,117 MiB WDDM budget, no Resizable BAR) at `1280x720`, `FSR 3.1 Quality`, `FSR FG 2x`, `2 levels down`, `Series S`:

| Metric | Stock Clancy `3.1.1` (12.8 min) | Clancy for GTX v1 (21.8 min) | Improvement |
|---|---|---|---|
| **VRAM on card (avg / p95)** | 4,130 / 4,687 MiB | **3,645 / 4,153 MiB** | **-485 MiB avg / -534 MiB p95** |
| **Windows eviction `MOVED OUT` (avg / p95)** | 850 / 1,333 MiB | **594 / 913 MiB** | **-256 MiB avg / -420 MiB p95** |
| **Stutters (`long frames / min`)** | 36.2 / min | **20.9 / min** | **-42% fewer stutters** |
| **Frame time spikes (`p95 max`)** | 103.7 ms | **87.4 ms** | **-16.3 ms** |
| **Minimum FPS (base / with FG 2x)** | 11.8 / 24 fps | **14.4 / 27 fps** | **+22% higher lows** |
| **Peak FPS (base / with FG 2x)** | 26.5 / 54 fps | **29.1 / 59 fps** | **+10% higher peaks** |
| **Stale buffers demoted (`go first`)** | 54 MiB med | **331 MiB med** | **6x more dead VRAM demoted** |

*The `v3.1.2` release adds Most-Full Heap Packing, non-ReBAR VRAM frame-data mirroring, UAV residency protection, Fat LTO, and AVX2 (`x86-64-v3`) on top of the measured v1 build.*

### Hardware compatibility & recommended presets

| GPU Family | Status / Tier | Recommended Preset |
|---|---|---|
| **GTX 1650 / 1650 SUPER (4 GB)** | Supported (`Small4Gb`) | `1280x720`, `FSR 3.1 Quality`, `FSR/XeSS FG 2x`, `2 levels down`, `Series S`, `30 FPS` (or `25`), `HDR/RT off` |
| **GTX 1660 / 1660 SUPER / 1660 Ti (6 GB)** | Supported (`Medium6Gb`) | `1920x1080`, `FSR 3.1 Balanced`, `FSR/XeSS FG 2x`, `2 levels down`, `Series S`, `30 FPS` (or `25`), `HDR/RT off` |
| **RTX 20/30/40/50, RX 6000+, Intel Arc** | Supported (`Standard`) | Untouched upstream behavior |
| **GTX 10xx (Pascal) and older** | Not supported | Hardware limit (no Mesh Shaders / Enhanced Barriers) |

- **CPU:** Any 64-bit x86 CPU with AVX2 (`x86-64-v3`: Intel 4th-gen+ / AMD Ryzen 1000-9000).
- **Memory:** 16 GB RAM + Windows page file >= 32 GB (40 GB+ combined commit).

### Install and play

#### Option A: Fresh install
1. Download **`Clancy-3.1.2.zip`** from [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest) and extract to a clean SSD folder (e.g. `C:\Games\Clancy-GTX`).
2. **NVIDIA required step (once):** Right-click **`nvidia-shader-heap.cmd`** > **Run as administrator**. Raises the driver shader heap to 2048 MB and prevents `Device Lost (0x887A0005)` crashes.
3. Open **`Clancy Launcher.exe`**. On first launch, allow it to download and verify the **DirectX 12 Agility SDK** (Microsoft) and **AMD FSR** (optional: **Intel XeSS** for XeSS Frame Generation).
4. On **Home**, select your game folder (`game_scarlett_master.exe`), click **Apply GTX 4 GB** or **Apply GTX 6 GB** if desired, and click **PLAY**.
   - First run prepares `render.pack` and compiles shaders once (10-30 minutes). Subsequent launches open in seconds.

#### Option B: Upgrade an existing Clancy `3.1.1` / `3.1.2` install (keeps shaders and saves)
1. Download **`Clancy-for-GTX-3.1.2-Patch.zip`** from [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest).
2. Extract directly over your Clancy folder (replaces `Clancy Launcher.exe` and `bin\native\clancy_native.dll`).
3. Open **`Clancy Launcher.exe`** and click **PLAY** — your `render.pack`, compiled pipelines, and saves are preserved.

### Building from source

Requires Rust (`1.98.1`, see `rust-toolchain.toml`) and MSVC build tools on Windows:

```powershell
# Build Clancy Launcher (Fat LTO)
cargo build --release -p clancy-launcher

# Build clancy_native.dll (Fat LTO + AVX2 / x86-64-v3)
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
cargo build --manifest-path native/Cargo.toml --release -p clancy-native --lib
```

### License

Licensed under **GPL-3.0-or-later**, matching upstream [ka1qux/clancy-larp](https://github.com/ka1qux/clancy-larp). See [LICENSE](LICENSE) and [NOTICE](NOTICE).
