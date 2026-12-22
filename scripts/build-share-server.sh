#!/usr/bin/env bash
# The folder to upload for sharing by link (docs/sharing-server.md): the web app, relay.php and a
# config to put your key in.
#   scripts/build-share-server.sh <new-folder> [--release]
set -euo pipefail
cd "$(dirname "$0")/.."
out="${1:?give a folder that does not exist yet}"
if [ -e "$out" ]; then
  echo "$out already exists; give a new folder, so nothing of yours is overwritten" >&2
  exit 1
fi
scripts/build-web.sh "$out" "${2:-}"
cp relay/relay.php "$out/relay.php"
cp relay/relay-config.example.php "$out/relay-config.php"
echo
echo "Ready in $out. Set a key in $out/relay-config.php, then upload the folder."
