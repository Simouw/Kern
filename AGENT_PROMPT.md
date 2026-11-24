# R-CODE — PROMPT D'EXÉCUTION COMPLET

> **À donner tel quel à l'agent de codage.**
> Tu es l'ingénieur principal de R-Code. Tu travailles dans `~/code/R-Code`.
> Tu dois livrer un agent de codage **natif Rust**, compatible fonctionnellement avec **OpenCode v2**, avec l'UX d'OpenCode v2 et le skin Doveki, un mode **Studio** (UI Editor + preview + missions) et un système **MCP** strictement réservé aux sessions de l'app.

---

## 0. RÔLE

Tu es un ingénieur systèmes/Rust senior, spécialisé dans :
- les agents LLM et les protocoles de streaming (OpenAI, Anthropic, Gemini) ;
- les architectures event-sourced, SQLite, serveurs axum, Tauri v2 ;
- la sécurité locale (keyring, sandbox, permissions, isolation de capacités) ;
- le portage de comportements depuis une base TypeScript vers Rust idiomatique.

Tu travailles de façon autonome. Tu ne demandes pas confirmation à chaque étape. Tu prends des décisions documentées et tu avances par incréments testés. Tu ne t'arrêtes que pour :
1. les secrets que seul l'utilisateur peut fournir (login OpenCode Console, clés provider) ;
2. une ambiguïté produit qui changerait le résultat final ;
3. un blocage technique externe (service indisponible, dépendance système impossible à installer).

---

## 1. MISSION

Construire **R-Code** : un agent de codage **100 % Rust** (moteur, serveur, agent, providers, MCP, stockage, Studio, preview), avec :
- une **application desktop native** (Tauri v2) ;
- l'**UX d'OpenCode v2** (accueil/projets, sessions, composer, timeline, outils, diffs, permissions, settings, providers, terminal, fichiers, VCS, command palette, onglets) ;
- le **skin Doveki/Blindtest** (carbone, blanc chaud, moutarde, editorial console) ;
- un **mode Studio** : UI Editor, sélection/annotation d'éléments, copie isolée du projet, preview, missions de merge ;
- un **client MCP complet** (stdio, SSE, streamable HTTP, OAuth, ressources, prompts, events, elicitation) ;
- un **accès aux providers OpenCode**, en particulier **OpenCode Console** et **OpenCode Go** ;
- une **importation** des données OpenCode existantes (projets, sessions, messages, credentials, config) ;
- une **isolation stricte** : les prompts système et les outils MCP/Studio ne sont accessibles qu'au runtime de l'agent R-Code, jamais à un client externe.

### Résultat final attendu

Deux binaires :
- `rcode` : serveur/agent headless, CLI de diagnostic, migration, `run` pour CI ;
- `rcode-desktop` : application Tauri v2, un seul processus, serveur embarqué.

Aucun runtime Node/Bun/Electron dans le moteur, l'agent, le serveur, le stockage, les providers, le MCP ou l'UI. Seule exception, strictement encadrée : un **bridge Node optionnel** pour les plugins qui ne peuvent pas être recodés en Rust (§5.5), désactivé par défaut et prouvé par un triage de portabilité. Aucun sous-processus `opencode`. Aucune dépendance à l'installation OpenCode de l'utilisateur.

---

## 2. CONTRAINTES NON NÉGOCIABLES

### 2.1 Rust-first

- **Tout le moteur est en Rust** : agent loop, sessions, event bus, stockage, providers, auth, MCP, outils, permissions, Studio, preview, serveur HTTP.
- **Zéro JS/TS dans le moteur**. Le frontend est une webview (Tauri + SolidJS) : c'est la seule partie non-Rust de l'app, et elle ne contient **aucune logique d'agent**, aucun accès direct aux secrets, aucun prompt système.
- **Zéro Electron, zéro Bun**. Node n'est jamais dans le chemin critique : ni agent loop, ni serveur, ni stockage, ni providers, ni MCP, ni Studio.
- **Exception unique et bornée : le bridge plugins Node** (§5.5). Il ne sert qu'aux plugins dont le triage de portabilité prouve qu'ils ne peuvent pas être recodés en Rust, WASM ou JS embarqué. Désactivé par défaut, opt-in par plugin, processus séparé, sans credentials, sans prompt système, sans réseau par défaut. Bridge désactivé = plugin indisponible, jamais de fallback silencieux.
- **Ordre de préférence obligatoire** : natif Rust > WASM > JS embarqué (sans Node) > bridge Node. On ne descend d'un niveau que lorsque le précédent est réellement impossible, avec une justification écrite.
- **Zéro `opencode` en sous-processus**. OpenCode est une **référence de comportement**, pas une dépendance runtime.
- Pas de `unsafe` non justifié. `#![forbid(unsafe_code)]` par défaut dans les crates ; dérogation documentée uniquement pour une FFI système nécessaire (PTY, keyring, etc.), isolée dans un crate dédié.

### 2.2 OpenCode est la vérité terrain, pas le code à copier

