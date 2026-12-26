# Caxi 2.0.8 (pre-alpha)

**Ainda não testado em Windows real.**

## Causas dos problemas da 2.0.7

| Sintoma | Causa | Como foi comprovada | Correção |
|---|---|---|---|
| Ctrl, Alt, Shift não eram capturados | O winit envia `ModifiersChanged` antes da tecla; o egui também emite `ControlLeft` etc., que anulava o toque. Os testes só simulavam `ModifiersChanged` | Leitura do código do winit 0.30 e egui-winit 0.38 | Captura por hook nativo |
| Teclas simples não agiam em páginas do Chrome/Edge | A raiz de toda página oferece `TextEditPattern`; a regra ignorava o "somente leitura" | Leitura do código do Chromium (`ax_platform_node_win.cc`); teste de regressão | `TextEdit` só conta se o elemento não for somente leitura |
| Caps Lock não podia ser escolhido | O egui o entrega com um nome que o Caxi não reconhecia | Código do egui e do capturador | Modelo de teclas ampliado |
| Teclado numérico indistinto; C/V/X com Ctrl | egui não separa o NumPad e transforma Ctrl+C/V/X em comandos | Código do egui-winit | Captura nativa |
| Delete, Espaço, Tab etc. recusados | Regra de validação da 2.0.7 | `hotkey.rs` | Aceitos com aviso |

Letras e números: a causa identificada é a classificação de foco em navegadores. Falhas em
**outros** programas não foram reproduzidas; se persistirem, use o log de depuração (linha
`focus classified`) para ver como o foco foi classificado. Outras causas possíveis, não
comprovadas: cursor de sistema mantido por um programa; foco `Pane`/`Window` (desconhecido);
teclas vindas de acesso remoto ou remapeador (ignoradas por projeto).

## 2.0.7 comparada à 2.0.8

| | 2.0.7 | 2.0.8 |
|---|---|---|
| Teclas sozinhas | A–Z, 0–9, F1–F24, Insert, Home, End, PgUp, PgDn, Ctrl/Alt/Shift | + símbolos, acentos, NumPad, travas, Pause, edição, setas, lados |
| Shift/AltGr + símbolo | não | sim |
| Proteção contra digitação | fixa | Inteligente, Sempre ativo, Desativada (por perfil) |
| Captura | egui, confirmação imediata | hook nativo, Confirmar/Limpar/Cancelar |
| Toque de modificador | até 700 ms | até 1000 ms |

## Limitações conhecidas

- Nada foi testado em Windows real; os testes sob Wine não cobrem UI Automation.
- O acionamento das funções (não só a captura) não foi exercitado de ponta a ponta.
- ABNT2, US-International, espanhol, português de Portugal e teclas mortas não foram
  testados com os layouts reais.
- Teclas mortas com Shift em alguns layouts podem não ser reconhecidas como mortas.
- Símbolos são gravados pela tecla virtual: ao trocar de layout, o rótulo muda para o que a
  mesma tecla virtual produz.
- O campo "digitar" exige Enter e usa o layout ativo naquele momento.
- As teclas do modo de rolagem continuam restritas a letras, números e navegação.
- Com o Num Lock desligado, o NumPad equivale às teclas de navegação.
- Aplicativos elevados não entregam teclas a um Caxi sem elevação.
