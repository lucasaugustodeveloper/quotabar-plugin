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
| Windows | Windows 11 x64 | Alvo definido; edição e builds ainda não validados |
| Windows 10 | Fora do suporte inicial | Não validado |
| ARM64 | Fora do suporte inicial | Não validado |
| WebView2 | Runtime instalado ou disponível pelo bootstrapper do instalador futuro | Não validado no Windows |
| Escala/DPI | Escalas de Windows 100% e 200% na primeira validação | Smoke test pendente |
| Monitores | Um e múltiplos monitores; monitor principal inicialmente | Múltiplos monitores pendentes |
| Barra de tarefas | Borda inferior inicialmente | Outras orientações e posições pendentes |

A matriz é um plano de validação, não uma declaração de compatibilidade. Preencher edição, número de build, versão WebView2 e resultados de DPI/monitores após executar o smoke test no Windows real.

## Layout do widget

`apps/desktop/src/WindowsWidget.tsx` contém uma projeção compacta reutilizável dos contratos `Snapshot` e `DashboardSettings`. Ela apresenta cada provedor e janela selecionados, estados de disponibilidade, barras acessíveis, N/D e dados desatualizados. As ações contextuais recebem handlers por propriedades. A tela ainda não está ligada ao shell Windows porque o transporte daemon WSL → Windows pertence à T13.

O teste `apps/desktop/src/WindowsWidget.test.tsx` cobre projeção de janelas e preferências, campos ausentes, stale e desconexão com fixtures locais. Ainda precisa ser executado com as dependências frontend instaladas.

## Próximas fatias

1. Rodar o protótipo em Windows 11 e validar posição, tamanho, escala, tarefa do Explorer e fechamento/reabertura.
2. Ligar o componente compacto à appbar depois de implementar o transporte da T13.
3. Definir e implementar um transporte local autenticado entre o daemon no WSL e o cliente Windows, preservando a sessão Codex dentro do WSL.
4. Integrar reconexão, inicialização no login e uma instalação reproduzível.
5. Atualizar o backlog somente depois de executar os checks definidos para cada fatia.

O histórico e a justificativa da superfície inicial estão em [ADR-004](decisions/ADR-004.md).
