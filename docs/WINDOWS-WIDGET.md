# Widget sempre visível no Windows

O objetivo é exibir no Windows as cotas do mesmo daemon Codex que roda no WSL. A superfície inicial em desenvolvimento é uma appbar Win32 hospedada pela janela Tauri existente. Ela não usa o Widgets Board nem um ícone de bandeja como indicador principal.

## Estado atual

- `apps/desktop/src-tauri/src/lib.rs` contém o registro inicial da appbar inferior no monitor principal.
- O experimento é opt-in: defina `QUOTABAR_WINDOWS_APPBAR=1` no processo que inicia o Tauri.
- A appbar registra e remove sua reserva de espaço no ciclo de vida da janela.
- O cliente Windows ainda não recebe snapshots: o IPC implementado pelo dashboard usa Unix Domain Socket, e a variante não Unix retorna indisponível.
- O visual e o encaixe ainda precisam ser conferidos em Windows real. O protótipo ainda não acompanha notificações de mudança de monitor, resolução ou posição da barra de tarefas.

## Matriz inicial de suporte

| Item | Alvo inicial | Situação |
|---|---|---|
| Windows | Windows 11 x64 | Host confirmado: Windows 11 Pro, build 26200, 64-bit; appbar ainda não validada |
| Windows 10 | Fora do suporte inicial | Não validado |
| ARM64 | Fora do suporte inicial | Não validado |
| WebView2 | Runtime instalado ou disponível pelo bootstrapper do instalador futuro | Runtime instalado: `159.0.4402.78` (informado pelo usuário) |
| Escala/DPI | Escalas de Windows 100% e 200% na primeira validação | Host informado em 100% (1x); escala por monitor e 200% pendentes |
| Monitores | Um e múltiplos monitores; monitor principal inicialmente | Host informou duas entradas; uma reporta `2560x1440`; papel de cada monitor pendente |
| Barra de tarefas | Borda inferior inicialmente | Host informou barra na borda inferior do monitor principal; outras orientações e posições pendentes |

A matriz é um plano de validação, não uma declaração de compatibilidade. A identificação do SO, edição, arquitetura, versão WebView2, escala atual e posição da barra de tarefas do host foi confirmada. A escala por monitor, a segunda tela e a validação visual da appbar continuam pendentes.

Inventário do host informado em 2026-12-28: `Win32_OperatingSystem` retornou `Microsoft Windows 11 Pro`, versão `10.0.26200`, build `26200`, arquitetura `64-bit`. A consulta anterior ao registro retornou `DisplayVersion=25H2`, `CurrentBuild.UBR=26200.10251` e `PROCESSOR_ARCHITECTURE=AMD64`; `ProductName=Windows 10 Pro` divergiu do resultado da API e não é usado para classificar o host. O runtime Microsoft Edge WebView2 foi informado na versão `159.0.4402.78`. `Win32_DesktopMonitor` retornou duas entradas, uma sem resolução e outra com `2560x1440`. O usuário informou escala `1x` e barra de tarefas inferior no monitor principal; resolução/identidade do monitor principal e DPI por monitor seguem pendentes.

## Layout do widget

`apps/desktop/src/WindowsWidget.tsx` contém uma projeção compacta reutilizável dos contratos `Snapshot` e `DashboardSettings`. Ela apresenta cada provedor e janela selecionados, estados de disponibilidade, barras acessíveis, N/D e dados desatualizados. As ações contextuais recebem handlers por propriedades. A tela ainda não está ligada ao shell Windows porque o transporte daemon WSL → Windows pertence à T13.

O teste `apps/desktop/src/WindowsWidget.test.tsx` cobre projeção de janelas e preferências, campos ausentes, stale e desconexão com fixtures locais. Ainda precisa ser executado com as dependências frontend instaladas.

### Smoke test da appbar (T11.2)

Com o checkout aberto no PowerShell do Windows e as dependências instaladas, execute na raiz do repositório:

```powershell
pnpm install --frozen-lockfile
$env:QUOTABAR_WINDOWS_APPBAR = '1'
pnpm --filter @quotabar/desktop tauri dev
```

Verifique que a janela se registra como appbar na borda inferior do monitor principal, reserva a área de trabalho, permanece visível, fecha sem deixar a reserva ativa e pode ser iniciada novamente. Ao encerrar o processo, confirme que o espaço reservado é devolvido. Registre resultados e mensagens de erro sem incluir dados de conta. O build deve rodar no toolchain Windows nativo (`x86_64-pc-windows-msvc`); o daemon no WSL ainda não fornece snapshots ao cliente Windows.

## Desenvolvimento pelo WSL

Inventário observado nesta sessão em 2026-12-28:

| Item | Resultado observado |
|---|---|
| Distro e versão | Arch Linux; identificação WSL `archlinux` |
| WSL | WSL 2; kernel `6.18.58.1-microsoft-standard-WSL2`; `wslinfo --wsl-version` informou `3.0.5.0` |
| Shell | zsh 5.9.3 |
| Checkout | `/home/lucas/Repositories/quotabar-plugin` dentro do filesystem Linux |
| Git | 2.56.1 |
| Codex CLI | 0.180.0; `codex app-server --help` respondeu e listou os comandos disponíveis |
| Rust/Cargo | rustc 1.100.0; cargo 1.100.0 |
| Node/pnpm | Node 24.22.3 e pnpm 12.31.0 nesta sessão; ambos diferem dos requisitos declarados pelo projeto (Node `>=26.8.0 <27`, pnpm 11.13.1) |
| Windows host | Windows 11 Pro, build 26200, 64-bit (informado pelo usuário via `Win32_OperatingSystem`); detalhes adicionais na matriz acima |
| Checkout acessível pelo Windows | Sim; `Test-Path` no caminho UNC do checkout retornou `True` |
| Windows Terminal/toolchain nativa | O usuário informou que instalou a toolchain Windows; a tentativa de executar PowerShell a partir desta sessão WSL falha na interop (`UtilBindVsockAnyPort: socket failed 1`), então versões ainda não foram verificadas aqui |

O inventário não valida o fluxo completo de uma sessão nova nem registra estado de autenticação. A ajuda do app-server foi consultada sem iniciar o servidor. Não executar login automaticamente e não copiar arquivos de sessão, `~/.codex`, tokens ou variáveis secretas para o Windows ou para o repositório.

Para o fluxo diário, execute comandos Linux no WSL e use uma instalação/toolchain Windows separada para builds Windows. Binários Linux produzidos no WSL não são artefatos Windows. Mantenha o checkout no filesystem Linux para o desenvolvimento Rust/Linux; o checkout em `/mnt/c` e o compartilhamento entre toolchains ainda não foram medidos nesta máquina. Um perfil Windows Terminal reproduzível e os comandos de validação no host ficam pendentes até a interop estar disponível.

## Próximas fatias

1. Rodar o protótipo em Windows 11 e validar posição, tamanho, escala, tarefa do Explorer e fechamento/reabertura.
2. Ligar o componente compacto à appbar depois de implementar o transporte da T13.
3. Definir e implementar um transporte local autenticado entre o daemon no WSL e o cliente Windows, preservando a sessão Codex dentro do WSL.
4. Integrar reconexão, inicialização no login e uma instalação reproduzível.
5. Atualizar o backlog somente depois de executar os checks definidos para cada fatia.

O histórico e a justificativa da superfície inicial estão em [ADR-004](decisions/ADR-004.md).
