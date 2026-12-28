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
3. Baixe o arquivo **`caxi-vX.X.X.exe`** (por exemplo, `caxi-v2.0.9.exe`).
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
página de Releases deste repositório e quer continuar, [confira o SHA-256 do arquivo](#segurança-e-privacidade)
e depois escolha **Mais informações** e **Executar assim mesmo**.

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
   **Esc** cancela. Segure **Shift** (configurável em Atalhos) ao completar a etiqueta para manter o botão direito pressionado.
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
| **Shift** (personalizável) ao completar uma etiqueta | Pressiona o botão direito e o mantém até você soltar a tecla |
| **Backspace** / **Esc** | Apagar uma letra / cancelar |

Todos os atalhos podem ser alterados na janela de configurações (globalmente ou por perfil).
Em teclados em que `Ctrl+Alt+letra` colide com o AltGr (como o ABNT2), o Caxi avisa.

### Atalhos de uma única tecla

Cada atalho global pode ser uma só tecla: letras (e Ç), números, teclado numérico e seus
operadores, símbolos e acentos, F1–F24, Espaço, Enter, Tab, Esc, Backspace, Insert, Delete,
Home, End, Page Up/Down, setas, Caps Lock, Num Lock, Scroll Lock, Pause, e **Ctrl**, **Alt**,
**Shift** (qualquer lado, ou só o esquerdo/direito) pressionados e soltos sozinhos.
Símbolos que pedem Shift ou AltGr são gravados como a combinação real (`Shift+1`, `AltGr+Q`).
Clique em **Alterar…**, pressione a tecla e **Confirmar**.

A opção **Proteção contra digitação** (global ou por perfil) tem três modos: *Inteligente*
(padrão), *Sempre ativo* (age também em campos comuns; senhas, terminais e locais não
identificados continuam protegidos) e *Desativar atalhos individuais*.

- No modo Inteligente, terminais, editores de código, Excel, Discord, WhatsApp, Telegram,
  Slack, Teams, Steam, Menu Iniciar e Pesquisa são sempre tratados como digitação.
- Logo após um clique ou outra tecla, a tecla pode ser apenas digitada. Pressione de novo.
- Jogos não têm campo de texto, então a tecla *é* capturada neles. Desative o Caxi no perfil.
- O Alt direito de teclados com AltGr só age se escolhido como “Alt direito”, num toque sozinho.
- Com as Teclas de Aderência ligadas, Ctrl, Alt e Shift sozinhos não acionam.
- Teclas enviadas por remapeadores, teclado virtual ou acesso remoto não acionam.
- Com o Num Lock desligado, o teclado numérico envia teclas de navegação.
- **Alt sozinho:** o Caxi envia o código sem função `0xE8` para o menu do programa não abrir.

Ainda não testado em Windows real. Se um aplicativo informar o foco errado, use uma combinação.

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

## Idiomas

A interface está disponível em **Português (Brasil)**, **English (United States)** e **Español**.

- **Detecção automática.** Por padrão (`language = "auto"`) o Caxi lê o idioma de exibição do Windows a cada inicialização, sem rede e sem privilégios de administrador. Qualquer variante de português usa Português (Brasil), de inglês usa English e de espanhol usa Español. Sem idioma suportado, ou se a leitura falhar, usa inglês.
- **Escolha manual.** *Geral → Idioma*. A mudança vale na hora e fica salva. A escolha manual sempre vence o Windows.
- **Voltar ao automático.** Escolha *Automático (Windows)* no mesmo menu.
- **Contribuir com traduções.** Veja [docs/TRANSLATING.md](docs/TRANSLATING.md).

## Perfis por aplicativo e site

**Criar um perfil de aplicativo:** *Perfis* > **+ Adicionar perfil** > **Aplicativo**. Escolha o
programa na lista (pesquise pelo nome ou pelo executável) ou use **Procurar…** para selecionar
qualquer `.exe`, inclusive portátil. Nada é executado. Personalize e clique em **Aplicar**.

**Criar um perfil de site:** **+ Adicionar perfil** > **Site**. Digite ou cole um endereço
(`youtube.com`, `https://github.com/usuario`) ou use **Usar site atual**. Escolha o site todo ou só
aquele caminho e as páginas abaixo dele, com ou sem subdomínios. Clique em **Aplicar**.

**Ativação automática:** o perfil acompanha a janela em primeiro plano e, nos navegadores, também a
troca de abas e a navegação. Não é preciso reiniciar nem escolher nada. O perfil ativo aparece nas
configurações e no menu da bandeja.

**Prioridade:** site com caminho (o mais longo vence) > site por domínio > aplicativo > global.
Entre alvos iguais vence o primeiro da lista, que mostra um aviso.

**Herança:** o perfil altera só o que você marcar como *Personalizar*; o resto vem das camadas de
baixo. O perfil global nunca é modificado. Só um perfil de site vale por vez (dois perfis de site
não se somam).

**Navegadores:** Chrome, Edge, Firefox, Brave, Opera, Vivaldi, Chromium, LibreWolf, Zen, Waterfox e
Arc são reconhecidos. A detecção foi feita para navegadores baseados em Chromium e para o Firefox e
**ainda não foi verificada em Windows real na 2.0.5**; veja [docs/testing-windows.md](docs/testing-windows.md).

**Privacidade da identificação de sites:** a barra de endereços é lida por UI Automation só enquanto
um navegador está em primeiro plano e existe um perfil de site habilitado (ou uma vez, quando você
clica em *Usar site atual*). O endereço fica apenas na memória: não vai para o log, não é gravado
nem enviado. Só as regras que você cria são salvas. Um programa escolhido na lista também salva o
caminho completo (para o ícone) no `config.toml`; a exportação de perfis o remove.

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
- Atalhos globais por perfil valem para **aplicativos**, não para **sites**: perfis de site herdam
  os atalhos globais do perfil do navegador.
- A leitura do endereço depende de o navegador expor a barra à acessibilidade. Com a barra oculta
  (tela cheia, quiosque, modo aplicativo) ou enquanto você digita nela, vale o perfil do
  aplicativo. Não há extensão de navegador.
- A troca de aba costuma ser percebida em uma fração de segundo; uma página que muda o endereço
  sem mudar o título pode levar cerca de 1 s.
- Um texto digitado na barra e deixado lá sem Enter pode ser lido como o endereço atual até você
  pressionar Esc.
- Com perfis de site habilitados, os navegadores ligam o suporte a acessibilidade, o que pode
  custar um pouco de memória e CPU a eles.
- A pausa automática da rolagem em campos de texto é verificada a cada ~0,5 s. Ao iniciar o modo, e sempre que o Caxi não conseguir identificar o campo em foco, as teclas passam para o aplicativo até haver uma resposta confirmada. Logo depois de você clicar em um campo, ainda pode haver até ~0,5 s em que uma tecla do modo é consumida.
- A prévia dentro da janela usa a fonte do egui (cores e opacidades exatas, glifos
  ligeiramente diferentes); *Testar na tela* mostra o resultado real.
- Aplicativos UWP aparecem como `ApplicationFrameHost.exe` para fins de perfil, e apps da
  Microsoft Store podem não aparecer na lista enquanto não estiverem abertos.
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
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo audit                 # cargo install cargo-audit
cargo build --release --locked -p caxi --target x86_64-pc-windows-msvc
```

No Windows, o `scripts\build-local.ps1` confere os pré-requisitos, executa as verificações
acima (exceto o `cargo audit`) e gera `dist\caxi-v2.0.9.exe` com o SHA-256:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-local.ps1
```

Detalhes: [docs/windows-local-build.md](docs/windows-local-build.md).

A lógica independente de plataforma é coberta por testes automatizados (172 quando
executados no Linux). Para refazer os ícones a partir de `assets/caxi-original.png`:
`python tools/generate_icons.py` (Pillow, NumPy, SciPy).

O fluxo de CI (`.github/workflows/ci.yml`) executa as verificações no Linux e no Windows e
publica um build `caxi-windows-x64` como artefato do Actions. Esse artefato é para
desenvolvedores; usuários comuns devem usar o download da versão (Release) acima.

## Segurança e privacidade

A seção completa, em inglês, está no [README principal](README.md#security-and-privacy). Resumo:

- O Caxi usa UI Automation (para achar os elementos da janela), um hook de teclado **temporário**
  (instalado só enquanto o modo de rótulos ou de rolagem está ativo) e `SendInput` (cliques
  alternativos, roda do mouse e Win+T para mostrar a barra de tarefas oculta). Não pede
  privilégios de administrador.
- As teclas digitadas **não são gravadas, registradas nem enviadas**. O programa não tem código de
  rede e não envia telemetria. Desde a 2.0.4, o `caxi.log` também não guarda mais o nome dos
  elementos ativados.
- Cada versão publicada traz um arquivo `SHA256SUMS.txt`. Para conferir:
  `Get-FileHash .\caxi-v2.0.9.exe -Algorithm SHA256` no PowerShell e compare com o arquivo.
- **Detecção de antivírus** e **aviso do SmartScreen** são coisas diferentes: a primeira é o
  julgamento de um produto de segurança (programas que usam hook de teclado podem gerar
  falsos positivos de aprendizado de máquina); o segundo é uma verificação de *reputação*,
  comum em programas novos ou sem assinatura, e não diz que o arquivo é malicioso.
- Não desative o antivírus nem crie exclusões para o Caxi. Para relatar uma vulnerabilidade,
  veja o [SECURITY.md](SECURITY.md).

Com um atalho de uma única tecla configurado, o hook de teclado e um hook de mouse deixam de
ser temporários: ficam instalados enquanto o Caxi está ativo. Nada digitado é guardado.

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
