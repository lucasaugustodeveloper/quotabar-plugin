# Widget sempre visível no Windows

O objetivo é exibir no Windows as cotas do mesmo daemon Codex que roda no WSL. A superfície inicial em desenvolvimento é uma appbar Win32 hospedada pela janela Tauri existente. Ela não usa o Widgets Board nem um ícone de bandeja como indicador principal.

## Estado atual

- `apps/desktop/src-tauri/src/lib.rs` contém o registro inicial da appbar inferior no monitor principal.
- O experimento é opt-in: defina `QUOTABAR_WINDOWS_APPBAR=1` no processo que inicia o Tauri.
- A appbar registra e remove sua reserva de espaço no ciclo de vida da janela.
- O cliente Windows ainda não recebe snapshots: o IPC implementado pelo dashboard usa Unix Domain Socket, e a variante não Unix retorna indisponível.
- O visual e o encaixe ainda precisam ser conferidos em Windows real. O protótipo ainda não acompanha notificações de mudança de monitor, resolução ou posição da barra de tarefas.

## Próximas fatias

1. Rodar o protótipo em Windows 11 e validar posição, tamanho, escala, tarefa do Explorer e fechamento/reabertura.
2. Implementar um layout de painel compacto que reutilize os dados e estados existentes do plugin XFCE.
3. Definir e implementar um transporte local autenticado entre o daemon no WSL e o cliente Windows, preservando a sessão Codex dentro do WSL.
4. Integrar reconexão, inicialização no login e uma instalação reproduzível.
5. Atualizar o backlog somente depois de executar os checks definidos para cada fatia.

O histórico e a justificativa da superfície inicial estão em [ADR-004](decisions/ADR-004.md).
