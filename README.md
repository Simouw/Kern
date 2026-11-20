# R-Code

Agent de codage **écrit en Rust**, compatible avec les contrats d'OpenCode v2, avec une
interface locale au skin Doveki (carbone, blanc chaud, moutarde).

R-Code lit, modifie et vérifie du code dans un workspace réel. Le moteur, les providers,
le stockage, les outils, le client MCP et le serveur HTTP sont en Rust. L'interface est
une webview SolidJS construite à la compilation ; elle ne contient aucune logique
d'agent et aucun secret.

> **État :** moteur, stockage, serveur, providers (OpenAI Chat Completions +
> Anthropic Messages), outils, auth Console/Go, client MCP stdio + streamable HTTP, Studio complet
> (Design Live, attachments de chat, Recrafter), une vue Git complète
> (gix + git, commit IA, GitHub PR/issues/releases),
> file d'attente des messages, UI web, **shell desktop Tauri** et un **client desktop
> GPUI natif** (`crates/rcode-app`) sont implémentés et testés. Le binaire `rcode`
> embarque l'UI web ; `rcode-app` embarque le moteur et une interface native.
> Les runtimes de plugins, le MCP OAuth, les missions Studio et les installeurs desktop
> restent à faire. Voir [`docs/PARITY.md`](docs/PARITY.md) et
> [`docs/GPUI_MIGRATION.md`](docs/GPUI_MIGRATION.md).

## Sommaire

