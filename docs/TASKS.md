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

## Expansão Windows — indicador sempre visível e desenvolvimento via WSL

As tarefas abaixo iniciam o suporte ao indicador QuotaBar no Windows mantendo a coleta Codex no WSL. A interface principal continua mostrando as cotas sem exigir clique. A appbar Win32 é apenas o primeiro experimento; a decisão final depende da validação em Windows real. O Windows Widgets Board não atende ao requisito de permanência. Não copiar tokens/sessões do WSL para o Windows e não declarar suporte até executar os checks da tarefa correspondente.

- [ ] T11 — Superfície QuotaBar sempre visível no Windows (T10; integração final T13). Aceite: indicador permanente mostra os mesmos snapshots e preferências do daemon; Windows 11 é o alvo inicial; nenhuma credencial é movida para o Windows.
  - [ ] T11.1 — Confirmar e registrar a matriz inicial de suporte Windows (edição/build do Windows 11, x64, WebView2, escala, monitores e posição da barra de tarefas). Tratar Windows 10 e ARM64 como não suportados até validação explícita.
  - [ ] T11.2 — Validar em Windows real a appbar Win32 opt-in iniciada por `QUOTABAR_WINDOWS_APPBAR=1` (T11.1): posição junto à barra de tarefas, reserva da área de trabalho, visibilidade, fechamento e remoção do registro. O scaffold inicial existe em `apps/desktop/src-tauri/src/lib.rs`; não marcar concluída antes da validação visual.
  - [ ] T11.3 — Implementar tratamento das notificações Win32 da appbar e reposicionamento quando mudar resolução, escala, orientação/posição da barra de tarefas, monitor principal ou disponibilidade de monitor. Garantir remoção do registro em toda saída e recuperação após encerramento inesperado.
  - [ ] T11.4 — Implementar layout compacto que reutilize os contratos, estados e preferências atuais do QuotaBar: identidade de provedor, todas as janelas reais selecionadas, barras, percentual usado/restante, estados conectado/stale/N/D e atualização local. Não inferir janela, percentual, reset, plano ou modelo.
  - [ ] T11.5 — Ajustar a interface para altura e largura disponíveis, escalas de DPI, alto contraste, teclado e leitor de tela. Manter o hover/detalhes complementares; as cotas principais devem continuar visíveis sem clique.
  - [ ] T11.6 — Implementar interação contextual do widget (atualizar agora, abrir propriedades/configurações, abrir dashboard e sair) sem transferir coleta para a UI. Evitar reconstruir os controles durante polling de snapshots ou preferências semanticamente iguais.
  - [ ] T11.7 — Definir comportamento de desconexão: iniciar sem daemon, reconectar com backoff, preservar último snapshot válido e mostrar estado desatualizado; fechar ou reiniciar a UI não deve encerrar a coleta no WSL.
  - [ ] T11.8 — Cobrir com testes automatizados o modelo de apresentação Windows, projeção de janelas, percentuais, campos ausentes, estado stale, desconexão, reconexão e descarte/remoção da appbar. Usar fixtures sanitizadas e não acessar conta real nos testes automatizados.
  - [ ] T11.9 — Executar smoke test visual em Windows real: login, reinício da app, Explorer, fechar/reabrir, pelo menos duas escalas, janela maximizada, uma e múltiplas telas, cada orientação/posição da barra de tarefas suportada e sessão WSL parada/reiniciada. Registrar versão do Windows, DPI e resultados sem dados de conta.
  - [ ] T11.10 — Definir empacotamento Windows reproduzível (instalador, upgrade, desinstalação, assinatura quando disponível, runtime WebView2 e autostart opcional). Não habilitar autostart sem opção clara de desativar e não deixar processos/entradas órfãos ao remover.
  - [ ] T11.11 — Documentar instalação, configuração, diagnóstico e limitações do widget; gerar pacote Windows e verificar instalação/upgrade/remoção em perfil de usuário limpo.
  Evidência inicial: [docs/WINDOWS-WIDGET.md](WINDOWS-WIDGET.md) e [ADR-004](decisions/ADR-004.md). A janela appbar e o alvo principal estão implementados como protótipo opt-in; ainda faltam build e validação no Windows real, layout compacto, callbacks Win32 e integração de dados.

