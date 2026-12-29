# Clancy for GTX

**[Português (PT-BR)](#português-pt-br) | [English](#english)**

Fork focado em desempenho do [Clancy (`ka1qux/clancy-larp`)](https://github.com/ka1qux/clancy-larp) (versão **`v3.1.5`**) com suporte em 1 clique, **Turing Hardware VRS Tier 2**, **compactação ao vivo de VRAM**, **shader GI rápido sem Ray Tracing**, telemetria **`[GTX-DIAG]`** e otimizações exclusivas para placas **NVIDIA GeForce GTX série 16 (4 GB e 6 GB)** — mantendo placas de 8 GB+ no comportamento original do projeto.

> **Aviso legal / Disclaimer:** Nenhum arquivo, código ou asset do jogo está incluído neste repositório nem nos releases. Você precisa fornecer a sua própria cópia do jogo de Xbox Series (a pasta que contém `game_scarlett_master.exe`). / *No game files, code, or assets are included in this repository or its releases. You must supply your own copy of the Xbox Series title.*

> **Créditos e Licença (GPL-3.0-or-later):** Baseado em [ka1qux/clancy-larp](https://github.com/ka1qux/clancy-larp), no motor Clancy Native (`Darner` e colaboradores) e em melhorias de VRAM/estabilidade portadas de [RecompDev/Tequila](https://github.com/RecompDev/Tequila) (PRs `#347`, `#352` e `#370`). Todos os avisos e licenças originais estão preservados em [LICENSE](LICENSE), [NOTICE](NOTICE) e [native/NOTICE.md](native/NOTICE.md).

---

## Português (PT-BR)

### Por que este fork existe

O Clancy original bloqueia artificialmente todas as placas GeForce GTX no launcher e calibra o renderizador D3D12 nativo para placas com 8 GB ou mais de VRAM. Porém, as placas **NVIDIA Turing GTX série 16** (GTX 1650 / 1650 SUPER de 4 GB e GTX 1660 / 1660 SUPER / 1660 Ti de 6 GB) possuem suporte de hardware completo a todos os recursos exigidos pelo DirectX 12 (Shader Model 6.6, Mesh Shaders, Resource Binding Tier 3, Tiled Resources Tier 2, Enhanced Barriers e **Variable Rate Shading Tier 2**) — faltando apenas Ray Tracing em hardware (DXR), que o motor nativo desativa automaticamente.

O **Clancy for GTX** desbloqueia as GTX Turing direto no launcher, oferece presets de 1 clique (incluindo **GTX 4 GB 720p**, **GTX 4 GB 1080p Desempenho** e **GTX 6 GB 1080p**) e aplica otimizações inéditas de VRAM, CPU e GPU na `clancy_native.dll` sem exigir recompilação do `render.pack`.

### Novidades da versão `v3.1.5`

#### Ganhos inéditos de GPU em milissegundos (sem recompilar `render.pack`)
1. **Turing Hardware VRS Tier 1/2 (`render/vrs.rs` + `recorder.rs`):**
   - Ativa `RSSetShadingRate` em hardware nas GPUs Turing+ (GTX 16xx/RTX) **exclusivamente** nos passes principais de G-buffer 3D (3 ou mais render targets de cor + profundidade, single-sample, >= 640x360).
   - **HUD, textos, menus, minimapa, sombras, prepass de profundidade, espelhos e pós-processamento ficam sempre em `1x1` nativo** — zero perda de nitidez na interface!
   - Configurável diretamente no launcher em **Gráficos > Qualidade > Variable Rate Shading (VRS)** ou via `CLANCY_GTX_VRS=off|balanced|performance` (`balanced` = `2x1` padrão em 4 GB; `performance` = `2x2` no preset 1080p; `off` padrão em 6 GB+).
2. **Shader GI temporal rápido sem Ray Tracing (`34fb51b8a0312e82.nort` via `render/renewed.rs`):**
   - Substituição em tempo de execução (zero rebuild de `render.pack`) para placas sem DXR 1.1: elimina buscas de iluminação difusa descartadas logo em seguida pelo `estimate_raise` (incluindo até 25 gathers de `light_nearby`, 24 loads de `light_round` e reprojeção temporal difusa em pixels opacos sem especular), preservando 100% exatos profundidade linear, normais, especular, translucidez e half-res.
   - **Medido ao vivo na GTX 1650 SUPER (1080p):** **`5,34 ms -> 3,97 ms`** (**-1,37 ms / 25,6% mais rápido** no mesmo passe; desativável com `CLANCY_GTX_FAST_GI=0`).
3. **Eliminação de 4 passes mortos de sombra RT (`light.rs`):**
   - Quando não há hardware DXR (`!rays`), desativa também os 4 passes de sombra RT distantes (`DISTANT`) que rodavam desperdiçando tempo de GPU sem TLAS (`CLANCY_GTX_SKIP_DEAD_RT=0` desativa).
4. **Iluminação indireta `estimate.hlsl` em `groupshared` + SSAO otimizado:**
   - Reescreve o loop N-body `light_at` (`gather` / `gather_more`) usando memória compartilhada em tiles (`TILE=64`, até 32x menos leituras globais de VRAM) e reduz `raise` SSAO de 12 pares `sin/cos` + 24 `sqrt` para 1 único `sincos` + matriz de rotação dourada + `rsqrt` em 8 amostras.

#### Otimizações de VRAM, CPU e estabilidade
5. **Direct Tail para non-ReBAR (`space.rs` — portado do Tequila PR `#347`):**
   - Em placas de 4 GB sem `frames_on_card`, elimina a cópia redundante RAM->RAM de ~100 MiB (economizando **100 MiB de memória**, ~4,4 GB/300 quadros de memcpy e ~1,85 ms/quadro de CPU; `CLANCY_SPACE_DIRECT_TAIL=0` desativa).
6. **Compactação ao vivo de heaps fragmentados (`space.rs` + `mapper.rs` + `carry.rs`):**
   - Em placas de 4/6 GB sem Resizable BAR, quando há muitos heaps com menos de 50% de uso (>= 128 MiB livres em 4 GB / >= 256 MiB em 6 GB), move tiles vivos dos heaps mais vazios para buracos já livres de heaps mais cheios via `CopyBufferRegion` durante um instante ocioso no fim do quadro e devolve os heaps vazios imediatamente ao WDDM (preservando todos os aliases de janela, seam, short e `on_twelve`; `CLANCY_SPACE_COMPACT=0` desativa).
7. **Reclamação física de render targets sobrescritos (`textures.rs` + `views.rs` + `stale.rs`):**
   - Libera fisicamente da VRAM render targets já comprovadamente sobrescritos pelo motor do console (`stale::overwritten`) e registra novamente os slots persistentes no `views.unborn` para religação automática caso voltem a ser usados (`CLANCY_GTX_RELEASE_STALE_RT=0` desativa).
8. **Detecção real de evicção de VRAM Dedicated+Shared (`strayed.rs` + `card.rs` — Tequila PR `#352`) e correção de DoF (`effects.rs` — Tequila PR `#370`):**
   - Detecta vazamento de VRAM mesmo quando o orçamento nunca ficou formalmente curto e evita falsos positivos em APUs com carveout na BIOS; restaura profundidade de campo uma única vez sem sobrescrever todo quadro.
9. **Launcher atualizado com 3 presets de 1 clique (`Clancy Launcher.exe`):**
   - **Aplicar GTX 4 GB** (`720p`, FSR Qualidade, FG 2x, VRS Automático 2x1), **Aplicar GTX 4 GB (1080p)** (`1080p`, FSR Desempenho, FG 2x, VRS Desempenho 2x2 + ajustes leves do RAGE 9) e **Aplicar GTX 6 GB** (`1080p`, FSR Equilibrado, FG 2x).
   - Telemetria `[GTX-DIAG]` expandida com `vrs=...`, `compact=...MiB` e `reclaimed=...MiB`.

### Resultados medidos na prática (GTX 1650 SUPER 4 GB)

Testado em **AMD Ryzen 5 7500F + 16 GB DDR5 + NVIDIA GTX 1650 SUPER 4 GB** (orçamento WDDM ~3.140 MiB, sem Resizable BAR):

| Métrica | Clancy Original `3.1.1` | Clancy for GTX `v3.1.2` | Clancy for GTX `v3.1.4` (88 min) | Destaque `v3.1.5` |
|---|---|---|---|---|
| **VRAM na placa (média / p95)** | 4.130 / 4.687 MiB | 3.579 / 4.049 MiB | **3.524 / 3.912 MiB** | **+Compactação ao vivo + RT reclaim** |
| **VRAM despejada (`MOVED OUT`)** | 850 / 1.333 MiB | 0 med / 57 avg | **0 MiB med / 160 MiB avg** | **PR #352 + Direct Tail (-100 MiB)** |
| **G-buffer 3D / Shader GI** | 13,6 ms / full GI | 13,6 ms / full GI | **3,8 ms** (proteção GDDR6) | **VRS 2x1/2x2 + GI -25,6% (-1,37 ms)** |
| **Travamentos (`long frames/min`)** | 36,2 / min | 35,0 / min | **16,1 / min** | **-56% vs original + Direct Tail** |
| **FPS médio (com FG 2x)** | ~36–40 fps | ~42 fps | **49,7 fps** (720p Qualidade) | **Mais margem para 720p e 1080p** |

### Compatibilidade e presets recomendados

| Placa de vídeo | Status / Perfil | Preset recomendado |
|---|---|---|
| **GTX 1650 / 1650 SUPER (4 GB)** | Suportada (`Small4Gb`) | **720p:** `1280x720`, `FSR 3.1 Qualidade`, `FG 2x`, `VRS Automático (2x1)` · **1080p:** `1920x1080`, `FSR 3.1 Desempenho`, `FG 2x`, `VRS Desempenho (2x2)` |
| **GTX 1660 / 1660 SUPER / 1660 Ti (6 GB)** | Suportada (`Medium6Gb`) | `1920x1080`, `FSR 3.1 Equilibrado`, `FSR/XeSS FG 2x`, `2 níveis abaixo`, `Series S`, `30 FPS`, `HDR/RT off` (`VRS` opcional) |
| **RTX 20/30/40/50, RX 6000+, Intel Arc** | Suportada (`Standard`) | Comportamento original preservado |
| **GTX 10xx (Pascal) e anteriores** | Não suportada | Limite de hardware (sem Mesh Shaders / Enhanced Barriers) |

- **Processador:** qualquer CPU x86-64 com AVX2 (`x86-64-v3`: Intel 4ª geração+ / AMD Ryzen 1000–9000).
- **Memória:** 16 GB de RAM + arquivo de paginação do Windows de 32 GB ou mais (40 GB+ combinados).

### Como instalar e jogar

#### Opção A: Instalação limpa do zero (ideal para enviar a amigos)
1. Baixe **`Clancy-3.1.5.zip`** em [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest) e extraia em uma pasta limpa no SSD (ex.: `C:\Jogos\Clancy-GTX`).
2. **Obrigatório em placas NVIDIA (uma única vez):** clique com o botão direito em **`nvidia-shader-heap.cmd`** > **Executar como administrador**. Isso aumenta o heap de shaders do driver para 2048 MB e evita crashes `Device Lost (0x887A0005)`.
3. Abra **`Clancy Launcher.exe`**. Na primeira abertura, clique em **Sim** para baixar e verificar o **DirectX 12 Agility SDK** (Microsoft) e o **AMD FSR** (opcional: **Intel XeSS** para XeSS Frame Generation).
4. Em **Início**, selecione a pasta do seu jogo (`game_scarlett_master.exe`), escolha seu preset em **Gráficos** (**Aplicar GTX 4 GB**, **Aplicar GTX 4 GB (1080p)** ou **Aplicar GTX 6 GB**) e aperte **JOGAR**.
   - A primeira execução prepara o `render.pack` e compila os shaders uma única vez (10 a 30 minutos). Depois disso, o jogo abre em segundos.

#### Opção B: Atualizar quem já tem Clancy `3.1.x` (mantém shaders e saves)
1. Baixe **`Clancy-for-GTX-3.1.5-Patch.zip`** em [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest).
2. Extraia por cima da sua pasta atual do Clancy (substitui `Clancy Launcher.exe`, `bin\native\clancy_native.dll` e `VERSION`).
3. Abra **`Clancy Launcher.exe`** e clique em **JOGAR** — seu `render.pack`, pipelines compilados e saves são preservados sem recompilar tudo!

### Variáveis avançadas (Clancy for GTX `v3.1.5`)
- `CLANCY_GTX_VRS=off|balanced|performance` — controla o Hardware VRS em GPUs Turing+ (também disponível na interface do launcher).
- `CLANCY_GTX_FAST_GI=0` — restaura o shader `34fb51b8a0312e82` completo do pack em GPUs sem DXR.
- `CLANCY_GTX_SKIP_DEAD_RT=0` — mantém os 4 passes de sombra RT distantes mesmo sem DXR.
- `CLANCY_SPACE_DIRECT_TAIL=0` — restaura a cópia RAM->RAM da cauda do frame heap sem ReBAR.
- `CLANCY_SPACE_COMPACT=0` — desativa a compactação ao vivo de heaps fragmentados em 4/6 GB.
- `CLANCY_GTX_RELEASE_STALE_RT=0` — desativa a liberação física de render targets sobrescritos.
- `CLANCY_DSTORAGE_CACHE_GB=6` — limita o cache de texturas no SSD (útil para SSDs com pouco espaço).

---

## English

### Why this fork exists

Upstream Clancy blocks all GeForce GTX GPUs in the launcher and tunes its native D3D12 renderer for cards with 8 GB+ of VRAM. However, **NVIDIA Turing GTX 16-series cards** (GTX 1650 / 1650 SUPER 4 GB and GTX 1660 / 1660 SUPER / 1660 Ti 6 GB) support every required hardware DirectX 12 feature (Shader Model 6.6, Mesh Shaders, Resource Binding Tier 3, Tiled Resources Tier 2, Enhanced Barriers, and **Variable Rate Shading Tier 2**) — they only lack hardware ray tracing (DXR), which the native engine disables automatically.

**Clancy for GTX** unlocks Turing GTX GPUs in the launcher, provides 1-click presets (**GTX 4 GB 720p**, **GTX 4 GB 1080p Performance**, and **GTX 6 GB 1080p**), and delivers original GPU, CPU, and VRAM optimizations in `clancy_native.dll` with zero `render.pack` rebuilds — while keeping 8 GB+ cards on untouched upstream behavior.

### What is new in `v3.1.5`

#### Original GPU millisecond savings (zero `render.pack` rebuild)
1. **Turing Hardware VRS Tier 1/2 (`render/vrs.rs` + `recorder.rs`):**
   - Applies per-draw `RSSetShadingRate` (`2x1` Balanced or `2x2` Performance) strictly on main 3D deferred G-buffer passes (3+ colour RTs + depth, single-sample, >= 640x360).
   - **HUD, UI, text, menus, shadows, depth prepass, mirrors, and post-processing always stay at full `1x1` resolution.**
   - Configurable directly in **Graphics > Quality > Hardware Variable Rate Shading (VRS)** or via `CLANCY_GTX_VRS=off|balanced|performance`.
2. **Runtime no-RT fast GI shader (`34fb51b8a0312e82.nort` via `render/renewed.rs`):**
   - Drops into existing `render.pack` installs with identical `PSV0` bindings: eliminates wasted diffuse temporal history / `light_nearby` (25 gathers) / `light_round` (24 loads) work that `estimate_raise` immediately overwrites when hardware rays are off, while keeping 100% exact linear depth, normals, specular, translucency, and half-res outputs.
   - **Measured on live GTX 1650 SUPER (1080p):** **`5.34 ms -> 3.97 ms`** (**-1.37 ms / 25.6% faster**; disable with `CLANCY_GTX_FAST_GI=0`).
3. **Skip 4 dead distant RT shadow passes when `!rays` (`light.rs`):**
   - Skips dead `DISTANT` ray-traced shadow passes on non-DXR cards (`CLANCY_GTX_SKIP_DEAD_RT=0` disables).
4. **`groupshared` N-body tiling + optimized SSAO in `shaders/estimate.hlsl`:**
   - Tiles `light_at` (`TILE=64`, up to 32x fewer global VRAM reads) and replaces 12 `sin/cos` + 24 `sqrt` calls in `raise` SSAO with 1 `sincos` + golden-angle rotation matrix + `rsqrt`.

#### VRAM, CPU, and stability upgrades
5. **Direct Tail for non-ReBAR GPUs (`space.rs` — ported from Tequila PR `#347`):** eliminates redundant ~100 MiB RAM-to-RAM tail copies (~4.4 GB/300f memcpy, ~1.85 ms/frame CPU saved; `CLANCY_SPACE_DIRECT_TAIL=0` disables).
6. **Live sparse-heap tile compaction (`space.rs` + `mapper.rs` + `carry.rs`):** relocates live tiles out of sparse (<50%) 2 MiB heaps during brief GPU-idle frame-end windows via `CopyBufferRegion`, preserving all window/seam/short/12-byte aliases and returning empty heaps straight to WDDM (`CLANCY_SPACE_COMPACT=0` disables).
7. **Physical reclamation of console-overwritten stale RTs (`textures.rs` + `views.rs` + `stale.rs`):** physically frees confirmed console-overwritten RTs back to WDDM with automatic `views.unborn` rebinding (`CLANCY_GTX_RELEASE_STALE_RT=0` disables).
8. **Dedicated+Shared VRAM eviction detection (`strayed.rs` + `card.rs` — Tequila PR `#352`) & DoF restore fix (`effects.rs` — Tequila PR `#370`).**
9. **Updated Launcher (`Clancy Launcher.exe`):** adds VRS selector, 3rd 1-click **Apply GTX 4 GB (1080p)** preset, and extended `[GTX-DIAG]` telemetry (`vrs`, `compact`, `reclaimed`).

### Install and play

#### Option A: Fresh install
1. Download **`Clancy-3.1.5.zip`** from [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest) and extract to a clean SSD folder (e.g. `C:\Games\Clancy-GTX`).
2. **NVIDIA required step (once):** Right-click **`nvidia-shader-heap.cmd`** > **Run as administrator** (raises the driver shader heap to 2048 MB and prevents `Device Lost 0x887A0005`).
3. Open **`Clancy Launcher.exe`**, allow DirectX 12 Agility SDK + AMD FSR (+ optional Intel XeSS) download, select your game folder (`game_scarlett_master.exe`), choose your preset in **Graphics** (**Apply GTX 4 GB**, **Apply GTX 4 GB (1080p)**, or **Apply GTX 6 GB**), and press **PLAY**.

#### Option B: Upgrade an existing Clancy `3.1.x` install (keeps shaders and saves)
1. Download **`Clancy-for-GTX-3.1.5-Patch.zip`** from [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest).
2. Extract directly over your Clancy folder and click **PLAY** — your `render.pack`, compiled pipelines, and saves are preserved.

### Building from source

Requires Rust (`1.98.1`, see `rust-toolchain.toml`) and MSVC build tools on Windows:

```powershell
# Build Clancy Launcher (Fat LTO)
cargo build --release -p clancy-launcher

# Build clancy_native.dll + clancy-native.exe (Fat LTO + AVX2 / x86-64-v3)
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
cargo build --manifest-path native/Cargo.toml --release -p clancy-native
```

### License

Licensed under **GPL-3.0-or-later**, matching upstream [ka1qux/clancy-larp](https://github.com/ka1qux/clancy-larp). See [LICENSE](LICENSE) and [NOTICE](NOTICE).
