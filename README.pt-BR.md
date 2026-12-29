# Clancy for GTX (Guia em Portugues)

**Fork focado em desempenho do [Clancy (`ka1qux/clancy-larp`)](https://github.com/ka1qux/clancy-larp) (`v3.1.1`) para rodar o motor nativo com 1 clique e otimizacoes reais de VRAM em placas NVIDIA GeForce GTX serie 16 (Turing de 4 GB e 6 GB).**

> **[Read in English](README.md)**

> **Nenhum arquivo, codigo ou asset do jogo e distribuido aqui.** Voce precisa da sua propria copia do jogo de Xbox Series (a pasta que contem `game_scarlett_master.exe`). Este projeto nao tem vinculo com a desenvolvedora ou publicadora do jogo.

> **Creditos e Licenca (GPL-3.0-or-later):** Baseado no projeto [ka1qux/clancy-larp](https://github.com/ka1qux/clancy-larp) e no motor Clancy Native (`Darner` e colaboradores). Todos os avisos e licencas originais estao preservados em [LICENSE](LICENSE), [NOTICE](NOTICE) e [native/NOTICE.md](native/NOTICE.md).

---

## Por que este fork existe

O Clancy original bloqueia todas as placas GeForce GTX no launcher e tem os limites do renderizador D3D12 nativo calibrados para placas de 8 GB ou mais. Porem, as placas **NVIDIA Turing GTX serie 16** (GTX 1650 / 1650 SUPER 4 GB e GTX 1660 / 1660 SUPER / 1660 Ti 6 GB) possuem suporte de hardware completo a todos os recursos exigidos pelo D3D12 (Shader Model 6.6, Mesh Shaders, Resource Binding Tier 3, Tiled Resources Tier 2 e Enhanced Barriers) — elas apenas nao possuem Ray Tracing em hardware (DXR), que o motor nativo desativa de forma limpa.

O **Clancy for GTX** desbloqueia as GTX Turing direto no launcher e aplica otimizacoes automaticas de VRAM na `clancy_native.dll` para placas de 4 GB e 6 GB, mantendo o comportamento original intacto em placas de 8 GB+.

---

## O que mudou em relacao ao original `v3.1.1`

### 1. Launcher (`Clancy Launcher.exe`)
- **Desbloqueio das GTX serie 16**: clique em **JOGAR** direto em 1 clique, sem tela de bloqueio artificial. Placas antigas sem suporte real de hardware (como GTX 10xx Pascal, sem Mesh Shaders) continuam barradas pela verificacao de recursos D3D12.
- **FSR 3.1 + FSR Frame Generation 2x + XeSS Frame Generation 2x liberados na GTX**: remove a trava exclusiva de RTX que resetava FSR/FG para TAA, oculta avisos desnecessarios de DLSS/Streamline e pula o download de DLLs de DLSS em placas GTX.
- **Presets automaticos por VRAM**:
  - **GTX 4 GB (1650 / 1650 SUPER):** `1280x720`, `FSR 3.1 Qualidade`, `FSR FG 2x`, `2 niveis abaixo`, `Series S`, `Ray Tracing off`, `HDR off`.
  - **GTX 6 GB (1660 / 1660 SUPER / 1660 Ti):** `1920x1080`, `FSR 3.1 Equilibrado`, `FSR FG 2x`, `2 niveis abaixo`, `Series S`, `Ray Tracing off`, `HDR off`.
- **Opcao extra `3 niveis abaixo`** no detalhe de texturas para placas de 4 GB no limite.
- **Atualizar a DLL nao recompila shaders**: trocar `clancy_native.dll` nao invalida o `render.pack` nem os pipelines ja compilados.

### 2. Renderizador Nativo (`clancy_native.dll` — Fat LTO + `x86-64-v3` AVX2)
Todas as otimizacoes sao ativadas automaticamente pelo `VramTier` (`Small4Gb` <= 4,5 GiB, `Medium6Gb` <= 6,5 GiB, `Standard` > 6,5 GiB):
- **Heaps de 2 MiB no alocador `space.rs`**: reduz os blocos de 4 MiB para 2 MiB em 4/6 GB (ajustavel via `CLANCY_SPACE_HEAP_MIB=1|2|4`) e devolve heaps vazios rapidamente sob pressao de VRAM.
- **Empacotamento Most-Full Heap (`space.rs`)**: aloca novos tiles de 64 KiB primeiro no heap parcialmente cheio mais lotado e nunca ressuscita heaps vazios que estao prestes a voltar ao Windows — drenando heaps esparsos de volta para a VRAM livre.
- **Demotion rapido de buffers 4K parados (`stale.rs`)**: rebaixa rapidamente alvos antigos e buffers 4K (`3840x2160`) sem uso para `D3D12_RESIDENCY_PRIORITY_MINIMUM`, fazendo o Windows despejar lixo antes de texturas ativas.
- **Depth UAV Twins sob demanda (`textures.rs`, `layouts.rs`)**: so aloca copias UAV de depth quando um shader realmente escreve nelas.
- **Margens de streaming e Card Relief calibradas para 4 GB e 6 GB** (`card.rs`, `limit.rs`, `files.rs`, `files_card.rs`, `render/mod.rs`).

---

## Resultados medidos na pratica (GTX 1650 SUPER 4 GB)

Testado em **AMD Ryzen 5 7500F + 16 GB DDR5 + NVIDIA GTX 1650 SUPER 4 GB (orcamento WDDM 3.117 MiB, sem Resizable BAR)** em `1280x720`, `FSR 3.1 Qualidade`, `FSR FG 2x`, `2 niveis abaixo`, `Series S`:

| Metrica | Clancy Original `3.1.1` (12,8 min) | Clancy for GTX v1 (21,8 min) | Ganho |
|---|---|---|---|
| **VRAM na placa (media / p95)** | 4.130 / 4.687 MiB | **3.645 / 4.153 MiB** | **-485 MiB media / -534 MiB p95** |
| **VRAM despejada pelo Windows `MOVED OUT`** | 850 / 1.333 MiB | **594 / 913 MiB** | **-256 MiB media / -420 MiB p95** |
| **Travamentos (`long frames / min`)** | 36,2 / min | **20,9 / min** | **-42% menos stutters** |
| **Picos de frametime (`p95 max`)** | 103,7 ms | **87,4 ms** | **-16,3 ms** |
| **FPS minimo (base / com FG 2x)** | 11,8 / 24 fps | **14,4 / 27 fps** | **+22% nas minimas** |
| **FPS maximo (base / com FG 2x)** | 26,5 / 54 fps | **29,1 / 59 fps** | **+10% nas maximas** |
| **Buffers mortos rebaixados (`go first`)** | 54 MiB med | **331 MiB med** | **6x mais limpeza de VRAM** |
| **Heaps vazios ociosos no `space`** | 9 med | **1 med** | **Devolucao imediata ao WDDM** |

*A build final (v2) soma o empacotador Most-Full Heap no `space.rs` + Fat LTO + `x86-64-v3` (AVX2/FMA/BMI2) sobre a v1 medida acima.*

---

## Como instalar e jogar

### Opcao A: Instalacao limpa do zero (ideal para enviar a amigos)
1. Baixe **`Clancy-3.1.1.zip`** em [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest) e extraia em uma pasta limpa no SSD (ex.: `C:\Jogos\Clancy-GTX`).
2. **Passo obrigatorio em placas NVIDIA (uma unica vez):** Clique com o botao direito em **`nvidia-shader-heap.cmd`** > **Executar como administrador**. Isso aumenta o heap de shaders do driver para 2048 MB e evita crashes `Device Lost (0x887A0005)`.
3. Abra **`Clancy Launcher.exe`**. Na primeira abertura, clique em **Sim** para baixar e validar o **DirectX 12 Agility SDK** (Microsoft) e o **AMD FSR** (opcional: **Intel XeSS** para XeSS Frame Generation).
4. Em **Inicio**, clique em **Procurar...**, selecione a pasta do seu jogo (`game_scarlett_master.exe`) e clique em **JOGAR**.
   - A primeira execucao prepara o `render.pack` e compila os shaders uma unica vez (10 a 30 min). Depois disso abre em segundos.

### Opcao B: Atualizar quem ja tem o Clancy `3.1.1` (sem recompilar shaders)
1. Baixe **`Clancy-for-GTX-3.1.1-Patch.zip`** em [Releases](https://github.com/Rafael-Lop/Clancy-for-GTX/releases/latest).
2. Extraia por cima da sua pasta atual do Clancy (substitui `Clancy Launcher.exe` e `bin\native\clancy_native.dll`).
3. Abra **`Clancy Launcher.exe`** e clique em **JOGAR** — seu `render.pack`, shaders compilados e saves sao preservados sem recompilar nada.

---

## Dicas importantes para 4 GB e 6 GB

- **Feche apps que comem VRAM em segundo plano** (navegadores abertos, aceleracao por hardware do Discord, overlays pesados): em uma placa de 4 GB, apps do desktop consomem facilmente 800 a 1.100 MiB de VRAM. Liberar 300-500 MiB aumenta direto o orcamento disponivel para o jogo!
- **FSR FG 2x vs XeSS FG 2x:** ambos funcionam nas GTX serie 16; voce pode alternar em **Graficos > Geracao de quadros** para escolher qual fica mais liso na sua tela.
- **SSD com pouco espaco?** Adicione `CLANCY_DSTORAGE_CACHE_GB=6` em **Opcoes > Variaveis extras** para limitar o cache de texturas no SSD.
- **Atalhos no jogo:** `F10` abre o menu do Clancy, `F9` mostra o painel de desempenho.

---

## Licenca

Licenciado sob **GPL-3.0-or-later**, mantendo os mesmos termos do projeto original [ka1qux/clancy-larp](https://github.com/ka1qux/clancy-larp). Veja [LICENSE](LICENSE) e [NOTICE](NOTICE).