- [ ] T12 — Ambiente Codex no WSL e acesso pelo Windows Terminal. Aceite: perfil reproduzível abre a distro e o repositório; Codex CLI roda no WSL com a sessão autorizada local; instruções não registram nem exibem segredos.
  - [ ] T12.1 — Inventariar distro e versão WSL, WSL 1/2, shell, Windows Terminal, Git, Codex CLI, Rust/Cargo, Node/pnpm, toolchain Windows e localização do checkout. Registrar versões e separar dependências Linux das necessárias ao build nativo Windows.
  - [ ] T12.2 — Definir a localização recomendada do checkout e o fluxo de build para Linux e Windows, considerando desempenho e compatibilidade de filesystem. Não pressupor que binários Linux gerados no WSL sejam binários Windows nem que um build Windows possa ser executado no ambiente Linux.
  - [ ] T12.3 — Documentar instalação/atualização do Codex CLI dentro da distro, inicialização da sessão autorizada e execução do `codex app-server --help`. Não copiar `~/.codex`, arquivos de sessão, tokens ou variáveis secretas para o Windows ou para o repositório.
  - [ ] T12.4 — Configurar um perfil Windows Terminal para a distro escolhida, shell, diretório do repositório, título e comando de abertura. Evitar fixar caminhos pessoais em scripts compartilhados; documentar como adaptar nome da distro e usuário.
  - [ ] T12.5 — Documentar comandos cotidianos de abrir Codex, inspecionar/compilar o projeto e iniciar o daemon no WSL. Informar claramente quais comandos devem rodar no WSL e quais devem rodar em PowerShell/Windows com toolchain nativa.
  - [ ] T12.6 — Verificar o fluxo em uma sessão nova do Windows Terminal: diretório correto, Git, Codex CLI, sessão válida, `app-server` disponível e nenhuma credencial em saída salva. Capturar somente versões e resultados sanitizados.
  - [ ] T12.7 — Documentar solução de problemas para distro parada, CLI ausente, sessão expirada, caminho de checkout inacessível, interop desabilitada e conflito entre toolchains. Não automatizar login nem iniciar comandos privilegiados.
  Evidência e instruções: criar ou complementar [docs/WINDOWS-WIDGET.md](WINDOWS-WIDGET.md) depois de validar os comandos no ambiente real do usuário.

- [ ] T13 — Transporte local seguro entre daemon WSL e widget Windows (T12.1–T12.6, T03, T06, T11.4). Aceite: o cliente Windows consulta e altera somente as operações autorizadas do IPC v1; Codex CLI e sessão continuam exclusivamente no WSL.
  - [ ] T13.1 — Registrar ADR comparando named pipe Windows, encaminhamento localhost do WSL e bridge explícita. Avaliar isolamento por usuário, exposição de rede, disponibilidade em WSL 1/2, mirrored networking, inicialização, reconexão, portabilidade e custo operacional antes de escolher.
  - [ ] T13.2 — Definir o limite de confiança e autenticação do transporte escolhido. Bind restrito ao loopback quando aplicável, validar identidade/permissão do cliente, proteger contra clientes locais não autorizados, replay e mensagens grandes; nunca expor uma porta sem controle de acesso.
  - [ ] T13.3 — Reutilizar os contratos e operações v1 existentes (`get_snapshot`, `refresh`, `get_settings`, `update_settings`) sem criar um segundo scheduler nem permitir acesso direto do widget aos adapters Codex.
  - [ ] T13.4 — Implementar a bridge/cliente com newline JSON, versão, ID de requisição, timeout, limite de mensagem, validação estrita, erro sanitizado, cancelamento e encerramento limpo. Não usar shell para processar dados IPC.
  - [ ] T13.5 — Definir descoberta/inicialização da distro e do endpoint sem gravar segredos em argumentos de processo, logs, perfil do Terminal ou arquivos do repositório. Se a autenticação exigir material secreto, usar mecanismo local protegido e documentar rotação/remoção.
  - [ ] T13.6 — Implementar reconexão com backoff e comportamento idempotente ao reiniciar daemon, bridge, WSL, Windows Terminal, widget ou Explorer. A UI não inicia coletores concorrentes e não apaga cache válido durante falhas.
  - [ ] T13.7 — Criar testes unitários e integrados com bridge/daemon simulados e fixtures sanitizadas para payload inválido, protocolo incompatível, timeout, permissão negada, cliente não autorizado, WSL indisponível, daemon reiniciado e operação em andamento.
  - [ ] T13.8 — Fazer validação manual com sessão Codex autorizada somente após os testes automatizados: comparar o snapshot recebido no Windows com o IPC local no WSL, sanitizar evidências e confirmar que nenhuma credencial ou dado privado foi registrado.
  - [ ] T13.9 — Documentar portas/recursos locais, permissões, modos de falha, diagnóstico e desinstalação da bridge; confirmar que a configuração padrão não torna a porta acessível pela LAN.

- [ ] T14 — Integração de ponta a ponta WSL, Windows Terminal e widget Windows (T11, T12, T13). Aceite: fluxo reprodutível em sessão autorizada e após reinícios, com indicador permanente e dados reais sem cópia de credenciais.
  - [ ] T14.1 — Iniciar daemon e Codex no WSL pelo fluxo documentado e iniciar o widget no Windows; confirmar que o cliente recebe somente snapshots sanitizados pelo transporte local.
  - [ ] T14.2 — Verificar que desligar/reiniciar WSL, daemon, bridge, Explorer, Windows Terminal ou widget não causa coleta duplicada, travamento, perda permanente de cache ou vazamento de credenciais.
  - [ ] T14.3 — Conferir correspondência de provedor, janelas reais, percentuais, reset, atualização, preferências e estado stale entre painel XFCE, dashboard e widget Windows usando dados permitidos.
  - [ ] T14.4 — Medir CPU e memória do daemon WSL, bridge e widget em repouso e durante reconexões; registrar ambiente e resultados antes de propor limites de produto.
  - [ ] T14.5 — Registrar evidência de instalação, uso, falhas e remoção em documento de integração Windows; fechar apenas tarefas com artefatos e checks correspondentes.
