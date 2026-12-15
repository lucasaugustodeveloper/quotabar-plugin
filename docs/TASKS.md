# Backlog revisado
- [ ] T01 — Spike CLI e plugin XFCE (primeira tarefa; sem dependências). Registrar versões, campos reais/ausentes, ABI GTK/libxfce4panel e prova de indicadores sempre visíveis; GenMon é opcional. Sem segredos em artefatos.
  - [x] T01.1 — Consultar documentação do Codex app-server e registrar versão e suporte Linux observado.
  - [x] T01.2 — Verificar `codex app-server --help`, protocolo e método `account/rateLimits/read`; registrar compatibilidade e formato disponível sem presumir campos.
  - [x] T01.3 — Com sessão Codex já autenticada, consultar o app-server; investigar separadamente as fontes autorizadas de Claude Code e Gemini CLI. Registrar campos presentes/ausentes, unidades, timestamps e erros.
  - [x] T01.4 — Sanitizar qualquer fixture e verificar que não contém credenciais, identificadores privados ou dados de conta.
  - [x] T01.5 — Verificar dependências, ABI e versão do GTK3/libxfce4panel disponíveis no ambiente XFCE alvo.
  - [ ] T01.6 — Provar que o painel consegue exibir indicadores de uso sempre visíveis; avaliar GenMon apenas como comparação opcional.
  - [x] T01.7 — Registrar limitações, evidências, versões e decisão de viabilidade para orientar T02–T04.

  Evidências e pendências: [docs/evidence/T01-SPIKE.md](evidence/T01-SPIKE.md). T01.6 permanece aberta até prova visual em XFCE real; T01.7 fica aberta até fechar essa limitação.
- [ ] T02 — Workspace Rust, C/Meson e frontend opcional (T01). Aceite: builds locais e checks passam.
  - [x] T02.1 — Definir e criar workspace Cargo e estrutura inicial do daemon, CLI e crates compartilhadas.
  - [x] T02.2 — Criar estrutura do plugin C/GTK3 com Meson/Ninja e detecção explícita das dependências XFCE. `meson setup`, `meson compile` e `meson test` passaram com Meson 1.12.1 temporário.
  - [x] T02.3 — Preparar estrutura do frontend Tauri/React/TypeScript como componente opcional.
  - [x] T02.4 — Configurar formatadores, linters e comandos de build/teste coerentes com a stack aprovada.
  - [x] T02.5 — Documentar comandos locais de build e dependências nativas confirmadas no T01.
- [x] T03 — Contratos, IPC v1 e fixtures sanitizadas (T01). Aceite: schema, campos opcionais, versão, erros e limites de mensagens definidos. Contratos Rust em `crates/core/src/contract.rs`, protocolo em [IPC-V1.md](evidence/IPC-V1.md), fixtures sanitizadas em `tests/fixtures/ipc/`; `cargo test --workspace` passou.
  - [x] T03.1 — Definir schema versionado para requisições, respostas, erros, ProviderUsage e UsageWindow.
  - [x] T03.2 — Especificar métodos `get_snapshot`, `refresh`, `get_settings` e `update_settings`, incluindo validação e opções aceitas.
  - [x] T03.3 — Definir framing newline JSON, limite de mensagem, timeout e comportamento para versão/método inválidos.
  - [x] T03.4 — Definir regras de null/N/D, timestamps UTC, percentuais e identidade de cotas compartilhadas.
  - [x] T03.5 — Criar fixtures sanitizadas cobrindo sucesso, campos ausentes, erro e dados desatualizados.
