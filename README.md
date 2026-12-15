# QuotaBar
Monitor local de cotas de IA com plugin nativo do painel XFCE como interface principal e dashboard complementar. Linux/XFCE primeiro, arquitetura portátil. CLI primeiro (Codex, Claude Code, Gemini CLI);

## Estado
T01 registrou o protocolo Codex e a compilação da ABI GTK3/libxfce4panel; T07/T09 validaram o plugin visualmente em sessão XFCE real. O adapter Codex está implementado; Claude e Gemini ficam fora do primeiro release. A validação final da coleta Codex deve ocorrer com sessão autorizada no alvo de distribuição.

## Instalação no Arch Linux/Manjaro

O pacote inicial é para **x86_64 com XFCE**. Ele instala o plugin nativo do painel, o daemon, a CLI e o dashboard. Para gerar o pacote a partir deste repositório, instale as dependências de compilação descritas em [docs/DISTRIBUTION-ARCH.md](docs/DISTRIBUTION-ARCH.md) e execute, como usuário comum, na raiz do projeto:

```sh
pnpm version:check
pnpm build:arch-package
sudo pacman -U packaging/arch/quotabar-*.pkg.tar.zst
```

O `makepkg` pode pedir para instalar dependências de build. O módulo XFCE usa a ABI das bibliotecas locais; para outras distribuições ou instalação manual, siga [docs/INSTALL-XFCE.md](docs/INSTALL-XFCE.md). O fluxo manual instala o plugin, mas requer iniciar o daemon separadamente.

## Uso

1. Instale e autentique o **Codex CLI** na sua conta, se quiser consultar cotas Codex. O QuotaBar usa a sessão já autorizada do Codex; sem ela, a cota fica indisponível. Claude Code e Gemini CLI ainda não têm adapters de coleta.
2. Para iniciar o daemon imediatamente e mantê-lo habilitado nas próximas sessões, execute `systemctl --user enable --now quotabar.service` após instalar o pacote. Sem esse comando, o autostart do pacote inicia o daemon ao entrar novamente na sessão XFCE.
3. No painel XFCE, abra **Itens do painel → Adicionar** e escolha **QuotaBar**. Os indicadores de cota aparecem diretamente no painel. Passe o mouse para ver detalhes; clique com o botão direito para **Atualizar agora**, abrir **Propriedades** ou **Abrir dashboard**.
4. Em **Propriedades**, escolha provedores e janelas visíveis, ordem, modelo (quando disponível), modo compacto/detalhado, percentual usado/restante e intervalo de atualização. As preferências são compartilhadas com o dashboard. Você também pode abrir o dashboard pelo lançador de aplicativos.

Para conferir o daemon e pedir uma coleta manual pelo terminal:

```sh
systemctl --user status quotabar.service
quotabar-cli status
quotabar-cli refresh
```

`N/D` indica que a fonte não forneceu dados; não representa 0%. Se a CLI mostrar que o daemon está indisponível, verifique o serviço acima. O dashboard pode ser fechado sem interromper a coleta. Para remover o pacote, consulte [docs/DISTRIBUTION-ARCH.md](docs/DISTRIBUTION-ARCH.md#instalação-e-remoção).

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
