# HaxeFlixel IDE (Android) — Rust + Tauri 2

IDE de HaxeFlixel para celular. Núcleo em **Rust** (`core/`), interface moderna em HTML/CSS/JS (`ui/`, sem build step),
casca **Tauri 2** (`src-tauri/`). Compila **HTML5 dentro do app**; **Windows/APK** via GitHub Actions com o **seu** `build.yml`.

## O que tem
- Vários projetos, modelos (Coletor de moedas / Em branco), sidebar de arquivos (criar, renomear, excluir, mover, enviar assets).
- Editor com realce Haxe/XML/YAML, auto-salvar, barra de símbolos para o teclado do celular, links de erro do compilador → linha.
- **Jogar** no app: o build HTML5 é servido por um servidor HTTP local em Rust (127.0.0.1) num iframe.
- **IA (OpenRouter, sua chave)**: lê/edita arquivos do projeto, roda o build, vê o log e se corrige sozinha.
- **GitHub**: cria repositório (público/privado, você escolhe) com `gh`/`git` do Termux, envia o projeto, lista e baixa builds.

## Como o Haxe roda no Android (não existe Haxe nativo para Android)
O app conversa com o Termux por uma pasta compartilhada (`/storage/emulated/0/HaxeFlixelIDE/.jobs`): o app grava um
script, o **agente** (`hxide-agent.sh`, rodando no Termux) executa e devolve log + código de saída. Sem intents, sem permissões extras.
O setup instala `proot-distro` + Debian, `apt install haxe neko` (se a versão for < 4.3, compila o Haxe 4.3.7 do código-fonte — melhor esforço)
e copia o toolchain embutido (`toolchain/`: Lime, OpenFL, Flixel, hxp, format — patchados, ver `toolchain/PATCHES.md`).

## Usar
1. Instale o APK (veja “Gerar o APK”) e dê **Acesso a todos os arquivos** ao app (Ajustes do Android).
2. Instale o Termux. No app: aba **Build → Ambiente** → copie o comando e cole no Termux (deixe aberto).
3. Toque em **Instalar ambiente Haxe** (uma vez). Depois, **Jogar** compila e roda.
4. IA: Configurações → chave do OpenRouter + modelo.
5. GitHub: no Termux, `gh auth login` (uma vez). Em Build, cole o seu `build.yml` e toque em **Enviar para o GitHub**.

## Gerar o APK
Suba esta pasta para um repositório no GitHub: o workflow `.github/workflows/android.yml` roda os testes e gera o APK
(artefato `haxeflixel-ide-apk`). Localmente: `cargo install tauri-cli --version "^2"`, `cargo tauri icon src-tauri/icons/icon.png`,
`cargo tauri android init`, aplicar as permissões do workflow no `AndroidManifest.xml`, `cargo tauri android build --apk --debug`.

## Desenvolver no computador (sem Android)
```
HXIDE_HOME=/tmp/ws cargo run -p hxide-core --bin hxide-dev -- 1420   # abre http://127.0.0.1:1420
cargo test -p hxide-core
```
Para testar builds localmente, rode o agente com `HXIDE_LOCAL=1 bash /tmp/ws/hxide-agent.sh` (usa o `haxe`/`neko` do PATH).

## Estado da verificação
- Testado aqui: 17 testes Rust; UI no Chromium (mobile); setup, build HTML5 e jogo rodando com o toolchain embutido;
  loop da IA contra um servidor OpenRouter **simulado**; scripts de job validados com `bash -n`.
- **Não testado aqui** (sem Android/Termux/GitHub): o APK Tauri, `proot-distro`/Haxe em ARM64, `gh` com repositório real, OpenRouter real.