- [ ] T04 — Adapter Codex app-server e adapters CLI independentes para Claude/Gemini (T02, T03). Aceite: normalização e falhas isoladas.
  - [x] T04.1 — Implementar a interface comum de adapter e registro por provedor/fonte.
  - [x] T04.2 — Implementar adapter Codex via app-server conforme evidências de T01, preservando apenas campos reais da resposta.
  - [ ] T04.3 — Implementar adapter autorizado e independente para Claude Code conforme evidências de T01.
  - [ ] T04.4 — Implementar adapter autorizado e independente para Gemini CLI conforme evidências de T01.
  - [x] T04.5 — Normalizar resultados para o contrato sem inferir cotas, períodos, modelos ou resets ausentes.
  - [x] T04.6 — Isolar timeout, saída inválida, falha e ausência de autenticação por provedor; nunca registrar segredos.
  Progresso: timeout, saída inválida, falhas genéricas e autenticação ausente do Codex são convertidos em estados/erros sanitizados; mensagens brutas, dados e stderr não são expostos. Testes verificam que a falha de um adapter não impede os demais. Claude e Gemini retornam indisponível sem invocar comandos interativos; T01 não confirmou interface não interativa autorizada.
- [x] T05 — Scheduler, cache e backoff (T04). Scheduler due-driven em `crates/providers`; o daemon (T06) chama os ticks configurados. Aceite coberto por testes do workspace.
  - [x] T05.1 — Aplicar intervalo configurável (cinco minutos por padrão) e impedir consultas sobrepostas por provedor/fonte.
  - [x] T05.2 — Manter o último snapshot validado separado do erro da tentativa mais recente; falha preserva os dados e os marca stale.
  - [x] T05.3 — Aplicar backoff exponencial com jitter e respeitar o maior prazo entre backoff e dica opcional de rate limit.
  - [x] T05.4 — Marcar snapshots stale por idade, falha ou reset expirado; consultar após expiração sem alterar a cota até um novo sucesso.
  - [x] T05.5 — Cobrir concorrência, cache, recuperação, backoff, rate limit, stale e expiração com relógio explícito e adapters simulados.
- [x] T06 — Daemon Rust e CLI de diagnóstico (T03, T05). Aceite: socket privado, instância única, snapshots, refresh e reconexão; sem segredos. Implementado em `apps/daemon` e `apps/cli`; `cargo test --workspace` passou.
  - [x] T06.1 — Criar socket Unix sob `$XDG_RUNTIME_DIR/quotabar/` com diretório 0700 e socket 0600.
  - [x] T06.2 — Validar runtime dir e falhar de forma segura quando permissões/caminho não forem válidos.
  - [x] T06.3 — Implementar servidor IPC v1 com validação de esquema, limites, timeouts e erros sanitizados.
  - [x] T06.4 — Garantir uma instância por usuário e definir inicialização sob demanda/supervisão conforme evidência do spike. O daemon é iniciado pelo supervisor da sessão; autostart permanece pendente. Socket bind atômico impede duplicatas e socket abandonado é recuperado após validar tipo, proprietário e modo.
  - [x] T06.5 — Expor snapshots e atualização manual usando scheduler/cache compartilhados. A atualização manual ignora o intervalo periódico, respeitando backoff/rate limit e consultas em andamento.
  - [x] T06.6 — Implementar CLI de diagnóstico que mostre estado e proveniência sem expor credenciais.
  - [x] T06.7 — Verificar reconexão após reinício do daemon e operação contínua sem clientes de UI. Testes cobrem desconexão/reinício; o daemon mantém scheduler próprio sem depender de cliente.
