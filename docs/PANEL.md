# Plugin XFCE — especificação técnica
Referência visual solicitada: https://docs.xfce.org/panel-plugins/xfce4-systemload-plugin/start
GenMon para spike opcional: https://github.com/xfce-mirror/xfce4-genmon-plugin

## Escopo
Plugin adicionável pelo menu de itens do painel; renderizar logo de cada provedor, sessão/diário e semana, barras e percentuais sem clique. Não consultar serviços externos diretamente. Dashboard e popover são complementares.

## Módulos
- plugin.c: entrada, ciclo de vida, orientação e tamanho, menu de contexto.
- provider-widget.c: composição por provedor e janela.
- usage-bar.c: renderização, contraste, N/D, estados de consumo.
- preferences.c: configuração de visibilidade, modelo, modo, ordem, usado/restante.
- ipc-client.c: conexão assíncrona, timeout, validação, reconexão e snapshots.
- resources: ícones e CSS; data: registro .desktop; meson.build: dependências e instalação conforme versão XFCE.

## Contrato inicial proposto (exemplo ilustrativo)
Requisição: `{"version":1,"id":"1","method":"get_snapshot","params":{}}`
Resposta: `{"version":1,"id":"1","result":{"providers":[],"updatedAt":null}}`
ProviderUsage e UsageWindow seguem ARCHITECTURE.md. Erros usam objeto error com code e message sanitizada, nunca segredos. Definir schema definitivo e fixtures em T03.

## Comportamento
- Em atualização inicial, mostrar carregando; sem daemon, mostrar desconectado e permitir reconexão.
- Em falha após sucesso, conservar último snapshot com indicação desatualizada.
- Atualização do painel a partir do cache local; temporizador de reset usa timestamp absoluto e relógio local.
- Sessão e semana independentes; Gemini pode mostrar D e W N/D. Múltiplos modelos: seleção explícita, sem média.
- Menu: atualizar, propriedades, abrir dashboard. Ao passar o mouse sobre um provedor, o tooltip mostra um cartão Rosé Pine com estado, janelas reais, barras de uso, percentuais usado/restante, reset em horário local, fonte e última sincronização. Campos ausentes aparecem como N/D.

## Aceitação
Adicionar/remover plugin, redimensionar painel, testar orientação horizontal e vertical, escala 1x/2x, tema claro/escuro, reinício do daemon/painel e falhas de cada provedor. Verificar ausência de bloqueios GTK, segredos no IPC e coleta duplicada. Validar que fechar dashboard não interrompe a coleta. Medir CPU/memória em ambiente real antes de definir metas numéricas. Documentar build, instalação, desinstalação e limitações.
