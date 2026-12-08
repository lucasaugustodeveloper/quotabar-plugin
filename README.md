# QuotaBar
Monitor local de cotas de IA com plugin nativo do painel XFCE como interface principal e dashboard opcional. Linux/XFCE primeiro, arquitetura portátil. CLI primeiro (Codex, Claude Code, Gemini CLI);

## Estado
Spike T01 em andamento: testes de protocolo Codex com saída sanitizada e compilação/ABI GTK3/libxfce4panel preparados. O teste visual em painel XFCE real continua pendente; daemon, plugin e dashboard ainda não foram implementados.

## Desenvolvimento previsto
Rust estável, Cargo, Node.js 26.14.0 LTS, pnpm, Tauri 2 (dashboard), compilador C, GTK3, libxfce4panel, Meson, Ninja, pkg-config e dependências nativas da distribuição. Consulte https://v2.tauri.app/start/prerequisites/ para instalação. Não instale dependências globais automaticamente.

## Interfaces
O plugin exibe cotas permanentemente no painel, sem abrir janelas. O daemon Rust fornece snapshots para o plugin, CLI e dashboard. GenMon é apenas uma prova de conceito opcional. Consulte docs/PANEL.md e ADR-002.
