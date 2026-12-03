#!/usr/bin/env bash
# Rejoue les contrôles des jurys sur l'image Docker (ou sur une URL déployée).
#   tools/verif_defis.sh                    -> image locale ndi2026-drame
#   tools/verif_defis.sh https://mon-site   -> site déployé (contrôles curl seulement)
set -uo pipefail

IMAGE=${IMAGE:-ndi2026-drame}
PAGES=(/ /items /items/1 /items/new /stats /memoire)
BROWSER_UA='Mozilla/5.0 (X11; Linux x86_64) Chrome/130'
fails=0
ok() { printf '  \033[32mOK\033[0m   %s\n' "$1"; }
ko() { printf '  \033[31mÉCHEC\033[0m %s\n' "$1"; fails=$((fails + 1)); }
check() { if eval "$2"; then ok "$1"; else ko "$1"; fi; }

cleanup() { docker rm -f ndi-verif ndi-verif-off >/dev/null 2>&1; }
trap cleanup EXIT

if [[ $# -ge 1 ]]; then
  URL=${1%/}
else
  echo "== Le dRAMe de la pénurie =="
  size=$(docker image inspect "$IMAGE" --format '{{.Size}}')
  ok "taille de l'image : $size octets ($((size / 1024)) Kio)"
  layers=$(docker image inspect "$IMAGE" --format '{{len .RootFS.Layers}}')
  ok "couches : $layers (FROM scratch)"
  cleanup
  docker run -d --name ndi-verif-off --network none "$IMAGE" >/dev/null
  sleep 1
  check "démarre sans réseau (--network none)" \
    '[[ $(docker inspect -f "{{.State.Running}}" ndi-verif-off) == true ]]'
  check "serveur prêt sans réseau" 'docker logs ndi-verif-off 2>&1 | grep -q "écoute"'

  docker run -d --name ndi-verif -p 18080:8080 "$IMAGE" >/dev/null
  URL=http://localhost:18080
  for _ in $(seq 20); do curl -s "$URL/healthz" >/dev/null && break; sleep 0.3; done
fi

echo "== curl-moi ça ($URL) =="
for p in "${PAGES[@]}"; do
  body=$(curl -sL --max-time 10 "$URL$p")
  ctype=$(curl -sL --max-time 10 -o /dev/null -w '%{content_type}' "$URL$p")
  plain=$(printf '%s' "$body" | sed 's/\x1b\[[0-9;]*m//g')
  maxw=$(printf '%s\n' "$plain" | awk '{ n = length($0); if (n > m) m = n } END { print m + 0 }')
  check "$p : text/plain ($ctype)" '[[ $ctype == text/plain* ]]'
  check "$p : pas de HTML" '! grep -qi "<html" <<<"$body"'
  check "$p : $maxw colonnes max (≤ 80)" '(( maxw <= 80 ))'
done
html=$(curl -sL --max-time 10 -A "$BROWSER_UA" -H 'Accept: text/html,*/*' "$URL/")
check "accueil : nom, commandes et commande d'envoi" 'body=$(curl -sL --max-time 10 "$URL/?color=0"); grep -q "Commandes" <<<"$body" && grep -q -- "-d " <<<"$body"'
check "navigateur : reçoit le site HTML" 'grep -q "<!doctype html>" <<<"$html"'
created=$(curl -sL --max-time 10 "$URL/items?color=0" --data-urlencode 'name=Contrôle jury' -d category=Test -d value=1)
check "écriture depuis le terminal (POST + redirection)" 'grep -q "CONTRÔLE JURY" <<<"$created"'
a=$(curl -s -o /dev/null --max-time 10 -w '%{http_code} %{time_total}' "$URL/anim")
check "animation terminée avant 10 s ($a)" '[[ $a == 200* ]]'
t=$(curl -s -o /dev/null --max-time 10 -w '%{time_total}' "$URL/")
ok "temps de réponse : ${t}s (limite du jury : 10 s)"

echo "== Prends tes ailes ! =="
for p in / /items /stats; do
  page=$(curl -sL -A "$BROWSER_UA" -H 'Accept: text/html' "$URL$p")
  bytes=$(printf '%s' "$page" | wc -c)
  check "$p : $bytes octets de HTML, aucun <script>" '! grep -qi "<script" <<<"$page"'
  check "$p : aucune ressource externe" '! grep -qiE "(src|href)=\"https?://" <<<"$page"'
done
mem=$(curl -s "$URL/memoire?color=0" | grep -E 'Mémoire résidente|Pic' | tr -s ' ')
ok "serveur : ${mem//$'\n'/ ; }"

echo
if ((fails)); then echo "$fails contrôle(s) en échec"; exit 1; fi
echo "Tous les contrôles passent."
