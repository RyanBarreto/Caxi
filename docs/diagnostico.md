# Modo de diagnóstico (Caxi 2.0.2)

Serve para descobrir por que o Caxi não etiqueta o menu Iniciar ou a Pesquisa.
Fica desligado por padrão e não exige recompilar.

## Como ligar (qualquer um)
1. Caxi > Configurações > **Diagnóstico** > marcar *Registrar diagnóstico…* e salvar.
2. Iniciar com o argumento `--diagnostico` (atalho: `caxi.exe --diagnostico`).
3. Definir a variável de ambiente `CAXI_DIAG=1` antes de abrir o Caxi.
4. Criar um arquivo vazio `caxi-diagnostico.on` em `%APPDATA%\Caxi`.

## Onde está o log
`%APPDATA%\Caxi\caxi-diagnostico.log` (cole esse endereço no Explorador).
Ao passar de 2 MB o arquivo é renomeado para `caxi-diagnostico.log.old`.

## Como coletar
Ligue o diagnóstico, abra o menu Iniciar, pressione o atalho principal do Caxi,
depois repita com a pesquisa ("calculadora"). Envie o arquivo.

## O que ler no log
- `start_scan ... foreground=[...]`: a janela em primeiro plano, e as linhas
  `surface candidate ... chosen=`: quais janelas do Iniciar/Pesquisa foram vistas
  e quais foram escolhidas.
- `scan hwnd=... strategy=... found=… kept=… discarded=… (motivos)`: o que cada
  estratégia de UI Automation encontrou e por que descartou o resto.
- `label X idx=… source=… strategy=… class=… rect=… overlaps_menu=…`: **origem de
  cada etiqueta**, inclusive a "S": a segunda etiqueta (alfabeto `asdfghjkl`);
  `overlaps_menu=false` indica que o elemento está fora do menu.
- `z-order: ... menu_above_overlay=true|false band=…`: se `true`, o menu é
  desenhado por cima das etiquetas (as etiquetas existem, mas ficam escondidas).
- `activate request` / `activated via`: método usado ao digitar a etiqueta.

## Privacidade
Não são gravados textos digitados, consultas de pesquisa, títulos de janela nem
nomes dos itens; apenas processos, classes, retângulos, contagens e tempos.
