# T01 — Evidências do spike

Data da execução: 2026-12-08. O resumo abaixo registra nomes de campos e tipos, sem persistir valores de uso, identificadores de conta, planos ou modelos.

## Codex app-server

- Ambiente: Linux; Codex CLI `0.174.0`.
- `codex app-server --help` confirma transporte `stdio://` padrão, opções `--stdio`/`--listen` e processo experimental.
- O teste ao vivo iniciou o app-server, completou `initialize`/`initialized` e recebeu resposta de `account/rateLimits/read` sem erro. O resumo reportou `rateLimits`, `rateLimitsByLimitId` e um bucket adicional, sem copiar seus valores.
- Campos observados em `rateLimits`: `limitId`, `limitName`, `normalModelSlug`, `primary`, `secondary`, `credits`, `individualLimit`, `spendControlReached`, `planType` e `rateLimitReachedType`. `accountId` também existe na resposta externa e é descartado pelo teste.
- `primary` e `secondary` vieram como objetos nesta execução, com `usedPercent`, `windowDurationMins` e `resetsAt`. O protocolo tipa `usedPercent` como inteiro arredondado; duração como minutos; `resetsAt` como Unix seconds. Duração e reset podem ser nulos. A resposta não garante que primary/secondary correspondam sempre a sessão e semana; mapear pela duração e manter janelas ausentes como N/D.
- O resultado é válido para esta versão/conta/instante. A API é experimental e campos opcionais devem continuar opcionais.

## Claude Code e Gemini CLI

- Claude Code `2.1.332` está instalado. A documentação oficial expõe `/usage` para uso/plano em uma sessão CLI; não foi identificado contrato não interativo ou JSON para leitura de cotas nesta inspeção. Não converter saída de terminal interativo em adapter sem evidência adicional.
- Gemini CLI não está instalado. A documentação oficial descreve `/stats model` como resumo interativo de uso da sessão e informação de limites para a cota atual. Não foi estabelecido método independente e não interativo para coleta.
- Não foi consultado nem gravado dado de uso de Claude/Gemini.

## GTK e painel XFCE

- GTK `3.24.52`, libxfce4panel `4.20.8`; pkg-config fornece headers e linker flags para `gtk+-3.0` e `libxfce4panel-2.0`.
- O teste de ABI compila e liga contra `xfce-panel-plugin.h`/libxfce4panel e executa `xfce_panel_plugin_get_type()` sem precisar abrir display.
- Ninja `1.13.2` está instalado; Meson não foi encontrado.
- Não havia processo XFCE panel acessível nesta sessão. A tentativa de consultar o painel iniciou GTK e falhou por falta de display utilizável. A visibilidade contínua de indicadores em painel real e a comparação opcional com GenMon seguem sem prova.

## Testes e privacidade

- `python3 tests/t01_app_server_smoke.py`: 2 testes passaram. Cobrem resumo de esquema, remoção de valores de conta/uso e redução de erro apenas ao código.
- `python3 tests/t01_app_server_smoke.py --live`: leitura real bem-sucedida; stdout contém apenas nomes de campos e tipos. Stderr do app-server é descartado.
- `sh tests/t01_xfce_abi.sh`: compilação, link e teste de ABI passaram.
- Nenhuma resposta real ou fixture de conta foi salva.

## Decisão provisória

Codex app-server é viável como fonte de leitura no ambiente observado, respeitando protocolo experimental, opcionais e janelas identificadas por duração real. A dependência GTK/libxfce4panel compila localmente; Meson precisa ser instalado antes da estrutura do plugin. Não declarar comprovada a UX sempre visível até executar o smoke visual em sessão XFCE real. Manter T01 aberta até essa prova e registrar suporte a Meson/GenMon ou justificar sua ausência.

## Referências

- [Codex App Server](https://developers.openai.com/codex/app-server/)
- [Tipos do protocolo Codex para rate limits](https://github.com/openai/codex/blob/main/codex-rs/app-server-protocol/src/protocol/v2/account.rs)
- [Claude Code: modelos, uso e limites](https://support.claude.com/en/articles/14552983-models-usage-and-limits-in-claude-code)
- [Gemini CLI: quotas e pricing](https://github.com/google-gemini/gemini-cli/blob/main/docs/resources/quota-and-pricing.md)
- [Gemini CLI: referência de comandos](https://github.com/google-gemini/gemini-cli/blob/main/docs/reference/commands.md)
