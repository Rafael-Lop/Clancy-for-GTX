# Clancy for GTX (Guia em Português)

> O guia completo em **Português e Inglês** está disponível diretamente no [README.md](README.md#português-pt-br).

Fork focado em desempenho do [Clancy (`ka1qux/clancy-larp`)](https://github.com/ka1qux/clancy-larp) (versão **`v3.1.15`**, base upstream `v3.1.14`, licença **GPL-3.0-or-later**) com suporte em 1 clique, **correção de iluminação indireta/auto-exposição e reflexos opacos sem DXR**, **renovação automática de filas D3D12 (com guard NVIDIA Turing)**, **governador de VRAM via D3DKMT**, **43 shaders nativos otimizados (zero rebuild de `render.pack`)**, **early graphics handoff (`hand_over.rs`)**, **coalescing no pool de streaming**, **cache-line packing no gravador**, **Enhanced Barriers exatas na Turing**, **VRS Tier 2 Adaptativo**, **fix do brilho azulado/LED em interiores sem DXR (Issue #1)**, **fix de quadrados atrás de carros no FSR FG 2x**, **Async Compute Turing**, **`CLANCY_FAST_SIM=1`** e **3 shaders GI rápidos sem Ray Tracing** para placas **NVIDIA GeForce GTX série 16 (4 GB e 6 GB)**.

## Instalação rápida

1. Baixe **`Clancy-3.1.15.zip`** em [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest) e extraia em uma pasta limpa no SSD (ou use **`Clancy-for-GTX-3.1.15-Patch.zip`** se já tiver o Clancy `3.1.x` instalado — preserva `render.pack`, shaders e saves).
2. **Obrigatório em placas NVIDIA (uma única vez):** clique com o botão direito em **`nvidia-shader-heap.cmd`** > **Executar como administrador**.
3. Abra **`Clancy Launcher.exe`**, aceite o download do DirectX 12 Agility SDK + FSR (+ XeSS opcional), escolha a pasta do jogo (`game_scarlett_master.exe`), selecione **Aplicar GTX 4 GB (720p)**, **Aplicar GTX 4 GB (936p)**, **Aplicar GTX 4 GB (1080p)** ou **Aplicar GTX 6 GB (1080p)** em **Gráficos** e aperte **JOGAR**.

Veja a lista completa de recursos, variáveis avançadas e detalhes técnicos da `v3.1.15` em [README.md](README.md#português-pt-br).
