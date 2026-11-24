# 05 — Backend gaps

La refonte UI ne doit pas promettre des comportements que le moteur ne peut pas tenir. Voici
ce qui existe, ce qui manque, et le travail proposé.

Légende : **UI** = faisable uniquement côté interface ; **API** = route ou contrat à ajouter ;
**DB** = schéma/migration ; **Engine** = boucle agent ou outils.

---

## 1. Ce qui existe déjà

| Fonction | État |
|---|---|
| Projets, sessions, messages, parts | Existant |
| SSE + replay, curseur d'événements | Existant |
| États durables (needs_approval, working, done, reviewed…) | Existant |
| Inbox cross-projet | Existant |
| File d'attente (count, delete, resume, steer flag) | Partiel |
| Permissions allow/deny, neverAsk global | Existant |
| Adoption des sessions importées | Existant |
| Modèles, providers, catalogue, custom provider | Existant |
| OpenCode Console device flow, clé API, usage | Existant |
| Studio preview, sélection, annotations, Recrafter | Existant |
| Git status/diff/stage/commit/push/branches/PR/issues/releases | Existant |
| Titre de session | Partiel |

### 1.1 Changements UI sans backend

| Changement | Dépendance |
|---|---|
| Barre d'outils directe, Settings à droite du plus | Aucune |
| Full Access retiré du header | Aucune ; l'état reste dans `/api/config` |
| Avatars modèle + glyph d'état | `session.model` existe ; mapping marque côté client |
| Logos provider/modèle exacts | Assets UI (Lucide/LobeHub) |
| Modèle : favoris + catalogue | UI ; providers/modèles viennent de `/api/provider` et `/api/model` |
| Studio unique par projet/Space | UI, clé `projectId` |
| Recrafter dans le menu + | API existante `/api/studio/{id}/recrafter` et outil `recrafter_scan` |
| Footer sidebar simplifié | Aucune |
| Tri sidebar Date / Project | UI + `localStorage` ; aucune API |

---

## 2. Gaps bloquants pour la nouvelle UI

### 2.1 Full Access global

- **Décision UI :** `Always Allow` devient `Full Access`, avec confirmation explicite.
- **Existant :** `neverAskPermissions` global dans `/api/config`.
- **À faire :** aucune API nouvelle ; ajouter un audit log côté serveur (recommandé). L'état
  Full Access est visible dans Settings → Permissions et dans le menu More, pas dans le header.
- **Risque :** un clic dans une approbation désactive toutes les confirmations. La confirmation
  doit être un vrai dialog, pas un toggle discret.

### 2.2 File d'attente : édition, réordonnancement, steer

- **Existant :** `GET /api/session/{id}/queue`, `DELETE …/queue/{queueId}`,
  `POST …/queue/{queueId}/resume`, champ `steer`.
- **Manque :** `PATCH …/queue/{queueId}` (texte), `POST …/queue/reorder`,
  `POST …/queue/{queueId}/steer`.
- **Impact UI :** les chips ne peuvent pas être éditées ou réordonnées sans API.
- **Travail :** API + stockage de l'ordre + runner qui respecte l'ordre et le steer.

### 2.3 Actions message : Retry, Edit, Branch

- **Existant :** Copy uniquement.
- **Manque :** `POST /api/session/{id}/message/{messageId}/retry`,
  `PATCH …/message/{messageId}` + re-run, `POST …/message/{messageId}/branch`.
- **Impact UI :** le menu contextuel ne peut pas tenir ses promesses.
- **Travail :** Engine + API. `Branch` crée une session enfant ou un nouveau message avec
  l'historique jusqu'au point de branchement. `parentId` existe déjà dans le schéma.

### 2.4 Instructions projet par Space

- **Décision UI :** chaque Space peut avoir des instructions projet.
- **Manque :** DB + API + injection dans le prompt système.
- **Travail :** table `project_instruction` ou champ JSON sur `project`, route
  `GET/PATCH /api/project/{id}`, injection dans `rcode-agent` au démarrage du run.
- **Impact :** sans backend, le champ Settings→Spaces doit être désactivé avec un hint.

### 2.5 Couleur / icône de Space

- **Décision UI :** glyphe + couleur.
- **Manque :** DB + API.
- **Travail :** ajouter `color` et `icon` au projet, migration, route PATCH.

### 2.6 Modèle / agent par défaut du Space

- **Manque :** stockage par projet.
- **Travail :** champs `default_model`, `default_agent` sur le projet, utilisés à la création
  de session.