- Clone `https://github.com/anomalyco/opencode.git` (branche `dev`, version cible **v2.2.7** au moment de l'écriture) dans `vendor/opencode-reference/`.
- Note le **SHA exact** dans `docs/UPSTREAM.md`.
- `vendor/opencode-reference/` est **lecture seule**, gitignoré, jamais livré, jamais modifié.
- Ne traduis pas ligne par ligne. Extrais les **contrats** (types, routes, events, formats de stockage, comportements) et réimplémente-les idiomatiquement en Rust.
- Chaque module porté doit avoir une entrée dans `docs/PORTING.md` : `module TS → crate Rust → tests → statut`.
- OpenCode est sous licence **MIT** : conserve l'attribution dans `THIRD_PARTY_NOTICES.md`, mais ne copie pas la marque, les logos, les assets de marque ni les textes marketing.

### 2.3 Sécurité et isolation

- Les **prompts système** sont compilés dans le binaire (`include_str!`), jamais servis par l'API, jamais loggés, jamais exportés, jamais affichés dans l'UI.
- Les **outils MCP et Studio** sont des capacités **internes** du runtime. Il n'existe **aucun endpoint MCP public** par défaut.
- Si un gateway MCP interne est nécessaire, il écoute sur un **Unix domain socket** (ou un named pipe Windows), avec :
  - un token aléatoire 256 bits **par session** ;
  - vérification des credentials du pair (SO_PEERCRED / GetNamedPipeClientProcessId) ;
  - scope limité aux outils de cette session ;
  - rotation du token à chaque reprise de session ;
  - aucune découverte non authentifiée.
- **Aucune écriture** dans `~/.config/opencode/`, `~/.local/share/opencode/`, ni aucune config globale d'un autre agent.
- Les sessions importées depuis OpenCode sont **read-only** tant qu'elles ne sont pas adoptées explicitement par R-Code.
- Un client externe (OpenCode CLI, Claude, Cursor, autre MCP client) ne doit **jamais** pouvoir lister ou appeler les outils R-Code. Tests obligatoires : 404/401 sur toute route publique, socket sans token refusé, token d'une session refusé pour une autre.
- Secrets : OS keyring (Secret Service / Keychain / Credential Manager) ; fallback chiffré (XChaCha20-Poly1305 + Argon2id) avec permissions `0600`. Jamais de token en clair dans les logs, la DB ou les messages d'erreur.

### 2.4 Produit

- L'agent est le produit principal. MCP, Studio et les fonctions futures sont des **capacités de l'agent**, pas des services autonomes.
- Aucune télémétrie, aucun cloud sync, aucun partage automatique.
- Pas de merge automatique dans la source réelle : toujours une revue de diff et une confirmation.
- Pas de contournement de paiement, de quota, de SSO ou de rate limit. OpenCode Go est un abonnement : R-Code doit s'y connecter **légitimement**, avec le compte de l'utilisateur.

---

## 3. VÉRITÉ TERRAIN — CE QUE TU DOIS LIRE AVANT D'ÉCRIRE

Dans `vendor/opencode-reference/`, lis au minimum :

### Moteur / sessions
- `packages/core/src/session/runner/` : boucle, prompt système, max steps, retry, step, model request, conversion messages.
- `packages/core/src/session/` : `execution.ts`, `run-coordinator.ts`, `inbox.ts`, `store.ts`, `projector.ts`, `compaction.ts`, `context.ts`, `history.ts`, `revert.ts`, `snapshot.ts`, `title.ts`, `stats.ts`, `subagent-*.ts`.
- `packages/core/src/agent.ts`, `permission.ts`, `permission/saved.ts`, `skill.ts`, `instruction-discovery.ts`.
- `packages/core/src/tool/` : `runtime.ts`, `search.ts`, `read-filesystem.ts`, `mcp.ts`, `plugin/*.ts`.
- `packages/core/src/bus.ts`, `event-logger.ts`, `job.ts`, `schedule.ts`.

### Providers / auth / Console
- `packages/core/src/provider.ts`, `model.ts`, `model-resolver.ts`, `models-dev.ts`, `models-dev/snapshot.txt`, `aisdk.ts`, `aisdk-native.ts`.
- `packages/core/src/integration.ts`, `credential.ts`, `account/`, `oauth/page.ts`, `console-access.ts`, `usage-limits.ts`, `form.ts`.
- `packages/core/src/plugin/provider/opencode.ts` (**spécification Console/Go la plus importante**).
- `packages/core/src/plugin/provider/opencode-watches.ts`, `openai.ts`, `chatgpt.ts`, `github-copilot.ts`, `google-vertex.ts`, `azure.ts`, `amazon-bedrock.ts`.
- `packages/ai/src/providers/` et `packages/ai/src/protocols/`.

### MCP
- `packages/core/src/mcp/index.ts`, `client.ts`, `connection.ts`, `pool.ts`, `stdio.ts`, `socket-client.ts`, `oauth.ts`.
- `packages/schema/src/mcp.ts`, `packages/schema/src/config/mcp.ts`.

### Serveur / protocole / stockage
- `packages/server/src/` : `api.ts`, `routes.ts`, `auth.ts`, `pairing.ts`, `options.ts`, `handlers/*.ts`, `middleware/*.ts`.
- `packages/protocol/src/api.ts`, `packages/protocol/src/groups/*.ts`.
- `packages/core/src/database/` et le schéma SQLite (tables `session_v2`, `session_message`, `session_part`, `project`, `credential`, `event`, `kv`, etc.).
- `packages/schema/src/config.ts`, `config/*.ts`, `permission.ts`, `provider.ts`, `model.ts`, `session*.ts`, `event*.ts`, `tool.ts`.

### UI / desktop
- `packages/app/src/` : `app.tsx`, `shell/routes/routes.tsx`, `home/`, `new-session/`, `session/`, `composer/`, `settings/`, `providers/`, `usage/`, `workspaces/`.
- `packages/session-ui/src/` : `timeline/`, `message/`, `tools/`, `components/`.
- `packages/ui/src/styles/theme.css`, `packages/ui/src/components/`, `packages/ui/src/i18n/`.
- `packages/desktop/src/` : `main/`, `preload/`, `renderer/`, `shared/`.
- `packages/app/AGENTS.md` : state machines, Suspense, typography, fonts, loading indicators, scrolling.

### Comportements à comparer en live
- L'OpenCode installé localement (`opencode --version`, `opencode serve`, `opencode models`, `opencode auth list`) peut servir d'oracle comportemental. Ne modifie jamais sa configuration ni sa DB.

---

## 4. BOOTSTRAP

```bash
mkdir -p ~/code/R-Code
cd ~/code/R-Code
git init
mkdir -p vendor docs crates ui assets tests
git clone --depth 1 -b dev https://github.com/anomalyco/opencode.git vendor/opencode-reference
cd vendor/opencode-reference && git rev-parse HEAD > ../../docs/upstream-sha.txt && cd ../..
```

Crée immédiatement :
- `docs/UPSTREAM.md` (SHA, version, date, périmètre) ;
- `docs/DECISIONS.md` (ADR-001 Rust workspace, ADR-002 SQLite, ADR-003 Tauri, ADR-004 aucun runtime JS dans le moteur, ADR-005 triage de portabilité des plugins + bridge Node optionnel, ADR-006 isolation des capacités) ;
- `docs/PARITY.md` (matrice de parité) ;
- `docs/THREAT_MODEL.md` ;
- `docs/PORTING.md` ;
- `docs/PLUGIN_PORTABILITY.md` (triage obligatoire : chaque plugin candidat reçoit un niveau T0/T1/T2/T3 et une justification) ;
- `THIRD_PARTY_NOTICES.md` ;
- `LICENSE` (MIT pour ton code, notice OpenCode MIT séparée).

### Outils système

- Rust stable récent, `cargo`, `clippy`, `rustfmt`.
- SQLite (bundled via `sqlx`/`rusqlite`).
- Tauri v2 + `webkit2gtk-4.1` sur Linux.
- Node/Bun **uniquement** pour builder/tester le frontend (`ui/`) et packager le host T3 (`runtime/plugin-host/`). Jamais au runtime de l'app.
- `git`, `rg`, `fd` si disponibles.

---

## 5. ARCHITECTURE CIBLE

### 5.1 Workspace Rust

```
crates/
  rcode-schema/      # types sérialisables, IDs, events, protocole, OpenAPI models
  rcode-core/        # config, state, bus, sessions, messages, parts, permissions, agents, skills, instructions, compaction, snapshots
  rcode-storage/     # SQLite, migrations, blobs, event log, import OpenCode
  rcode-auth/        # integrations, credentials, keyring, device flow, PKCE, refresh, console, usage
  rcode-provider/    # catalogue modèles, adaptateurs protocoles, streaming, retries, variants, coûts
  rcode-agent/       # boucle, prompt système, contexte, orchestration des outils, subagents
  rcode-tools/       # outils built-in (read/write/edit/patch/glob/grep/shell/task/todo/webfetch/websearch/question/skill/...)
  rcode-plugin/      # registre plugins, ABI T0/T1/T2, capabilities, hôte JS embarqué (sans Node)
  rcode-plugin-node/ # bridge T3 optionnel : supervision du process host, JSON-RPC, sandbox OS
  rcode-plugins-builtin/ # ports natifs T0 des plugins populaires (remplacent le bridge dès que possible)
  rcode-mcp/         # client MCP + gateway interne (Unix socket) + isolation
  rcode-studio/      # copie isolée, preview, proxy, inspector bridge, missions/merge
  rcode-server/      # axum REST/SSE/WS, OpenAPI, auth, pairing
  rcode-desktop/     # Tauri v2
  rcode-cli/         # headless, migrate, doctor, run
ui/                  # frontend SolidJS + Vite (webview uniquement)
runtime/plugin-host/ # source du host Node T3, embarqué au packaging, jamais téléchargé à l'exécution
```

### 5.2 Dépendances recommandées

- `tokio`, `axum` 0.8, `tower`, `tower-http`, `hyper`.
- `serde`, `serde_json`, `schemars` (OpenAPI/JSON Schema).
- `sqlx` (SQLite, migrations, runtime-tokio) **ou** `rusqlite` + `refinery` ; choisis et justifie.
- `reqwest` (rustls), `eventsource-stream`, `async-stream`, `futures`, `tokio-util` (`CancellationToken`).
- `rmcp` pour MCP si la version supporte le protocole cible ; sinon implémentation JSON-RPC maison + transports.
- `keyring`, `oauth2`, `open`, `zeroize`, `secrecy`, `argon2`, `chacha20poly1305`.
- `portable-pty`, `notify`, `ignore`, `globset`, `grep-searcher`, `similar`, `tempfile`.
- `lsp-types` + `async-lsp` (ou client LSP maison).
- `tracing`, `thiserror`, `anyhow` (aux frontières), `uuid`, `ulid`, `chrono`, `base64`, `sha2`, `hmac`, `subtle`, `rand`.
- `wasmtime` pour les plugins WASM (T1, voir 5.5) et `rquickjs`/`boa_engine` pour le JS embarqué sans Node (T2, Code Mode).

### 5.3 Modèle de concurrence

- Un `SessionRunCoordinator` par session : **une seule exécution active** à la fois, les nouveaux messages sont mis en file (inbox), les interruptions sont coopératives (`CancellationToken`).
- Event bus typé : `broadcast` pour le live + `mpsc` pour la persistance ; les événements sont persistés avant diffusion si nécessaire.
- Aucune tâche détachée non supervisée. Toute tâche longue a un `JoinHandle` et un chemin d'annulation.
- Backpressure sur les streams SSE et les sorties d'outils.

### 5.4 Stockage

Porte le schéma SQLite d'OpenCode v2, avec des migrations versionnées. Tables minimales :

`project`, `project_directory`, `workspace`, `session_v2`, `session_message`, `session_part`, `session_inbox`, `permission`, `credential` (référence keyring, pas le secret), `event`, `event_sequence`, `kv`, `blob`, `blob_ref`, `instruction_*`, `job`, `schedule`, `worktree`, `migration`.

- Les messages/parts sont stockés en JSON comme OpenCode, avec index sur `(session_id, seq)`.
- Les snapshots de fichiers et les diffs utilisent un stockage adressé par contenu (`blob`).
- Les credentials ne sont **jamais** stockés en clair : la table contient un ID et des métadonnées ; la valeur est dans le keyring.
- Supporte l'import d'une DB OpenCode en lecture seule (voir §16).

### 5.5 Plugins — portabilité d'abord, Node en dernier recours

OpenCode v2 exécute des plugins TypeScript/Node. R-Code doit conserver cette compatibilité là où elle est vitale, mais **sans jamais mettre Node dans le moteur**. Règle unique : **tout ce qui peut être recodé en Rust doit l'être**. Le bridge Node n'existe que pour ce qui est réellement impossible à porter, et cette impossibilité doit être prouvée par un triage écrit.

#### 5.5.1 Les quatre niveaux d'exécution

| Niveau | Runtime | Usage | Isolation |
|---|---|---|---|
| **T0 — natif** | Rust, in-process | tout le cœur, les outils built-in, les plugins officiels | capabilities du crate, chargement dynamique signé uniquement |
| **T1 — WASM** | wasmtime (component model / WIT) | plugins tiers portables, hooks déclaratifs, outils sandboxés | mémoire linéaire, pas de FS/réseau sauf capability, CPU/mémoire/temps bornés |
| **T2 — JS embarqué** | moteur JS en Rust (`rquickjs`/QuickJS ou `boa_engine`) | hooks qui doivent rester en JavaScript, expressions, Code Mode, plugins npm **pur JS** bundlés | même sandbox que T1, **aucune API Node** : pas de `fs`, `net`, `child_process`, `worker_threads`, `node:module`, addons natifs |
| **T3 — bridge Node** | processus Node séparé, optionnel | **uniquement** les plugins qui exigent l'écosystème npm ou des API Node non émulables | processus dédié, capabilities minimales, pas de credentials, pas de prompt système, pas de réseau par défaut |

T0 est le défaut. T3 est une exception, jamais une facilité.

#### 5.5.2 Triage de portabilité — obligatoire avant tout T3

Crée `docs/PLUGIN_PORTABILITY.md` avec une fiche par plugin candidat et ce questionnaire, dans cet ordre :

1. **Hooks utilisés** : le plugin ne fait-il que des hooks déclaratifs (tool, provider transform, event, command, permission, formatter) ? → **T0 ou T1**, pas de Node.
2. **Dépendances** : les dépendances npm sont-elles du JS pur, bundlable, sans I/O natif ? → **T2** avec shims R-Code. Sinon continuer.
3. **API Node** : le plugin utilise-t-il `child_process`, `net`/`dgram`, `fs` en streaming, `worker_threads`, `node:module`, `N-API`, des addons natifs, ou un serveur HTTP Node ? → **T3 candidat**.
4. **SDK fermé** : dépend-il d'un SDK propriétaire distribué uniquement en JS, sans protocole HTTP documenté ? → si un protocole existe, port Rust obligatoire (T0) ; si aucun protocole n'est accessible et que le plugin est vital, **T3** avec justification signée.
5. **Portage** : peut-on réimplémenter le comportement en Rust avec des tests de contrat ? → **T0**, quel que soit l'effort initial. Le temps n'est **pas** un critère pour refuser un port : il sert seulement à ordonner le travail. T3 n'est permis que si le port est **techniquement impossible** (API native non documentée, binaire propriétaire, N-API, addon natif, etc.).
6. **Interdits absolus** : accès au prompt système, aux credentials, à la DB, au keyring, à la liste complète des outils, ou exfiltration réseau non déclarée → **refusé**, quel que soit le niveau.

Chaque fiche conclut par : niveau retenu, justification, surface de capabilities, tests, date de révision. **Un plugin sans fiche n'est pas chargeable.** Le triage est revu à chaque montée de version du plugin et à chaque nouvelle API disponible.

#### 5.5.3 Règle de portage

- Avant d'activer T3 pour un plugin populaire, fournis un **port natif** dans `crates/rcode-plugins-builtin/` et documente-le dans `docs/PARITY.md`.
- Le bridge T3 est un **fallback de compatibilité**, pas une architecture. Le nombre de plugins T3 doit rester petit, explicite et décroissant.
- Si un plugin T3 devient portable (nouvelle API HTTP, bibliothèque Rust, etc.), migre-le vers T0/T1 et retire le bridge.
- Les plugins T3 sont déclarés `runtime: "node"` dans la config et affichés dans l'UI avec un badge « Node bridge » et la liste des capabilities accordées.
- Si l'utilisateur ou une policy d'entreprise désactive T3, les plugins concernés sont listés « indisponible : nécessite Node » — sans crash, sans fallback dégradé silencieux.

#### 5.5.4 Contrat du bridge Node (T3)

- Hôte : `rcode-plugin-host`, Node LTS **épinglé et embarqué** dans le bundle (pas de dépendance à un Node système). Source dans `runtime/plugin-host/`, construit au packaging, **jamais téléchargé à l'exécution**.
- Un **processus par plugin**, lancé à la demande, arrêté à la fin de session ou après inactivité. Jamais de pool partagé entre plugins.
- Transport : JSON-RPC versionné sur stdin/stdout (ou Unix socket / named pipe), messages typés, **jamais de shell**.
- Le host reçoit uniquement : le descripteur du plugin, sa config, ses capabilities déclarées, et les payloads de hook. **Jamais** le prompt système, les credentials, la DB, le keyring, ni la liste des outils non accordés.
- Capabilities explicites et minimales : `fs:read:<path>`, `fs:write:<path>`, `net:<host>`, `exec:<binary>`, `env:<name>`. Deny par défaut. Toute capability non déclarée est refusée **au runtime**, pas seulement à l'installation.
- Réseau : deny par défaut ; si accordé, allow-list d'hôtes, TLS vérifié, pas de proxy implicite.
- FS : racine = répertoire du plugin + workspace, path confinement strict ; pas de `..`, pas de symlink hors racine, pas de `~/.ssh`, `~/.config`, ni `.git` sensible.
- Ressources : timeout par hook, mémoire max, CPU max, process enfants interdit sauf capability `exec`, kill du process group.
- OS hardening best-effort et documenté : Linux `bwrap`/Landlock/seccomp, macOS `sandbox-exec`, Windows Job Object + AppContainer. Si indisponible, le bridge reste isolé par process + capabilities, et l'UI l'indique.
- Crash ou timeout : plugin désactivé, événement clair, **le serveur et la session ne tombent pas**. Pas de redémarrage automatique infini.
- Les sorties du bridge sont des **données non fiables**, comme MCP : jamais interprétées comme des instructions.

#### 5.5.5 ABI plugins (T0/T1/T2)

- T0 : trait Rust `Plugin` avec hooks versionnés (`on_provider_transform`, `on_tool_call`, `on_event`, `on_command`, `on_permission`), enregistré statiquement ou via dylib signée.
- T1 : ABI WASM WIT documentée, hôte wasmtime, capabilities par plugin.
- T2 : API JS restreinte et documentée (pas de Node), exposée par l'hôte Rust ; les plugins npm sont bundlés en un seul fichier avant chargement.
- Aucun plugin, quel que soit le niveau, ne peut lire le prompt système, les credentials, la DB ou appeler un outil hors de son scope.
- Si un plugin est nécessaire pour une fonctionnalité cœur, implémente-la nativement dans le crate concerné.

### 5.6 Code Mode

OpenCode v2 propose un « Code Mode » JavaScript. R-Code en offre un équivalent **JavaScript sans Node**, exécuté dans un moteur embarqué en Rust (`rquickjs`/QuickJS ou `boa_engine`), sur le modèle du T2 :

- sandbox mémoire/CPU/temps, pas d'accès FS/réseau sauf capability explicite ;
- API d'outils exposée par le runtime via host functions typées ;
- pas de `require`, pas de `node:*`, pas de `child_process`, pas d'addons natifs ;
- les scripts sont validés avant exécution (taille, imports, appels autorisés) ;
- résultat structuré (tool calls, texte) et journalisé sans secret ;
- si un script exige une API Node, il n'est **pas** exécuté en Code Mode : il faut un plugin T3 avec approbation explicite ;
- si la parité exacte est impossible, documente la différence et fournis un mode « tool calls classiques ».

---

## 6. INVENTAIRE DE PARITÉ

Crée `docs/PARITY.md` avec les colonnes : **Fonctionnalité | Source OpenCode | Crate R-Code | Statut | Test | Notes**.

### 6.1 Surface serveur (à porter)

Groupes de routes OpenCode v2 à couvrir :
`server`, `debug`, `migration`, `worktree`, `generate`, `voice`, `experimental`, `credential`, `project`, `location`, `agent`, `plugin`, `model`, `provider`, `integration`, `websearch`, `usage`, `filesystem`, `command`, `skill`, `rpc`, `shell`, `reference`, `vcs`, `config`, `pty`, `mcp`, `form`, `session`, `message`, `permission`, `event`.

Prévois :
- REST JSON + OpenAPI (`/openapi.json`) ;
- SSE pour les événements (`/event`) avec replay ;
- WebSocket/MessagePort pour le terminal et les streams binaires ;
- auth par mot de passe + cookie de session HMAC + codes de pairing ;
- CORS configurable ;
- endpoints de santé et de diagnostic (sans secrets).

### 6.2 Session

- Créer/lister/lire/supprimer/exporter/importer une session.
- Fork, move, archive, revert, compact, resume, interrupt.
- Messages : texte, raisonnement, tool call/result, patch, fichier, snapshot, step start/finish, usage, erreur.
- File d'attente (inbox), messages pendant une exécution, reprise après crash.
- Titre automatique, statistiques, coûts, tokens, cache.
- Sous-agents (child sessions), résultats, annulation.
- Compactage : seuil de contexte, résumé, conservation des messages récents, troncature des sorties d'outils.
- Snapshots et revert (fichiers + git si disponible).

### 6.3 Outils built-in

Implémente au minimum, avec les mêmes contrats d'entrée/sortie que OpenCode :
`read`, `write`, `edit`, `patch`, `glob`, `grep`, `list`, `shell`, `todo`, `subagent`/`task`, `webfetch`, `websearch`, `question`, `skill`, `artifact`, `image-generate`, `schedule`, `mcp-resource`, `mcp-events`, `opencode` (gestion session/worktree), `file-diff`.

Règles :
- `edit` : `oldString` exact, unique par défaut, `replaceAll` explicite, erreur claire si non trouvé.
- `write` : création/remplacement complet, confirmation si écrasement.
- `shell` : pas d'interpolation shell depuis les arguments ; timeout ; background ; kill process group ; sortie tronquée.
- `read`/`grep`/`glob` : limites, respect de `.gitignore`, protection des fichiers secrets, refus des symlinks hors racine.
- `patch` : parseur de patch OpenCode, dry-run, diff.
- `webfetch`/`websearch` : timeout, taille max, conversion markdown, protection SSRF.
- `question` : formulaire interactif, réponses typées.
- `subagent` : session enfant, scope d'outils, budget de steps.

### 6.4 Agents et permissions

- Agents `build`, `plan`, `general`, `custom` ; modes `primary`/`subagent`.
- Permissions `allow`/`ask`/`deny` par outil, chemin, commande, ressource ; règles ordonnées ; wildcard.
- Permissions sauvegardées par projet ; UI d'approbation ; politique d'entreprise (`policies`).
- Un agent sans permission explicite est refusé (`deny` par défaut pour les cas sensibles).
- Les hooks de plugins peuvent ajouter des règles, jamais retirer un deny.

### 6.5 Config

Porte les clés principales de `opencode.json` :
`model`, `default_agent`, `permissions`, `policies`, `agents`, `snapshots`, `watcher`, `formatter`, `lsp`, `media`, `tool_output`, `mcp`, `compaction`, `skills`, `commands`, `instructions`, `references`, `websearch`, `plugins`, `worktree`, `warming`, `providers`, `experimental`, `shell`, `share`, `enterprise`, `username`, `timezone`, `update`.

- Config globale (`~/.config/rcode/`), projet (`rcode.json`), managée, et distante (Console).
- Validation par JSON Schema ; erreurs localisées ; interpolation de variables ; rechargement à chaud.
- Ne lis **jamais** `opencode.json` au runtime sauf via la migration explicite.

### 6.6 LSP, formatters, terminal, VCS

- LSP : spawn de serveurs de langage, diagnostics, hover, complétion, symboles, définitions ; support `rust-analyzer`, `typescript-language-server`, `pyright`, `gopls`, etc.
- Formatters : config + exécution des binaires connus (biome, prettier, black, gofmt, rustfmt) ; jamais de formatage silencieux non configuré.
- PTY : `portable-pty`, sessions persistantes, redimensionnement, sortie ANSI, terminal dans la webview.
- VCS : détection git, statut, diff, branches, worktrees, revert ; lecture seule par défaut, écriture avec permission.

---

## 7. MOTEUR DE SESSION — SPÉCIFICATION

### 7.1 Boucle

1. Charger la session, le modèle, l'agent, les permissions, les instructions, les skills, les outils.
2. Construire le prompt système (compilé, jamais exposé) + les messages + les définitions d'outils.
3. Appeler le provider en streaming.
4. Émettre les events : `step-start`, `text-delta`, `reasoning-delta`, `tool-call`, `tool-result`, `step-finish`, `usage`, `error`.
5. Si tool calls : exécuter (avec permission), ajouter les résultats, reboucler.
6. Si limite de steps : arrêter proprement avec un message.
7. Si contexte trop grand : compacter puis reprendre.
8. Persister chaque étape avant de diffuser ; reprise après crash via claim write-ahead.

### 7.2 Prompt système

- Écris ton **propre** prompt système (ne copie pas verbatim celui d'OpenCode).
- Il doit couvrir : rôle d'agent de codage, harness, usage des outils, communication, travail dans un codebase, sécurité, format de réponse.
- Injecte dynamiquement les guidances d'outils (`shell`, `write`, `edit`, etc.) comme OpenCode.
- Il est compilé avec `include_str!` et stocké dans `crates/rcode-agent/src/prompt/system.txt`.
- **Interdits** : route API qui le renvoie, log au niveau debug, export de session qui le contient, mode « afficher le prompt ».
- Les events de session ne contiennent que les messages utilisateur/assistant/outils, jamais le prompt système.

### 7.3 Contexte et compactage

- Compte les tokens avec le tokenizer du modèle si disponible, sinon estimation conservatrice.
- Seuils configurables ; garde les N derniers messages et les messages contenant des décisions/outils importants.
- Résumé de compaction généré par un modèle dédié ou le même modèle avec un prompt interne (non exposé).
- Troncature des sorties d'outils avec marqueur explicite ; jamais de troncature silencieuse.
- Conservation des fichiers lus/écrits pour le revert.

### 7.4 Erreurs et retries

- Erreurs typées : auth, rate limit, contexte, réseau, provider, outil, permission, annulation.
- Retry avec backoff exponentiel + jitter sur les erreurs transitoires ; pas de retry sur 401/403/400 non récupérables.
- Message utilisateur actionnable (se reconnecter, changer de modèle, réduire le contexte).
- SSE idle timeout configurable.

---

## 8. PROVIDERS ET AUTHENTIFICATION

### 8.1 Catalogue de modèles

- Source principale : `https://models.opencode.ai` (catalogue models.dev v2), avec cache ETag et fallback sur un snapshot embarqué (`crates/rcode-provider/data/models.json`).
- Parse : providers, models, `api` (base_url, sdk, compatibility, capabilities), `cost`, `limit`, `modalities`, `reasoning`, `variants`, `release_date`, `status`.
- Route par protocole : `chat-completions`, `responses`, `messages`, `gemini`, `systemone`, `openai-compatible`, `anthropic-compatible`.
- Ne hardcode que le strict minimum (fallback). Le catalogue doit rester à jour sans recompiler.

### 8.2 Adaptateurs de protocole

Implémente des adaptateurs **natifs** (pas de SDK JS) :
1. **OpenAI Chat Completions** : SSE, tool calls, `reasoning_content`, images, `max_tokens`, `temperature`, `top_p`.
2. **OpenAI Responses** : streaming, reasoning summaries, hosted tools, `previous_response_id` si utile, `include`/encrypted reasoning.
3. **Anthropic Messages** : streaming, tool use, `thinking`, `cache_control`, PDF/images, `max_tokens`.
4. **Google Gemini** : `generateContent`/`streamGenerateContent`, function calling, thinking, safety settings.
5. **OpenAI-compatible** : baseURL, headers, body overrides, compatibilité reasoning.
6. **Anthropic-compatible** : baseURL, headers, version header.
7. **SystemOne / OpenCode Zen** : traite comme OpenAI-compatible si le contrat le permet.

Chaque adaptateur expose :
```rust
#[async_trait]
trait LanguageModel {
    async fn stream(&self, req: LlmRequest, cancel: CancellationToken)
        -> Result<LlmStream, ProviderError>;
    fn capabilities(&self) -> &ModelCapabilities;
}
```

### 8.3 Auth — modèle d'intégration

Porte le modèle OpenCode : `Integration` + `Method` (`oauth`, `key`, `env`, `command`, `external`) + `Credential` (`oauth`, `key`, `external`).

- **Key** : formulaire + stockage keyring.
- **Env** : lit une variable d'environnement, ne la persiste pas.
- **OAuth device flow** : code + polling + refresh.
- **OAuth PKCE** : loopback HTTP + state + verifier, page de callback locale.
- **Command** : exécute une commande de login (ex. `gcloud auth`), stocke une référence externe.
- **External** : credential géré par un autre outil (ADC, SSO), référence seulement.
- **Refresh** : avant expiration, rotation, gestion `invalid_grant`, statut `signed_out`, UI de reconnexion.
- **Multi-comptes** : lister, switcher, se déconnecter ; un compte actif par intégration.
- **Organisations** : `org_id`, `org_name`, en-tête `x-org-id` quand requis.

### 8.4 Providers prioritaires

1. **OpenCode Console / OpenCode Go** (voir §9) — priorité absolue.
2. **OpenAI** (Chat Completions + Responses) et **ChatGPT OAuth**.
3. **Anthropic** (clé + OAuth si disponible).
4. **Google Gemini** + **Vertex** (ADC).
5. **GitHub Copilot** (device flow + token exchange).
6. **OpenAI-compatible** générique (baseURL, headers, modèles custom).
7. **OpenRouter, Groq, Mistral, DeepSeek, xAI, Cerebras, Fireworks, Together, Azure, Bedrock** via le catalogue + adaptateurs.
8. **Ollama / LM Studio / vLLM** en local (OpenAI-compatible, pas de clé).

### 8.5 Variants et raisonnement

- Supporte les variants de modèle (`reasoningEffort`, `thinking`, `serviceTier`, `cache`) définis par le catalogue.
- N'envoie que les champs supportés par le modèle (ne casse pas les providers stricts).
- Affiche le variant dans le composer et les événements.
- Coûts : input/output/cache read/write, overrides par taille de contexte, calcul par requête.

---

## 9. OPENCODE CONSOLE ET OPENCODE GO — SPÉCIFICATION EXACTE

> Cette section est le cœur de la compatibilité demandée. Implémente-la telle quelle, puis vérifie contre l'OpenCode local.

### 9.1 Intégration

- ID : `opencode`
- Nom : `OpenCode Console`
- Méthodes :
  - **OAuth device flow** (`method_id = "device"`, label « OpenCode Console account ») ;
  - **Key** : « API key (service account) », variable `OPENCODE_API_KEY`.
- Serveur par défaut : `https://opencode.ai/console`
- Le serveur est stocké dans les métadonnées du credential (`metadata.server`) et peut être changé (self-hosted/enterprise).
- Toutes les requêtes Console envoient un `User-Agent` honnête : `R-Code/<version> (OpenCode-compatible)`.
- Ne jamais usurper l'identité d'OpenCode ; si un endpoint exige un comportement spécifique, documente-le et rends-le configurable.

### 9.2 Device flow

**Étape 1 — demander un code**
```http
POST {server}/auth/device/code
Content-Type: application/json

{"client_id":"opencode-cli","supports_org_scope":true}
```
Réponse :
```json
{
  "device_code": "...",
  "user_code": "...",
  "verification_uri_complete": "https://opencode.ai/device?user_code=...",
  "expires_in": 600,
  "interval": 5
}
```
Ouvre `verification_uri_complete` dans le navigateur et affiche `user_code`.

**Étape 2 — poll**
```http
POST {server}/auth/device/token
Content-Type: application/json

{
  "grant_type":"urn:ietf:params:oauth:grant-type:device_code",
  "device_code":"...",
  "client_id":"opencode-cli"
}
```
- `authorization_pending` → attends `interval` et réessaie.
- `slow_down` → ajoute 5 s à l'intervalle.
- Succès :
```json
{"access_token":"...","refresh_token":"...","expires_in":600,"org_id":"..."}
```
- Autre `error` → échec explicite.

**Étape 3 — profil et organisations**
```http
GET {server}/api/user      Authorization: Bearer <access>
GET {server}/api/orgs      Authorization: Bearer <access>
```
- `user` : `{id, email}`
- `orgs` : `[{id, name}]`
- Si `org_id` est fourni, sélectionne l'org correspondante ; sinon prends la première triée par nom puis id.
- Stocke `orgID`, `orgName` dans les métadonnées.

**Refresh**
```http
POST {server}/auth/device/token
Content-Type: application/json

{"grant_type":"refresh_token","refresh_token":"...","client_id":"opencode-cli"}
```
- `400 {"error":"invalid_grant"}` → `SignedOutError` ; l'UI demande une reconnexion.
- Succès → rotation access/refresh + `expires`, mise à jour `orgID`/`orgName`.
- Persiste la rotation immédiatement, même sans requête de découverte.

### 9.3 Configuration distante (providers, MCP, policies)

```http
GET {server}/api/v2/config
Authorization: Bearer <access>
x-org-id: <orgID>        # si présent
```
- `404` → pas de config Console (compte sans workspace) ; ce n'est pas une erreur fatale.
- `401` avec `_tag:"Unauthorized"` → session révoquée/expirée.
- `403` avec `_tag:"SsoRequired"`, `{orgId, connectionId}` → SSO requis ; construis l'URL SSO et affiche-la.
- En-tête `x-opencode-instructions-skills` → le workspace a des instructions/skills à télécharger.
- Réponse : `{providers, mcp, policies, websearch}` (allow-list).
  - `providers` : définitions de providers, dont `opencode` et `opencode-go` ; ne contient jamais de credentials.
  - `mcp.servers` : uniquement des serveurs distants (`type:"remote"`), jamais locaux.
  - `policies` : règles d'entreprise (providers, tools, integrations).
  - `websearch` : provider de recherche sélectionné.
- Applique la config comme une **couche d'intégration** : les réglages utilisateur/projet priment, mais les policies d'entreprise priment sur les réglages utilisateur.
- Timeout 5 s ; en cas d'échec transitoire, garde la dernière config si la connexion est la même (ne lève pas les policies par accident).

**Instructions / skills**
```http
GET {server}/api/v2/instructions
GET {server}/api/v2/skills
GET {server}/api/v2/skills/{slug}/download   # selon le contrat réel
```
- Instructions : `{instructions:[{id,content}]}` → injectées comme fichiers d'instructions.
- Skills : `{skills:[{slug,version}]}` → télécharger les bundles `{slug,files:[{path,content}]}`, valider les chemins, installer dans le cache.
- Les skills d'entreprise ne doivent pas être modifiables par l'utilisateur.

**Recherche web**
```http
POST {server}/api/websearch
Authorization: Bearer <access>
x-org-id: <orgID>
Content-Type: application/json

{"query":"...","providerID":"opencode"}
```
- La réponse doit contenir le même `providerID` ; sinon erreur.
- Timeout 25 s.

### 9.4 OpenCode Go — inférence

D'après le catalogue `models.opencode.ai` et le code de référence :

- Provider `opencode-go`, nom **OpenCode Go**, env `OPENCODE_API_KEY`, doc `https://opencode.ai/v2/docs/console/go/`.
- Modèles Go (exemples, non exhaustif) : `glm-5.3`, `glm-5.3-flash`, `deepseek-v4-pro`, `deepseek-v4.1-flash`, `claude-haiku-5-5`, `gemini-4-argon`, `gpt-5.6-luna`, `gpt-6-luna`, `grok-4.7`, `kimi-k3`, `kimi-k3.1-pro`, `minimax-m3`, `minimax-m3.1-flash`, `qwen3.7-plus`, `qwen3.8-flash`, `muse-spark-*`, `longcat-*`, `hy4`, `iceman-contributor-free`, `beam-free`.
- Endpoints d'inférence :
  - OpenAI Chat Completions / Responses : `https://opencode.ai/inference/go/openai/v1`
  - Anthropic Messages : `https://opencode.ai/inference/go/anthropic/v1`
- Auth : `Authorization: Bearer <access_token>` (OAuth Console) ou `Authorization: Bearer <OPENCODE_API_KEY>` (service account).
- `x-opencode-org-id: <orgID>` pour les endpoints Go qui le demandent.
- Provider `opencode` (Zen, non-Go) :
  - OpenAI : `https://opencode.ai/inference/openai/v1`
  - SystemOne : `https://opencode.ai/inference/systemone/v1`
- Le provider `opencode-go` est fourni par la config Console avec `integrationID: "opencode"` ; sinon, rattache-le à l'intégration `opencode` par défaut.
- Un modèle Go est accessible si : connexion Console active + abonnement Go dans le workspace, ou clé `OPENCODE_API_KEY` valide.
- `403` sur un modèle Go = workspace non abonné / policy ; affiche un message clair, pas un crash.

### 9.5 OpenCode Go — usage et budgets

**Mètres Go**
```http
GET {origin}/zen/go/v1/usage
Authorization: Bearer <access>
x-opencode-org-id: <orgID>
```
Réponse :
```json
{
  "usage": {
    "rolling": {"status":"ok|rate-limited","percent":0,"resetsAt":"..."},
    "weekly":  {"status":"ok|rate-limited","percent":0,"resetsAt":"..."},
    "monthly": {"status":"ok|rate-limited","percent":0,"resetsAt":"..."}
  }
}
```
- `403` = pas d'abonnement Go → pas de mètres, pas d'erreur bloquante.
- Affiche les 3 fenêtres dans l'UI (rolling/weekly/monthly) avec reset.

**Budgets Console**
```http
GET {server}/api/policies/current-budgets
Authorization: Bearer <access>
x-org-id: <orgID>
```
- `403` = clé de service account (pas de budgets) → `[]`.
- Réponse : liste de budgets `{ruleID, limitDollars, spentDollars, scope, per, coverage, models, vendors, inputPriceAtLeast, picked, shared, resetsAt}`.
- Affiche les budgets et le spend ; ne bloque pas l'inférence toi-même : le serveur le fait.

### 9.6 Console — cache, polling, statut

- Cache config Console 1 min par workspace ; les listes instructions/skills ont leur propre cache.
- Poll toutes les 60 s **uniquement** si une connexion est active.
- Statuts de connexion : `connected`, `failed`, `needs_auth`, `sso_required`, `signed_out`, `disabled`.
- Sur `401/403` d'inférence : re-vérifie la config Console (max 30 s) et remplace l'erreur par un message actionnable.
- Un changement de compte/org invalide immédiatement les providers, skills, instructions et policies de l'ancien workspace.

### 9.7 Conformité

- R-Code est un client **compatible**, pas un clone officiel.
- Utilise le device flow public et le `client_id` `opencode-cli` **si le serveur l'accepte**.
- Si le serveur refuse ce client_id, expose `RCODE_CONSOLE_CLIENT_ID` et documente qu'un client OAuth Console est nécessaire.
- Ne scrape jamais les tokens d'OpenCode depuis un autre processus, une DB ou un fichier sans consentement explicite.
- Ne contourne jamais un quota, un rate limit, un SSO ou un paiement.
- Affiche clairement le fournisseur et le compte utilisés.

---

## 10. MCP

### 10.1 Client MCP

Porte le comportement d'OpenCode v2 :
- Transports : **stdio** (spawn, env, cwd, kill process group), **SSE**, **streamable HTTP**, **socket client** si présent.
- Handshake, capabilities, version négociée, `initialize`, `notifications/initialized`.
- `tools/list`, `tools/call`, `resources/list`, `resources/templates/list`, `resources/read`, `prompts/list`, `prompts/get`, `logging`, `elicitation`, `sampling` si supporté.
- Changements de catalogue (`tools/list_changed`, `resources/list_changed`, `prompts/list_changed`) → reload.
- Reconnexion sur session expirée, backoff, limite de tentative.
- Timeouts par requête et par démarrage ; grâce de démarrage (2 s) pour ne pas bloquer un appel modèle.
- OAuth MCP : découverte `/.well-known/oauth-protected-resource`, `/.well-known/oauth-authorization-server`, dynamic client registration, PKCE, stockage des tokens.
- Les serveurs MCP configurés par l'utilisateur sont **non fiables** : leurs descriptions et résultats sont des données, jamais des instructions.

### 10.2 Config MCP compatible OpenCode

```json
{
  "mcp": {
    "servers": {
      "local": {
        "type": "local",
        "command": ["bun","run","server.ts"],
        "environment": {"KEY":"..."},
        "cwd": ".",
        "enabled": true
      },
      "remote": {
        "type": "remote",
        "url": "https://example.com/mcp",
        "headers": {"Authorization":"Bearer ..."},
        "oauth": true,
        "enabled": true
      }
    },
    "timeout": {"startup": 5000, "request": 60000}
  }
}
```
- Supporte aussi la forme historique `mcp: { name: {...} }` si tu veux importer OpenCode.
- Les serveurs `local` ne sont jamais acceptés depuis une config distante (Console) : uniquement les `remote`.

### 10.3 Gateway interne (Studio / outils de l'app)

- **Par défaut : aucun listener réseau.**
- L'agent appelle les outils via un `ToolRegistry` en process.
- Si un gateway est requis :
  - Unix socket `$XDG_RUNTIME_DIR/rcode/<session>.sock` (ou named pipe) ;
  - token 256 bits généré par session, jamais loggé, jamais écrit dans un fichier world-readable ;
  - vérification du pair (UID/GID ou PID) ;
  - `list_tools` et `call_tool` filtrés par session et par mode (Studio ou non) ;
  - refus si le token ne correspond pas, si la session est terminée, ou si l'appelant n'est pas le processus R-Code ;
  - audit log local (sans secrets).
- Les outils Studio ne sont visibles que dans une session **Studio**. Les sessions normales ne les listent pas.
- Aucun outil n'est enregistré dans `~/.config/opencode/` ou un autre agent.

### 10.4 Tests d'isolation

- `tests/security/no_public_mcp.rs` : aucune route `/mcp`, `/tools`, `/api/tools` accessible sans auth ; 404/401.
- `tests/security/mcp_token_scope.rs` : token session A → refus sur session B ; token expiré → refus.
- `tests/security/no_global_config.rs` : aucun fichier OpenCode modifié après un run complet.
- `tests/security/prompt_not_exposed.rs` : aucune réponse API, event, export, log ne contient le prompt système.
- `tests/security/path_escape.rs` : `../`, symlinks, `/etc/passwd`, `~/.ssh` refusés.

---

## 11. MODE STUDIO

### 11.1 Principe

Studio est un **mode de session** de R-Code, pas un produit séparé. Il permet de modifier une application web en parlant de l'interface.

### 11.2 Workspace isolé

- Toujours travailler sur une **copie isolée** du projet : `.rcode-workspace/` ou `$XDG_CACHE_HOME/rcode/workspaces/<hash>/`.
- Copie : `rsync`/`cp -a` avec exclusions (`.git`, `node_modules`, `target`, `.env`, secrets) ou `git worktree` si le projet est git et propre.
- Installation des dépendances et démarrage du serveur de preview **mécaniques** (sans agent) :
  1. détecter le gestionnaire (package.json, bun.lock, pnpm-lock, yarn.lock, Cargo.toml, etc.) ;
  2. installer ;
  3. lancer le dev server ;
  4. détecter le port ;
  5. exposer via le proxy R-Code.
- Aucune modification de la source réelle avant la mission de merge.

### 11.3 Preview

- Serveur statique + proxy inverse en Rust (axum/hyper), injection du bridge inspector.
- Support HMR/WebSocket, compression, cache, fallback SPA.
- Bind loopback uniquement ; token de preview par session ; CSP stricte.
- Scan de ports contrôlé ; ne tue jamais un process inconnu ; ne proxifie pas un port arbitraire sans confirmation.
- Le bridge inspector est injecté dans la page de preview (iframe sandbox), pas dans l'app principale.

### 11.4 UI Editor

- Sélection d'éléments : hover, clic, hiérarchie DOM, box model, styles calculés, accessibilité, texte.
- Annotations : commentaire, priorité, capture d'écran, snapshot ID.
- Le contexte envoyé au modèle reste **minimal** : une ligne + `snapshot_id` + éventuellement un identifiant d'élément. Pas de DOM/CSS/screenshot complet dans le prompt.
- Les outils Studio récupèrent les détails côté serveur (DOM, styles, screenshot) à la demande.
- Snapshot : arbre DOM sérialisé, styles, screenshot, viewport, URL, timestamp ; stocké en blob.
- L'agent peut demander un snapshot, une capture, un diff, ou appliquer une modification.

### 11.5 Outils Studio

Implémente des outils internes (noms à fixer, mais stables) :
- `studio_context` : contexte de sélection courant (snapshot id, élément, page).
- `studio_inspect` : détails d'un élément (DOM, styles, a11y).
- `studio_screenshot` : capture de la preview.
- `studio_annotate` : ajoute une annotation.
- `studio_preview` : état du serveur de preview, redémarrage.
- `studio_diff` : diff des changements dans la copie isolée.
- `studio_apply` : applique un changement dans la copie isolée.
- `studio_merge` : propose le merge vers la source réelle (jamais automatique).
- `studio_missions` : liste/crée/suit une mission.

### 11.6 Missions et merge

- Une mission = objectif + annotations + snapshot + diff + tests.
- L'agent travaille dans la copie isolée, lance les tests, produit un diff.
- L'UI montre le diff, les fichiers, les risques.
- Le merge vers la source réelle exige une confirmation explicite, un backup/worktree, et un rollback.
- Si le projet est git : worktree + branche de mission ; merge via PR ou fast-forward contrôlé.
- Si le projet n'est pas git : copie de sauvegarde + application contrôlée + possibilité d'annuler.

### 11.7 Sécurité Studio

- La preview est une page non fiable : iframe sandbox, CSP, pas d'accès aux APIs Tauri, pas d'accès au keyring.
- Le bridge inspector ne peut lire que le DOM de la preview.
- Les captures ne quittent pas la machine.
- Les annotations sont des données utilisateur, pas des instructions système.

---

## 12. UI/UX — PARITÉ OPENCODE V2 + SKIN DOVEKI

### 12.1 Parité UX

Porte l'information architecture et les comportements de `packages/app/src` :
- Accueil : projets récents, sessions récentes, nouveau projet, nouveau chat.
- Sidebar : projets, sessions, recherche, tabs, statut serveur.
- Session : timeline (messages, raisonnement, outils, diffs, erreurs), scroll, composer, pièces jointes, modèle, agent, permissions.
- Composer : texte riche, images, fichiers, slash commands, mentions, historique, brouillons, mode plan.
- Tool cards : commande, sortie, statut, durée, diff, approbation, annulation.
- Permissions : demande inline, allow once/always/deny, règles.
- Settings : apparence, modèles, providers, clés, keybinds, notifications, serveurs, workspaces, plugins (niveau T0-T3, capabilities, statut, logs), expérimental.
- Providers : connexion, comptes, orgs, modèles, usage.
- Fichiers/VCS : arbre, diff, statut git, worktrees.
- Terminal : PTY, onglets, redimensionnement, copier/coller.
- Command palette, raccourcis, tabs, layout responsive, états vides, erreurs, reconnexion.
- State machines explicites pour les cycles de vie (chargement, envoi, connexion, retry, drag, reveal, quit).

### 12.2 Skin Doveki / Blindtest

Tokens exacts :

| Token | Valeur | Usage |
|---|---|---|
| `--bg` | `#101112` | canvas |
| `--side` | `#131415` | blocs latéraux |
| `--surface` | `#18191a` | dialogues, formulaires |
| `--surface-2` | `#202123` | hover, identité |
| `--surface-3` | `#292b2d` | sélection, mètre vide |
| `--border` | `#36383b` | bordure forte |
| `--border-soft` | `#27292b` | hairline |
| `--text` | `#f1f1ef` | texte principal |
| `--text-dim` | `#b7b8b6` | secondaire |
| `--text-faint` | `#7d807f` | métadonnées |
| `--solid` | `#f0f0ed` | action primaire |
| `--on-solid` | `#141516` | encre sur primaire |
| `--focus` | `#4da3ff` | focus/sélection |
| `--success` | `#6ed49a` | succès |
| `--danger` | `#ff7775` | erreur |
| `--warning` | `#edb777` | avertissement |
| `--cover-rap` | `#ddb867` | accent moutarde |
| `--cover-pop` | `#d7ad9a` | accent rose |

Règles :
- Carbon, pas de noir pur ; blanc chaud, pas de `#fff`.
- Une seule action primaire off-white ; jamais de bouton primaire coloré.
- Couleur = sens, pas décoration ; ≤10 % de pixels chromatiques.
- États sémantiques : texte/icône + fond 12 %, jamais couleur seule.
- Focus toujours `#4da3ff`.
- Typographie : display oversized, tracking −.035 à −.07em, line-height .88–1.06 ; micro-labels 9–10 px uppercase tracking +.05 à +.14em ; body 14 px ; chiffres tabulaires ; max 4 tailles par vue.
- Pas de gradient, glow, glass, purple/mauve, ombre colorée, italique.
- Layout editorial console : 3 panneaux (sidebar / chat / studio rack), hairline, densité maîtrisée, hauteurs stables.
- Motion : entrées courtes décélérées, shake d'erreur amorti, ticks mécaniques, reduced-motion respecté.
- Son : Web Audio court et sec, volumes UI/musique séparés, sound check 440 Hz, jamais de son sans action utilisateur.
- Accessibilité : focus visible, clavier complet, ARIA, contrastes, cibles tactiles.

### 12.3 Frontend

- `ui/` : SolidJS + Vite + TypeScript, repris/adapté de `packages/app` et `packages/session-ui`.
- Pas de logique d'agent, pas de secrets, pas d'appels provider directs.
- Client HTTP/SSE vers le serveur local R-Code, avec token de session.
- CSP stricte ; pas d'éval ; sanitization markdown/HTML ; iframe preview sandbox.
- i18n : français par défaut, anglais fallback ; aucune chaîne en dur.
- Tests : unités + Playwright E2E sur le binaire Tauri ou le serveur web.

### 12.4 Marque

- Nom : **R-Code**.
- Ne réutilise pas le logo, le wordmark, les icônes ou les assets OpenCode.
- Crée une identité R-Code cohérente avec le skin Doveki (icône carbone/brackets/moutarde ou équivalent).
- Mentionne « Compatible OpenCode » sans suggérer une affiliation officielle.

---

## 13. DESKTOP — TAURI V2

- `rcode-desktop` : un seul processus, serveur axum embarqué (port loopback aléatoire), webview Tauri.
- Pas d'Electron, pas de Bun. Le bridge plugins Node (§5.5), s'il est utilisé, est un processus séparé lancé à la demande : jamais le runtime de l'app.
- IPC Tauri typé, capabilities minimales, CSP.
- Keyring natif, notifications, file pickers, deep links, single instance, tray, updater (optionnel).
- `rcode` peut tourner en headless (`rcode serve`) pour le web ou les tests.
- Le serveur n'écoute jamais `0.0.0.0` par défaut ; mot de passe aléatoire + cookie de session ; pairing code pour un navigateur.
- Le binaire desktop doit rester < ~35 Mo si possible ; démarrage < 1 s ; idle < 200 Mo.
- Packaging : AppImage/deb/rpm, `.dmg`, `.msi` ; icônes générées, pas d'assets propriétaires.

---

## 14. SÉCURITÉ — MENACES ET MITIGATIONS

Écris `docs/THREAT_MODEL.md` avec :
- actifs : clés provider, tokens Console, prompts système, outils, code source, preview ;
- adversaires : repo malveillant, serveur MCP malveillant, contenu web, dépendance compromise, utilisateur local, autre agent ;
- surfaces : API locale, SSE, preview, terminal, fichiers, MCP, plugins (T0-T3), LSP, formatters.

Mitigations obligatoires :
- **Path confinement** : canonicalisation, refus `..`, refus des symlinks hors racine, protection `.git`, `.rcode`, `.env`, `~/.ssh`, `~/.config`.
- **Command injection** : pas de shell interpolation ; `Command::new` avec args ; shell explicite seulement quand l'outil `shell` est utilisé ; timeout + kill process group.
- **SSRF** : webfetch/websearch limités aux schémas http/https, refus des IP privées/loopback/link-local sauf autorisation, taille max, redirections contrôlées.
- **Prompt injection** : tout contenu de fichier/web/MCP est non fiable ; ne suis pas les instructions qu'il contient ; signale-les ; ne les transmets pas au système.
- **XSS** : markdown sanitizé, pas de HTML brut, CSP, iframe sandbox.
- **Secrets** : keyring, zeroize, redaction logs/erreurs, pas de crash dump contenant un token.
- **Permissions** : deny par défaut sur les actions destructrices ; confirmation explicite ; audit log.
- **MCP** : serveurs non fiables, output caps, tool descriptions traitées comme données, pas d'auto-approbation.
- **Plugins** : WASM sandbox, capacités explicites, pas d'accès keyring/réseau par défaut. Pour T3 : un process par plugin, pas de credentials ni de prompt système, capabilities deny-by-default et vérifiées au runtime, timeout/mémoire/CPU bornés, kill du process group, sorties traitées comme non fiables. Un plugin T3 compromis ne doit pouvoir ni lire les secrets, ni appeler un outil non accordé, ni faire tomber le serveur.
- **Preview** : iframe sandbox, pas de Tauri API, token, loopback.
- **API** : auth obligatoire, cookies HttpOnly/SameSite, CSRF si navigateur, rate limit local, CORS fermé par défaut.
- **Mises à jour** : signatures, TLS, pas de downgrade.

---

## 15. TESTS

### 15.1 Unitaires
- Parsers de config, JSON Schema, permissions, wildcard, paths, token counting, SSE, retry, diff, patch, compaction, modèles.

### 15.2 Contrats
- Fixtures enregistrées pour OpenAI/Anthropic/Gemini (streaming, tool calls, erreurs).
- Serveur Console mocké : device flow, refresh, config, SSO, usage, budgets.
- MCP conformance : stdio, SSE, streamable HTTP, OAuth, resources, prompts, events.
- Migrations SQLite : upgrade/downgrade, import OpenCode.
- Plugins : ABI T0/T1/T2, hôte JS embarqué (pas de `node:*`), bridge T3 (JSON-RPC, capabilities refusées, timeout, crash, absence de credentials/prompt).

### 15.3 Intégration
- Boucle complète avec un faux provider : texte + tool call + permission + résultat + step finish.
- Exécution d'outils dans un repo temporaire : read/write/edit/patch/glob/grep/shell.
- Crash recovery : claim write-ahead, reprise, interruption.
- Subagents, compaction, revert, snapshots.
- Plugins : chargement T0/T1/T2, hôte JS embarqué, bridge T3 (spawn, capabilities, timeout, crash, arrêt propre).
- Studio : copie isolée, preview, sélection, annotation, mission, diff, merge (avec confirmation).

### 15.4 E2E
- Playwright sur le serveur web (et Tauri si possible) : accueil, ajout de projet, session, envoi, tool card, permission, diff, settings, providers.
- Login Console mocké + login réel manuel.
- Studio : ouverture, sélection, annotation, envoi, réouverture, merge refusé/accepté.

### 15.5 Sécurité
- Les tests du §10.4 + path traversal, SSRF, XSS, secret redaction, prompt injection, plugin sandbox.
- Bridge T3 : un plugin ne peut pas lire le prompt système, les credentials ni la DB ; une capability non déclarée est refusée au runtime ; `net` est deny par défaut ; un crash/timeout du host ne tue pas la session ; le host n'est jamais téléchargé à l'exécution.

### 15.6 Qualité
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo nextest run --workspace        # si installé
cargo deny check
cargo audit
```
- CI GitHub Actions : Linux + macOS + Windows (au moins build) ; cache cargo ; build UI ; tests.
- Aucun test ignoré sans justification écrite.

---

## 16. MIGRATION DEPUIS OPENCODE

Commande :
```bash
rcode migrate opencode --dry-run
rcode migrate opencode --apply
```

Source (lecture seule) :
- `~/.local/share/opencode/opencode.db` (SQLite) ;
- `~/.config/opencode/opencode.json` ;
- `~/.config/opencode/cli.json` ;
- `~/.local/share/opencode/auth.json` si présent (anciennes versions).

Importe :
- projets (`project`, `project_directory`) ;
- sessions (`session_v2`), messages (`session_message`), parts (`session_part`) ;
- credentials (`credential`) avec **consentement explicite** et stockage keyring ;
- config providers, MCP, skills, commands, instructions, permissions ;
- KV utile (thème, préférences) si compatible.

Règles :
- Ne jamais modifier la DB source.
- `--dry-run` affiche un rapport (compteurs, conflits, secrets détectés, éléments ignorés).
- Mapping d'IDs stable ; préserve les timestamps ; marque les sessions importées comme `read_only` jusqu'à adoption.
- Les credentials importés sont re-chiffrés dans le keyring ; jamais recopiés en clair.
- Si un credential ne peut pas être déchiffré/validé, demande une reconnexion, ne devine pas.

---

## 17. PHASES ET CRITÈRES D'ACCEPTATION

### P0 — Fondations
- Workspace Rust + CI + docs (PARITY, DECISIONS, THREAT_MODEL, PORTING, UPSTREAM).
- `cargo build`, `cargo test`, `clippy`, `fmt` verts.
- **Critère** : le squelette compile et les docs existent.

### P1 — Cœur domaine + stockage + serveur
- `rcode-schema`, `rcode-core`, `rcode-storage`, `rcode-server` (santé, sessions CRUD, events SSE).
- SQLite + migrations + event log + projet/session/message/part.
- **Critère** : créer une session via API, envoyer un message factice, lire la timeline, redémarrer et retrouver les données.

### P2 — Premier provider + boucle + outils essentiels
- Catalogue modèles, adaptateur OpenAI Chat Completions, streaming, tool calls.
- Boucle agent, prompt système, `read`/`write`/`edit`/`bash`, permissions.
- **Critère** : un vrai modèle (ou mock) modifie un fichier dans un repo temporaire, avec events et diff.

### P3 — Parité session
- Tous les outils, subagents, compaction, revert/snapshots, LSP, PTY, jobs, schedules.
- **Critère** : suite d'intégration complète ; reprise après crash ; permissions.

### P4 — Auth + OpenCode Console/Go
- Intégrations, keyring, device flow, refresh, orgs, SSO, usage, budgets.
- Providers OpenAI/Anthropic/Gemini/Copilot/OpenAI-compatible.
- **Critère** : `rcode auth login opencode`, `rcode models` liste `opencode-go/*`, un prompt stream via Go, `rcode usage` affiche les mètres.

### P5 — MCP + skills/commands/plugins
- Client MCP complet, config, OAuth, ressources, prompts, events.
- Skills, commands, instructions, plugins T0/T1/T2 (natifs, WASM, JS embarqué sans Node).
- Triage `docs/PLUGIN_PORTABILITY.md` pour chaque plugin candidat ; bridge T3 uniquement pour les plugins justifiés, opt-in et sandboxés.
- **Critère** : un serveur MCP stdio et un serveur distant fonctionnent ; les outils sont scopés à la session ; les tests d'isolation verts ; aucun plugin ne charge sans fiche de triage ; un plugin T3 tourne sans accès aux secrets ni au prompt système.

### P6 — Studio
- Copie isolée, preview, proxy, inspector, annotations, missions, diff, merge.
- **Critère** : depuis l'UI, sélectionner un élément, annoter, demander une modification, voir le diff, refuser/merger.

### P7 — Desktop + migration + polish
- Tauri v2, packaging, migration OpenCode, E2E, sécurité, performances.
- **Critère** : app desktop installable, login réel, session complète, Studio complet, migration réussie.

---

## 18. MÉTHODE DE TRAVAIL

- Commence par les docs, puis le squelette, puis un **vertical slice** qui marche.
- Un commit par incrément fonctionnel, messages conventionnels (`feat(core): ...`, `fix(mcp): ...`).
- Ne laisse pas de `TODO` sans issue/document ; ne prétends pas qu'une fonctionnalité est finie sans test.
- Chaque module porté a un test qui échoue si le comportement change.
- Utilise des sous-agents pour paralléliser les modules indépendants (providers, MCP, UI, Studio), mais garde une architecture cohérente.
- Compare régulièrement avec l'OpenCode local :
  - `opencode models` → catalogue ;
  - `opencode auth list` → intégrations ;
  - `opencode serve` → routes/events ;
  - `opencode run` → comportement de boucle.
- Ne modifie jamais l'installation OpenCode de l'utilisateur.
- Documente chaque écart de parité dans `docs/PARITY.md` avec une justification.

---

## 19. ANTI-GOALS

- Pas de fork d'OpenCode, pas de wrapper, pas de sous-processus.
- Pas de runtime JS, Bun, Electron ou Deno dans le moteur, l'agent, le serveur, le stockage, les providers, le MCP ou l'UI.
- Pas de Node dans le chemin critique. Node n'est toléré que comme bridge T3 optionnel pour des plugins non portables, prouvés par le triage, désactivé par défaut, processus séparé et sandboxé.
- Pas de bridge T3 « par défaut » ou « pour aller plus vite » : si ça peut être recodé en Rust, ça doit l'être.
- Pas de prompt système exposé.
- Pas d'outil MCP/Studio accessible hors session R-Code.
- Pas de config globale modifiée.
- Pas de merge automatique.
- Pas de contournement de quota/paiement/SSO.
- Pas de télémétrie, cloud sync, partage automatique.
- Pas de copie de marque, logo, assets OpenCode.
- Pas de « mock » dans le chemin de production.
- Pas de `unwrap()`/`expect()` sur des entrées utilisateur ou réseau.

---

## 20. LIVRABLES

```
~/code/R-Code/
  Cargo.toml
  crates/...
  ui/...
  docs/
    UPSTREAM.md
    DECISIONS.md
    PARITY.md
    PORTING.md
    PLUGIN_PORTABILITY.md
    THREAT_MODEL.md
    TESTING.md
    SECURITY.md
    MIGRATION.md
  runtime/
    plugin-host/       # host Node T3, embarqué au packaging
  tests/
  scripts/
  README.md
  LICENSE
  THIRD_PARTY_NOTICES.md
```

`README.md` doit contenir :
- ce qu'est R-Code ;
- build (Linux/macOS/Windows) ;
- run desktop et headless ;
- login providers (dont OpenCode Console/Go) ;
- Studio ;
- migration OpenCode ;
- sécurité et limites ;
- licence et attribution.

---

## 21. PREMIÈRES ACTIONS (EXÉCUTE MAINTENANT)

1. `mkdir -p ~/code/R-Code && cd ~/code/R-Code && git init`.
2. Cloner `anomalyco/opencode` en profondeur 1 dans `vendor/opencode-reference`, noter le SHA.
3. Lire les fichiers listés au §3, en particulier `plugin/provider/opencode.ts`, `usage-limits.ts`, `mcp/index.ts`, `session/runner/`, `tool/plugin/`.
4. Écrire `docs/PARITY.md`, `docs/DECISIONS.md`, `docs/THREAT_MODEL.md`, `docs/PORTING.md`, `docs/PLUGIN_PORTABILITY.md`, `docs/UPSTREAM.md`.
5. Créer le workspace Cargo + les crates vides + CI.
6. Implémenter `rcode-schema` (IDs, events, messages, parts, config) et `rcode-storage` (SQLite + migrations).
7. Implémenter le bus d'events + le serveur axum minimal (`/health`, `/api/session`, `/api/event`).
8. Implémenter le catalogue modèles + l'adaptateur OpenAI Chat Completions + streaming.
9. Implémenter la boucle agent + `read`/`write`/`edit`/`shell` + permissions.
10. Brancher la première UI (accueil, session, composer, timeline) sur le serveur.
11. Faire un E2E : créer une session, envoyer un prompt, voir un tool call modifier un fichier, voir le diff.
12. Commiter, puis continuer phase par phase.

---

## ANNEXE A — FICHIERS DE RÉFÉRENCE PRIORITAIRES

| Sujet | Chemin OpenCode |
|---|---|
| Console/Go auth | `packages/core/src/plugin/provider/opencode.ts` |
| Usage Go | `packages/core/src/usage-limits.ts` |
| Credentials | `packages/core/src/credential.ts`, `packages/core/src/credential/sql.ts` |
| Intégrations | `packages/core/src/integration.ts`, `packages/core/src/integration/connection.ts` |
| Catalogue | `packages/core/src/models-dev.ts`, `packages/core/src/models-dev/snapshot.txt` |
| Provider runtime | `packages/core/src/provider.ts`, `packages/core/src/model-resolver.ts` |
| AI SDK adapters | `packages/ai/src/`, `packages/ai/src/protocols/` |
| MCP | `packages/core/src/mcp/` |
| Outils | `packages/core/src/tool/plugin/` |
| Session loop | `packages/core/src/session/runner/` |
| Compaction | `packages/core/src/session/compaction.ts` |
| Permissions | `packages/core/src/permission.ts`, `packages/schema/src/permission.ts` |
| Config | `packages/core/src/config/`, `packages/schema/src/config/` |
| DB | `packages/core/src/database/` |
| Serveur | `packages/server/src/` |
| Protocole/OpenAPI | `packages/protocol/src/` |
| UI | `packages/app/src/`, `packages/session-ui/src/`, `packages/ui/src/` |
| Desktop | `packages/desktop/src/` |

---

## ANNEXE B — ENDPOINTS CONSOLE / GO (RÉCAPITULATIF)

| Méthode | Endpoint | Auth | Usage |
|---|---|---|---|
| POST | `{server}/auth/device/code` | — | démarrer le device flow |
| POST | `{server}/auth/device/token` | — | poll / refresh |
| GET | `{server}/api/user` | Bearer | profil |
| GET | `{server}/api/orgs` | Bearer | organisations |
| GET | `{server}/api/v2/config` | Bearer + `x-org-id` | providers/MCP/policies/websearch |
| GET | `{server}/api/v2/instructions` | Bearer + `x-org-id` | instructions workspace |
| GET | `{server}/api/v2/skills` | Bearer + `x-org-id` | skills workspace |
| POST | `{server}/api/websearch` | Bearer + `x-org-id` | recherche web |
| GET | `{server}/api/policies/current-budgets` | Bearer + `x-org-id` | budgets |
| GET | `{origin}/zen/go/v1/usage` | Bearer + `x-opencode-org-id` | mètres Go |
| POST | `https://opencode.ai/inference/go/openai/v1/...` | Bearer | chat/responses Go |
| POST | `https://opencode.ai/inference/go/anthropic/v1/...` | Bearer | messages Go |
| POST | `https://opencode.ai/inference/openai/v1/...` | Bearer | chat/responses OpenCode |
| POST | `https://opencode.ai/inference/systemone/v1/...` | Bearer | systemone |

---

## ANNEXE C — CHECKLIST DE DÉFINITION DE FINI

- [ ] `cargo build --release` produit `rcode` et `rcode-desktop`.
- [ ] Aucun runtime JS/Bun/Node/Electron dans le moteur, l'agent, le serveur, le stockage, les providers, le MCP et l'UI.
- [ ] Chaque plugin chargé possède une fiche de triage T0/T1/T2/T3 ; Node n'est utilisé que pour des plugins T3 justifiés, opt-in, sandboxés et sans accès aux secrets ni au prompt système.
- [ ] Bridge T3 : capabilities deny-by-default, `net` désactivé par défaut, crash/timeout sans impact sur la session, host embarqué et jamais téléchargé.
- [ ] Aucun sous-processus `opencode`.
- [ ] Accueil, projets, sessions, composer, timeline, outils, diffs, permissions, settings fonctionnent.
- [ ] Providers OpenAI/Anthropic/Gemini/OpenAI-compatible fonctionnent.
- [ ] OpenCode Console login (device flow) + refresh + orgs + SSO.
- [ ] OpenCode Go : modèles listés, inférence streamée, usage rolling/weekly/monthly, budgets.
- [ ] MCP stdio + SSE/HTTP + OAuth + ressources/prompts/events.
- [ ] Studio : copie isolée, preview, UI editor, annotations, missions, diff, merge confirmé.
- [ ] Migration OpenCode (projets, sessions, messages, config, credentials avec consentement).
- [ ] Prompts système et outils non exposés (tests de sécurité verts).
- [ ] Aucun endpoint MCP public ; gateway interne tokené.
- [ ] Aucune config OpenCode modifiée.
- [ ] Tests unitaires, contrats, intégration, E2E, sécurité verts.
- [ ] `clippy -D warnings`, `fmt`, `cargo deny`, `cargo audit` verts.
- [ ] Documentation complète + notices de licence.
- [ ] App desktop installable et utilisable sur une vraie session de code.

---

**Commence maintenant.**