- [x] T07 — Plugin XFCE nativo (T02, T06). Aceite: logo, S/D e W, barras e percentuais sempre visíveis, orientação/tamanho, N/D, tooltip, menu e ciclo de vida seguro.
  - [x] T07.1 — Registrar o plugin para instalação e inclusão pelo menu de itens do painel XFCE. `meson install --destdir` instalou módulo e desktop entry; smoke test do painel usou destino e sessão D-Bus temporários.
  - [x] T07.2 — Implementar cliente IPC assíncrono sem bloquear o loop principal GTK. Testes locais de socket Unix cobrem ida e volta, cancelamento e recuperação após o daemon voltar; compilação C usa `-Wall -Wextra -Werror`.
  - [x] T07.3 — Renderizar marcas dos provedores, janelas disponíveis, barras e percentuais, adaptando altura e orientação do painel. Regras de período, cor e projeção passaram em testes C.
  - [x] T07.4 — Exibir N/D e estados de conexão/cache sem converter dados ausentes em zero nem apagar último sucesso. Fixtures ausente/stale cobertas por testes.
  - [x] T07.5 — Implementar tooltip com janela, usado/restante, reset, fonte e última atualização. Testes verificam também valores ausentes e estado stale.
  - [x] T07.6 — Implementar menu de contexto para atualizar, abrir propriedades e abrir dashboard opcional. Itens e callbacks de integração verificados no smoke de scaffold.
  - [x] T07.7 — Liberar timers, callbacks e conexões ao remover/destruir o plugin; cobrir reconexão ao daemon. Testes verificam cancelamento, recuperação após retorno do daemon e liberação do callback GTK.
  - [x] T07.8 — Validar compilação C com warnings e funcionamento em XFCE real, incluindo escalas e orientações suportadas. Build e testes Meson (ABI e modelo) passam; inspeção visual em XFCE 4.20.8 confirmou horizontal a 26/48 px, vertical a 48 px e horizontal a 48 px com `GDK_SCALE=2`.
  Progresso: fixture sintética mostra Codex S/W, Claude D e Gemini M com barras/percentuais e N/D. A validação visual encontrou e corrigiu o registro do módulo ausente, itens de menu sem `show`, ausência de área de evento para hover e corte das janelas no painel compacto. Tooltip agregado, menu e remoção/reinício do item também foram confirmados em configuração isolada; o painel real permaneceu intacto.
  Atualização visual: o hover de cada provedor usa um cartão GTK com estado, barras por janela, percentuais e reset local, conforme referência fornecida. O tooltip padrão do GTK calculava a janela sobre o ponteiro e a ocultava repetidamente; a janela de hover do plugin é posicionada fora da área do indicador. Snapshots e preferências idênticos não recriam os widgets durante o polling. Build sem warnings e testes Meson (ABI e modelo/IPC) passaram. No XFCE real, o pacote 0.1.0-13 mostrou o cartão Codex imóvel e visível durante 10 segundos de hover parado.
  Refinamento do polling: preferências semanticamente iguais também deixam de reconstruir os widgets quando o JSON muda apenas na ordem das chaves ou na formatação; falha de atualização manual só redesenha se o estado stale mudar. Testes cobrem igualdade, mudança de percentual, estado e preferências. Build com warnings como erro e testes Meson passaram.
  Correção IPC: uma atualização manual solicitada durante outra consulta fica na fila e é enviada assim que a consulta termina. O teste com daemon simulado retém a resposta automática, pede `refresh` e confirma o envio posterior; o cancelamento também descarta o pedido pendente. Build do plugin e testes Meson passaram.
  Correção do hover: o redesenho invalida o conteúdo em cache do cartão também após falha na atualização manual. Teste GTK abre o cartão em “Conectado”, simula a falha e confirma “Dados desatualizados” sem mover o ponteiro; build e testes Meson passaram.
- [x] T08 — Preferências compartilhadas (T07). Aceite coberto por testes do workspace Rust e Meson.
  - [x] T08.1 — Definir schema e defaults para configurações compartilhadas pelo daemon.
  - [x] T08.2 — Persistir provedores/janelas visíveis, ordem e modelo selecionado quando houver múltiplas cotas.
  - [x] T08.3 — Persistir modo compacto/detalhado, percentual usado/restante e intervalo de atualização.
  - [x] T08.4 — Implementar leitura/atualização de configurações por IPC com validação e permissões adequadas.
  - [x] T08.5 — Conectar propriedades do plugin às configurações compartilhadas e confirmar persistência após reinício.
  Progresso: defaults e validação estrita no contrato v1; daemon persiste atomicamente em `$XDG_CONFIG_HOME/quotabar/settings.json` (fallback `~/.config/quotabar/settings.json`), com diretório 0700 e arquivo 0600. O plugin edita ordem/visibilidade de provedores e janelas, seleção entre modelos observados, modo compacto, usado/restante e intervalo; o scheduler aplica o intervalo salvo. Testes cobrem recarga após reinício, patch inválido, diretório inseguro, modelo IPC e apresentação de restante.
