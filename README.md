# R-Code

Agent de codage **écrit en Rust**, compatible avec les contrats d'OpenCode v2, avec une
interface locale au skin Doveki (carbone, blanc chaud, moutarde).

R-Code lit, modifie et vérifie du code dans un workspace réel. Le moteur, les providers,
le stockage, les outils, le client MCP et le serveur HTTP sont en Rust. L'interface est
une webview SolidJS construite à la compilation ; elle ne contient aucune logique
d'agent et aucun secret.

> **État :** moteur, stockage, serveur, providers (OpenAI Chat Completions +
> Anthropic Messages), outils, auth Console/Go, client MCP stdio + streamable HTTP, Studio complet
> (copie isolée, preview, sélection, annotations, diff, merge confirmé, outils agent),
> file d'attente des messages, UI web et **shell desktop Tauri** sont implémentés et
> testés. Le binaire `rcode` embarque l'UI. Les runtimes de plugins, le MCP OAuth,
> les missions Studio et les installeurs desktop restent à faire.
> Voir [`docs/PARITY.md`](docs/PARITY.md).

## Sommaire

- [Démarrage](#démarrage)
- [Providers et OpenCode Console / Go](#providers-et-opencode-console--go)
- [Utilisation](#utilisation)
- [Studio](#studio)
- [Migration depuis OpenCode](#migration-depuis-opencode)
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

Les providers sont résolus depuis le catalogue embarqué (`crates/rcode-provider/data/models.json`)
puis rafraîchis depuis `https://models.opencode.ai` quand le réseau est disponible
(`--offline` ou `RCODE_CATALOG_OFFLINE=1` pour couper).

## Utilisation

### Headless

```bash
rcode run "explique la structure de ce projet" --dir ~/code/app
rcode run "corrige le test qui échoue" --model opencode-go/deepseek-v4.1-flash
rcode run "mets à jour le README" --yes   # approuve les permissions (CI uniquement)
```

Sans `--yes`, chaque action sensible demande une confirmation dans le terminal.

### Serveur + UI

Ouvrez l'URL imprimée. L'interface propose : accueil, projets, sessions, timeline
(texte, raisonnement, outils, diffs, erreurs), composer (modèle/agent), permissions
inline, réglages, providers et usage Console.

### Session

- `POST /api/session` crée une session ;
- `POST /api/session/{id}/message` envoie un prompt et démarre une exécution ;
- `GET /api/event?sessionID=…&after=…` diffuse les événements avec replay ;
- `POST /api/session/{id}/interrupt` annule ;
- `POST /api/session/{id}/permission/{permissionID}` répond `allow` ou `deny`.

Une seule exécution active par session. Les prompts envoyés pendant une exécution sont
mis en file (inbox), persistés au démarrage de leur run, puis exécutés dans l'ordre.

## Studio

Studio est un mode de session, accessible par le bouton **Studio** :

- copie isolée du projet (`.git`, `node_modules`, `target`, `.env`, clés exclus) ;
- preview sur un port loopback dédié, avec jeton et inspecteur injecté ;
- sélection d'élément, annotations, contexte minimal injecté dans le prompt ;
- l'agent travaille **dans la copie** (`RunOptions.workspace`) ;
- diff unifié, merge en deux étapes, confirmation explicite, backup
  `.rcode-backup/` ;
- outils agent : `studio_context`, `studio_diff`, `studio_preview`,
  `studio_annotate`, `studio_merge`.

Serveur de dev optionnel : indiquez une commande et un port au démarrage (proxy HTTP).
Détails et limites : [`docs/STUDIO.md`](docs/STUDIO.md).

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
  rcode-studio/     copie isolée, diff, merge, preview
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
