# Windows test checklist

Everything below needs a real Windows 10 22H2 or Windows 11 machine. Caxi has
been tried by hand on a real Windows machine, but this checklist is not a
record of results: an item that is not ticked should be considered
**unverified**. Please report results (and `%APPDATA%\Caxi\caxi.log`) in an
issue.

Get `caxi-vX.X.X.exe` from the
[latest release](https://github.com/RyanBarreto/Caxi/releases/latest) (or the
[releases list](https://github.com/RyanBarreto/Caxi/releases)), from the CI
artifact `caxi-windows-x64`, or run `cargo run --release -p caxi`.

Sections I-O cover what was added in 0.2.0 (Caxi); section P covers 2.0.1: migration, appearance,
profiles, taskbar, scroll mode; section Q covers 2.0.3: the Start menu is left
to Windows.

## A. Basics
- [ ] Double-click `caxi.exe`: the window opens, a tray icon appears, status says **Ativo**.
- [ ] `%APPDATA%\Caxi\config.toml` and `caxi.log` exist.
- [ ] Launching a second copy raises the first window and exits (no second tray icon).

## B. Hints (try Notepad, Settings, File Explorer, a browser, Calculator)
- [ ] Focus another app, press **Ctrl+Alt+F**: labels appear over buttons/links/fields.
- [ ] Typing a full label activates that element; the window shows "Última ação" with the method used.
- [ ] Labels typed so far dim; non-matching labels disappear; **Backspace** restores them.
- [ ] **Esc** cancels; pressing the shortcut again cancels; **Tab/Enter/arrows** cancel and still reach the app.
- [ ] Typed letters never appear in the target app while hints are shown.
- [ ] Open a menu in the app first (e.g. File), then press the shortcut: the menu stays open (focus not stolen).
- [ ] Alt+Tab to another window while hints are shown: hints disappear by themselves.
- [ ] Holding the shortcut's last key a bit long does not select a hint by accident.
- [ ] A window with no accessible elements shows "Nenhum elemento clicável…" and does not hang.

## C. Displays
- [ ] 125 % / 150 % scaling: labels sit on the right elements.
- [ ] Two monitors with different scaling: labels correct on both, font size follows each monitor.
- [ ] Secondary monitor to the left of / above the primary one (negative coordinates).

## D. Settings
- [ ] **Alterar…**, press **Ctrl+Shift+Space**: it becomes the shortcut and works immediately; pressing the old one does nothing.
- [ ] Capture then press **Esc**: nothing changes and the old shortcut works again.
- [ ] A combination used by another program (e.g. one registered by an AutoHotkey script) shows the "já está sendo usado" message and the old shortcut keeps working.
- [ ] Manual entry: `Win+Shift+K` works; `Ctrl+Banana`, `F`, `Shift+A`, `Alt+F4` are rejected with a clear message.
- [ ] Alphabet: `jkl` (too short), `asdfa` (duplicate), `ação` (invalid) are rejected; `jklfdsa` is accepted and labels change on the next activation.
- [ ] **Desativar** frees the shortcut (the other app receives it again); **Ativar** takes it back.
- [ ] Close and reopen the program: shortcut, alphabet, enabled state and the autostart checkbox are as left.

## E. Background and tray
- [ ] Closing the window (X) keeps the program running; the shortcut still works.
- [ ] Tray icon turns grey when disabled; its tooltip shows the state and shortcut.
- [ ] Tray left-click and **Abrir configurações** reopen the window.  *(Highest risk: depends on the window being woken while hidden.)*
- [ ] Tray **Ativado** toggles and the window reflects it when reopened.
- [ ] Tray **Sair** closes everything and the icon disappears (no ghost icon).

## F. Autostart
- [ ] Tick "Iniciar com o Windows": `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` gets value `Caxi`.
- [ ] Sign out and in: Caxi starts hidden in the tray (no window) and the shortcut works.  *(Also high risk: starting hidden.)*
- [ ] Untick it: the registry value is removed.

## G. Activation fallbacks
- [ ] Find an element that is not activatable: the window explains why.
- [ ] Enable *Avançado → clique do mouse*: the same element now gets a real click, and the pointer returns to where it was.
- [ ] An elevated (administrator) window: Caxi cannot act on it (expected, documented).

## H. Robustness
- [ ] With a hung application in front, press the shortcut: other apps' typing is never blocked; the scan gives up after ~10 s.
- [ ] Delete `config.toml` while closed: a default one is recreated. Corrupt it: the program starts, keeps a `.bad` copy and shows a notice.

## I. Migration from Clickless
- [ ] With an old `%APPDATA%\Clickless\config.toml` (custom hotkey/alphabet) and no `%APPDATA%\Caxi`: first launch imports them and shows a notice; the old file is untouched.
- [ ] If autostart was on under Clickless: after launch only the `Caxi` Run value exists (the `Clickless` one is gone) and sign-in starts a single instance.

## J. Icon
- [ ] `caxi.exe` shows the pineapple/knife icon in Explorer (all view sizes), the window title bar, the taskbar, Alt+Tab and the tray; tray icon turns grey when disabled; background is transparent (no white square).
- [ ] Properties > Details shows product name **Caxi**, description *Keyboard Navigation Tool for Windows* and version 2.0.4.

## K. Appearance
- [ ] Background 0 %, text 100 %: the content behind a label is visible through it and the letters stay readable (use **Testar na tela** over a busy window).
- [ ] Background 100 %, text 30 %: faint letters; border colour/opacity/off, font size/weight, padding and radius change the real labels.
- [ ] HEX field accepts `#FA0`, `FFAA00`; invalid text turns red and is not applied; picker and HEX stay in sync.
- [ ] Live preview matches the real labels' colours/opacities; **Restaurar aparência padrão** restores the amber/black look.
- [ ] Apply bar: nothing reaches the labels until **Aplicar**; **Descartar** reverts.

## L. Profiles
- [ ] Create an app profile for `notepad.exe` that changes the background colour: only Notepad is affected. Disable the profile: it stops applying.
- [ ] Create a site profile for `youtube.com` (Chrome/Edge/Firefox): labels change on youtube.com and subdomains, not on other sites; switching tabs re-evaluates at the next activation. The window title is irrelevant (try a page whose title does not mention the site).
- [ ] Priority: app profile sets alphabet A, site profile sets colour B: on the site both apply; elsewhere in the browser only A.
- [ ] A profile with "Caxi neste contexto: desativado": the shortcut is released there (the app receives it) and works again elsewhere; a site-level "disabled" shows the notice when the shortcut is pressed.
- [ ] Per-app shortcut override works when switching apps (Alt+Tab) and conflicts are reported.
- [ ] Duplicate, delete (with confirmation), export one / all, import (names de-duplicated), restart: everything persists.
- [ ] *Criar perfil para...* buttons appear for the program/site last used.

## M. Taskbar
- [ ] **Ctrl+Alt+T** with any app in front: labels on the Start button, search, pinned and open apps, tray icons, clock, quick settings, notifications, task view. Test Windows 10 and 11.
- [ ] Activating the hidden-icons chevron, the clock or quick settings labels the flyout automatically.
- [ ] Two monitors with the taskbar on both: both are labelled; with different DPI scales the labels are on the right elements.
- [ ] Auto-hide taskbar: it slides in, gets labelled; Esc brings the previous window's focus back.
- [ ] Taskbar on the left/right/top edge.
- [ ] **Ctrl+Alt+F** also labels the taskbar when "Incluir a barra de tarefas" is on, and not when it is off.
- [ ] Shift + label on a tray icon opens its context menu.

## N. Scroll mode
- [ ] **Ctrl+Alt+S**: indicator appears. In Chrome/Edge/Firefox (YouTube feed, Reddit, a news site, a PDF), File Explorer, Notepad, Word/Excel: `J`/`K` scroll continuously while held and stop the moment the key is released; `H`/`L` scroll horizontally where possible.
- [ ] `1`-`4` change speed (0.5x/1x/2x/4x) while scrolling without leaving the mode; the indicator follows; edited speeds in Rolagem take effect after Aplicar.
- [ ] Smooth on/off, acceleration on/off, max speed and sensitivity are noticeable.
- [ ] Page with several scrollable areas (YouTube with the side panel, a chat app): `N` cycles areas and the indicator shows `área n/m`.
- [ ] Click into a text field (address bar, search box): the indicator shows *em pausa* and `j`/`k` are typed normally; leaving the field resumes.
- [ ] Ctrl+J, Alt+Tab, Shift+J are never intercepted. `Esc` and the toggle shortcut leave the mode; switching windows leaves it (configurable).
- [ ] With the mode off, typing is unaffected everywhere.
- [ ] Try the three delivery methods in an app that ignores the default.

## O. Performance and exit
- [ ] Idle CPU ~0 % and RAM stays modest (check Task Manager after an hour in the tray).
- [ ] Scanning a big page (a long web page) never freezes the settings window or the shortcuts.
- [ ] Tray **Sair** and Alt+F4 on the process leave no ghost tray icon, no stuck keyboard hook (type normally afterwards) and no registered hotkeys.

## P. Caxi 2.0.1 (scroll indicator and theme)

Scroll indicator: appears for 3 s, fades in ~0.2 s, scrolling continues; a speed
key shows it again; Esc removes it at once; options in Rolagem (1-10 s, disabled
states); per-profile override works.

Theme: Aparência > Tema da interface switches instantly (system / light / dark),
survives a restart, follows a Windows light/dark change when on "Seguir o
sistema"; every page, dialog, tooltip and the title bar are legible; label colours
and transparency are unchanged.

## Q. Caxi 2.0.3 (the Start menu is left to Windows)

Caxi no longer labels, follows or scrolls the Start menu; Windows' own keyboard
navigation of it must keep working untouched.
- [ ] **Ctrl+Alt+T**, type the label of the Start button: the label session ends,
  the Start menu opens, **no labels appear** over it and no further labels show
  up on their own afterwards (also on a cold start, when the menu is slow).
- [ ] Inside the open Start menu the arrow keys, Tab, type-to-search and Esc
  behave exactly as without Caxi running.
- [ ] Open Start with the Windows key and press **Ctrl+Alt+F**: nothing happens
  (no labels, no keys captured). Same for **Ctrl+Alt+S**: scroll mode does not
  start while Start has the focus.
- [ ] **Ctrl+Alt+T** while Start is open still labels the taskbar (and only the
  taskbar).
- [ ] The Search button of the taskbar and the Search flyout: labelled as in 2.0.2
  (a regression check; the Search code is unchanged).
- [ ] Hidden-icons chevron, clock, quick settings and notifications still label
  their flyout automatically after being activated.
- [ ] A `config.toml` written by 2.0.2 (with `diagnostics = true`) opens without a
  warning, and the settings page no longer has a "Diagnóstico" section.

## S. Caxi 2.0.4 (typing protection, second audit) — **to be run on real Windows**

Automated tests cover the decision logic only; none of these has been run yet.
- [ ] Notepad open, text cursor in it. Press **Ctrl+Alt+S** and immediately type `hjkl123n` fast: every character appears in Notepad; the indicator reads *em pausa*.
- [ ] Same, but with the cursor on a web page (not in a field): after a moment `J`/`K` scroll and are not typed.
- [ ] Click into the browser address bar, type `jkjk` right away (within half a second): note whether a character is lost (known limitation, up to ~0.5 s).
- [ ] An application that exposes no accessibility tree (or Narrator/UIA blocked): with *Pausar ao digitar* on, `J`/`K` are typed instead of scrolling and the indicator says *campo de texto não identificado*. Turn the option off: scrolling works there.
- [ ] While scroll mode is active, open Aparência/Rolagem, turn *Pausar ao digitar* off, **Aplicar**: scrolling resumes at once in a text-free area; turn it on again: typing in a field is protected within ~1 s.
- [ ] While scroll mode is active, change the key bound to *rolar para baixo* (e.g. `J` to `S`), **Aplicar**: `S` scrolls, `J` is typed normally.
- [ ] While scroll mode is active in `notepad.exe`, create a profile for it with *Caxi neste contexto: desativado*, **Aplicar**: scroll mode ends and `J` is typed.
- [ ] While scroll mode is active, press **Alterar…** for a shortcut: scroll mode ends and the capture works.
- [ ] Leave scroll mode on for 5 minutes with continuous use: it never times out (by design).
- [ ] Hint mode: wait 20 s without typing: it ends and typing is normal again.
- [ ] After every case above, type normally in Notepad: no key is lost or stuck (repeat with a key held while the mode ends).
- [ ] Hold **J** (scrolling), then click into a text field: scrolling stops, no letter stays stuck, later `j` characters are typed.

## T. Caxi 2.0.4 (release candidate review) — **to be run on real Windows**

- [ ] In a web page, start scroll mode, hold **J**, then press and release **Shift** while still holding: after releasing J, scrolling stops and no `j` stays repeating.
- [ ] In Notepad with scroll mode on (paused), hold **J**, click outside the field while holding, release: the repetition stops at release, nothing stays stuck.
- [ ] Hold a letter in Notepad, press Ctrl+Alt+S while holding, release: the letter stops repeating.
- [ ] With *delivery = wheel input*, scroll and Tab/click into a field while holding: the pointer returns.
- [ ] **Microsoft Word** (and WordPad, if present): with scroll mode on and the cursor in the text, `hjkl` is typed.
- [ ] A PDF in Edge and in your PDF reader: note whether scroll mode works or says *campo de texto não identificado*.
- [ ] Windows Terminal: note whether `j`/`k` are typed or consumed (known limitation).
- [ ] Turn *exit on window switch* off, disable Caxi for `notepad.exe`, start scroll mode elsewhere and switch to Notepad: the mode ends.
- [ ] Open the tray menu for more than 5 s during scroll mode, close it: typing is normal and nothing keeps scrolling.
- [ ] Press **Win+L** while holding **J**, unlock: `j` types normally and nothing keeps scrolling.
- [ ] Windows 10 x64 and Windows 11 x64: sections R, S and T on each.

## R. Caxi 2.0.4 (security and trust)

- [ ] Properties > Details: Product name Caxi, File description *Keyboard Navigation Tool for Windows*, File and Product version 2.0.4, Original filename caxi.exe, Copyright line present; the icon is the same as before.
- [ ] Double-click starts Caxi **without** a UAC prompt (the manifest requests normal privileges). In Task Manager > Details, "Elevated" is *No*.
- [ ] Hint mode, scroll mode, taskbar labels, profiles and *Start with Windows* behave as in 2.0.3.
- [ ] Activate an element with a long, recognisable name, then open `%APPDATA%\Caxi\caxi.log`: the line says "activated an element via ..." and the name does **not** appear.
- [ ] *Abrir a pasta* (Advanced page) opens Explorer on `%APPDATA%\Caxi`.
- [ ] On a clean Windows install (or VM) without the Visual C++ Redistributable, the release `.exe` starts (static CRT).
- [ ] `Get-FileHash` of the release `.exe` equals its line in `SHA256SUMS.txt`; `gh attestation verify` succeeds.

## U. Caxi 2.0.5 (dynamic profiles) — **to be run on real Windows 10 and Windows 11**

Nothing in this section has been run yet. Give the global, YouTube and VS Code profiles
clearly different label colours and scroll speeds, and watch *Perfil ativo* in the tray menu.

Activation
- [ ] YouTube tab, then VS Code, then Notepad, then YouTube again: YouTube, VS Code, Global, YouTube.
- [ ] Switch tabs with Ctrl+Tab and by mouse; type a new URL; Back and Forward.
- [ ] Site that changes URL without reloading (YouTube video to home; GitHub folders).
- [ ] Two browser windows on different sites: Alt+Tab between them.
- [ ] Minimise, restore, close the browser; Win+D: no profile stays behind.
- [ ] While typing in the address bar, and in F11/video full screen: browser or global profile.
- [ ] Repeat the tab tests on Chrome, Edge, Firefox, Brave, Opera, Vivaldi and Chromium; note failures.
- [ ] Switch tabs while scroll mode is on: speed and keys follow the new site.
- [ ] Site profile with Caxi disabled: the label shortcut reaches the browser there and works again on other tabs.
- [ ] Press the label shortcut immediately after switching tabs, many times: labels use the right colours.

Application picker
- [ ] Friendly names, icons and paths are shown; Chrome, VS Code, Discord, Steam and Notepad++ are found.
- [ ] No duplicates; no obvious Windows internals.
- [ ] *Procurar…* with a portable .exe and a shortcut: the program is **not** started.
- [ ] Keyboard only: open, search, arrows, Enter, Esc, Tab.
- [ ] Scroll the whole list quickly; reopen it 20 times: memory and handle count in Task Manager stay stable.

Management and upgrade
- [ ] Start 2.0.5 over a real 2.0.4 `config.toml` (keep a copy): all profiles load and behave.
- [ ] *Usar site atual* after using a browser; also with the browser minimised (friendly error).
- [ ] Duplicate, delete with confirmation, search, export, import.
- [ ] 125 % and 150 % display scaling: the dialogs fit at the minimum window size.
- [ ] No Caxi process activity growth with no site profile enabled (browser not inspected).
- [ ] `%APPDATA%\\Caxi\\caxi.log` contains no address.
- [ ] File properties show version 2.0.5.

## V. Caxi 2.0.6 (languages) — **to be run on real Windows 10 and Windows 11**

- [ ] First start with Windows in pt-BR, pt-PT, en-US, en-GB, es-ES, es-MX and an unsupported language (fr-FR).
- [ ] Change the Windows display language, sign in again: "auto" follows it; a manual choice does not.
- [ ] Switch among the three languages with the keyboard only (Tab, Enter, arrows/Tab, Enter).
- [ ] After switching: every page, the tray menu and tooltip, the last action and pending warnings change.
- [ ] Every page, the add-profile dialogs and a profile editor in each language, light and dark, at 100/125/150/200 % scaling and at the minimum window size: nothing cut or overlapping.
- [ ] Scroll indicator, including the paused states, in each language.
- [ ] Import/export dialogs: translated title and filter (the dialog buttons follow Windows).
- [ ] Start over a real 2.0.5 `config.toml` (keep a copy): profiles and settings intact.
- [ ] Automatic profile switching never changes the language.
- [ ] "Restore all settings" returns the language to automatic.
- [ ] Hints, scrolling, shortcuts, autostart and taskbar labels work as in 2.0.5.
- [ ] File properties show version 2.0.6.

## W. Caxi 2.0.7 (single keys) — **to be run on real Windows 10 and Windows 11**

Set Z = labels, X = taskbar, C = scroll.

- [ ] Desktop and a web page with nothing focused: Z, X, C act; no letter reaches the app.
- [ ] Google search, address bar, password field, textarea, contenteditable, ChatGPT, Gmail,
      WhatsApp Web, Discord Web, Google Docs — in Chrome, Edge, Firefox, Brave, Opera: letters are typed.
- [ ] Click a field and type "z" immediately; same after Tab, Alt+Tab, Ctrl+L, "/" and page autofocus.
- [ ] Stay idle in a field for 5 minutes, then type "z".
- [ ] Notepad, Word, Excel, VS Code, Discord, WhatsApp, Telegram, Steam chat: letters are typed.
- [ ] Start menu, Search, Explorer address/search/rename, Run, Settings, sign-in prompts.
- [ ] Windows Terminal, PowerShell, CMD, Git Bash, IDE terminals.
- [ ] Hold Z in a field while clicking outside: it keeps repeating, nothing activates.
- [ ] Ctrl as shortcut: tap acts; Ctrl+C/V/Z/A, Ctrl+Shift+Esc, Ctrl+click, Ctrl+wheel and a long hold do not.
- [ ] Alt as shortcut: tap acts without opening the menu; Alt+Tab, Alt+F4, Alt+Enter, Alt+Shift still work.
- [ ] Shift as shortcut: tap acts; Shift+Tab, Shift+click, capitals do not.
- [ ] ABNT2 and US-International: AltGr characters and dead keys, with Ctrl and Alt as shortcuts.
- [ ] No modifier ever stays stuck (on-screen keyboard shows the state).
- [ ] Sticky Keys on: modifier taps do not act.
- [ ] Capture Z, Ctrl, Alt, Shift, Ctrl+Shift+F in settings; Esc cancels; typing "Ctrl" + Enter works.
- [ ] Duplicate and scroll-key shortcuts are refused; profile switching changes the keys.
- [ ] Hint mode and scroll mode: priority as in docs/architecture.md; C toggles scroll off.
- [ ] Lock the PC while holding a key; unlock; shortcuts still work.
- [ ] Quit Caxi while holding a key: nothing stays stuck.
- [ ] No single key configured: no difference from 2.0.6.
- [ ] CPU and memory against 2.0.6 (idle 10 min, and typing), with and without a single key.
- [ ] 2.0.6 `config.toml` loads with profiles intact; file properties show 2.0.7.

## X. Caxi 2.0.8 — **executar em Windows 10 e 11 reais**

Para cada atalho: Alterar… → pressionar → Confirmar → Aplicar. Marque o resultado real.

Captura
- [ ] A–Z, Ç, 0–9, NumPad 0–9 e + - * / , Enter (Num Lock ligado e desligado).
- [ ] Ctrl, Alt, Shift: qualquer lado e “Somente este lado”.
- [ ] Caps, Num e Scroll Lock (o estado não muda na captura), Pause.
- [ ] Esc, Delete, Backspace, Tab, Insert, Home, End, PgUp, PgDn, setas.
- [ ] ABNT2: `' [ ] ; , . / \ - =`, `´ ~`, Shift+`´`, Shift+`~`, Shift+6 (¨), AltGr+Q.
- [ ] Repetir em US, US-International, espanhol e PT-PT; trocar o layout com o Caxi aberto.

Acionamento (etiquetas, barra de tarefas, rolagem)
- [ ] Z, `;`, `[`, Caps Lock, Home e Ctrl: Área de Trabalho, Explorador, página comum,
      YouTube fora de campos, no Chrome, Edge e Firefox.
- [ ] A tecla é digitada em: barra de endereços, busca do Google, comentários, contenteditable,
      WhatsApp, Discord, ChatGPT, Bloco de Notas, Word, VS Code, terminal, senha, renomear.
- [ ] Caps Lock: fora de texto não alterna; digitando alterna; após pausar/encerrar volta ao normal.
- [ ] Com etiquetas visíveis, a letra do atalho ainda seleciona a etiqueta.
- [ ] Digitar João, Ação, Configuração, Você, Café, Não, Português com E e ´ como atalhos.
- [ ] Ctrl+C/V/Z/A/S, Ctrl+clique, Ctrl+roda, Alt+Tab, Alt+F4, Alt+Enter, Shift+A/1/seta/clique.
- [ ] AltGr não aciona “Ctrl” nem “Alt”.
- [ ] Segurar a tecla executa uma vez; Alt+Tab rápido e toque imediato não perdem digitação.

Configuração
- [ ] Os três modos de proteção, global e por perfil; senha continua protegida em “Sempre ativo”.
- [ ] Conflito Ctrl × Ctrl esquerdo é recusado; reiniciar preserva `+ - = \`.
- [ ] config.toml da 2.0.7 carrega sem perdas.
- [ ] Encerrar o Caxi (inclusive pelo Gerenciador de Tarefas) deixa o teclado normal.

