# Clancy for GTX (Guia em Português)

> O guia completo em **Português e Inglês** está disponível diretamente no [README.md](README.md#português-pt-br).

Fork focado em desempenho do [Clancy (`ka1qux/clancy-larp`)](https://github.com/ka1qux/clancy-larp) (versão **`v3.1.9`**, base upstream `v3.1.9`, licença **GPL-3.0-or-later**) com suporte em 1 clique, **VRS Tier 2 Adaptativo sem lock por draw**, **evicção real de RTs ociosos (`asleep.rs`) + varredura de RTs zumbis**, **teto de PSO por VRAM**, **fix do stutter de 5 s (`NtGetNextThread`)**, **Async Compute Turing sem polling de 1 kHz**, **`CLANCY_FAST_SIM=1`**, **3 shaders GI rápidos sem Ray Tracing** e **`MEM_WRITE_WATCH` otimizado** para placas **NVIDIA GeForce GTX série 16 (4 GB e 6 GB)**.

## Instalação rápida

1. Baixe **`Clancy-3.1.9.zip`** em [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest) e extraia em uma pasta limpa no SSD (ou use **`Clancy-for-GTX-3.1.9-Patch.zip`** se já tiver o Clancy `3.1.x` instalado — preserva `render.pack`, shaders e saves).
2. **Obrigatório em placas NVIDIA (uma única vez):** clique com o botão direito em **`nvidia-shader-heap.cmd`** > **Executar como administrador**.
3. Abra **`Clancy Launcher.exe`**, aceite o download do DirectX 12 Agility SDK + FSR (+ XeSS opcional), escolha a pasta do jogo (`game_scarlett_master.exe`), selecione **Aplicar GTX 4 GB (720p)**, **Aplicar GTX 4 GB (936p)**, **Aplicar GTX 4 GB (1080p)** ou **Aplicar GTX 6 GB (1080p)** em **Gráficos** e aperte **JOGAR**.

Veja a lista completa de recursos, variáveis avançadas e detalhes técnicos da `v3.1.9` em [README.md](README.md#português-pt-br).
