# PRD — QuotaBar
## Objetivo
Monitorar cotas reais das assinaturas de IA, com foco em ferramentas CLI. Executar localmente, sem servidor externo. XFCE é a plataforma inicial; não depender de distribuição Linux ou desktop específico no core.
## Requisitos funcionais
- RF01: exibir logo e cotas de sessão e semana por provedor diretamente no painel XFCE, com percentuais e barras sempre visíveis. Cota diária substitui a sessão apenas quando for a janela real disponível, rotulada D. Padrão proposto: usado, configurável para restante.
- RF02: hover mostra detalhes e reset; clique pode abrir dashboard opcional; menu de contexto oferece propriedades e atualização manual. Nenhuma janela é necessária para ler as cotas principais.
- RF03: monitorar Codex CLI, Claude Code e Gemini CLI independentemente.
- RF04: apresentar percentual utilizado, restante, nome/duração da janela e tempo para reset. Exibir períodos diário e semanal quando realmente fornecidos; sessão de 5h não é diária.
- RF05: distinguir modelo, conta, fonte CLI/web e plano quando disponíveis.
- RF06: abas CLI, Web e Geral; não duplicar cotas compartilhadas; integrações web opcionais.
- RF07: atualização automática a cada 5 min (configurável), manual e ao abrir se cache vencido; contagem regressiva local a cada segundo.
- RF08: exibir estados conectado, desconectado, expirado, indisponível, erro e dados desatualizados.
- RF09: permitir habilitar provedores e alternar percentual usado/restante e modo compacto/detalhado.
## Não funcionais
Baixo consumo de recursos, credenciais protegidas, sem chamadas de inferência para medir uso, isolamento de falhas por provedor, compatibilidade testável e acessibilidade.
## Escopo posterior
Notificações 75/90/100% de consumo e reset, temas Moon/Dawn, histórico SQLite, múltiplas contas, adapters Claude Code e Gemini CLI, Windows/macOS. Web após MVP CLI. O pacote Arch inicial configura autostart do daemon na sessão XFCE.
## Aceitação MVP
No release inicial Arch/Manjaro, Codex CLI pode ser configurado; dados disponíveis aparecem com fonte e horário; ausência não vira zero; falha não apaga último resultado válido; nenhuma credencial aparece em logs; plugin adicionável pelo painel XFCE, cotas legíveis sem clique, dashboard fechado não interrompe coleta, menu de propriedades funcional. Claude e Gemini ficam como provedores futuros até seus adapters serem implementados.

- RF10: permitir ocultar provedores/janelas, escolher modelo quando houver várias cotas e ajustar modo compacto/detalhado.
- RF11: daemon único por usuário; plugin e dashboard consomem o mesmo snapshot local.
