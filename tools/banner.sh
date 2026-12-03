#!/usr/bin/env bash
# Génère le logo ASCII de l'accueil (constante Rust à coller dans src/pages.rs).
#   tools/banner.sh "Nom de l'appli" [police toilet, défaut : future]
set -euo pipefail
toilet -f "${2:-future}" -w 80 "$1" | sed -e 's/[[:space:]]*$//' -e '/^$/d' \
  | awk 'BEGIN { print "pub const BANNER: &[&str] = &[" } { gsub(/\\/, "\\\\"); gsub(/"/, "\\\""); print "    \"" $0 "\"," } END { print "];" }'
