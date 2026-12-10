# QuotaBar
Monitor local de cotas de IA com plugin nativo do painel XFCE como interface principal e dashboard complementar. Linux/XFCE primeiro, arquitetura portátil. CLI primeiro (Codex, Claude Code, Gemini CLI);

## Estado
T01 registrou o protocolo Codex e a compilação da ABI GTK3/libxfce4panel; T07/T09 validaram o plugin visualmente em sessão XFCE real. O adapter Codex está implementado; Claude e Gemini ficam fora do primeiro release. A validação final da coleta Codex deve ocorrer com sessão autorizada no alvo de distribuição.

## Desenvolvimento previsto
Rust estável, Cargo, Node.js 26, pnpm 11, Tauri 2, compilador C, GTK3, libxfce4panel, json-glib, Meson, Ninja, pkg-config e dependências nativas da distribuição. Consulte https://v2.tauri.app/start/prerequisites/ para a lista do Tauri por distribuição; este projeto não instala dependências globais automaticamente. No ambiente do spike foram observados Rust 1.97.1, Node 26.8.2, pnpm 11.13.1, GTK 3.24.52, libxfce4panel 4.20.8, json-glib 1.10.8 e Ninja 1.13.2. Meson não está instalado no sistema; setup, compilação e testes locais foram validados com Meson 1.12.1 temporário em `/tmp`.

## Build e checks locais
Na raiz do repositório:

```sh
pnpm install --frozen-lockfile
pnpm build
pnpm lint
pnpm typecheck
pnpm test
```

Os scripts de raiz compilam workspace Rust e frontend do dashboard Tauri. Para configurar e compilar o plugin XFCE, instale Meson junto das dependências GTK/libxfce4panel/json-glib. Configure `prefix` e `libdir` conforme `pkg-config --variable=prefix libxfce4panel-2.0` e `pkg-config --variable=libdir libxfce4panel-2.0`, depois compile e teste:

```sh
XFCE_PREFIX="$(pkg-config --variable=prefix libxfce4panel-2.0)"
XFCE_LIBDIR="$(pkg-config --variable=libdir libxfce4panel-2.0)"
MESON_LIBDIR="${XFCE_LIBDIR#"$XFCE_PREFIX"/}"
meson setup build/xfce plugins/xfce --prefix="$XFCE_PREFIX" --libdir="$MESON_LIBDIR"
meson compile -C build/xfce
meson test -C build/xfce
```

O fluxo de instalação, remoção e smoke test está em [docs/INSTALL-XFCE.md](docs/INSTALL-XFCE.md).

Para iniciar o daemon no ambiente de sessão atual e consultar o snapshot pelo terminal:

```sh
cargo run -p quotabar-daemon
cargo run -p quotabar-cli -- status
cargo run -p quotabar-cli -- refresh
```

O daemon usa `$XDG_RUNTIME_DIR/quotabar/`; exige o diretório de runtime existente, privado e pertencente ao usuário atual. No pacote Arch, um serviço `systemd --user` é iniciado automaticamente pelo autostart da sessão XFCE. O comando de diagnóstico não inicia processos automaticamente.

O setup Meson falha explicitamente se `gtk+-3.0`, `libxfce4panel-2.0`, `json-glib-1.0` ou `gio-unix-2.0` não estiver disponível no `pkg-config`. O build Tauri completo também requer as dependências nativas listadas na documentação oficial do Tauri para a distribuição local. No pacote Arch, o dashboard é incluído, mas continua independente do ciclo de vida do daemon e do plugin.

## Distribuição

O primeiro pacote alvo é Arch Linux/Manjaro x86_64. O pacote Arch integra plugin XFCE, dashboard nativo, daemon e CLI; WebKitGTK é instalado como dependência de runtime. O plugin é compilado para a ABI XFCE local, portanto não é um binário universal entre distribuições. Consulte [docs/DISTRIBUTION-ARCH.md](docs/DISTRIBUTION-ARCH.md). O código usa [licença não comercial](LICENSE) com [termos adicionais](LICENSE-ADDITIONAL-TERMS.md) para redistribuição gratuita do código-fonte modificado; não é uma licença open source aprovada pela OSI.

## Interfaces
O plugin exibe cotas permanentemente no painel, sem abrir janelas. O daemon Rust fornece snapshots para o plugin, CLI e dashboard. GenMon é apenas uma prova de conceito opcional. Consulte docs/PANEL.md e ADR-002.

O contrato de comunicação entre clientes e daemon está descrito em [docs/evidence/IPC-V1.md](docs/evidence/IPC-V1.md) e implementado em `crates/core`.
