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
- Mesuré le 3 déc. : **DISK USAGE 241 Ko / CONTENT SIZE 118 Ko**, une couche, binaire de 114 580 octets. Le détail des techniques est dans le `README` (section dRAMe).
- Historique de la taille de l'image : axum + tokio 800 Ko → bibliothèque standard seule 505 Ko → nightly `build-std` 290 Ko → `opt-level=s`, arrêt immédiat et couche unique **241 Ko**.
- Le jury teste **hors ligne** : l'image démarre avec `--network none` (contrôlé par `tools/verif_defis.sh`).
- Le Docker du jury peut compter différemment : avec containerd, DISK USAGE vaut environ deux fois CONTENT SIZE ; sur overlay2, on lit environ 120 Ko.
- Bonus P = NP : démonstration humoristique dans le `README`.

## Prends tes ailes ! (isty Mantes) — au plus 300 Mo, jugé sur les techniques
- **Vitrine pour le jury : `/memoire`**, en web et en terminal. Elle montre les mesures en direct (mémoire résidente, pic, part de la limite de 300 Mo), le poids de la page d'accueil et la liste des techniques (`pages::TECHNIQUES`).
- Mesuré le 3 déc. sur l'image Docker, après **2 000 requêtes dont 200 en parallèle** (toutes en 200, en 4,3 s) : **376 Ko de mémoire résidente, pic de 384 Ko, soit 0,125 % de la limite** (image précédente). Avec l'image finale : 280 Ko au démarrage, **pic de 504 Ko** après 2 000 requêtes (200 en parallèle) et une série de requêtes piégées (malformées, trop grosses, encodage invalide), toutes refusées proprement. `docker stats` donne 1,75 Mio pour tout le conteneur.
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
