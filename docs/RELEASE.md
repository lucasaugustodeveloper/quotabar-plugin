# Publicação de uma versão

## Escopo do primeiro release

- Alvo: Arch Linux/Manjaro x86_64 com XFCE e systemd --user.
- Pacote principal: plugin XFCE, dashboard Tauri nativo, daemon, CLI e autostart da sessão juntos.
- Único adapter incluído: Codex CLI. Validar leitura com uma sessão autorizada antes do anúncio; Claude e Gemini permanecem planejados e devem aparecer como N/D.
- Dashboard: incluído no pacote principal como binário nativo; AppImage pode ser publicado como formato alternativo.
- Licença: `LICENSE` mais `LICENSE-ADDITIONAL-TERMS.md`; source-available, não comercial, não OSI open source. Não anunciar como open source.

## Preparar a versão

1. Escolha a versão semver em `Cargo.toml`, `apps/desktop/package.json`, `apps/desktop/src-tauri/Cargo.toml`, `apps/desktop/src-tauri/tauri.conf.json`, `plugins/xfce/meson.build` e `packaging/arch/PKGBUILD`.
2. Execute `pnpm version:check` e corrija qualquer divergência.
3. Revise `Cargo.lock` e `pnpm-lock.yaml`; não regenere dependências sem necessidade.
4. Atualize notas da versão com mudanças, limitações conhecidas, compatibilidade XFCE testada e instruções de upgrade.
5. Confirme que o aviso de copyright `QuotaBar contributors` em `LICENSE` corresponde ao titular dos direitos e atualize-o se necessário.
6. Crie uma tag anotada `vX.Y.Z` no commit a publicar. Nunca mova nem reutilize uma tag publicada.

## Gerar os artefatos

O workflow `.github/workflows/release-arch.yml` compila o pacote principal num container Arch Linux e publica-o como artifact da execução do workflow. Ele é um build de fonte reproduzível a partir da tag e dos lockfiles; por ser uma distribuição rolling, a versão de dependências nativas do container precisa ser registrada e o resultado não deve ser chamado bit-for-bit reproduzível sem comparação explícita.

O dashboard nativo é compilado pelo `PKGBUILD` com `tauri build --no-bundle`. Um AppImage alternativo pode ser gerado separadamente conforme `docs/DASHBOARD.md`. Registre a versão da distribuição, arquitetura, versões de Rust, Node.js, pnpm, GTK, libxfce4panel, Meson e WebKitGTK usadas. Gere hashes dos arquivos finais:

```sh
sha256sum quotabar-*.pkg.tar.zst > SHA256SUMS
# Opcional, se também gerar o AppImage alternativo:
sha256sum QuotaBar_*.AppImage >> SHA256SUMS
```

Não inclua tokens, cookies, dados de contas ou fixtures de cotas reais nos artefatos/logs.

## Publicar

Anexe ao release GitHub:

- pacote `quotabar-*.pkg.tar.zst`;
- AppImage alternativo do dashboard, se gerado;
- `SHA256SUMS`;
- `PKGBUILD` e `.SRCINFO` quando o pacote AUR estiver publicado;
- fontes correspondentes à tag e os dois arquivos de licença;
- notas de versão e link para `docs/DISTRIBUTION-ARCH.md`.

Para submissão AUR, atualize `pkgver`/`pkgrel`, gere `packaging/arch/.SRCINFO` a partir do `PKGBUILD` da versão a publicar (`makepkg --printsrcinfo > .SRCINFO`) e envie os dois arquivos ao repositório AUR. Revise a saída antes de enviar.

Antes de anunciar, instale e valide o pacote numa VM Arch e numa VM Manjaro XFCE x86_64: autostart do daemon, socket privado, inclusão do plugin, leitura Codex, comportamento N/D para fontes futuras, reinício do daemon/painel, abertura do dashboard pelo plugin e lançador, atualização e remoção. O workflow atual compila, mas não substitui esses smoke tests visuais.

## Compatibilidade prometida

O package `x86_64` destina-se à família Arch com XFCE. O módulo XFCE usa ABI nativa do sistema e não é binário universal entre distribuições. Para ampliar a compatibilidade de binários pré-compilados, adicione alvos testados e builds específicos; para derivados com bibliotecas diferentes, distribua o `PKGBUILD` para compilação local.
