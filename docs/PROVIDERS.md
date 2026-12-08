# Provedores
As fontes abaixo são candidatas discutidas, não verificadas no ambiente do usuário. Confirmar documentação e versões antes de codificar.
| Fonte | Estratégia | Limites esperados (não garantidos) |
|---|---|---|
| Codex CLI | `codex app-server`, método `account/rateLimits/read`; validar disponibilidade, campos e compatibilidade no spike | janelas e reset conforme resposta real; não presumir sessão/semanal |
| Claude Code | mecanismo autorizado CLI/OAuth, a validar; adapter independente | sessão, semanal e modelo somente quando fornecidos |
| Gemini CLI | consulta autorizada de cotas por modelo, a validar; adapter independente | diária ou outra janela; semanal não garantida |
| ChatGPT Web | investigar fonte oficial/autorizada | desconhecido; não equivale ao Codex |
| Claude Web | investigar fonte autorizada e compartilhamento com CLI | não duplicar se comprovadamente compartilhada |
| Gemini Web | investigar fonte oficial/autorizada | desconhecido; não equivale ao CLI |
## Spike inicial
Consultar a documentação e a versão instalada do Codex CLI; confirmar suporte Linux e sintaxe via `codex app-server --help`. Com uma sessão já autenticada, validar o protocolo do app-server e a consulta `account/rateLimits/read`, registrando janelas, percentuais, resets, unidade, timestamps, erros e escopo da conta. Não presumir que os campos de uso correspondam às janelas de sessão/semanal do produto. Para Claude Code e Gemini CLI, investigar separadamente mecanismos autorizados. Sanitizar fixtures antes de salvar; não inventar endpoints.

## Consumo pelo plugin
Somente o daemon executa adapters. Cada janela é identificada pelo período real e modelo, quando disponível. O plugin recebe snapshot sanitizado; janela semanal ausente aparece N/D. Não converter sessão em diária, nem estimar reset. Cotas web são opcionais e não bloqueiam o MVP.
