# Clickless

**Navegação pelo teclado em qualquer aplicativo, não só no navegador.**

Aperte um atalho global, letras aparecem sobre tudo o que é clicável na janela
ativa, digite as letras e o elemento é acionado. É como o Vimium-C, mas para o
desktop inteiro: em vez do DOM da página, o Clickless lê a árvore de
acessibilidade do sistema (Microsoft UI Automation no Windows).

> **Status: pré-alpha, somente Windows.** A lógica independente de plataforma
> tem 36 testes unitários. O código do Windows compila e passa no
> `clippy -D warnings` em verificação cruzada, mas **ainda não foi executado
> em um Windows real.** Siga o roteiro em
> [docs/testing-windows.md](docs/testing-windows.md).

## Como obter

- **Baixar pronto:** aba *Actions* do GitHub, última execução bem-sucedida do
  *CI*, artefato `clickless-windows-x64` (o SmartScreen pode avisar: o `.exe` não é assinado).
- **Compilar:** instale o [Rust](https://rustup.rs) 1.95+ e rode
  `cargo run --release -p clickless`.

## Como usar

1. Abra o `clickless.exe`: aparece a janela de configurações e um ícone na bandeja.
2. Em outro programa, pressione **Ctrl+Alt+F** (padrão).
3. Digite as letras sobre o elemento desejado. **Backspace** apaga uma letra, **Esc** cancela.
4. Ao fechar a janela, o Clickless continua na bandeja do sistema.

Na janela você altera o atalho (basta pressioná-lo), as letras das etiquetas e
a opção de iniciar com o Windows. As configurações ficam em
`%APPDATA%\Clickless\config.toml` e o registro de eventos em `clickless.log`, na mesma pasta.

Veja o [README em inglês](README.md) para limitações conhecidas, arquitetura e como contribuir.
