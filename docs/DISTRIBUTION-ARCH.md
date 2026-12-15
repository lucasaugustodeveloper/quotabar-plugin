# Distribuição Arch Linux e Manjaro

## Alvo inicial

O primeiro pacote é `quotabar` para `x86_64`, voltado a Arch Linux, Manjaro e derivados que tenham XFCE compatível. Ele contém o plugin XFCE, dashboard Tauri nativo, daemon, CLI, serviço `systemd --user`, autostart da sessão e documentação. O dashboard é iniciado sob demanda pelo menu do plugin ou pelo lançador de aplicativos; não exige instalar um AppImage separado.

O artefato é um pacote nativo Arch (`.pkg.tar.zst`) ou um `PKGBUILD` que compila a partir do código-fonte. Não é um binário universal entre distribuições: o plugin é carregado pelo painel XFCE e depende das ABIs de GTK3 e libxfce4panel. O mesmo `PKGBUILD` pode ser usado em Arch e derivados para compilar contra as bibliotecas instaladas localmente. Um binário pré-compilado deve ser validado para cada ambiente alvo.

A licença aplicada é source-available e não comercial, com termos adicionais que exigem disponibilizar gratuitamente o código correspondente a modificações redistribuídas. Ela proíbe vender o software ou versões modificadas e não é open source aprovada pela OSI. A distribuição precisa incluir `LICENSE` e `LICENSE-ADDITIONAL-TERMS.md`.

## Componentes instalados juntos

- `/usr/lib/xfce4/panel/plugins/libquotabar.so` e entrada de plugin XFCE;
- `/usr/bin/quotabar-daemon` e `/usr/bin/quotabar-cli`;
- `/usr/bin/quotabar-desktop` e `/usr/share/applications/io.quotabar.desktop`;
- `/usr/lib/systemd/user/quotabar.service`;
- `/usr/share/xdg/autostart/quotabar-daemon.desktop`, que inicia o serviço na sessão gráfica;
- ícone, documentos de licença e arquivo-fonte correspondente em `/usr/share/doc/quotabar/source/`.

O daemon usa `$XDG_RUNTIME_DIR` da sessão e não roda como root. O serviço inclui `~/.local/bin` no `PATH` para encontrar o Codex CLI instalado pelo usuário. O autostart pede ao `systemd --user` para iniciar o serviço na próxima sessão XFCE. Para habilitar o serviço de forma persistente e iniciá-lo já na sessão atual, execute como usuário comum (sem `sudo`):

```sh
systemctl --user enable --now quotabar.service
```

Na versão do pacote anterior a esta mudança, a unidade aparece como `static` e `enable` falha. Sem reinstalar, habilite essa unidade já instalada com `systemctl --user add-wants default.target quotabar.service`; use `systemctl --user start quotabar.service` se ela ainda não estiver ativa. O link criado permanece válido após a atualização do pacote.

Para conferir ou parar o serviço:

```sh
systemctl --user stop quotabar.service
systemctl --user status quotabar.service
```

O plugin pode ser adicionado pelo menu **Itens do painel → Adicionar**. Codex CLI precisa estar instalado e autenticado pelo usuário para fornecer cotas. Claude e Gemini permanecem visíveis como indisponíveis/N/D até que seus adapters sejam implementados.

## Dependências de build

Em Arch/Manjaro, instale Rust/Cargo, Node.js 26, pnpm, Meson, Ninja, `pkgconf`, GTK3, WebKitGTK 4.1, `xfce4-panel`, json-glib e as ferramentas base-devel. O `PKGBUILD` declara dependências de compilação e runtime; WebKitGTK 4.1 é runtime do dashboard. `codex` é opcional porque é instalado e autenticado separadamente pelo usuário.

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

Após entrar na sessão XFCE, adicione o item QuotaBar ao painel. O autostart inicia o daemon na sessão do usuário mesmo sem `enable --now`. Para remover:

```sh
systemctl --user disable --now quotabar.service
sudo pacman -R quotabar
```

A remoção preserva as preferências em `~/.config/quotabar`; remova-as manualmente apenas se também quiser apagar suas configurações locais.

## Dashboard incluído

O pacote instala o executável Tauri compilado sem bundle em `/usr/bin/quotabar-desktop`, integrado ao lançador do XFCE e ao menu de contexto do plugin. Pacman instala a dependência de runtime WebKitGTK 4.1 junto com o pacote. Um AppImage pode continuar sendo gerado para distribuição alternativa, mas não é necessário para usuários do pacote Arch.

## Preparação da publicação

1. Escolha e publique uma tag `vX.Y.Z`; tags publicadas não devem ser movidas ou reutilizadas.
2. Atualize o `pkgver` e incremente `pkgrel` quando mudar apenas o empacotamento.
3. Execute o build em Arch x86_64 limpo e valide o conteúdo com `pacman -Qlp`.
4. Instale o pacote em uma VM Arch e Manjaro XFCE; valide iniciar sessão, plugin, daemon, socket, reinício e remoção.
5. Publique o pacote, PKGBUILD, fontes correspondentes, SHA-256, notas de versão e instruções. Se desejado, publique também o AppImage como alternativa independente.
6. Inclua `LICENSE` e `LICENSE-ADDITIONAL-TERMS.md` no fonte, pacote e arquivos distribuídos.

O plugin XFCE continua dependente da versão/ABI disponível no sistema. Não anunciar suporte garantido a todo derivado Arch sem smoke test específico.
