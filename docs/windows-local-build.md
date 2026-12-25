# Compilar o Caxi 2.0.7 localmente no Windows (Rust MSVC)

Este guia gera o `caxi.exe` na sua máquina com a mesma toolchain usada pelo
workflow de release (`x86_64-pc-windows-msvc`, runtime C estático). Nada aqui
envia arquivos a serviços externos, desativa proteções do Windows ou usa
empacotadores/ofuscação.

> **Status:** o código-fonte desta revisão foi verificado por `cargo test` e
> `clippy` no Linux e por `cargo clippy` com alvo Windows (somente verificação
> de tipos). **Ele ainda não foi compilado nem executado em Windows real.** O
> primeiro build seu é o primeiro teste real. O binário local **não** é um
> release oficial; não o publique como tal.

## 1. Pré-requisitos (uma vez)

1. **Windows 10 ou 11, 64 bits.**
2. **Ferramentas de build do Visual Studio.** Baixe "Build Tools for Visual
   Studio" em <https://visualstudio.microsoft.com/downloads/> (seção *Tools for
   Visual Studio*) e instale a carga de trabalho **"Desenvolvimento para desktop
   com C++"**. Ela traz o `link.exe` e o Windows SDK (necessário para o
   `rc.exe`, que o `build.rs` usa para embutir ícone, manifesto e versão).
3. **Rust via rustup**, de <https://rustup.rs>. Escolha o host
   `x86_64-pc-windows-msvc` e o canal `stable` (o projeto exige Rust 1.95 ou
   mais novo):

   ```powershell
   rustup default stable-x86_64-pc-windows-msvc
   rustup component add rustfmt clippy
   rustc -Vv
   cargo -V
   ```

   Guarde a saída de `rustc -Vv`: ela identifica a toolchain do seu build.

## 2. Obter e conferir o código

1. Extraia `caxi-source-v2.0.7.zip` em uma pasta curta, por exemplo
   `C:\src\caxi-source-v2.0.7`.
2. Compare o hash do ZIP com o informado no checklist de entrega:

   ```powershell
   Get-FileHash .\caxi-source-v2.0.7.zip -Algorithm SHA256
   ```

## 3. Verificar, testar e compilar

Na pasta do projeto:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-local.ps1
```

O `-ExecutionPolicy Bypass` vale só para esse processo. O script:

1. confere Rust (host `x86_64-pc-windows-msvc`, 1.95 ou mais novo), Cargo,
   rustfmt, Clippy, ferramentas C++ do MSVC e Windows SDK, e lista o que faltar;
2. executa `fmt --check`, `clippy`, `test` e `build --release`, com `--locked` e
   alvo MSVC explícito, parando no primeiro erro;
3. confere que o `.exe` é x64 e não depende de `VCRUNTIME140.dll`;
4. copia o resultado para `dist\caxi-v2.0.7.exe`, gera `dist\SHA256SUMS.txt`
   (somente do executável) e mostra versão, tamanho e SHA-256.

Tudo fica registrado em `build-local-log.txt` (contém caminhos locais; revise
antes de compartilhar). O script não instala nada nem muda configurações globais.

## 4. Registrar o que foi gerado

Guarde o log, a saída de `rustc -Vv` e o SHA-256. O hash do seu build pode
diferir do hash do release, gerado em outra máquina.

Opcional, no "Developer PowerShell for VS":

```powershell
dumpbin /dependents .\dist\caxi-v2.0.7.exe
```

Esperado: somente DLLs do Windows.

## 5. Ver o que o Microsoft Defender diz (sem mudar proteções)

* **Não** adicione exclusões e **não** desative a proteção em tempo real.
* Se o Defender bloquear ou colocar `caxi.exe` em quarentena, abra
  *Segurança do Windows → Proteção contra vírus e ameaças → Histórico de
  proteção* e anote o nome exato da detecção e a data. No PowerShell:

  ```powershell
  Get-MpThreatDetection | Select-Object InitialDetectionTime, ThreatID, Resources
  Get-MpThreat | Select-Object ThreatID, ThreatName, SeverityID
  ```

* Para varrer um arquivo manualmente (uma varredura local, sem envio):

  ```powershell
  Start-MpScan -ScanType CustomScan -ScanPath "C:\src\caxi-source-v2.0.7\dist\caxi-v2.0.7.exe"
  ```

* O Windows pode enviar amostras automaticamente à Microsoft, conforme a opção
  *Envio automático de amostras* da sua instalação. Isso é configuração sua e
  este guia não a altera. Se preferir controlar o envio, decida isso antes de
  compilar.
* Se o binário for bloqueado e você precisar testá-lo, faça-o em uma **máquina
  virtual separada**, não enfraquecendo o Windows principal.

## 6. Testar em Windows real

Siga `docs/testing-windows.md`. Para esta revisão, as seções **S** e **T** são as mais
importantes (proteção de digitação do modo de rolagem). Antes delas, teste em um
ambiente descartável e **nunca com senhas reais** nos campos usados.

Teste mínimo de segurança antes de qualquer outra coisa:

1. Abra o Bloco de Notas, clique no texto e pressione **Ctrl+Alt+S**.
2. Digite rapidamente `hjkl123n`. Todos os caracteres devem aparecer.
3. Pressione **Esc** e digite novamente: tudo normal.
4. Feche o Caxi pelo ícone da bandeja (**Sair**) e digite: nenhum atraso, tecla
   presa ou atalho preso.

## 7. Problemas comuns

| Sintoma | Causa provável |
|---|---|
| `linker 'link.exe' not found` | Carga de trabalho C++ não instalada ou terminal aberto antes da instalação. Reabra o terminal. |
| Erro em `build.rs` falando de `rc.exe` / `winresource` | Windows SDK ausente. Reinstale a carga de trabalho C++ com o Windows SDK. |
| `package requires rustc 1.95` | `rustup update stable`. |
| Cargo quer atualizar o `Cargo.lock` | Use `--locked` e anote o erro; não regenere o lock. |
| Arquivo em `target\` sumiu durante o build | O antivírus pode ter agido sobre um artefato; veja o histórico de proteção (seção 5). |
| Download de crates falha | Rede/proxy; o build precisa de acesso a `crates.io` e `static.crates.io`. |

## 8. O que NÃO fazer

* Não publicar o binário local como release oficial.
* Não usar o executável MinGW anterior (`…-UNOFFICIAL-mingw-build.exe`) como
  referência: é de outra toolchain.
* Não compactar, empacotar ou ofuscar o `.exe`.
