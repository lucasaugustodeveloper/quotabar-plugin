# Dashboard Tauri

O dashboard é um cliente do mesmo daemon local consumido pelo plugin XFCE. Ele não inicia coleta de provedores, não lê credenciais e não mantém um cache próprio. Fechar a janela não encerra o daemon.

No pacote Arch/Manjaro, o dashboard acompanha o plugin em `/usr/bin/quotabar-desktop` e usa WebKitGTK 4.1 instalado pelo gerenciador de pacotes. O AppImage abaixo é uma alternativa para distribuição independente.

## Desenvolvimento e verificações

Na raiz do repositório:

```sh
pnpm --filter @quotabar/desktop dev
pnpm --filter @quotabar/desktop test
pnpm --filter @quotabar/desktop lint
pnpm --filter @quotabar/desktop build
```

O modo `dev` abre o frontend sem o runtime Tauri; nesse modo o painel mostra o estado desconectado. A comunicação real usa o comando nativo `ipc_request`, que envia exclusivamente os métodos IPC v1 `get_snapshot`, `refresh`, `get_settings` e `update_settings` pelo socket local.

O dashboard consulta snapshots e preferências ao abrir e a cada 15 segundos. O botão **Atualizar agora** solicita uma atualização ao daemon e recarrega os dados. O intervalo de coleta automática continua compartilhado com o plugin e é aplicado pelo daemon.

O daemon verifica a coleta pendente a cada 5 segundos, inclusive quando o intervalo configurado é de 1 minuto. Falhas e limites da fonte ainda podem adiar uma nova tentativa pelo backoff; o plugin lê o mesmo snapshot do daemon a cada 5 segundos.

A janela abre em **Configurações**, com cabeçalho, navegação superior, controles gerais e provedores em linhas. As barras de cada provedor ficam uma abaixo da outra. **Visão Geral** mantém os filtros CLI/Web/Geral e os cartões de cotas. O menu lateral da referência visual fica para uma etapa posterior. Os valores exibidos continuam vindo apenas do snapshot do daemon.

A janela nativa tem tamanho fixo de 900 × 1000 pixels. Quando o conteúdo excede essa área, a rolagem ocorre dentro do dashboard.

## Gerar AppImage

Em Linux x86_64 com as dependências nativas do Tauri/WebKitGTK instaladas:

```sh
pnpm --filter @quotabar/desktop build:appimage
```

O bundle sai em `apps/desktop/src-tauri/target/release/bundle/appimage/`. A configuração atual direciona o empacotamento para AppImage e usa `assets/icons/quotabar.png` como marca no cabeçalho. O ícone do bundle fica em `apps/desktop/src-tauri/icons/icon.png`. O bundle validado neste ambiente foi `QuotaBar_0.1.0_amd64.AppImage` (104,10 MiB).

O AppImage é específico para Linux x86_64 e não torna o plugin XFCE portátil. O dashboard ainda depende das bibliotecas gráficas nativas suportadas pela combinação de distribuição, GTK e WebKitGTK instalada. Outras arquiteturas e sistemas operacionais precisam de builds próprios. O plugin continua sendo a interface principal; o dashboard é complementar.

## Renderização Linux

O processo Linux define `WEBKIT_DISABLE_DMABUF_RENDERER=1` antes de iniciar o Tauri. Isso contorna falhas do renderer DMA-BUF/WebKitGTK que aparecem como `Failed to create GBM buffer ... Invalid argument`, ao custo de desativar o caminho de composição mais rápido. Esse fallback segue a recomendação da [documentação de gráficos Linux do Tauri](https://tauri.app/develop/debug/linux-graphics/).

Para testar o renderer padrão e desativar o fallback nesta execução, inicie o AppImage com `WEBKIT_DISABLE_DMABUF_RENDERER=0`. Se o erro ou uma janela sem conteúdo reaparecer, remova essa variável para voltar ao fallback.

## Dados e apresentação

As abas CLI e Web filtram pelo campo `source`; Geral inclui ambas. Uma cota só é deduplicada entre provedores quando o daemon informa o mesmo `sharedQuotaId`. Campos ausentes aparecem como N/D; plano, conta, modelo, percentuais e reset só são exibidos quando presentes no snapshot. Erros por provedor permanecem isolados e snapshots stale mantêm o último sucesso visível.

As preferências de provedores/janelas, modelo, modo compacto, usado/restante e intervalo são enviadas ao daemon e persistidas com as mesmas regras usadas pelo plugin. A interface segue Rosé Pine, usa controles HTML nativos para navegação por teclado e apresenta contorno de foco visível.
