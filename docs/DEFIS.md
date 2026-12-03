# Défis visés et arguments pour le jury

## curl-moi ça (Niort Tech) — barème sur 20
| Palier | Points | Où c'est fait |
|---|---|---|
| Accueil : nom, propos en 3 lignes, liste des commandes | éliminatoire | `pages::home` : logo (`BANNER`), 3 lignes (`Block::Lines`), `pages::commands()` (GET et `curl -d`) |
| Parcours : 3 écrans ou plus, contenu réel | 6 | `/items`, `/items/N`, `/stats`… **à remplacer par le contenu du sujet national** |
| Interaction : action qui change l'état, visible des deux côtés | 6 | `curl -d … /items` → redirection 303 → élément affiché ; visible aussi sur `/items` côté web |
| Panache | 6 | couleurs ANSI, tableaux encadrés, barres, logo ASCII, animation `/anim` (1,8 s) |
| Lien avec le sujet national | 2 | **à faire avec le sujet** |

- Le jury lit d'abord un **enregistrement où seules les couleurs sont rendues** : les écrans fixes n'émettent que des codes couleur (SGR), ce que vérifie `tests/bareme.rs`. Seule `/anim` déplace le curseur. Le flux est envoyé progressivement sans `Content-Length` et se termine en 1,8 s. Son dernier état reste lisible.
- Les commandes affichées sont copiables dans zsh : les adresses contenant `?` sont entre guillemets.
- En cas d'égalité, la lisibilité à 80 colonnes départage : chaque écran est testé.
- Un en-tête `Vary: Accept, User-Agent` empêche un CDN de servir le HTML à curl.
- **Hébergement** : le site doit rester en ligne jusqu'au **vendredi 11 décembre**, et répondre en moins de 10 s même au premier appel. Il faut donc une instance toujours allumée.

## Le dRAMe de la pénurie (Montpellier)
- **Rendus attendus** : l'image publiée sur un registre public (`tools/publier.sh`) et le dépôt, pour que le jury lise le `Dockerfile`. C'est le leader qui dépose.
- **Projet dédié** (`drame/`), indépendant du sujet national et de curl-moi ça : un site d'une page sur l'éco-conception de l'image, servi par un serveur Rust `no_std` de 2 958 octets. Mesuré le 3 déc. : **DISK USAGE 11,4 Ko**, `docker save` 10,5 Ko, une couche, un seul fichier (un bloc de 4 Ko), 16 Ko de mémoire au pic après 2 000 requêtes. Techniques dans le `README` (section dRAMe).
- À confirmer par le leader : le défi demande que l'image contienne « votre projet (pas d'image vide) ». Notre projet dRAMe est ce site ; si le jury exige le projet national, l'image complète de l'application est prête (`Dockerfile.app`, 70,5 Ko).
- Historique de la taille de l'image de l'application (`Dockerfile.app`) : axum + tokio 800 Ko → bibliothèque standard seule 505 Ko → nightly `build-std` 290 Ko → `opt-level=s`, arrêt immédiat et couche unique 241 Ko → sans flottants, sans résolveur DNS ni `printf`, sans tables de déroulement, `opt-level=z` 140 Ko → runtime sans std ni libc 90 Ko → binaire sous 9 blocs de 4 Ko et sans dossier `/data` 80 Ko → compresseur maison (LZMA + filtre x86, décompresseur de 2 Ko) à la place d'UPX, 8 blocs **70,5 Ko**.
- Le jury teste **hors ligne** : l'image démarre avec `--network none` (contrôlé par `tools/verif_defis.sh`).
- Le Docker du jury peut compter différemment : avec containerd, DISK USAGE vaut environ deux fois CONTENT SIZE ; sur overlay2, on lit environ 40 Ko. Dans les deux cas Docker arrondit chaque fichier au bloc de 4 Ko : le build échoue si le binaire dépasse 32 768 octets, pour ne pas perdre 4 Ko sans le voir.
- Bonus P = NP : démonstration humoristique dans le `README`.

