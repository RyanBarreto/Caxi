<p align="center"><img src="assets/caxi-256.png" alt="Logo do Caxi" width="128"></p>

<h1 align="center">Caxi</h1>

<p align="center"><strong>Navegação pelo teclado em qualquer aplicativo do Windows, não só no navegador.</strong></p>

<p align="center">
  <a href="https://github.com/RyanBarreto/Caxi/releases"><img alt="Versão mais recente" src="https://img.shields.io/github/v/release/RyanBarreto/Caxi?include_prereleases&label=vers%C3%A3o&color=3F8A3A"></a>
  <img alt="Plataforma: Windows" src="https://img.shields.io/badge/plataforma-Windows%2010%20%7C%2011-555">
  <a href="LICENSE"><img alt="Licença: MIT" src="https://img.shields.io/badge/licen%C3%A7a-MIT-555"></a>
</p>

Aperte um atalho global e letras aparecem sobre tudo o que é clicável na janela
ativa (e na barra de tarefas). Digite as letras e o elemento é acionado.
Ative o modo de rolagem e role páginas, documentos e listas com `J K H L`.
É como o Vimium-C, mas para o desktop inteiro: em vez do DOM da página, o Caxi
lê a árvore de acessibilidade do sistema (Microsoft UI Automation).

> **Status:** O Caxi está atualmente em pré-alpha e já foi testado manualmente em um computador com Windows. O desenvolvimento continua em andamento e alguns aplicativos ainda podem apresentar problemas de compatibilidade.

<p align="center">
  <a href="https://github.com/RyanBarreto/Caxi/releases/latest"><img alt="Baixar o Caxi para Windows" src="https://img.shields.io/badge/Baixar%20o%20Caxi%20para%20Windows-caxi.exe-3F8A3A?style=for-the-badge"></a>
</p>

<p align="center">
  <a href="https://github.com/RyanBarreto/Caxi/releases/latest">Versão mais recente</a> ·
  <a href="https://github.com/RyanBarreto/Caxi/releases">Todas as versões</a>
</p>

<p align="center"><a href="README.md">English</a> · <strong>Português (Brasil)</strong></p>

## Instalação rápida

Você não precisa saber programar nem ter uma conta no GitHub.

