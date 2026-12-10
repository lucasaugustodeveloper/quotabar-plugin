# Arquitetura
## Stack proposta
Tauri 2, Rust, Tokio, Reqwest, Serde, React, TypeScript, Vite, Tailwind CSS, shadcn/ui, Zustand, Zod, pnpm, Cargo Workspace, Biome, Clippy, Vitest, Cargo Test, GitHub Actions. Keyring/Secret Service quando necessário. SQLite somente para histórico futuro. Licença MIT sugerida, a confirmar.
## Fluxo
Plugin XFCE (C/GTK3), CLI Rust e dashboard Tauri opcional -> IPC local -> daemon Rust (scheduler/cache) -> registry -> adapters CLI/web -> fontes externas. Snapshots normalizados retornam aos clientes. O daemon é a única autoridade de coleta e não depende da UI. Core não importa Tauri. Plataforma isola integração nativa. Para cotas Codex, usar o `codex app-server` e validar o método `account/rateLimits/read` no spike; os demais provedores mantêm adapters independentes.
## Estrutura alvo
apps/{daemon,cli,desktop}; apps/desktop/{src,src-tauri}; plugins/xfce/{src,resources,data}; crates/{core,providers,credentials,platform}; packages/{ui,contracts}; tests; docs. Começar pequeno e extrair módulos conforme necessidade.
## Contrato conceitual
ProviderUsage: provider (codex|claude|gemini), source (cli|web), plan?, account?, status, windows[], updatedAt?, error?. UsageWindow: id, label, period (session|daily|weekly|monthly|custom), durationSeconds?, usedPercent?, remainingPercent?, resetsAt? (ISO 8601 UTC), model?, sharedQuotaId?. Campos desconhecidos são null; timestamps absolutos; percentuais 0–100. Não inferir compartilhamento sem evidência. Cache por conta/fonte; deduplicar apenas identidade de cota confirmada.
## Operação
Consultas em paralelo com timeout, sem sobreposição por fonte, backoff com jitter e respeito a rate limits. Cache último sucesso e estado de erro separados. UI recalcula reset localmente; ao expirar, consultar fonte sem assumir renovação. Subprocessos sem shell, argumentos fixos, saída validada e limite de tamanho.
## Plataforma
Plugin nativo XFCE: C, GTK3, libxfce4panel, Meson/Ninja e pkg-config. Validar ABI e dependências na distribuição alvo. Preferir plugin externo quando suportado para isolamento. GenMon opcional para spike; não substitui o plugin definitivo. Dashboard Tauri secundário; tray genérico apenas fallback opcional. KDE, Waybar, Polybar, GNOME e outros SO exigem adapters próprios; não prometer binário universal.

## IPC e ciclo de vida
Unix Domain Socket no Linux, caminho sob $XDG_RUNTIME_DIR/quotabar/ com diretório privado (0700) e socket restrito ao usuário (0600); falhar de forma segura se runtime dir inválido. Protocolo JSON UTF-8 delimitado por newline, versão 1, limite de mensagem e timeout. Operações get_snapshot, refresh, get_settings, update_settings; validar esquema e lista de opções, rejeitar desconhecidas. Nunca transportar credenciais. A UI usa polling local assíncrono inicialmente; coleta externa a cada 5 min por padrão. Daemon único por usuário e reconexão com backoff. O pacote Arch fornece serviço systemd de usuário iniciado pelo autostart da sessão XFCE; em desenvolvimento o daemon é iniciado manualmente. Fechar UI não encerra daemon; remover plugin não apaga configurações. AppImage apenas para dashboard; plugin exige instalação nativa compatível com XFCE.

## Workspace alvo
```text
apps/daemon/
apps/cli/
apps/desktop/{src,src-tauri}/
plugins/xfce/
  src/{plugin.c,provider-widget.c,usage-bar.c,preferences.c,ipc-client.c}
  resources/{icons,style.css}
  data/quotabar.desktop.in
  meson.build
crates/{core,providers,credentials,platform}/
packages/{ui,contracts}/
tests/
docs/
```
