#!/usr/bin/env bash
# Publie l'image du défi dRAMe sur un registre public.
#   tools/publier.sh docker.io/<utilisateur>/ndi2026-drame      (après : docker login)
#   tools/publier.sh ghcr.io/<utilisateur>/ndi2026-drame        (après : docker login ghcr.io)
# Construit, vérifie, étiquette (:latest et :<date-heure>), pousse, puis affiche la commande
# que le jury utilisera.
set -euo pipefail

DEST=${1:?usage : tools/publier.sh <registre>/<utilisateur>/<image>}
cd "$(dirname "$0")/.."
TAG=$(date +%Y%m%d-%H%M)

docker build -t ndi2026-drame .
tools/verif_defis.sh
docker tag ndi2026-drame "$DEST:latest"
docker tag ndi2026-drame "$DEST:$TAG"
docker push "$DEST:$TAG"
docker push "$DEST:latest"

echo
echo "Publié : $DEST:latest (et $DEST:$TAG)"
docker images "$DEST" --format 'Taille locale : {{.Size}}'
cat <<EOF

À vérifier depuis une autre machine (ou après 'docker logout') :
  docker pull $DEST:latest
  docker images $DEST
  docker run --rm -p 8080:8080 $DEST:latest     # machine sans Internet : aucun accès réseau requis
  curl -sL localhost:8080
Penser à rendre le dépôt public (Docker Hub : public par défaut ; GHCR : Package settings → Public).
EOF