1. Abra a página da [versão mais recente](https://github.com/RyanBarreto/Caxi/releases/latest).
   (Se o GitHub mostrar uma lista de versões, abra a que está no topo: é a mais nova.)
2. Role a página até a seção **Assets**.
3. Baixe o arquivo **`caxi-vX.X.X.exe`** (por exemplo, `caxi-v2.0.3.exe`).
4. Salve o executável em uma pasta que você vá manter, como `C:\Ferramentas\Caxi`. Se pretende
   iniciar o Caxi com o Windows, não o deixe em *Downloads* nem na Área de Trabalho, onde
   ele pode ser movido ou apagado.
5. Dê dois cliques no arquivo para executá-lo. A janela de configurações abre e um ícone
   aparece na bandeja do sistema.
6. Em qualquer outro aplicativo, aperte **Ctrl+Alt+F** para começar.

O usuário comum só precisa do arquivo `.exe`. Não há instalador: o programa é executado
diretamente. Você **não** precisa:

- instalar o Rust nem o Visual Studio,
- baixar o código-fonte,
- usar o GitHub Actions,
- executá-lo como administrador.

O executável ainda não possui assinatura digital, então o Windows SmartScreen pode mostrar
um aviso ("O Windows protegeu seu computador") na primeira execução. Se você o baixou da
página de Releases deste repositório e quer continuar, escolha **Mais informações** e depois
**Executar assim mesmo**.

Arquivos que você encontra em uma versão (Release):

| Arquivo | Finalidade |
|---|---|
| `caxi-vX.X.X.exe` | Aplicativo pronto para uso no Windows |
| `caxi-source-vX.X.X.zip` | Código-fonte para desenvolvedores |
| Source code (zip/tar.gz) | Código-fonte gerado automaticamente pelo GitHub |

Para desinstalar, saia do Caxi pelo ícone da bandeja e apague o `.exe`. Se você ativou
*Iniciar com o Windows*, desmarque essa opção antes. As configurações ficam em `%APPDATA%\Caxi`.

## Primeiros passos

1. Execute o `caxi.exe`: a janela de configurações aparece e um ícone é adicionado à bandeja
   do sistema. Fechar a janela mantém o Caxi funcionando na bandeja.
2. Vá para outro programa (um navegador, o Explorador de Arquivos, as Configurações...) e
   aperte **Ctrl+Alt+F**.
3. Digite as letras mostradas sobre o elemento desejado. **Backspace** apaga uma letra e
   **Esc** cancela. Segure **Shift** ao completar a etiqueta para clicar com o botão direito.
4. Aperte **Ctrl+Alt+T** para mostrar só a barra de tarefas, mesmo com outro programa em
   primeiro plano.
5. Aperte **Ctrl+Alt+S** para ligar ou desligar o modo de rolagem e role com `J K H L`.

## Principais funcionalidades

- Etiquetas sobre botões, links, abas, itens de menu, campos e caixas de seleção.
- Barra de tarefas: botões Iniciar e Pesquisa, apps fixados e abertos, bandeja e ícones ocultos, relógio, configurações rápidas, notificações e Visão de tarefas. Uma barra por monitor, ocultação automática, DPI por monitor. Depois que um item da barra abre um menu (ícones ocultos, configurações rápidas...), esse menu é etiquetado automaticamente.
- Rolagem universal por teclado: contínua, suave, com aceleração opcional; o indicador na tela se oculta sozinho após 1 a 10 s (padrão 3 s, opcional).
- Tema da interface claro, escuro ou automático, independente das cores das etiquetas.
- Aparência das etiquetas totalmente personalizável, com transparência real por pixel e prévia.
- Perfis por aplicativo e por site, com herança, importação e exportação.
- Janela de configurações em português do Brasil, ícone na bandeja, inicialização com o Windows, instância única.
- Sem telemetria, sem rede, sem serviços e sem permissão de administrador. O executável tem menos de 8 MB.

## Atalhos padrão

| Atalho | Função |
|---|---|
| **Ctrl+Alt+F** | Mostrar etiquetas na janela ativa (e na barra de tarefas, se habilitado) |
| **Ctrl+Alt+T** | Mostrar etiquetas só na barra de tarefas |
| **Ctrl+Alt+S** | Ligar/desligar o modo de rolagem |
| **Shift** ao completar uma etiqueta | Clicar com o botão direito em vez do clique normal |
| **Backspace** / **Esc** | Apagar uma letra / cancelar |

Todos os atalhos podem ser alterados na janela de configurações (globalmente ou por perfil).
Em teclados em que `Ctrl+Alt+letra` colide com o AltGr (como o ABNT2), o Caxi avisa.

## Modo de rolagem

| Tecla | Função |
|---|---|
| **Ctrl+Alt+S** | Ativar/desativar o modo |
| `J` / `K` | Rolar para baixo / cima |
| `H` / `L` | Rolar para a esquerda / direita |
| `1` `2` `3` `4` | Velocidade lenta (0,5×) / normal (1×) / rápida (2×) / muito rápida (4×) |
| `N` | Próxima área de rolagem (páginas com várias áreas) |
| `Esc` | Sair do modo |

Segurar a tecla rola continuamente; soltar para na hora. Todas as teclas e velocidades são
configuráveis, assim como suavização, aceleração progressiva, velocidade máxima,
sensibilidade e rolagem horizontal/vertical. As teclas do modo **não interferem na
digitação**: são ignoradas com Ctrl, Alt, Shift ou Win pressionados e pausam sozinhas
quando um campo de texto tem o foco.

## Personalização

- **Aparência:** cor e opacidade do fundo, das letras e da borda (de forma independente),
  tamanho e espessura da fonte, margem interna, arredondamento dos cantos, seletor visual de
  cores com campo HEX, prévia em tempo real e o botão *Testar na tela*, que mostra etiquetas
  reais sobre a sua área de trabalho.
- **Tema:** a janela de configurações pode seguir o Windows, ou ser clara ou escura.
- **Letras:** o alfabeto usado nas etiquetas pode ser alterado (e é validado) nas configurações.
- **Onde ficam os dados:** `%APPDATA%\Caxi\config.toml` (log em `caxi.log`). Configurações de
  versões anteriores continuam sendo carregadas. Se existir um `%APPDATA%\Clickless\config.toml`
  (o Caxi se chamava Clickless), ele é importado uma vez e nunca é modificado.

## Perfis por aplicativo e site

Em **Perfis** você cria, edita, duplica, exclui, importa e exporta perfis. A prioridade é
**site > aplicativo > global**, e cada perfil só sobrescreve o que você marcar como
*Personalizar*; o resto é herdado.

- Um perfil pode alterar a aparência, as letras, o tamanho das etiquetas, os atalhos, as
  velocidades e o comportamento da rolagem, ou desativar o Caxi naquele contexto.
- **Perfis de aplicativo** usam o nome do executável (opcionalmente o título e a classe da janela).
- **Perfis de site** usam o endereço lido da **barra de endereços** do navegador via UI
  Automation (Chrome, Edge, Firefox, Brave, Opera, Vivaldi...), **nunca só o título da janela**.
  Funcionam por domínio (inclui subdomínios) e prefixo de caminho (`reddit.com` + `/r/rust`).
- Modelos prontos: Explorador de Arquivos, Chrome, Edge, Firefox, YouTube, Reddit, GitHub.

## Compatibilidade e limitações conhecidas

- **O Menu Iniciar não é suportado pelo Caxi, de propósito.** O próprio Windows já permite
  usá-lo pelo teclado (abra-o com a tecla Windows, ou com a etiqueta do botão Iniciar da
  barra de tarefas, e use as setas e a digitação para pesquisar). Enquanto o Menu Iniciar
  está com o foco, o atalho de etiquetas e o modo de rolagem do Caxi não fazem nada, e o Caxi
  não interfere no menu.
- As etiquetas sobre o menu de Pesquisa do Windows são feitas com o melhor esforço e podem
  ficar incompletas.
- Janelas de programas **executados como administrador** não podem ser lidas nem
  controladas por um Caxi comum (limitação do Windows, UIPI).
- Atalhos globais por perfil valem para **aplicativos**, não para **sites**: o Windows
  registra um atalho global por vez e não sabe em qual site você está. Perfis de site herdam
  os atalhos do perfil do navegador.
- A leitura do endereço depende de o navegador expor a barra de endereços à acessibilidade;
  sem isso o Caxi usa o perfil do aplicativo. Não há extensão de navegador.
- A pausa automática da rolagem em campos de texto é verificada a cada ~0,5 s.
- A prévia dentro da janela usa a fonte do egui (cores e opacidades exatas, glifos
  ligeiramente diferentes); *Testar na tela* mostra o resultado real.
- Aplicativos UWP aparecem como `ApplicationFrameHost.exe` para fins de perfil.
- Alguns aplicativos não expõem bem seus elementos às ferramentas de acessibilidade e podem
  ser etiquetados só em parte. Veja [docs/compatibility.md](docs/compatibility.md) e, se
  encontrar um, abra uma issue com o modelo *App compatibility report*.

O roteiro de testes manuais está em [docs/testing-windows.md](docs/testing-windows.md).

## Compilação para desenvolvedores

Você só precisa disto se quiser modificar o Caxi. Para apenas usá-lo, veja a
[Instalação rápida](#instalação-rápida).

Requisitos: Windows 10 22H2 ou 11, [Rust](https://rustup.rs) 1.95+ (toolchain
`stable-x86_64-pc-windows-msvc`) e as *Build Tools do Visual Studio* com
"Desenvolvimento para desktop com C++" (o `rustup` orienta a instalação).

```powershell
git clone https://github.com/RyanBarreto/Caxi.git
cd Caxi
cargo test --workspace      # opcional
cargo build --release       # gera target\release\caxi.exe
.\target\release\caxi.exe
```

Atalho: `cargo run --release -p caxi`. O executável é autônomo (só usa DLLs do Windows); o
ícone e as informações de versão são embutidos na compilação (`crates/caxi/build.rs`,
`assets/caxi.ico`).

Verificações usadas no desenvolvimento:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release
```

A lógica independente de plataforma é coberta por testes automatizados (152 quando
executados no Linux). Para refazer os ícones a partir de `assets/caxi-original.png`:
`python tools/generate_icons.py` (Pillow, NumPy, SciPy).

O fluxo de CI (`.github/workflows/ci.yml`) executa as verificações no Linux e no Windows e
publica um build `caxi-windows-x64` como artefato do Actions. Esse artefato é para
desenvolvedores; usuários comuns devem usar o download da versão (Release) acima.

## Estrutura do projeto

| Caminho | Conteúdo |
|---|---|
| `crates/core` | Lógica pura: etiquetas, atalhos, configuração, perfis, máquina de estados da rolagem, rasterizador |
| `crates/platform-windows` | Thread do motor, UI Automation, sobreposição em camadas, hooks de teclado, bandeja |
| `crates/caxi` | O aplicativo de configurações (egui) e o script de build que embute o ícone |
| `assets`, `tools/generate_icons.py` | Logotipo e ícones, e o script que os gera |
| `docs` | [Arquitetura](docs/architecture.md), [Testes no Windows](docs/testing-windows.md), [Compatibilidade](docs/compatibility.md) |

Mais: [Como contribuir](CONTRIBUTING.md) · [Changelog](CHANGELOG.md)

## Licença

[MIT](LICENSE).
