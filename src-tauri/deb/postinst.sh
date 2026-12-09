#!/bin/sh
# postinst do pacote .deb — ver tauri.conf.json >
# bundle.linux.deb.postInstallScript.
#
# Atualiza a base de dados de aplicações e a cache de ícones para que o
# atalho e o ícone apareçam no menu sem ser preciso reiniciar a sessão
# (AU-M6). Nunca falha a instalação: cada comando é tolerante à ausência
# da ferramenta (ambientes mínimos sem desktop-file-utils ou GTK).
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
exit 0
