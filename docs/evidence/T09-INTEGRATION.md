# Evidências da T09 — integração e instalação

## Testes e validações executados

- `rtk cargo test --workspace`: 35 testes passaram em 17 suítes, incluindo `apps/daemon/tests/provider_ipc_flow.rs`.
- `rtk cargo fmt --check`: passou.
- `PYTHONPATH=/tmp/quotabar-meson rtk proxy python3 -m mesonbuild.mesonmain test -C build/xfce --print-errorlogs`: ABI e modelo/IPC do painel passaram (2 testes).
- Instalação Meson em `/tmp/quotabar-t09-stage` produziu o módulo em `usr/local/lib/xfce4/panel/plugins/libquotabar.so` e o registro em `usr/local/share/xfce4/panel/plugins/quotabar.desktop`. `ninja uninstall` com o mesmo `DESTDIR` removeu os arquivos e diretórios de staging; nenhum arquivo permaneceu.
- O XFCE instalado nesta máquina informa `prefix=/usr` e `libdir=/usr/lib` pelo `pkg-config`. Reconfigurei o build com esses valores e validei staging em `usr/lib/xfce4/panel/plugins/libquotabar.so` e `usr/share/xfce4/panel/plugins/quotabar.desktop`; o uninstall removeu ambos.
- Após a instalação do usuário, os arquivos foram encontrados em `/usr/lib/xfce4/panel/plugins/libquotabar.so` e `/usr/share/xfce4/panel/plugins/quotabar.desktop`. O registro declara `X-XFCE-Module=quotabar` e `X-XFCE-API=2.0`; o módulo exporta `xfce_panel_module_construct` e `ldd -r` não apontou dependências ou símbolos ausentes. O usuário confirmou que o item aparece e funciona no painel.
- A inspeção de `plugins/xfce/src` encontrou `g_spawn_async` somente no callback que abre o executável opcional `quotabar-desktop`. O plugin não invoca CLIs de provedores nem acessa tokens.
- Smoke em XFCE ativo: confirmei o plugin 12 no painel 1; removi o ID da lista `plugin-ids`, observei que o wrapper `libquotabar.so` descarregou, restaurei a configuração e confirmei um novo wrapper carregado. O painel foi reiniciado durante o ciclo.
- Com o painel ativo, alterei temporariamente o painel 1 para vertical, o tema GTK para `Adwaita` e a escala GTK para 2x. Os comandos de reinício concluíram; restaurei modo horizontal padrão (propriedade `mode` removida), `Mojave-Dark` e escala 1x. O wrapper do QuotaBar voltou a carregar. A sessão registrou um aviso do tema Mojave-Dark sobre `-gtk-icon-size`, sem impedir os reinícios.
- Reiniciei o daemon ativo com SIGTERM e iniciei nova instância. O socket foi recuperado e `quotabar-cli status` recebeu um snapshot novo do Codex após a coleta. Claude e Gemini permaneceram indisponíveis, conforme adapters atuais.
- Recursos em uso normal, duas amostras com 15 s de intervalo após a coleta inicial e uma atualização periódica: daemon RSS 3.920 KiB e CPU 0,1%; wrapper QuotaBar RSS 51.240 KiB e CPU 0,1%; painel XFCE RSS 76.060 KiB e CPU 0,7–0,8%. `%CPU` é a média de vida reportada pelo `ps`, não uma leitura instantânea.
- Ambiente da medição: Manjaro Linux, kernel 6.18.63-3-MANJARO, XFCE Panel 4.20.8, GTK 3.24.52, json-glib 1.10.8, tema `Mojave-Dark`, escala 1x. Não foram definidos limites de recursos a partir dessas amostras.

O teste de integração Rust usa adapters scripted, cache/scheduler reais, `DaemonServer` e pedidos IPC pelo socket Unix. Ele cobre falha isolada, último sucesso preservado e stale após erro, reset transportado sem alteração, percentuais ausentes como `null`, cliente IPC desconectado entre pedidos e uma chamada por provedor enquanto a primeira coleta está em andamento. Os testes C já exercitam o cliente IPC assíncrono contra um daemon mock e projetam fixtures sanitizadas para apresentação do painel.

## Revalidação após T10

- `rtk cargo test --workspace`: 35 testes passaram, incluindo o fluxo de integração com adapters scripted.
- `rtk pnpm test`: os 10 testes do scaffold e 9 testes Vitest passaram.
- `meson test -C build/xfce --print-errorlogs`: 2 testes passaram (`xfce-abi` e `panel-model`), nenhum falhou. Resultado confirmado pelo usuário após configurar Meson no sistema.
- A comunicação do dashboard está restrita a `ipc_request` e aos métodos IPC v1. A ponte Tauri abre conexões curtas ao socket privado; não inicia nem encerra o daemon. Ao fechar a janela, o processo cliente termina sem enviar uma operação de parada. O daemon mantém seu scheduler em threads próprias.
- A integração testa pedidos IPC em conexões sucessivas e a coleta protegida contra repetição enquanto há trabalho em andamento. A verificação por código confirmou que o plugin só inicia o dashboard opcional no callback de menu; não executa CLIs de provedores nem lê tokens.
- Não havia daemon, painel XFCE ou janela do dashboard ativos nesta sessão para um novo ensaio visual de fechar a janela. A validação da independência combina o teste de integração, a inspeção da ponte/processos e o smoke XFCE previamente registrado; não houve nova observação visual do evento de fechar.
- A tentativa inicial de repetir Meson nesta sessão falhou porque o ambiente temporário anterior havia sido removido. Após a instalação do Meson e a configuração de `build/xfce`, o usuário executou os dois testes com sucesso, fechando essa limitação.