- [Démarrage](#démarrage)
- [Providers et OpenCode Console / Go](#providers-et-opencode-console--go)
- [Utilisation](#utilisation)
- [Studio](#studio)
- [Git](#git)
- [Migration depuis OpenCode](#migration-depuis-opencode)
- [Interface GPUI native](#build-gpui-interface-native)
- [Sécurité et limites](#sécurité-et-limites)
- [Structure du dépôt](#structure-du-dépôt)
- [Licence](#licence)

## Démarrage

Prérequis : Rust stable récent, Node LTS **uniquement pour construire l'UI**, SQLite
fourni par `rusqlite` (bundled). Le mode headless ne nécessite pas webkit.

```bash
git clone <repo> R-Code && cd R-Code

# UI (build-time only)
cd ui && npm install && npm run build && cd ..

# binaire headless
cargo build --release -p rcode-cli
./target/release/rcode doctor
./target/release/rcode serve --port 4096 --open
```

`rcode serve` affiche une URL contenant `?token=…`. Le jeton est généré par processus ;
il peut être fixé avec `--token` ou `RCODE_TOKEN`. Le serveur n'écoute que sur
`127.0.0.1` sauf `--allow-remote` explicite.

Sans build UI, le serveur expose l'API et une page d'accueil minimale.

### Build desktop

```bash
cargo build -p rcode-desktop
./target/debug/rcode-desktop
```

Le shell Tauri v2 démarre le serveur embarqué sur un port loopback aléatoire et ouvre
la webview. Un seul processus, aucun Node/Electron. Les installeurs
(AppImage/deb/dmg/msi) ne sont pas encore générés (bundle désactivé).

L'UI est embarquée dans le binaire au build : `ui/dist` est intégré par
`rcode-server`. Un `rcode` compilé sans UI construite affiche la page minimale.

### Build GPUI (interface native)

```bash
cargo build -p rcode-app
./target/debug/rcode-app
```

`rcode-app` démarre le moteur et le serveur embarqué sur un port loopback aléatoire,
puis affiche l'interface GPUI (inbox, sessions, revue, Git, réglages, palette). Aucun
Node ni webview n'est requis. Les polices Inter / JetBrains Mono et les icônes sont
embarquées dans le binaire. `RCODE_DB` et `RCODE_OPEN_SESSION` sont respectés.

La migration, l'inventaire des composants repris (Zed, Onlook, GitButler, Cline,
Linear), les licences et les limites connues sont documentés dans
[`docs/GPUI_MIGRATION.md`](docs/GPUI_MIGRATION.md).

## Providers et OpenCode Console / Go

### Connexion Console (device flow)

```bash
rcode auth login opencode
rcode auth list
rcode models | grep opencode-go
rcode usage
```

La connexion est aussi disponible dans **Réglages → Connexion** (device flow ou clé
API) ; le code d'appareil ne quitte pas le serveur.

Le flux utilise `POST {server}/auth/device/code`, le polling `…/token`, le refresh avec
rotation, `GET /api/user`, `/api/orgs`, la config workspace, les instructions/skills,
la recherche web, les budgets et les mètres Go (`/zen/go/v1/usage`).

Le jeton est stocké dans le keyring OS. Si aucun keyring n'est disponible :

```bash
export RCODE_VAULT_PASSPHRASE='une phrase longue et unique'
```

Le fallback est un coffre Argon2id + XChaCha20-Poly1305 en `0600` dans
`~/.config/rcode/vault.bin`. Aucun token n'est écrit dans SQLite, les logs ou les
messages d'erreur.

### Clé API

```bash
OPENCODE_API_KEY=sk-... rcode auth login opencode --api-key
# ou pour un provider classique :
OPENAI_API_KEY=... ANTHROPIC_API_KEY=... rcode models
```

Les providers sont résolus depuis le catalogue embarqué (`crates/rcode-provider/data/models.json`),
puis rafraîchis depuis `https://models.opencode.ai`. Si ce catalogue est réduit ou
indisponible, R-Code fusionne automatiquement **models.dev** (236 providers, ~9 000 modèles :
OpenAI, Anthropic, Google, NVIDIA, Groq, xAI, Mistral, DeepSeek, OpenRouter, etc.).
`--offline` ou `RCODE_CATALOG_OFFLINE=1` coupe le réseau.

**Réglages → Providers** permet d'enregistrer une clé par provider, de rafraîchir le
catalogue et d'ajouter un provider custom (base URL, protocole, modèles). Le sélecteur
de modèle du composer est une recherche sur **tous** les modèles, pas une liste figée.

## Utilisation

### Headless

```bash
rcode run "explique la structure de ce projet" --dir ~/code/app
rcode run "corrige le test qui échoue" --model opencode-go/deepseek-v4.1-flash
rcode run "mets à jour le README" --yes   # approuve les permissions (CI uniquement)
```

Sans `--yes`, chaque action sensible demande une confirmation dans le terminal.

### Serveur + UI

Ouvrez l'URL imprimée. L'interface est organisée comme une salle de contrôle :
rail global, boîte de réception (« à traiter », en cours, à relire), sessions en
onglets, stage de travail et rail de signal (statut, tour, contexte, file d'attente).
La timeline regroupe l'activité de l'agent en tours (exploration, changements,
commandes, raisonnement), les permissions sont inline avec leur portée, et les
changements du dernier tour s'ouvrent dans une surface Review. Studio devient une
surface Preview plein écran. Composer avec file d'attente, palette de commandes
(`Ctrl/⌘ K`), réglages, providers et usage Console restent disponibles. Dans
**Réglages → Autorisations**, le mode « Ne jamais demander » exécute les actions
sans confirmation ; les règles `deny`, la confinement au workspace et la protection
des fichiers sensibles restent actives.

### Session

- `POST /api/session` crée une session ;
- `PATCH /api/session/{id}` renomme (`title`) ou archive/restaure (`archived`) ;
- `GET /api/session?archived=true` liste les archives ;
- `POST /api/session/{id}/message` envoie un prompt et démarre une exécution ;
- `GET /api/session/{id}/event-cursor` donne le curseur d'événements courant ;
- `GET /api/event?sessionID=…&after=…` diffuse les événements avec replay ;
- `POST /api/session/{id}/interrupt` annule ;
- `POST /api/session/{id}/permission/{permissionID}` répond `allow` ou `deny`.

Une seule exécution active par session. Les prompts envoyés pendant une exécution sont
mis en file (inbox), persistés au démarrage de leur run, puis exécutés dans l'ordre.
Le titre d'une nouvelle session est généré par le modèle gratuit `beam-free` à partir
de la première demande.

## Studio

Studio est le panneau d'outils de la session, accessible par le bouton **Studio**
(`Ctrl/⌘ ⇧ D`). C'est un dock : il ne remplace pas le chat et le mode **Plein écran**
garde le chat visible ou le masque explicitement via le bouton **Chat**. Il travaille
sur le **projet réel** (pas de copie, pas de merge) :

- **Design (Live)** : preview loopback avec jeton ; **mode sélection toggleable**
  (bouton **Sélectionner** dans la barre / `Ctrl+I`), rechargement, ouverture dans un
  onglet secondaire ; un clic sélectionne un élément, un commentaire devient une
  **pièce jointe du chat** (chip dans le composer, modifiable/supprimable) ;
- **Recrafter** : inventaire en lecture seule (framework, scripts, routes,
  composants, assets), sans exécuter le projet ;
- outils agent : `studio_context`, `studio_attachments`, `studio_preview`,
  `studio_annotate`, `recrafter_scan`.

Serveur de dev optionnel : indiquez une commande et un port au démarrage (proxy HTTP).
Détails et limites : [`docs/STUDIO.md`](docs/STUDIO.md).

## Git

Une vue Git plein écran, **hors Studio**, ouverte par le bouton **Git** d'une session
ou par le raccourci `git` à côté d'un projet. Le bouton **Retour** revient à la vue
précédente.

- statut `gix` : branche, upstream, ahead/behind, staged/unstaged/untracked,
  conflits, opération en cours ;
- diff, indexation/désindexation, discard confirmé ;
- commit, amend, **Message IA** (modèle gratuit `beam-free`) puis commit + push ;
- fetch, pull (`ff-only`/merge/rebase), push (pas de force sans confirmation) ;
- branches (checkout/create/merge/rebase/delete), stash, tags, abort, conflits ;
- GitHub : PR, issues, releases, via `gh` s'il est installé et authentifié, sinon
  token R-Code (`GITHUB_TOKEN`/`GH_TOKEN` en secours) ;
- outils agent : `git_status`, `git_diff`, `git_commit`, `git_push`, `git_branch`.

`gix` fournit le modèle, le statut et les révisions ; les opérations que `gix`
n'expose pas encore passent par le binaire `git`. Détails :
[`docs/GIT.md`](docs/GIT.md).

## Migration depuis OpenCode

```bash
rcode migrate --dry-run
rcode migrate --apply
```

La base source est ouverte en lecture seule. Les sessions importées sont
**read-only** jusqu'à adoption explicite (`Adopter` dans l'UI ou
`POST /api/session/{id}/adopt`). Les credentials ne sont jamais copiés : reconnectez
les providers. Voir [`docs/MIGRATION.md`](docs/MIGRATION.md).

## Sécurité et limites

- Aucun endpoint MCP public ; aucun accès externe aux outils.
- Le prompt système est compilé et n'est exposé par aucune route, event, export ou log.
- Confinement des chemins, refus des symlinks hors workspace, `.env`/clés protégés.
- `webfetch` bloque loopback, réseaux privés et link-local (anti-SSRF).
- Aucune télémétrie. Aucun partage de session.
- Aucun merge automatique. Aucun contournement de quota, SSO ou paiement.
- Pas de Node, Bun, Electron ou sous-processus `opencode` dans le moteur.
- Les plugins sans fiche de triage sont refusés ; le bridge Node (T3) est désactivé.

Détails : [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md) et
[`docs/SECURITY.md`](docs/SECURITY.md).

## Structure du dépôt

```
crates/
  rcode-schema/     types sérialisables, events, config, permissions
  rcode-core/       config, paths, bus, agents, permissions
  rcode-storage/    SQLite, migrations, blobs, import OpenCode
  rcode-auth/       keyring/vault, device flow, orgs, config, usage
  rcode-provider/   catalogue, adaptateurs OpenAI/Anthropic, streaming
  rcode-agent/      boucle, prompt système, historique, compaction
  rcode-tools/      read/write/edit/patch/glob/grep/list/shell/todo/webfetch
  rcode-mcp/        client MCP stdio (JSON-RPC)
  rcode-plugin/     registre + triage de portabilité
  rcode-studio/     preview, inspecteur, recrafter
  rcode-git/        statut gix, opérations git, GitHub
  rcode-server/     axum REST/SSE, auth, SSE replay
  rcode-cli/        binaire `rcode`
ui/                 SolidJS + Vite (webview)
docs/               parité, décisions, portage, menace, tests, migration
tests/security/     tests de non-régression sécurité
```

## Développement

```bash
scripts/check.sh          # fmt + clippy -D warnings + tests + build UI
scripts/dev.sh --port 4096
cargo test --workspace
```

La référence OpenCode est clonée en lecture seule dans `vendor/opencode-reference/`
(gitignoré). Voir [`docs/UPSTREAM.md`](docs/UPSTREAM.md).

## Licence

MIT pour R-Code. Le texte MIT d'OpenCode (référence comportementale) est reproduit dans
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). Aucune marque, aucun logo et aucun
asset OpenCode n'est utilisé. « Compatible OpenCode » décrit une interopérabilité, pas
une affiliation.
