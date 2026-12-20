<p align="center"><img src="assets/caxi-256.png" alt="Caxi" width="128"></p>

# Caxi

**Navegação pelo teclado em qualquer aplicativo do Windows, não só no navegador.**

Aperte um atalho global, letras aparecem sobre tudo o que é clicável na janela
ativa (e na barra de tarefas), digite as letras e o elemento é acionado.
Ative o modo de rolagem e role páginas, documentos e listas com `J K H L`.
É como o Vimium-C, mas para o desktop inteiro: em vez do DOM da página, o Caxi
lê a árvore de acessibilidade do sistema (Microsoft UI Automation).

> **Status: pré-alpha, somente Windows.** A lógica independente de plataforma
> é coberta por testes automatizados (99 testes no total). O código do Windows
> **compila** (verificação cruzada `x86_64-pc-windows-gnu`) e passa no `clippy`
> sem avisos, mas **ainda não foi executado em um Windows real**: siga o
> roteiro em [docs/testing-windows.md](docs/testing-windows.md). Veja
> também as [limitações conhecidas](#limitações-conhecidas).

## Como obter

- **Compilar no Windows** (recomendado), veja [Compilar e executar](#compilar-e-executar-no-windows).
- **Baixar pronto:** aba *Actions* do GitHub, última execução bem-sucedida do
  *CI*, artefato `caxi-windows-x64`. O SmartScreen pode avisar: o `.exe` não é assinado.

## Como usar

1. Abra o `caxi.exe`: aparece a janela de configurações e um ícone na bandeja.
2. Em outro programa, pressione **Ctrl+Alt+F** (padrão) e digite as letras sobre o elemento desejado.
   **Backspace** apaga uma letra, **Esc** cancela. Segure **Shift** ao completar
   a etiqueta para clicar com o botão direito.
3. **Ctrl+Alt+T** mostra só a barra de tarefas (Menu Iniciar, pesquisa, apps
   fixados e abertos, bandeja e ícones ocultos, relógio, configurações rápidas,
   notificações, Visão de tarefas), mesmo com outro programa em primeiro plano.
4. **Ctrl+Alt+S** liga/desliga o modo de rolagem (veja abaixo).
5. Fechar a janela mantém o Caxi na bandeja do sistema.

### Modo de rolagem

| Tecla | Função |
|---|---|
| **Ctrl+Alt+S** | Ativar/desativar o modo |
| `J` / `K` | Rolar para baixo / cima |
| `H` / `L` | Rolar para a esquerda / direita |
| `1` `2` `3` `4` | Velocidade lenta (0,5×) / normal (1×) / rápida (2×) / muito rápida (4×) |
| `N` | Próxima área de rolagem (páginas com várias áreas) |
| `Esc` | Sair |

Segurar a tecla rola continuamente; soltar para na hora. Todas as teclas e
velocidades são configuráveis, assim como suavização, aceleração progressiva,
velocidade máxima, sensibilidade e rolagem horizontal/vertical. Um indicador
discreto mostra a velocidade. As teclas do modo **não interferem na digitação**:
são ignoradas com Ctrl/Alt/Shift/Win pressionados e pausam sozinhas quando um
campo de texto tem o foco.

### Aparência das etiquetas

Em **Aparência**: cor e opacidade (0–100 %) do fundo e das letras, **de forma
independente** (dá para deixar o fundo quase invisível e manter as letras
nítidas), cor e opacidade da borda (ou sem borda), tamanho e espessura da fonte,
margem interna, arredondamento dos cantos, seletor visual de cores + campo HEX,
**prévia em tempo real**, botão **Testar na tela** (etiquetas reais sobre a sua
área de trabalho) e **Restaurar aparência padrão**. A transparência é real
(`UpdateLayeredWindow` com alfa por pixel): o conteúdo atrás da etiqueta aparece.

### Perfis por aplicativo e site

Em **Perfis**: crie, edite, duplique, exclua, importe e exporte perfis.
A resolução segue a prioridade **site > aplicativo > global**, e cada perfil só
sobrescreve o que você marcar como *Personalizar* (o resto é herdado):

- aparência, letras, tamanho das etiquetas, atalhos, velocidades e comportamento
  da rolagem, e ativar/desativar o Caxi naquele contexto;
- **aplicativo:** nome do executável (opcionalmente título e classe da janela);
- **site:** lido da **barra de endereços** do navegador via UI Automation
  (Chrome, Edge, Firefox, Brave, Opera, Vivaldi…), **nunca só do título da janela**.
  Funciona por domínio (inclui subdomínios) e prefixo de caminho (`reddit.com` + `/r/rust`).
- Modelos prontos: Explorador de Arquivos, Chrome, Edge, Firefox, YouTube, Reddit, GitHub.
- O botão *Criar perfil para…* aparece para o programa/site que você estava usando.

## Compilar e executar no Windows

Requisitos: Windows 10 22H2 ou 11, [Rust](https://rustup.rs) 1.95+ (toolchain
`stable-x86_64-pc-windows-msvc`) e as *Build Tools do Visual Studio* com
"Desenvolvimento para desktop com C++" (o `rustup` orienta a instalação).

```powershell
git clone <este repositório> caxi
cd caxi
cargo test --workspace           # opcional
cargo build --release            # gera target\release\caxi.exe
.\target\release\caxi.exe
```

Atalho: `cargo run --release -p caxi`. O executável é autônomo (só usa DLLs do
Windows); o ícone e as informações de versão são embutidos na compilação
(`crates/caxi/build.rs`, `assets/caxi.ico`). Não precisa de administrador.

Verificações usadas no desenvolvimento: `cargo fmt --all`,
`cargo test --workspace`, `cargo clippy --workspace --all-targets`,
`cargo build --release`. Para refazer os ícones a partir de
`assets/caxi-original.png`: `python tools/generate_icons.py` (Pillow, NumPy, SciPy).

## Configurações e migração do Clickless

As configurações ficam em `%APPDATA%\Caxi\config.toml` (log em `caxi.log`).
Na primeira execução, se existir `%APPDATA%\Clickless\config.toml`, o Caxi
**importa** atalho, letras, ativação, inicialização com o Windows e o clique
sintético; o arquivo antigo nunca é apagado. A entrada de inicialização
automática antiga (`Clickless`) é substituída pela nova (`Caxi`), sem iniciar
duas vezes. Arquivos quebrados são guardados como `.bad` e as partes válidas
são aproveitadas.

## Funcionalidades

- Etiquetas sobre botões, links, abas, itens de menu, campos, caixas de seleção…
- Barra de tarefas (uma por monitor, ocultação automática, Windows 10/11, DPI por monitor), com encadeamento automático para o menu aberto.
- Menu Iniciar (Windows 10/11): aplicativos, blocos, pastas, energia, usuário, configurações e pesquisa, com o menu já aberto ou aberto por uma etiqueta da barra de tarefas; as etiquetas acompanham o menu e somem quando ele fecha.
- Tema da interface claro, escuro ou automático, independente das cores das etiquetas.
- Indicador de rolagem que se oculta sozinho após 1 a 10 s (padrão 3 s; opcional).
- Rolagem universal por teclado, com detecção da área de rolagem (UI Automation `ScrollPattern`) e três métodos de entrega.
- Aparência personalizável com transparência real e prévia.
- Perfis por aplicativo/site com herança, importação e exportação.
- Bandeja do sistema, inicialização com o Windows, instância única.
- Sem telemetria, sem rede, sem serviços; menos de ~8 MB de executável.

## Limitações conhecidas

- **Nunca executado em Windows real** por quem escreveu estas alterações; veja o
  roteiro de testes manuais em [docs/testing-windows.md](docs/testing-windows.md).
- Janelas de programas **executados como administrador** não podem ser lidas nem
  controladas por um Caxi comum (limitação do Windows/UIPI).
- Atalhos globais por perfil valem para **aplicativos**, não para **sites**: o
  Windows registra um atalho global por vez e não sabe em qual site você está.
  Perfis de site herdam os atalhos do perfil do navegador.
- A leitura do endereço depende de o navegador expor a barra de endereços à
  acessibilidade; sem isso o Caxi usa o perfil do aplicativo. Não há extensão de
  navegador (avaliada e descartada nesta versão: exigiria um *native messaging
  host* separado, contra o princípio de não ter serviços extras).
- Pausa automática da rolagem em campos de texto é verificada a cada ~0,5 s.
- A prévia dentro da janela usa a fonte do egui (cores/opacidades exatas, glifos
  ligeiramente diferentes); **Testar na tela** mostra o resultado real.
- Aplicativos UWP aparecem como `ApplicationFrameHost.exe` para fins de perfil.
- `Ctrl+Alt+letra` pode colidir com AltGr em teclados como o ABNT2; o Caxi avisa.

## Documentação

[Arquitetura](docs/architecture.md) · [Testes no Windows](docs/testing-windows.md) ·
[Compatibilidade](docs/compatibility.md) · [Como contribuir](CONTRIBUTING.md) ·
[Changelog](CHANGELOG.md)

Licença MIT.
