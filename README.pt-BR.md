# Clancy for GTX (Guia em Português)

> O guia completo em **Português e Inglês** está disponível diretamente no [README.md](README.md#português-pt-br).

Fork focado em desempenho do [Clancy (`ka1qux/clancy-larp`)](https://github.com/ka1qux/clancy-larp) (versão **`v3.1.13`**, base upstream `v3.1.13`, licença **GPL-3.0-or-later**) com suporte em 1 clique, **Enhanced Barriers exatas na Turing**, **VRS Tier 2 Adaptativo (`2+ MRT` de cor + profundidade, `4x4` no céu e Motion Vectors excluídos; 4 GB e 6 GB)**, **`estimate.hlsl` em checkerboard 50% (`32x18` células)**, **fix do brilho azulado/LED em interiores sem DXR (Issue #1)**, **fix de quadrados/arrasto atrás de carros no FSR FG 2x**, **evicção por uso (`files_heat.rs`) + despejo imediato (`files_card.rs`)**, **20+ novas proteções contra crash**, **fix de boot sem ReBAR (`carry.rs`)**, **nitidez protegida em objetos próximos**, **teto de PSO otimizado (`3584`/`4096`)**, **fix do stutter de 5 s (`NtGetNextThread`)**, **Async Compute Turing sem polling de 1 kHz**, **`CLANCY_FAST_SIM=1`** e **3 shaders GI rápidos sem Ray Tracing** para placas **NVIDIA GeForce GTX série 16 (4 GB e 6 GB)**.

## Instalação rápida

1. Baixe **`Clancy-3.1.13.zip`** em [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest) e extraia em uma pasta limpa no SSD (ou use **`Clancy-for-GTX-3.1.13-Patch.zip`** se já tiver o Clancy `3.1.x` instalado — preserva `render.pack`, shaders e saves).
2. **Obrigatório em placas NVIDIA (uma única vez):** clique com o botão direito em **`nvidia-shader-heap.cmd`** > **Executar como administrador**.
3. Abra **`Clancy Launcher.exe`**, aceite o download do DirectX 12 Agility SDK + FSR (+ XeSS opcional), escolha a pasta do jogo (`game_scarlett_master.exe`), selecione **Aplicar GTX 4 GB (720p)**, **Aplicar GTX 4 GB (936p)**, **Aplicar GTX 4 GB (1080p)** ou **Aplicar GTX 6 GB (1080p)** em **Gráficos** e aperte **JOGAR**.

Veja a lista completa de recursos, variáveis avançadas e detalhes técnicos da `v3.1.13` em [README.md](README.md#português-pt-br).
