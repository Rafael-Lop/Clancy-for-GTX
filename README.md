# Clancy for GTX

**[Português (PT-BR)](#português-pt-br) | [English](#english)**

Fork focado em desempenho do [Clancy (`ka1qux/clancy-larp`)](https://github.com/ka1qux/clancy-larp) (base **`v3.1.4`**) com suporte em 1 clique, telemetria avançada **`[GTX-DIAG]`** e otimizações reais de VRAM/PCIe para placas **NVIDIA GeForce GTX série 16 (Turing de 4 GB e 6 GB)** — mantendo placas de 8 GB+ no comportamento original do projeto.

> **Aviso legal / Disclaimer:** Nenhum arquivo, código ou asset do jogo está incluído neste repositório nem nos releases. Você precisa fornecer a sua própria cópia do jogo de Xbox Series (a pasta que contém `game_scarlett_master.exe`). / *No game files, code, or assets are included in this repository or its releases. You must supply your own copy of the Xbox Series title.*

> **Créditos e Licença (GPL-3.0-or-later):** Baseado no projeto [ka1qux/clancy-larp](https://github.com/ka1qux/clancy-larp) e no motor Clancy Native (`Darner` e colaboradores). Todos os avisos e licenças originais estão preservados em [LICENSE](LICENSE), [NOTICE](NOTICE) e [native/NOTICE.md](native/NOTICE.md).

---

## Português (PT-BR)

### Por que este fork existe

O Clancy original bloqueia artificialmente todas as placas GeForce GTX no launcher e calibra o renderizador D3D12 nativo para placas com 8 GB ou mais de VRAM. Porém, as placas **NVIDIA Turing GTX série 16** (GTX 1650 / 1650 SUPER de 4 GB e GTX 1660 / 1660 SUPER / 1660 Ti de 6 GB) possuem suporte de hardware completo aos recursos exigidos pelo DirectX 12 (Shader Model 6.6, Mesh Shaders, Resource Binding Tier 3, Tiled Resources Tier 2 e Enhanced Barriers) — faltando apenas Ray Tracing em hardware (DXR), que o motor nativo desativa automaticamente.

O **Clancy for GTX** desbloqueia as GTX Turing direto no launcher, adiciona painéis de configurações recomendadas dentro da própria interface e aplica otimizações de VRAM e barramento PCIe exclusivas na `clancy_native.dll` para 4 GB e 6 GB.

### Novidades desta versão (`v3.1.4`)

#### Base upstream Clancy `v3.1.3` + `v3.1.4` integrada
- **Cópias parciais de unlock de buffer (`written.rs`):** envia pela PCIe apenas o trecho modificado em cada unlock em vez do buffer inteiro, cortando centenas de gigabytes de tráfego PCIe em placas sem Resizable BAR.
- **Shader de sombra do sol otimizado para NVIDIA (`ab5455fc6abb804f`):** sombras solares mais rápidas diretamente nas GTX série 16.
- **Alívio automático de texturas distantes (`CLANCY_AUTO_TEXTURES`):** suaviza automaticamente a distância dos mipmaps distantes quando a VRAM enche (mantendo objetos próximos nítidos) e recupera gradualmente quando há folga.
- **Pular draws vazios + contadores por thread + recuperação automática de VRAM:** elimina draws ociosos, tira trabalho de snapshot dos locks de textura e recupera texturas ativas se o Windows as despejar.
- **Qualidade de vida:** **Even Frame Pacing** (`by_clock.rs`), limites de **25 e 50 FPS**, bloqueio das Teclas de Aderência (5x Shift), mudo em segundo plano, crossfade mais suave de árvores distantes (10 m), suporte a giroscópio DualSense, exportação de fotos do celular em JPEG e gravação atômica do `launcher.ini`.

#### Otimizações exclusivas do Clancy for GTX (`v3.1.4`)
1. **Correção do gargalo PCIe em 4 GB (`limit.rs` + `space.rs`):**
   - **Proteção de texturas do mundo na GDDR6 (`limit.rs`):** em placas de 4 GB (`Small4Gb`), credita os buffers `stale`/4K já rebaixados para prioridade mínima (`behind`) ao calcular o orçamento de `files`, evitando que o Card Relief despeje 100% (~840 MiB) das texturas ativas do mundo para a RAM via PCIe (o que antes fazia o G-buffer saltar de ~3,9 ms para 13,6 ms).
   - **`frames_on_card` calibrado por VRAM (`space.rs`):** desativado por padrão em **4 GB (`Small4Gb`)** para economizar ~160 MiB de VRAM e cortar 68% das esperas de fila de cópia (ainda ativável com `CLANCY_NATIVE_RENDER_FRAMES_ON_CARD=1`), mantido ligado em **6 GB (`Medium6Gb`)** e **8 GB+**.
2. **Alocador e gerenciamento de VRAM 4 GB / 6 GB (`clancy_native.dll` — Fat LTO + `x86-64-v3` AVX2):**
   - Ativação automática por capacidade (`Small4Gb` <= 4,5 GiB, `Medium6Gb` <= 6,5 GiB, `Standard` > 6,5 GiB intacto).
   - **Heaps de 2 MiB + Most-Full Heap Packing (`space.rs`):** reduz blocos de 4 MiB para 2 MiB (`CLANCY_SPACE_HEAP_MIB=1|2|4`), empacota sempre no heap parcialmente cheio mais lotado e nunca ressuscita heaps vazios esperando para voltar ao Windows.
   - **Demotion rápido de buffers 4K parados (`stale.rs`)** + **Depth UAV Twins sob demanda (`textures.rs`, `layouts.rs`)** com proteção de residência UAV.
   - **Recuperação de auto-texturas (`texture_relief.rs`)** e margens de streaming calibradas para 4 GB e 6 GB.
3. **Telemetria avançada `[GTX-DIAG]` + Profiler GPU de 24 passes (`hooks.rs` + `clock.rs`):**
   - Emite a cada ~15 s uma linha compacta **`[GTX-DIAG]`** no `logs\native.log` com toda a radiografia de VRAM (`used/budget/moved/shared/behind/left_files`), `space` (`live/heaps/empty/half/mirror`), `textures`, `files_card/files_beside` e `auto_tex`.
   - Amostragem automática de **24 passes/shaders de GPU** a cada ~90 s no `clock.rs` (2x mais frequente e 50% mais detalhada em placas de 4/6 GB, sem impacto nos quadros normais).
4. **Launcher desbloqueado e guiado (`Clancy Launcher.exe`):**
   - Desbloqueio das GTX 16xx em 1 clique (mantendo bloqueio real de hardware em GTX 10xx Pascal).
   - Painel **Recomendado para GTX 16xx (4 GB e 6 GB)** nas abas **Início** e **Gráficos** com botões de 1 clique (**Aplicar GTX 4 GB** / **Aplicar GTX 6 GB**).
   - **FSR 3.1 + FSR FG 2x + XeSS FG 2x** liberados na GTX + opção extra `3 níveis abaixo` + atualizações na série `3.1.x` preservando shaders e saves.

### Resultados medidos na prática (GTX 1650 SUPER 4 GB)

Testado em **AMD Ryzen 5 7500F + 16 GB DDR5 + NVIDIA GTX 1650 SUPER 4 GB** (orçamento WDDM ~3.140 MiB, sem Resizable BAR) em `1280x720`, `FSR 3.1 Qualidade`, `FSR FG 2x`, `2 níveis abaixo` e `Series S`:

| Métrica | Clancy Original `3.1.1` | Clancy for GTX `v1` | Clancy for GTX `v3.1.2` | Evolução |
|---|---|---|---|---|
| **VRAM na placa (média / p95)** | 4.130 / 4.687 MiB | 3.645 / 4.153 MiB | **3.579 / 4.049 MiB** | **-551 MiB média / -638 MiB p95** |
| **VRAM despejada (`MOVED OUT`)** | 850 / 1.333 MiB | 594 / 913 MiB | **0 MiB med / 57 MiB avg** | **-93% evicção do Windows** |
| **Heaps vazios ociosos (`space`)** | 9 med | 1 med | **0 med** | **Devolução imediata ao WDDM** |
| **Travamentos (`long frames/min`)** | 36,2 / min | **20,9 / min** | 35,0 / min* | **-42% na v1; v3.1.4 remove a regressão PCIe** |
| **FPS mínimo (base / com FG 2x)** | 11,8 / 24 fps | **14,4 / 27 fps** | 14,0 / 27 fps | **+22% nas mínimas** |

*\*Na `v3.1.2`, o espelho `frames_on_card` + despejo total de `files` em 4 GB causou 108 mil esperas de fila e G-buffer de 13,6 ms — exatamente os dois gargalos corrigidos nesta `v3.1.4` junto com cópias parciais de buffer e sombra solar otimizada para NVIDIA.*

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
1. Baixe **`Clancy-3.1.4.zip`** em [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest) e extraia em uma pasta limpa no SSD (ex.: `C:\Jogos\Clancy-GTX`).
2. **Obrigatório em placas NVIDIA (uma única vez):** clique com o botão direito em **`nvidia-shader-heap.cmd`** > **Executar como administrador**. Isso aumenta o heap de shaders do driver para 2048 MB e evita crashes `Device Lost (0x887A0005)`.
3. Abra **`Clancy Launcher.exe`**. Na primeira abertura, clique em **Sim** para baixar e verificar o **DirectX 12 Agility SDK** (Microsoft) e o **AMD FSR** (opcional: **Intel XeSS** para XeSS Frame Generation).
4. Em **Início**, selecione a pasta do seu jogo (`game_scarlett_master.exe`), clique em **Aplicar GTX 4 GB** ou **Aplicar GTX 6 GB** se desejar o preset pronto e aperte **JOGAR**.
   - A primeira execução prepara o `render.pack` e compila os shaders uma única vez (10 a 30 minutos). Depois disso, o jogo abre em segundos.

#### Opção B: Atualizar quem já tem Clancy `3.1.x` (mantém shaders e saves)
1. Baixe **`Clancy-for-GTX-3.1.4-Patch.zip`** em [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest).
2. Extraia por cima da sua pasta atual do Clancy (substitui `Clancy Launcher.exe`, `bin\native\clancy_native.dll` e `VERSION`).
3. Abra **`Clancy Launcher.exe`** e clique em **JOGAR** — seu `render.pack`, pipelines compilados e saves são preservados.

### Dicas extras para 4 GB e 6 GB
- **Feche apps que consomem VRAM em segundo plano:** navegadores com aceleração de hardware e o Discord costumam ocupar de 800 a 1.100 MiB antes mesmo do jogo abrir. Fechar o navegador ou desativar a aceleração por hardware do Discord libera facilmente 300 a 500 MiB extras de VRAM.
- **FSR FG 2x vs XeSS FG 2x:** ambos funcionam nas GTX série 16; alterne em **Gráficos > Geração de quadros** para escolher qual pacing prefere.
- **SSD com pouco espaço?** Adicione `CLANCY_DSTORAGE_CACHE_GB=6` em **Suporte > Mais variáveis** para limitar o cache de texturas no SSD.
- **Atalhos no jogo:** `F10` abre o menu do Clancy e `F9` mostra o painel de desempenho.

---

## English

### Why this fork exists

Upstream Clancy blocks all GeForce GTX GPUs in the launcher and tunes its native D3D12 renderer for cards with 8 GB+ of VRAM. However, **NVIDIA Turing GTX 16-series cards** (GTX 1650 / 1650 SUPER 4 GB and GTX 1660 / 1660 SUPER / 1660 Ti 6 GB) support every required hardware DirectX 12 feature (Shader Model 6.6, Mesh Shaders, Resource Binding Tier 3, Tiled Resources Tier 2, and Enhanced Barriers) — they only lack hardware ray tracing (DXR), which the native engine disables automatically.

**Clancy for GTX** unlocks Turing GTX GPUs in the launcher, adds built-in GTX 16xx recommended preset panels directly inside the UI, and introduces 4 GB and 6 GB VRAM/PCIe optimizations plus `[GTX-DIAG]` telemetry in `clancy_native.dll`, while keeping 8 GB+ cards on untouched upstream behavior.

### What is new in `v3.1.4`

#### Merged from upstream Clancy `v3.1.3` + `v3.1.4`
- **Partial buffer unlock copies (`written.rs`):** copies only the modified byte range on buffer unlocks instead of entire buffers, slashing hundreds of gigabytes of PCIe traffic on non-ReBAR GPUs.
- **Faster NVIDIA sun shadow shader (`ab5455fc6abb804f`):** direct GPU performance improvement on GTX 16-series cards.
- **Automatic distant texture relief (`CLANCY_AUTO_TEXTURES`):** steps down distant mip distances smoothly when VRAM stays full while keeping nearby objects sharp, then restores gradually when headroom returns.
- **Empty-draw skipping, per-thread render counters, lock-free snapshot pacing, and automatic VRAM residency reclamation.**
- **Quality of life:** **Even Frame Pacing** (`by_clock.rs`), **25 / 50 FPS caps**, Sticky Keys (5x Shift) guard, Mute in background, smoother 10 m tree crossfade, DualSense gyro aiming, phone JPEG photo export, and crash-safe atomic `launcher.ini` writes.

#### Exclusive Clancy for GTX optimizations (`v3.1.4`)
1. **4 GB PCIe / VRAM bottleneck fixes (`limit.rs` + `space.rs`):**
   - **GDDR6 world-texture protection (`limit.rs`):** on 4 GB cards (`Small4Gb`), credits already-demoted stale/4K buffers (`behind`, up to 512 MiB) against `used` so Card Relief no longer dumps 100% (~840 MiB) of active world textures to PCIe system RAM (which previously slowed the G-buffer pass from 3.9 ms to 13.6 ms).
   - **Tier-aware `frames_on_card` (`space.rs`):** defaults off on **4 GB (`Small4Gb`)** to reclaim ~160 MiB of VRAM and cut copy-queue waits by 68% (still opt-in via `CLANCY_NATIVE_RENDER_FRAMES_ON_CARD=1`), while staying enabled on **6 GB (`Medium6Gb`)** and **8 GB+** non-ReBAR cards.
2. **4 GB / 6 GB VRAM allocator & memory management (`clancy_native.dll` — Fat LTO + `x86-64-v3` AVX2):**
   - Automatic `VramTier` gating (`Small4Gb` <= 4.5 GiB, `Medium6Gb` <= 6.5 GiB, `Standard` > 6.5 GiB untouched).
   - **2 MiB tile heaps + Most-Full Heap Packing (`space.rs`)**, faster stale 4K buffer demotion (`stale.rs`), lazy depth UAV twins (`textures.rs`, `layouts.rs`), and 4/6 GB auto-texture & streaming margins.
3. **Enhanced `[GTX-DIAG]` telemetry + 24-pass GPU profiler (`hooks.rs` + `clock.rs`):**
   - Emits a compact `[GTX-DIAG]` line every ~15 s in `logs\native.log` covering VRAM (`used/budget/moved/shared/behind/left_files`), `space`, `textures`, `files_card/files_beside`, and `auto_tex`.
   - Samples the top **24 GPU passes/shaders** every ~90 s on 4/6 GB cards with zero overhead on normal frames.
4. **Unlocked & guided Launcher (`Clancy Launcher.exe`):**
   - 1-click GTX 16xx launch, built-in **Recommended for GTX 16xx (4 GB & 6 GB)** panels on **Home** and **Graphics**, FSR 3.1 + FSR FG 2x + XeSS FG 2x enabled on GTX, extra `3 levels down` texture option, and zero shader recompilation on `3.1.x` updates.

### Install and play

#### Option A: Fresh install
1. Download **`Clancy-3.1.4.zip`** from [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest) and extract to a clean SSD folder (e.g. `C:\Games\Clancy-GTX`).
2. **NVIDIA required step (once):** Right-click **`nvidia-shader-heap.cmd`** > **Run as administrator** (raises the driver shader heap to 2048 MB and prevents `Device Lost 0x887A0005`).
3. Open **`Clancy Launcher.exe`**, allow DirectX 12 Agility SDK + AMD FSR (+ optional Intel XeSS) download, select your game folder (`game_scarlett_master.exe`), click **Apply GTX 4 GB** or **Apply GTX 6 GB**, and press **PLAY**.

#### Option B: Upgrade an existing Clancy `3.1.x` install (keeps shaders and saves)
1. Download **`Clancy-for-GTX-3.1.4-Patch.zip`** from [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest).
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
