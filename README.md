# ndi2026-drame

Socle de l'application de la Nuit de l'Info 2026, indépendant du sujet. Il vise trois défis : curl-moi ça, Le dRAMe de la pénurie et Prends tes ailes ! (voir `docs/DEFIS.md`).

## Le dRAMe de la pénurie : une image de 11,4 Ko

Projet à part, dans `drame/` : un site d'une page sur l'éco-conception de l'image elle-même (`drame/index.html`) et le serveur HTTP qui le sert (`drame/src/main.rs`, 80 lignes). Il ne dépend ni du sujet national ni de l'application des autres défis.

| Mesure (3 déc.) | Valeur |
|---|---|
| `docker images` : DISK USAGE (containerd) | **11,4 Ko** |
| `docker save` (image complète, tar) | **10,5 Ko** |
| Binaire (seul fichier de l'image : serveur + page) | **2 958 octets**, un bloc de 4 Ko |
| Couches | **1** (`FROM scratch`) |
| Mémoire du serveur (pic après 2 000 requêtes, 200 en parallèle) | **16 Ko** |
| Réseau nécessaire au démarrage | **aucun** |

Comment (voir `Dockerfile`) :
1. **Ni bibliothèque standard, ni libc** : Rust `no_std`, point d'entrée `_start`, 13 appels système Linux écrits à la main.
2. **Réponse HTTP fixée à la compilation** (`concat!` + `include_str!`) : le serveur n'a pas de tas et n'alloue jamais de mémoire.
3. **Un processus par visiteur** (`fork`), SIGCHLD ignoré : un client lent ne bloque personne (délai de 5 s), le noyau récupère les processus finis, aucun reste après 2 000 requêtes.
4. **Compté au bloc près** : Docker arrondit chaque fichier à 4 Ko ; le binaire tient dans un bloc, et le build échoue s'il dépasse 4 096 octets. Pas de dossier `/data`, pas d'autre fichier.
5. **Binaire dépouillé** : `core` recompilé pour la taille (`build-std`, `optimize_for_size`), `opt-level=z`, LTO, panics en arrêt immédiat, ni tables de déroulement, ni build-id, ni RELRO, ni en-têtes de sections (`strip --strip-section-headers`).
6. **Site sobre** : zéro JavaScript, zéro police, zéro image, une requête, 2 Ko de HTML ; thème clair ou sombre selon le système ; CSP qui interdit toute ressource externe.
7. **Fonctionne hors ligne**, image `FROM scratch` à une couche, utilisateur non-root (65534), nightly figé par empreinte (reconstruction identique).

Progression de l'image (application complète, `Dockerfile.app`) : 800 Ko → 505 Ko → 290 Ko → 241 Ko → 140 Ko → 90 Ko → 70,5 Ko ; puis projet dédié **11,4 Ko**.

Vérifier hors ligne :
```sh
docker build -t ndi2026-drame . && docker run --rm --network none ndi2026-drame   # démarre sans réseau
docker run --rm -p 8080:8080 ndi2026-drame   # puis http://localhost:8080
tools/verif_defis.sh                         # taille, couche, hors ligne, site, charge, mémoire
```

**Démonstration de P = NP.** Soit N = 1. Alors NP = 1 × P = P. ∎
(Valable dans un conteneur de 11,4 Ko ; la généralisation ne tient pas dans la RAM qui reste.)

## Commandes

```sh
cargo run                         # http://localhost:8080
curl -sL localhost:8080           # version terminal
curl -sL 'localhost:8080/stats?color=0'   # sans couleurs ANSI
cargo test && cargo clippy --all-targets -- -D warnings
docker build -f Dockerfile.app -t ndi2026-app . && docker run --rm -p 8080:8080 ndi2026-app
# avec sauvegarde des ajouts :
docker run --rm -p 8080:8080 --user 0 -v ndi-data:/data -e DATA_FILE=/data/items.tsv ndi2026-app
curl -sL localhost:8080/items -d 'name=Test' -d category=Nord -d value=3   # ajout depuis le terminal
tools/publier.sh docker.io/<utilisateur>/ndi2026-drame   # rendu dRAMe : publication sur un registre public
```

## Vérifier les défis

```sh
tools/verif_defis.sh                       # dRAMe : image ndi2026-drame
tools/verif_defis.sh --app                 # curl-moi ça + Prends tes ailes, image ndi2026-app
tools/verif_defis.sh https://site-deploye  # curl-moi ça + Prends tes ailes, site en ligne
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
- `src/http.rs` : requêtes et réponses HTTP/1.1 ; serveur à threads avec la fonctionnalité `std`.
- `drame/` : projet du défi dRAMe (site + serveur `no_std` de 3 Ko), image du `Dockerfile`.
- `tiny/` : runtime sans std ni libc de l'image complète de l'application (`Dockerfile.app`) (`sys.rs` appels système, `heap.rs` allocateur, `shared.rs` données partagées).
- `pack/` et `tools/pack.py` : compresseur de l'image de l'application (LZMA + filtre x86, décompresseur `no_std`).
- `vercel/` : adaptateur Vercel (`api/app.rs`, `vercel.json`).
- `src/lib.rs` : les routes (`handle`). `/api/*` renvoie du JSON, `/memoire` affiche l'empreinte mémoire du serveur, `/healthz` sert au contrôle de santé.

## Ajouter une page ce soir

1. Adapter `Item`/`NewItem` (et `validate`) dans `data.rs`.
2. Écrire `pages::ma_page(&store) -> Page` avec les blocs existants.
3. Ajouter la route dans le `match` de `handle()` (`src/lib.rs`).
4. Elle existe aussitôt en HTML et en texte. Le test « 80 colonnes » vérifie la nouvelle page si on l'ajoute à sa liste.
