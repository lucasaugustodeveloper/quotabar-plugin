# Distribuição Arch Linux e Manjaro

## Alvo inicial

O primeiro pacote é `quotabar` para `x86_64`, voltado a Arch Linux, Manjaro e derivados que tenham XFCE compatível. Ele contém o plugin XFCE, daemon, CLI, serviço `systemd --user`, autostart da sessão e documentação. O dashboard Tauri/AppImage é opcional e distribuído separadamente.

O artefato é um pacote nativo Arch (`.pkg.tar.zst`) ou um `PKGBUILD` que compila a partir do código-fonte. Não é um binário universal entre distribuições: o plugin é carregado pelo painel XFCE e depende das ABIs de GTK3 e libxfce4panel. O mesmo `PKGBUILD` pode ser usado em Arch e derivados para compilar contra as bibliotecas instaladas localmente. Um binário pré-compilado deve ser validado para cada ambiente alvo.

A licença aplicada é source-available e não comercial, com termos adicionais que exigem disponibilizar gratuitamente o código correspondente a modificações redistribuídas. Ela proíbe vender o software ou versões modificadas e não é open source aprovada pela OSI. A distribuição precisa incluir `LICENSE` e `LICENSE-ADDITIONAL-TERMS.md`.

## Componentes instalados juntos

- `/usr/lib/xfce4/panel/plugins/libquotabar.so` e entrada de plugin XFCE;
- `/usr/bin/quotabar-daemon` e `/usr/bin/quotabar-cli`;
- `/usr/lib/systemd/user/quotabar.service`;
- `/usr/share/xdg/autostart/quotabar-daemon.desktop`, que inicia o serviço na sessão gráfica;
- ícone, documentos de licença e arquivo-fonte correspondente em `/usr/share/doc/quotabar/source/`.

O daemon usa `$XDG_RUNTIME_DIR` da sessão e não roda como root. O serviço inclui `~/.local/bin` no `PATH` para encontrar o Codex CLI instalado pelo usuário. O autostart pede ao `systemd --user` para iniciar o serviço. Para iniciar ou parar manualmente:

```sh
systemctl --user start quotabar.service
systemctl --user stop quotabar.service
systemctl --user status quotabar.service
```

O plugin pode ser adicionado pelo menu **Itens do painel → Adicionar**. Codex CLI precisa estar instalado e autenticado pelo usuário para fornecer cotas. Claude e Gemini permanecem visíveis como indisponíveis/N/D até que seus adapters sejam implementados.

## Dependências de build

Em Arch/Manjaro, instale Rust/Cargo, Meson, Ninja, `pkgconf`, GTK3, `xfce4-panel`, json-glib e as ferramentas base-devel. O `PKGBUILD` declara as dependências de compilação e runtime. `codex` é opcional porque é instalado e autenticado separadamente pelo usuário.

## Build local

Para empacotar o checkout atual, gere o pacote diretamente do repositório:

```sh
pnpm version:check
pnpm build:arch-package
```

O script gera um arquivo determinístico do checkout atual, inclusive alterações locais, e passa essa fonte ao `makepkg`. O pacote gerado fica em `packaging/arch/`. Dependências Cargo são obtidas no estágio `prepare()` e o build compila offline com `--frozen`; o pacote inclui os fontes correspondentes. Não execute `makepkg` como root. Para publicar no AUR, mantenha `PKGBUILD` e `.SRCINFO` juntos, atualize `pkgver`/`pkgrel` e verifique manualmente os metadados de cada release. O `PKGBUILD` usa tag quando executado sem `QUOTABAR_LOCAL_ARCHIVE`; tags publicadas não devem ser movidas nem reutilizadas.

Para um build limpo no ambiente Arch, use uma VM ou container Arch x86_64 atualizado com `base-devel`; para controle melhor das dependências, construa em chroot limpo usando `devtools`. Guarde o commit/tag de origem, versões das dependências, log de build e SHA-256 dos artefatos. Arch é rolling release: reconstruir o mesmo código com bibliotecas mais novas pode produzir um binário diferente, então não declarar reprodutibilidade bit a bit sem comparar os artefatos em ambiente fixado.

## Instalação e remoção

```sh
sudo pacman -U packaging/arch/quotabar-*.pkg.tar.zst
```

Após entrar na sessão XFCE, adicione o item QuotaBar ao painel. O autostart inicia o daemon na sessão do usuário. Para remover:

```sh
systemctl --user stop quotabar.service
sudo pacman -R quotabar
```

A remoção preserva as preferências em `~/.config/quotabar`; remova-as manualmente apenas se também quiser apagar suas configurações locais.

## Dashboard opcional

O AppImage é publicado como artefato separado. Ele não contém o plugin nem o daemon. Instale o AppImage como `~/.local/share/quotabar/QuotaBar.AppImage` e copie `packaging/dashboard/quotabar-desktop` para `~/.local/bin/quotabar-desktop`; o diretório precisa estar no `PATH`. O dashboard continua dependendo do WebKitGTK e das bibliotecas gráficas suportadas pelo Tauri.

## Preparação da publicação

1. Escolha e publique uma tag `vX.Y.Z`; tags publicadas não devem ser movidas ou reutilizadas.
2. Atualize o `pkgver` e incremente `pkgrel` quando mudar apenas o empacotamento.
3. Execute o build em Arch x86_64 limpo e valide o conteúdo com `pacman -Qlp`.
4. Instale o pacote em uma VM Arch e Manjaro XFCE; valide iniciar sessão, plugin, daemon, socket, reinício e remoção.
5. Publique o pacote, PKGBUILD, AppImage opcional, fontes correspondentes, SHA-256, notas de versão e instruções.
6. Inclua `LICENSE` e `LICENSE-ADDITIONAL-TERMS.md` no fonte, pacote e arquivos distribuídos.

O plugin XFCE continua dependente da versão/ABI disponível no sistema. Não anunciar suporte garantido a todo derivado Arch sem smoke test específico.
