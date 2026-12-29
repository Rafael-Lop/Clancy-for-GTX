# Clancy for GTX

**[Português (PT-BR)](#português-pt-br) | [English](#english)**

Fork focado em desempenho do [Clancy (`ka1qux/clancy-larp`)](https://github.com/ka1qux/clancy-larp) (versão **`v3.1.7`**) com suporte em 1 clique, **VRS Tier 2 Adaptativo por Conteúdo (`RSSetShadingRateImage`)**, **Async Compute Turing**, **3 shaders GI rápidos sem Ray Tracing**, **promoção de render targets quentes em VRAM (`v3.1.6`)**, **`MEM_WRITE_WATCH` (`v3.1.7`)** e **8 proteções extras contra crash do motor** para placas **NVIDIA GeForce GTX série 16 (4 GB e 6 GB)** — mantendo placas de 8 GB+ no comportamento original do projeto.

> **Aviso legal / Disclaimer:** Nenhum arquivo, código ou asset do jogo está incluído neste repositório nem nos releases. Você precisa fornecer a sua própria cópia do jogo de Xbox Series (a pasta que contém `game_scarlett_master.exe`). / *No game files, code, or assets are included in this repository or its releases. You must supply your own copy of the Xbox Series title.*

> **Créditos e Licença (GPL-3.0-or-later):** Baseado em [ka1qux/clancy-larp](https://github.com/ka1qux/clancy-larp) (`v3.1.7`), no motor Clancy Native (`Darner` e colaboradores) e em melhorias de VRAM/estabilidade/qualidade portadas de [RecompDev/Tequila](https://github.com/RecompDev/Tequila) (PRs `#339`, `#347`, `#352`, `#359`, `#370` e `ef01cace`). Todos os avisos e licenças originais estão preservados em [LICENSE](LICENSE), [NOTICE](NOTICE) e [native/NOTICE.md](native/NOTICE.md).

---

## Português (PT-BR)

### Por que este fork existe

O Clancy original bloqueia artificialmente todas as placas GeForce GTX no launcher e calibra o renderizador D3D12 nativo para placas com 8 GB ou mais de VRAM. Porém, as placas **NVIDIA Turing GTX série 16** (GTX 1650 / 1650 SUPER de 4 GB e GTX 1660 / 1660 SUPER / 1660 Ti de 6 GB) possuem suporte de hardware completo a todos os recursos exigidos pelo DirectX 12 (Shader Model 6.6, Mesh Shaders, Resource Binding Tier 3, Tiled Resources Tier 2, Enhanced Barriers, **Variable Rate Shading Tier 2** e **Async Compute**) — faltando apenas Ray Tracing em hardware (DXR), que o motor nativo desativa automaticamente.

O **Clancy for GTX** desbloqueia as GTX Turing direto no launcher, oferece 4 presets de 1 clique (**GTX 4 GB 720p**, **GTX 4 GB 936p Qualidade**, **GTX 4 GB 1080p** e **GTX 6 GB 1080p**) e aplica otimizações inéditas de VRAM, CPU e GPU na `clancy_native.dll` sem exigir recompilação do `render.pack`.

### Novidades da versão `v3.1.7`

#### Sem perda visual: fim do celular borrado, queda de FPS por VRAM e Async Compute ligado
1. **Turing VRS Tier 2 Adaptativo por Conteúdo (`render/vrs.rs` + `shaders/vrs_classify.hlsl`):**
   - Substitui o VRS uniforme `2x2` (que borrou o celular e textos 3D em 1080p na `v3.1.5`) por um **Shading Rate Image (`R8_UINT`, `16x16` px/tile)** computado em ~0,04 ms por quadro a partir de contraste perceptual em espaço `log2` (luminância + croma) e vetores de movimento sanitizados.
   - **Celular, textos 3D, placas, rostos e bordas de alto contraste ficam sempre em `1x1` nativo cristalino**, enquanto céu, asfalto, paredes lisas e áreas planas recebem `2x1`, `1x2` ou `2x2` direcionais.
   - Configurável no launcher em **Gráficos > Qualidade > VRS em hardware Adaptativo (Tier 2)** ou via `CLANCY_GTX_VRS=off|adaptive|performance|2x1|2x2`.
2. **Clancy upstream `v3.1.5` + `v3.1.6` + `v3.1.7` integrado com nossa gestão unificada de VRAM:**
   - **Recuperação de queda permanente de FPS (`v3.1.6` `a76a27fa`):** separa texturas em quentes (últimos 180 quadros em 4 GB / 300 em 6 GB+) vs frias, rebaixa a prioridade WDDM (`LOW`) de todas as frias, promove os Render Targets quentes de volta à GDDR6 (`HIGH`) mesmo acima do orçamento e marca RTs de UI em 4K (`3840x2160`) como stale — eliminando o despejo do G-buffer ativo para RAM que derrubava o FPS em `1664x936` e `1080p`.
   - **Snapshots de textura em blocos de 4 MiB (`v3.1.6` `128f7a70`):** reduz em 59%–69% o desperdício de VRAM dos snapshots de streaming.
   - **`MEM_WRITE_WATCH` (`v3.1.7` `2ab16e27`):** usa `GetWriteWatch` do Windows para copiar apenas páginas de 4 KiB realmente modificadas dos dados persistentes de quadro (alívio forte de CPU/PCIe especialmente na GTX 1660 6 GB sem ReBAR).
   - **Janela idle unificada + cooldown de 60 s (`hooks.rs` + `space.rs`):** une liberação de RTs sobrescritos, compactação de heaps `space` e promoção de RTs quentes em uma única pausa breve, eliminando engasgos repetidos de 80–120 ms.
   - **Correções extras do upstream:** fix de tatuagens/decorações de personagens (`45a05dbc`), hotkeys F1/F10/câmera remapeáveis com suporte a TrueKeys (`2c8ac9af` + `ed4944e7`) e fix RX 7000 `by_depth` (`656046a1`).
3. **Async Compute Turing ativado nos presets GTX (`engine.rs` + `system.rs`):**
   - Mantém as 5 threads nativas de gravação (`CLANCY_SUBRENDER_WORKERS=5`) junto com `async_compute_enabled = on`, acordando a fila de Computação Assíncrona do RAGE 9 para sobrepor compute shaders puros de buffer em paralelo com o G-buffer e sombras em placas limitadas por GPU.
4. **3 Shaders GI rápidos sem Ray Tracing (`render/renewed.rs` — zero rebuild de `render.pack`):**
   - Além do **`34fb51b8a0312e82.nort`** (-25,6% / -1,37 ms @ 1080p), a `v3.1.7` otimiza também os dois samplers de probe GI executados todo quadro (**`2dc364df5d3278b8.nort`**, -58,5% menor, e **`940c2635dc1312f4.nort`**, -62,2% menor), removendo avaliações difusas L2 SH, heightfield tint, sky fallback e reservoir top-4 descartados pelo `estimate_raise`, preservando 100% exatos `outMeta`, `outSpec1/2` e `outHalf` (`CLANCY_GTX_FAST_GI=0` desativa).
   - Libera fast-FP nos 32 shaders volumétricos (`8bbcbda6008eaa37` etc.) para NVIDIA no compilador de pack (`EXACT` restrito a AMD).
5. **Melhorias portadas do Tequila (`PR #339`, `PR #359`, `ef01cace`):**
   - **8 proteções extras contra crash do motor (`PR #339`):** `event_pool`, `vehicle_lod_distances`, `interior_bounds`, `entity_components`, `page_transitions`, `model_check`, `kind_lookup` e `addon_records` (todas com verificação de bytes antes do patch; `CLANCY_NATIVE_GAME_GUARDS=0` desativa).
   - **Vetores de movimento sanitizados para Frame Generation (`dlss.rs` + `generate.rs`):** FSR FG, XeSS FG e DLSS FG agora recebem vetores sem NaN/Inf, reduzindo artefatos e fantasmas em texto/movimento.
   - **Cabos e fios limpos sob FSR/XeSS/DLSS (`PR #359`):** regra de shader integrada ao `clancy-native-shader` para futuros packs.
6. **4 presets de 1 clique no Launcher (`Clancy Launcher.exe`):**
   - **Aplicar GTX 4 GB (720p)** (máximo FPS), **Aplicar GTX 4 GB (936p)** (`1664x936` FSR Qualidade — equilíbrio de ouro entre nitidez e fluidez), **Aplicar GTX 4 GB (1080p)** (Full HD com VRS Adaptativo nítido em textos) e **Aplicar GTX 6 GB (1080p)** — todos preservando ajustes leves de GPU do RAGE 9 e Async Compute ligado.

### Compatibilidade e presets recomendados

| Placa de vídeo | Status / Perfil | Preset recomendado |
|---|---|---|
| **GTX 1650 / 1650 SUPER (4 GB)** | Suportada (`Small4Gb`) | **Fluido:** `1280x720` FSR Qualidade · **Nítido:** `1664x936` FSR Qualidade · **Full HD:** `1920x1080` FSR Desempenho — todos com `FG 2x`, `VRS Adaptativo Tier 2`, `Async Compute ON` |
| **GTX 1660 / 1660 SUPER / 1660 Ti (6 GB)** | Suportada (`Medium6Gb`) | `1920x1080`, `FSR 3.1 Equilibrado`, `FSR/XeSS FG 2x`, `Async Compute ON`, `2 níveis abaixo`, `Series S`, `30 FPS`, `HDR/RT off` (`VRS Adaptativo` opcional) |
| **RTX 20/30/40/50, RX 6000+, Intel Arc** | Suportada (`Standard`) | Comportamento original preservado |
| **GTX 10xx (Pascal) e anteriores** | Não suportada | Limite de hardware (sem Mesh Shaders / Enhanced Barriers) |

- **Processador:** qualquer CPU x86-64 com AVX2 (`x86-64-v3`: Intel 4ª geração+ / AMD Ryzen 1000–9000).
- **Memória:** 16 GB de RAM + arquivo de paginação do Windows de 32 GB ou mais (40 GB+ combinados).

### Como instalar e jogar

#### Opção A: Instalação limpa do zero (ideal para enviar a amigos)
1. Baixe **`Clancy-3.1.7.zip`** em [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest) e extraia em uma pasta limpa no SSD (ex.: `C:\Jogos\Clancy-GTX`).
2. **Obrigatório em placas NVIDIA (uma única vez):** clique com o botão direito em **`nvidia-shader-heap.cmd`** > **Executar como administrador**. Isso aumenta o heap de shaders do driver para 2048 MB e evita crashes `Device Lost (0x887A0005)`.
3. Abra **`Clancy Launcher.exe`**. Na primeira abertura, clique em **Sim** para baixar e verificar o **DirectX 12 Agility SDK** (Microsoft) e o **AMD FSR** (opcional: **Intel XeSS** para XeSS Frame Generation).
4. Em **Início**, selecione a pasta do seu jogo (`game_scarlett_master.exe`), escolha seu preset em **Gráficos** (**Aplicar GTX 4 GB (720p)**, **Aplicar GTX 4 GB (936p)**, **Aplicar GTX 4 GB (1080p)** ou **Aplicar GTX 6 GB (1080p)**) e aperte **JOGAR**.
   - A primeira execução prepara o `render.pack` e compila os shaders uma única vez (10 a 30 minutos). Depois disso, o jogo abre em segundos.

#### Opção B: Atualizar quem já tem Clancy `3.1.x` (mantém shaders e saves)
1. Baixe **`Clancy-for-GTX-3.1.7-Patch.zip`** em [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest).
2. Extraia por cima da sua pasta atual do Clancy (substitui `Clancy Launcher.exe`, `bin\native\clancy_native.dll`, `bin\native\clancy-native.exe` e `VERSION`).
3. Abra **`Clancy Launcher.exe`**, aplique o preset desejado em **Gráficos** e clique em **JOGAR** — seu `render.pack`, pipelines compilados e saves são preservados (apenas os 2 shaders novos compilam em segundos)!

### Variáveis avançadas (Clancy for GTX `v3.1.7`)
- `CLANCY_GTX_VRS=off|adaptive|performance|2x1|2x2` — controla o Hardware VRS Tier 2/1 (também disponível na interface do launcher).
- `CLANCY_SUBRENDER_WORKERS=5` — mantém 5 threads de gravação para ativar Async Compute (configurado automaticamente pelo toggle do launcher).
- `CLANCY_GTX_FAST_GI=0` — restaura os 3 shaders GI completos do pack (`34fb51b8`, `2dc364df`, `940c2635`).
- `CLANCY_GTX_SKIP_DEAD_RT=0` — mantém os 4 passes de sombra RT distantes mesmo sem DXR.
- `CLANCY_WRITE_WATCH=0` — desativa `MEM_WRITE_WATCH` nos dados persistentes de quadro.
- `CLANCY_NATIVE_GAME_GUARDS=0` — desativa as 8 proteções extras contra crash do motor.
- `CLANCY_SPACE_DIRECT_TAIL=0` — restaura a cópia RAM->RAM da cauda do frame heap sem ReBAR.
- `CLANCY_SPACE_COMPACT=0` — desativa a compactação ao vivo de heaps fragmentados em 4/6 GB.
- `CLANCY_GTX_RELEASE_STALE_RT=0` — desativa a liberação física de render targets sobrescritos.
- `CLANCY_DSTORAGE_CACHE_GB=6` — limita o cache de texturas no SSD (útil para SSDs com pouco espaço).

---

## English

### Why this fork exists

Upstream Clancy blocks all GeForce GTX GPUs in the launcher and tunes its native D3D12 renderer for cards with 8 GB+ of VRAM. However, **NVIDIA Turing GTX 16-series cards** (GTX 1650 / 1650 SUPER 4 GB and GTX 1660 / 1660 SUPER / 1660 Ti 6 GB) support every required hardware DirectX 12 feature (Shader Model 6.6, Mesh Shaders, Resource Binding Tier 3, Tiled Resources Tier 2, Enhanced Barriers, **Variable Rate Shading Tier 2**, and **Async Compute**) — they only lack hardware ray tracing (DXR), which the native engine disables automatically.

**Clancy for GTX** unlocks Turing GTX GPUs in the launcher, provides 4 one-click presets (**GTX 4 GB 720p**, **GTX 4 GB 936p Quality**, **GTX 4 GB 1080p**, and **GTX 6 GB 1080p**), and delivers original GPU, CPU, and VRAM optimizations in `clancy_native.dll` with zero `render.pack` rebuilds — while keeping 8 GB+ cards on untouched upstream behavior.

### What is new in `v3.1.7`

1. **Content-Adaptive Hardware VRS Tier 2 (`render/vrs.rs` + `shaders/vrs_classify.hlsl`):**
   - Replaces uniform Tier 1 `2x2` VRS with a per-frame `R8_UINT` Shading Rate Image (`RSSetShadingRateImage`, `16x16` px tiles, ~0.04 ms) using perceptual `log2` luma + chroma gradients and motion vectors.
   - **Phone screen, 3D text, signs, faces, and sharp edges stay crystal-clear at native `1x1`**, while smooth sky, roads, and walls use directional `2x1` / `1x2` or `2x2`.
2. **Full upstream Clancy `v3.1.5` + `v3.1.6` + `v3.1.7` merge + unified VRAM maintenance:**
   - **Hot-RT VRAM residency promotion & cold texture demotion (`a76a27fa`):** fixes permanent FPS collapse when over budget by lowering all cold textures to `LOW` priority, promoting hot render targets back to GDDR6 (`HIGH`), and marking stale 4K UI render targets (`3840x2160`).
   - **4 MiB texture snapshot blocks (`128f7a70`):** cuts texture snapshot VRAM overhead by 59%–69%.
   - **`MEM_WRITE_WATCH` (`2ab16e27`):** copies only dirty 4 KiB pages of lasting frame data via Windows `GetWriteWatch`.
   - **Unified GPU-idle maintenance + 60 s compaction cooldown:** eliminates periodic 80–120 ms compaction pauses while reclaiming RTs and heaps in one pass.
   - Character decoration/tattoo fix (`45a05dbc`), remappable hotkeys with TrueKeys (`2c8ac9af` + `ed4944e7`), and RX 7000 `by_depth` fix (`656046a1`).
3. **Turing Hardware Async Compute enabled in GTX presets:**
   - Keeps the engine's native 5 recording threads (`CLANCY_SUBRENDER_WORKERS=5`) + `async_compute_enabled = on` so RAGE 9's Asynchronous Compute Queue overlaps pure buffer compute with graphics on GPU-bound GTX 16xx cards.
4. **3 runtime no-RT fast GI shaders (`render/renewed.rs`, zero `render.pack` rebuild):**
   - Adds **`2dc364df5d3278b8.nort`** (-58.5% DXIL) and **`940c2635dc1312f4.nort`** (-62.2% DXIL) alongside **`34fb51b8a0312e82.nort`** (-25.6% live GPU time), eliminating dead diffuse L2 SH / heightfield / sky / top-4 reservoir work overwritten by `estimate_raise` while keeping 100% exact metadata, specular probe, and half-res outputs.
   - Restricts the `EXACT` volumetric float workaround in `clancy-native-pack` to AMD GPUs only so NVIDIA packs keep fast-FP enabled.
5. **Tequila stability & quality ports (`PR #339`, `PR #359`, `ef01cace`):**
   - 8 additional byte-verified engine crash guards (`event_pool`, `vehicle_lod_distances`, `interior_bounds`, `entity_components`, `page_transitions`, `model_check`, `kind_lookup`, `addon_records`).
   - NaN/Inf-sanitized motion vectors fed to FSR FG, XeSS FG, and DLSS FG.
   - Clean power cables under FSR/XeSS/DLSS in `clancy-native-shader`.
6. **4 one-click Launcher presets (`720p`, `936p Quality`, `1080p`, and `6 GB 1080p`)** + dedicated Async Compute toggle.

### Install and play

#### Option A: Fresh install
1. Download **`Clancy-3.1.7.zip`** from [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest) and extract to a clean SSD folder (e.g. `C:\Games\Clancy-GTX`).
2. **NVIDIA required step (once):** Right-click **`nvidia-shader-heap.cmd`** > **Run as administrator** (raises the driver shader heap to 2048 MB and prevents `Device Lost 0x887A0005`).
3. Open **`Clancy Launcher.exe`**, allow DirectX 12 Agility SDK + AMD FSR (+ optional Intel XeSS) download, select your game folder (`game_scarlett_master.exe`), choose your preset in **Graphics**, and press **PLAY**.

#### Option B: Upgrade an existing Clancy `3.1.x` install (keeps shaders and saves)
1. Download **`Clancy-for-GTX-3.1.7-Patch.zip`** from [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest).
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
