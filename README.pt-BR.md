# Clickless

**Navegação pelo teclado em qualquer aplicativo, não só no navegador.**

Aperte um atalho, letras aparecem sobre tudo o que é clicável na janela ativa,
digite as letras e o elemento é acionado. Como o Vimium-C, mas para o
desktop inteiro: em vez do DOM da página, o Clickless lê a árvore de
acessibilidade do sistema (UI Automation no Windows, AT-SPI2 no Linux).

> **Status: pré-alpha.** O backend do Windows é um rascunho ainda não compilado
> em uma máquina real. O núcleo independente de plataforma tem testes unitários.

Para compilar no Windows: instale o [Rust](https://rustup.rs) e rode
`cargo run --release -p clickless`. Atalho padrão: **Ctrl+Alt+F**.

Veja o [README em inglês](README.md) para roadmap, limitações e como contribuir.
