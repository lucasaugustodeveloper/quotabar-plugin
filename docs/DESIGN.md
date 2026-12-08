# Design
Tema inicial Rosé Pine: base #191724, surface #1f1d2e, overlay #26233a, muted #6e6a86, subtle #908caa, text #e0def4, love #eb6f92, gold #f6c177, rose #ebbcba, pine #31748f, foam #9ccfd8, iris #c4a7e7.
## Painel XFCE — interface principal
Inspirado no System Load Monitor: fundo herdado do painel, sem cápsula decorativa obrigatória. Logo por provedor e duas linhas compactas com rótulo, barra e percentual; S = sessão, W = semanal, D = diário. Exemplo ilustrativo:
```text
[Codex] S ▰▰▱▱ 42%   [Claude] S ▰▰▰▱ 72%   [Gemini] D ▰▱▱▱ 21%
        W ▰▰▰▱ 68%            W ▰▰▱▱ 54%            W —     N/D
```
Não agregar percentuais entre provedores. Cores por consumo real: Foam #9ccfd8 (0–74%), Gold #f6c177 (75–89%), Love #eb6f92 (90–100%), Muted #6e6a86 (indisponível). A cor representa consumo mesmo quando o texto mostra restante. Ajustar a altura ao painel e testar escalas, orientação e contraste; tooltip detalha período, usado/restante, reset e atualização. Clique abre dashboard opcional; menu abre propriedades. Modo compacto pode esconder barras, mas mantém as cotas visíveis. N/D não é 0%.
## Dashboard e popup opcionais
Cabeçalho QuotaBar, configurações, abas CLI/Web/Geral, seletor usado/restante. Cards por provedor com logo, nome, plano opcional, status, barras por janela, percentual usado e restante, reset relativo e absoluto, fonte, atualização e botão atualizar. Cota compartilhada identificada sem duplicação. Tooltip resumido quando suportado. Janela compacta adaptada à área disponível, navegação por teclado, sem depender exclusivamente de cores.
## Estados
Loading inicial, sucesso, parcial, indisponível, autenticação expirada, erro, cache antigo. Dados simulados somente em fixtures claramente marcadas. Temas Moon e Dawn posteriores.

## Configurações
Geral: autostart, intervalo e idioma. Provedores: fontes, modelos, conexão e visibilidade. Aparência: modo, usado/restante, tema e ordem. Notificações: limiares e reset (posterior). Avançado: diagnóstico, cache e redefinição. Preferências do plugin disponíveis pelo menu de contexto; dashboard compartilha configuração do daemon.