- [x] T09 — Testes integrados, instalação nativa e smoke test XFCE (T08). Aceite: instalação/remoção reproduzíveis; fechar dashboard não afeta coleta; medições de recursos.
  - [x] T09.1 — Cobrir integração entre adapters, scheduler/cache, daemon, IPC e plugin com fixtures/mocks sanitizados. Teste Rust end-to-end até IPC mais testes C do IPC/modelo do painel; fixtures sanitizadas.
  - [x] T09.2 — Verificar falha isolada por provedor, cache stale, resets, campos ausentes e ausência de coleta duplicada. Coberto pela integração daemon/IPC, scheduler e testes do painel.
  - [x] T09.3 — Criar e documentar fluxo reproduzível de instalação e remoção do plugin. Guia em [INSTALL-XFCE.md](INSTALL-XFCE.md); staging Meson e `ninja uninstall` verificados.
  - [x] T09.4 — Executar smoke test em XFCE real: adicionar/remover, orientação, escala, temas e reinício de painel/daemon. Item removido/reincluído via configuração da sessão, testado vertical e horizontal, escala 2x e tema Adwaita; painel e daemon reiniciados e wrapper reconectado.
  - [x] T09.5 — Verificar que fechar dashboard não interrompe coleta e que o plugin não acessa provedores/token diretamente.
  - [x] T09.6 — Medir CPU e memória em uso normal e registrar ambiente e resultados antes de definir metas. Duas amostras do daemon, wrapper do plugin e painel registradas nas evidências; sem limites definidos.
  Evidências: [docs/evidence/T09-INTEGRATION.md](evidence/T09-INTEGRATION.md). A T09.5 foi fechada após T10: dashboard e daemon são processos independentes; o dashboard só envia pedidos IPC locais e não inicia nem encerra o daemon. A integração automatizada cobre clientes IPC desconectados e coleta sem duplicação; inspeção do plugin confirma que ele só abre o dashboard pelo menu e não invoca provedores nem lê tokens.
- [x] T10 — Dashboard Tauri opcional Rosé Pine (T06, T08). Aceite implementado e verificado no frontend, ponte nativa e AppImage Linux x86_64.
  - [x] T10.1 — Implementar conexão IPC e estados de carregamento, desconectado, parcial, erro e cache antigo.
  - [x] T10.2 — Implementar cards por provedor/janela com fonte, modelo/plano/conta quando disponíveis e usado/restante.
  - [x] T10.3 — Implementar abas CLI, Web e Geral, filtros e representação de cotas compartilhadas sem duplicação.
  - [x] T10.4 — Implementar atualização manual e configurações compartilhadas com o plugin.
  - [x] T10.5 — Aplicar tema Rosé Pine, controles nativos acessíveis por teclado e foco visível.
  - [x] T10.6 — Configurar e gerar AppImage; documentar limitações de distribuição em [DASHBOARD.md](DASHBOARD.md).
  Progresso: bridge Tauri valida método, contrato, permissões do socket, tamanho/quadro, timeout e resposta; interface consulta sem bloquear GTK nem acessar provedores. Testes Vitest, lint, build frontend e `cargo check` do shell passaram. Build AppImage: `QuotaBar_0.1.0_amd64.AppImage` (104,10 MiB). O AppImage aplica o fallback WebKitGTK recomendado para o erro GBM observado; detalhes e opção de override em [DASHBOARD.md](DASHBOARD.md). Filtros Web dependem de fontes web ainda não implementadas; campos ausentes seguem N/D.