- **Impact :** sinon le défaut reste global.

### 2.7 Recherche universelle

- **Décision UI :** Spotlight cherche chats, messages, fichiers, commandes, actions.
- **Existant :** recherche client-side sur les sessions uniquement.
- **Manque :** index serveur (SQLite FTS5) + route `/api/search?q=…&scope=…`.
- **Travail :** FTS sur `session`, `session_message`, `session_part`, `project`; index des
  fichiers du workspace à la demande ; résultats typés.
- **Impact :** sans backend, le prototype utilise des mocks et l'UI réelle se limite aux
  sessions.

### 2.8 Notifications OS

- **Décision UI :** bloquants + done, son, badge, DND.
- **Manque :** plugin Tauri de notification + permissions OS + mapping événements.
- **Travail :** `tauri-plugin-notification`, préférences persistées, déduplication, clic →
  ouvre le chat.
- **Impact :** dans le navigateur, fallback `Notification API` si autorisé.

### 2.9 Pièces jointes fichier / image

- **Décision UI :** menu + avec Attach file, Attach image.
- **Existant :** `attachmentIds` ne concerne que les attachments Studio.
- **Manque :** upload de fichiers/image, stockage blob, conversion en parts, limites de taille.
- **Travail :** route `/api/session/{id}/attachment`, blob store existant, `PartData::File`.
- **Impact :** sinon le menu + n'affiche que Studio selection.

### 2.10 Duplicate / Export de session

- **Manque :** routes.
- **Travail :** `POST /api/session/{id}/duplicate`, `GET /api/session/{id}/export?format=md|json`.
- **Impact :** menu contextuel incomplet.

### 2.11 Git init depuis l'UI

- **Manque :** route `POST /api/git/init`.
- **Travail :** `rcode-git` init + UI.
- **Impact :** l'état « not a repository » ne peut pas proposer l'initialisation.

### 2.12 Attribution des changements au tour

- **Décision UI :** Review supprimé, Git montre tout le worktree.
- **Conséquence :** impossible de savoir quel tour a changé quel fichier.
- **Option future :** conserver les snapshots/diffs de tool calls et ajouter un filtre
  « Touched by this chat » dans Git. Le backend stocke déjà les outputs d'outils, donc c'est
  faisable sans nouveau schéma.
- **Décision :** hors scope v1, documenté comme limite.

### 2.13 Virtualisation et streaming

- **UI :** virtualisation côté client.
- **API :** le serveur renvoie tout le timeline ; pour les très longues sessions, ajouter
  pagination (`?before=…&limit=…`) et delta SSE.
- **Travail :** route timeline paginée + événements partiels.

### 2.14 Brouillons et restauration

- **UI :** localStorage par chat.
- **Option :** persister côté serveur pour multi-appareils (hors scope local-first).

### 2.15 Tabs et fenêtres

- **UI :** localStorage par Space.
- **Aucun backend nécessaire.**

### 2.16 Sons et haptics

- **UI :** Web Audio pour le web, `expo-haptics`/GPUI plus tard.
- **Aucun backend nécessaire.**

### 2.17 Fonts et icônes

- **UI :** assets embarqués.
- **Travail :** ajouter Instrument Sans (OFL) et le set SVG custom dans `ui/src/assets`.
- **Licence :** vérifier OFL et conserver le notice.

---

## 3. Ordre de travail recommandé

1. **UI shell + chat** avec données existantes (aucun backend).
2. **Full Access** (UI + audit log).
3. **Queue edit/reorder/steer** (API + runner).
4. **Recherche FTS** (DB + API).
5. **Space settings** (DB + API + prompt).
6. **Notifications OS** (Tauri).
7. **Attachments** (API + blob).
8. **Message actions** (Engine + API).
9. **Git init, duplicate/export** (API).
10. **Pagination timeline** (API).

---

## 4. Ce qu'il ne faut pas promettre avant que ce soit prêt

- Ne pas afficher `Attach file` / `Attach image` si l'API n'existe pas : le menu doit être
  désactivé avec un hint, ou masqué.
- Ne pas afficher les actions Retry/Edit/Branch tant que le backend ne les supporte pas.
- Ne pas afficher « Always Allow » comme un simple bouton : c'est Full Access global.
- Ne pas afficher une recherche universelle qui ne cherche que les titres.
- Ne pas afficher des notifications OS si le plugin n'est pas installé.
- Ne pas afficher un badge de « changes per turn » si l'attribution n'existe pas.
