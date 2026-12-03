# ndi2026-drame

Socle de l'application de la Nuit de l'Info 2026, indépendant du sujet. Il vise trois défis : curl-moi ça, Le dRAMe de la pénurie et Prends tes ailes ! (voir `docs/DEFIS.md`).

## Le dRAMe de la pénurie : une image de 241 Ko

| Mesure (3 déc.) | Valeur |
|---|---|
| `docker images` : DISK USAGE / CONTENT SIZE | **241 Ko / 118 Ko** |
| Binaire (seul fichier de l'image, avec `/data`) | **114 580 octets** |
| Couches | **1** (`FROM scratch`) |
| Mémoire du serveur en marche | **environ 280 Ko** |
| Réseau nécessaire au démarrage | **aucun** |

Comment (voir `Dockerfile`) :
1. **Zéro dépendance** : serveur HTTP, rendu HTML et texte, JSON et sauvegarde écrits avec la seule bibliothèque standard Rust.
2. **Binaire statique musl** dans une image `FROM scratch` : ni système, ni shell, ni bibliothèque partagée.
3. **Bibliothèque standard recompilée pour la taille** (`build-std`, `optimize_for_size`), `opt-level=s`, LTO, une seule unité de compilation, symboles retirés.
4. **Panics en arrêt immédiat**, sans formatage `Debug` ni position des panics. Les erreurs de démarrage restent affichées explicitement (`src/main.rs`).
5. **Compression UPX** (LZMA).
6. **Une seule couche** : le binaire (propriété de root) et `/data` (inscriptible par l'utilisateur 65534) sont copiés ensemble.
7. **Ressources embarquées** : la CSS est dans le binaire. Il n'y a ni police, ni CDN, ni appel réseau, donc **l'image fonctionne hors ligne**.
8. **Reconstruction identique** : l'image nightly est figée par son empreinte `sha256`. Le repli sur Rust stable est dans `Dockerfile.stable` (binaire de 243 Ko).

Vérifier hors ligne :
```sh
docker run --rm --network none ndi2026-drame          # démarre sans aucun réseau
docker run --rm -p 8080:8080 ndi2026-drame && curl -sL localhost:8080
tools/verif_defis.sh                            # taille, démarrage hors ligne, contrôles
```

**Démonstration de P = NP.** Soit N = 1. Alors NP = 1 × P = P. ∎
(Valable dans un conteneur de 241 Ko ; la généralisation tient dans la marge.)

## Commandes

```sh
cargo run                         # http://localhost:8080
curl -sL localhost:8080           # version terminal
curl -sL 'localhost:8080/stats?color=0'   # sans couleurs ANSI
cargo test && cargo clippy --all-targets -- -D warnings
docker build -t ndi2026-drame . && docker run --rm -p 8080:8080 ndi2026-drame
# avec sauvegarde des ajouts :
docker run --rm -p 8080:8080 -v ndi-data:/data -e DATA_FILE=/data/items.tsv ndi2026-drame
curl -sL localhost:8080/items -d 'name=Test' -d category=Nord -d value=3   # ajout depuis le terminal
tools/publier.sh docker.io/<utilisateur>/ndi2026-drame   # rendu dRAMe : publication sur un registre public
```

## Vérifier les défis

```sh
tools/verif_defis.sh                       # image locale : dRAMe + curl + mémoire
tools/verif_defis.sh https://site-deploye  # site en ligne (depuis un autre réseau)
python3 tools/mesure_navigateur.py http://localhost:8080   # mémoire dans Chromium
```

## Déploiement Vercel (Prends tes ailes, curl-moi ça)

`vercel/` est un adaptateur de 80 lignes (runtime Rust de Vercel) qui envoie toutes les routes à `ndi::handle` : mêmes pages, même rendu texte/HTML, animation `/anim` en flux. L'image dRAMe n'en dépend pas.

Import du dépôt sur vercel.com : **Root Directory = `vercel`**, garder « Include files outside the root directory » activé, aucun autre réglage. Puis :

```sh
tools/verif_defis.sh https://<projet>.vercel.app
```

Limite : les ajouts sont gardés en mémoire par instance Vercel ; une nouvelle instance repart des données de démonstration.

## Organisation

- `src/view.rs` : modèle de page (blocs Titre, Texte, Tableau, Barres, Formulaire…), sans aucun rendu. Un formulaire devient un `<form>` dans le navigateur et une commande `curl --data-urlencode` dans le terminal.
- `src/pages.rs` : les pages du domaine. **C'est le seul fichier à adapter au sujet**, avec `data.rs`.
- `src/render_html.rs`, `src/render_text.rs` : les deux rendus (le texte ne dépasse jamais 80 colonnes).
- `src/negotiate.rs` : choix HTML ou texte selon `Accept` et `User-Agent` ; `?format=text|html` force le rendu.
- `src/http.rs` : serveur HTTP/1.1 minimal (bibliothèque standard uniquement).
- `vercel/` : adaptateur Vercel (`api/app.rs`, `vercel.json`).
- `src/lib.rs` : les routes (`handle`). `/api/*` renvoie du JSON, `/memoire` affiche l'empreinte mémoire du serveur, `/healthz` sert au contrôle de santé.

## Ajouter une page ce soir

1. Adapter `Item`/`NewItem` (et `validate`) dans `data.rs`.
2. Écrire `pages::ma_page(&store) -> Page` avec les blocs existants.
3. Ajouter la route dans le `match` de `handle()` (`src/lib.rs`).
4. Elle existe aussitôt en HTML et en texte. Le test « 80 colonnes » vérifie la nouvelle page si on l'ajoute à sa liste.
