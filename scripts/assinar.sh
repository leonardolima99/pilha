#!/bin/bash
# Assina a Pilha com o certificado Apple Development deste Mac. O Keychain reconhece o time da Apple (Team ID), e a
# versão nova lê as senhas sem pedir de novo. Um certificado feito em casa não serve: a permissão fica presa à versão.
# O macOS pede a sua senha para usar a chave. Escolha "Permitir", nunca "Sempre Permitir": assim nada assina sem você.
set -euo pipefail
[ "$(uname)" = Darwin ] || exit 0

app="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/target/release/bundle/macos/Pilha.app"
certificado="$(security find-identity -v -p codesigning | awk '/"Apple Development: / { print $2; exit }')"
if [ -z "$certificado" ]; then
  echo "Sem certificado Apple Development válido: o macOS vai pedir as senhas a cada versão nova." >&2
  certificado="-"
fi
# runtime: impede que outro programa injete código na Pilha para ler as senhas por ela
codesign --force --options runtime --timestamp=none --identifier dev.dreamforge.pilha --sign "$certificado" "$app"
codesign --verify --strict "$app"
