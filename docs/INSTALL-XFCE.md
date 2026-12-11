# Instalação e smoke test do plugin XFCE

O plugin é um módulo nativo do painel XFCE. O daemon continua responsável por coletar cotas; o plugin só lê snapshots pelo socket IPC local.

## Dependências e build

Instale Rust/Cargo, Meson, Ninja, pkg-config, GTK3, libxfce4panel, json-glib e gio-unix usando os pacotes da distribuição. Na raiz do repositório:

Use os diretórios informados pelo `libxfce4panel-2.0` para que o painel encontre tanto o módulo quanto o arquivo `.desktop`:

```sh
XFCE_PREFIX="$(pkg-config --variable=prefix libxfce4panel-2.0)"
XFCE_LIBDIR="$(pkg-config --variable=libdir libxfce4panel-2.0)"
MESON_LIBDIR="${XFCE_LIBDIR#"$XFCE_PREFIX"/}"
meson setup build/xfce plugins/xfce --prefix="$XFCE_PREFIX" --libdir="$MESON_LIBDIR"
meson compile -C build/xfce
meson test -C build/xfce --print-errorlogs
```

Se `build/xfce` já estiver configurado, use `meson configure build/xfce --prefix="$XFCE_PREFIX" --libdir="$MESON_LIBDIR"` no lugar de `meson setup`.

O setup falha se alguma dependência nativa não estiver disponível no `pkg-config`.

Os ícones em `assets/icons/` são instalados no tema `hicolor`. `quotabar.png` é usado pelo item de menu e pela entrada `.desktop`; os três ícones de provedores aparecem diretamente no painel.

## Instalação reproduzível em staging

Este fluxo instala os arquivos sob um diretório temporário, sem alterar o sistema:

```sh
meson install -C build/xfce --destdir "$PWD/build/xfce-stage"
find build/xfce-stage -type f -print
DESTDIR="$PWD/build/xfce-stage" ninja -C build/xfce uninstall
```

O `DESTDIR` deve ser o mesmo na instalação e na remoção. O alvo `uninstall` usa o registro gerado pelo build e remove somente os arquivos instalados por esse build. Se Meson estiver em um ambiente Python temporário, mantenha o `PYTHONPATH` desse ambiente definido também ao executar `ninja uninstall`.

## Instalação local no sistema

Revise `meson configure build/xfce` e confirme que `prefix` e `libdir` correspondem aos valores de `pkg-config`. No ambiente de referência eles são `/usr` e `/usr/lib`:

```sh
sudo meson install -C build/xfce
```

Adicione QuotaBar pelo menu **Itens do painel → Adicionar**. Para remover o módulo instalado por esse build:

```sh
sudo ninja -C build/xfce uninstall
```

Remova também o item QuotaBar da configuração do painel antes de encerrar a sessão. A remoção do plugin não apaga configurações do daemon em `~/.config/quotabar`.

## Smoke test em sessão XFCE

Use uma conta de sistema sem dados reais de provedor ou uma configuração isolada do daemon. Não use fixtures como se fossem cotas reais.

1. Inicie o daemon e confirme que o socket está em `$XDG_RUNTIME_DIR/quotabar/daemon.sock`.
2. Adicione QuotaBar pelo menu de itens do painel; confirme indicadores permanentes, estados N/D e tooltip sem abrir uma janela.
3. Remova o item e adicione-o de novo; confirme que o painel e o daemon continuam ativos.
4. Repita nas orientações horizontal e vertical, em escalas 1x e 2x e com os temas claro e escuro disponíveis.
5. Reinicie o daemon e depois o painel; confirme reconexão, configurações preservadas e ausência de processos órfãos.
6. Feche o dashboard opcional, se estiver instalado; confirme que o daemon continua atualizando snapshots.

Registre versões do XFCE, GTK, libxfce4panel e Meson, orientação, escala, tema e resultado. A coleta continua sendo responsabilidade do daemon; o código do plugin não deve invocar CLIs de provedores nem ler credenciais.

## Limitações

O plugin depende de ABI e diretórios de módulos compatíveis com o XFCE da distribuição. A validação por staging cobre caminhos e remoção dos arquivos registrados; ela não substitui o smoke test visual em uma sessão XFCE real.
