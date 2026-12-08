# QuotaBar
Monitor local de cotas de IA com plugin nativo do painel XFCE como interface principal e dashboard opcional. Linux/XFCE primeiro, arquitetura portátil. CLI primeiro (Codex, Claude Code, Gemini CLI);

## Estado
Documentação inicial; nenhum código implementado. Comece por AGENTS.md e docs/TASKS.md. Valide os provedores, o plugin GTK3 e o IPC local antes de implementar a interface completa.

## Desenvolvimento previsto
Rust estável, Cargo, Node.js 26.14.0 LTS, pnpm, Tauri 2 (dashboard), compilador C, GTK3, libxfce4panel, Meson, Ninja, pkg-config e dependências nativas da distribuição. Consulte https://v2.tauri.app/start/prerequisites/ para instalação. Não instale dependências globais automaticamente.

## Interfaces
O plugin exibe cotas permanentemente no painel, sem abrir janelas. O daemon Rust fornece snapshots para o plugin, CLI e dashboard. GenMon é apenas uma prova de conceito opcional. Consulte docs/PANEL.md e ADR-002.
