# IPC v1

O contrato de wire é implementado em `crates/core/src/contract.rs`; mudanças incompatíveis exigem nova versão. O transporte é um Unix domain socket privado, com mensagens UTF-8 JSON delimitadas por LF (`\n`). CRLF é aceito como terminador. Cada mensagem tem no máximo 65.536 bytes antes do LF; EOF antes do LF, UTF-8 inválido, JSON malformado ou quadro acima do limite encerra a conexão sem interpretar conteúdo parcial. Uma conexão aceita várias mensagens sequenciais; respostas preservam o `id` da requisição.

O cliente aplica timeout de 5 segundos por requisição. Timeout encerra a operação local; o daemon não deve executar ações externas a partir de `update_settings`, e `refresh` pode continuar no daemon sem bloquear outros clientes.

## Envelopes

Requisição: `version` inteiro (atualmente `1`), `id` textual de 1 a 128 bytes sem caracteres de controle, `method` e `params` objeto. Métodos aceitos:

| Método | `params` | Resultado |
| --- | --- | --- |
| `get_snapshot` | `{}` | `{ providers: ProviderUsage[], updatedAt: timestamp UTC ou null, stale?: boolean }` |
| `refresh` | `{}` | `{ accepted: boolean }` |
| `get_settings` | `{}` | objeto de configurações compartilhadas |
| `update_settings` | patch não vazio | objeto de configurações atualizado |

`get_settings` retorna todas as preferências compartilhadas:

```json
{
  "compact": false,
  "showRemaining": false,
  "visibleProviders": ["codex", "claude", "gemini"],
  "providerOrder": ["codex", "claude", "gemini"],
  "visibleWindows": [],
  "selectedModels": [],
  "refreshIntervalSeconds": 300
}
```

`update_settings` aceita patches não vazios destes campos: `compact` e `showRemaining` booleanos; `visibleProviders` como lista semântica de provedores (repetições são normalizadas mantendo a primeira); `providerOrder` como permutação dos três provedores; `visibleWindows` como até 256 objetos `{ provider, windowId, visible }`; `selectedModels` como até um objeto `{ provider, model }` por provedor; e `refreshIntervalSeconds` como inteiro entre 60 e 3600 inclusive. IDs de janela não vazios têm até 128 bytes; nomes de modelo não vazios têm até 256 bytes; ambos rejeitam caracteres de controle. Atualizar `visibleWindows` aplica as chaves recebidas e preserva preferências de janelas que não aparecem no snapshot atual. Campos desconhecidos, estruturas duplicadas inválidas, tipos incorretos e valores fora da faixa retornam `invalid_request` sem alterar o estado.

O daemon persiste o JSON em `$XDG_CONFIG_HOME/quotabar/settings.json`, ou `~/.config/quotabar/settings.json` quando `XDG_CONFIG_HOME` não estiver definido. O diretório próprio do QuotaBar usa modo `0700`, o arquivo usa `0600` e a gravação substitui o arquivo atomicamente. Diretórios compartilhados ou arquivos com permissões inseguras não são aceitos. `get_snapshot`, `refresh` e `get_settings` rejeitam parâmetros adicionais.

Resposta de sucesso contém `version`, `id` e `result`. Erro contém `version`, `id` e `{ error: { code, message } }`. Exatamente um entre `result` e `error` é permitido. Mensagens são curtas e sanitizadas; nunca incluem caminho de credencial, token, saída bruta do provedor ou dados de conta. Códigos v1: `unsupported_version`, `method_not_found`, `invalid_request`, `invalid_response`, `invalid_data`, `unavailable`, `timeout`, `internal`.

Versão não suportada e método desconhecido retornam erro com os mesmos `id` e `version` recebidos. Mensagens sem envelope decodificável, sem `id` válido ou acima do limite são encerradas sem resposta, para evitar refletir entrada inválida/arbitrariamente grande. O campo `version` da resposta permanece `1`.

## Dados de uso

`ProviderUsage` contém `provider` (`codex|claude|gemini`), `source` (`cli|web`), `status` (`available|unavailable|authentication_required|error`), `plan`, `account`, `windows`, `updatedAt` e `error`. `UsageWindow` contém `id`, `label`, `period` (`session|daily|weekly|monthly|custom`), `durationSeconds`, `usedPercent`, `remainingPercent`, `resetsAt`, `model` e `sharedQuotaId`.

Campos opcionais desconhecidos são `null`; a UI apresenta N/D e nunca substitui ausência por zero. Timestamps usam UTC RFC 3339 com `Z`; a implementação v1 serializa segundos inteiros (`YYYY-MM-DDTHH:mm:ssZ`). Percentuais são números finitos entre 0 e 100, inclusive. A identidade de uma cota compartilhada só aparece em `sharedQuotaId` quando comprovada pela fonte; nome/modelo/período não permitem deduzir compartilhamento. Snapshots stale preservam os últimos dados válidos e marcam `stale: true`, com erro recente separado.

## Fixtures

`tests/fixtures/ipc/` contém exemplos sanitizados para sucesso, campos ausentes, erro e dados stale. Todos são ilustrativos e não representam conta, cota ou resposta real de provedor.