## Prends tes ailes ! (isty Mantes) — au plus 300 Mo, jugé sur les techniques
- **Vitrine pour le jury : `/memoire`**, en web et en terminal. Elle montre les mesures en direct (mémoire résidente, pic, part de la limite de 300 Mo), le poids de la page d'accueil et la liste des techniques (`pages::TECHNIQUES`).
- Mesuré le 3 déc. sur l'image Docker (runtime sans std) : processus serveur à **108 Ko** de mémoire résidente au démarrage, **108 Ko au pic** après 2 000 requêtes dont 200 en parallèle (toutes en 200, en 4,3 s), 200 ajouts simultanés (aucun perdu) et des requêtes piégées (corps trop gros 413, encodage invalide), soit **0,035 % de la limite**. Le parent n'alloue rien par requête : chaque connexion vit dans un processus fils dont la mémoire est rendue au système à la fin. `docker stats` donne 1,17 Mio pour tout le conteneur. La version à threads (Vercel) : 280 Ko au démarrage, pic de 504 Ko.
- Côté navigateur, mesuré dans Chromium (`tools/mesure_navigateur.py`) : 1 requête par page, moins de 4 Ko, 55 à 96 nœuds DOM. Le tas JS est de 662 Ko, contre 627 Ko pour `about:blank` : la page n'ajoute que **35 Ko** au minimum du navigateur.

  | page | tas JS | nœuds DOM | requêtes | octets reçus |
  |---|---|---|---|---|
  | about:blank (référence) | 627 Ko | 4 | 0 | 0 |
  | / | 662 Ko | 96 | 1 | 3 845 |
  | /items | 662 Ko | 91 | 1 | 3 174 |
  | /stats | 662 Ko | 67 | 1 | 3 076 |
  | /memoire | 662 Ko | 88 | 1 | 3 837 |
- Techniques :
  - zéro dépendance ;
  - pas de ramasse-miettes ni de runtime asynchrone ;
  - un thread par connexion, avec une pile de 128 Ko, et 64 connexions au plus ;
  - requêtes bornées (8 Ko d'en-têtes, 16 Ko de corps, 5 s de délai) ;
  - lecture des données sans copie ;
  - HTML rendu par le serveur, sans JavaScript, avec 2 Ko de CSS intégrée ;
  - aucune ressource externe, **imposé par un en-tête Content-Security-Policy** (`default-src 'none'`) : le navigateur refuse tout script et toute ressource externe. Vérifié dans Chromium : style appliqué, formulaire fonctionnel, aucune violation ;
  - animations CSS qui respectent `prefers-reduced-motion`.
- Règle pour la nuit : toute dépendance front (bibliothèque JS, carte, graphique) doit justifier son coût mémoire. Préférer du SVG ou du CSS générés côté serveur.

## Vérifier avant de rendre
- `tools/verif_defis.sh` rejoue les contrôles des trois jurys sur l'image locale : taille, démarrage sans réseau, `curl` sur chaque page (text/plain, pas de HTML, 80 colonnes au plus), écriture depuis le terminal, aucun script ni ressource externe, mémoire du serveur.
- `tools/verif_defis.sh https://site-deploye` lance les contrôles `curl` sur le site en ligne. **Il faut le lancer depuis un autre réseau** (partage de connexion du téléphone).
- Hébergement : le jury lance `curl --max-time 10`. Un hébergeur gratuit qui met le service en veille (Render free, Fly avec arrêt automatique) a un réveil de 30 à 60 s : **échec**. Il faut une instance toujours allumée (Fly `min_machines_running = 1`, un VPS, ou Render payant). Il faut aussi vérifier que l'hébergeur ne bloque pas le User-Agent de curl.

## Réflexes pour la nuit
- Aucune ressource externe dans le HTML (polices, scripts, images distantes) : ça casse le défi hors ligne et ça complique la conformité RGPD.
- Toute nouvelle page passe par `Page`/`Block` : jamais de HTML écrit à la main dans un handler.
