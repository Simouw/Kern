# 06 — Prototype

## 1. Ouvrir

Le prototype est statique, sans build, dans `docs/design-v2/prototype/`.

```bash
cd docs/design-v2/prototype
python3 -m http.server 4173
# puis http://localhost:4173
```

Ou ouvrir directement `index.html` dans un navigateur récent. Les fonts sont locales
(`assets/fonts`), les icônes sont des SVG inline.

---

## 2. Données

Le prototype utilise des données mockées :

- trois Spaces : `Aurora` (bleu), `Northwind` (teal), `Personal` (violet) ;
- des chats avec statuts `working`, `needs_approval`, `done`, `failed`, `idle` ;
- une conversation avec messages, lignes d'outils, Thinking, code, changes ;
- une approbation shell ;
- une queue de deux messages ;
- une pile de notifications ;
- des providers, modèles, usage ;
- un dépôt Git avec fichiers, commits, branches, PRs.

Aucune requête réseau, aucun secret, aucune écriture disque.

---

## 3. Parcours à tester

### 3.1 Premier lancement

1. Écran de déverrouillage (token) → `Unlock`.
2. Onboarding : `Connect a provider` → `Add project` → `Start a chat` (skippable).
3. Chat vide avec composer centré.

### 3.2 Boucle quotidienne

1. Ouvrir un chat depuis la sidebar.
2. Lire les lignes d'outils, déplier `Ran 3 commands`.
3. Ouvrir `Thinking`.
4. Cliquer `Changes` → Git plein écran.
5. Revenir au chat.
6. Ouvrir Studio, sélectionner un élément, écrire une note, attacher.
7. Envoyer un message, voir la réponse et le streaming simulé.
8. Approuver une permission, puis tester `Deny with note`.
9. Ouvrir la pile de notifications, `View all`, filtrer.
10. Ouvrir Spotlight (`⌘K`), chercher un chat, un message, une action.

### 3.3 Multi-sessions

1. Ouvrir plusieurs chats → onglets en pilules.
2. Fermer le dernier onglet → liste des chats.
3. Changer de Space → onglets différents.
4. Épingler un chat, archiver, renommer, dupliquer, exporter (mock).

### 3.4 Outils

1. Studio flottant : déplacer, redimensionner, fermer, rouvrir.
2. Fenêtre modèle : recherche, favoris, providers.
3. Fenêtre Info : tokens, coût, queue.
4. Settings : parcourir les sections, changer densité/verre/mouvement.
5. Git : Changes, History, Branches, PRs, commit box, double-clic destructif.

### 3.5 Mobile

Réduire la fenêtre sous 640 px :

1. Tab bar `Chats / Inbox / Spaces / Settings`.
2. Liste des chats.
3. Chat plein écran.
4. Inbox en plein écran.
5. Pas de Studio ni de Git.

---

## 4. Raccourcis du prototype

| Raccourci | Action |
|---|---|
| `⌘K` / `Ctrl+K` | Spotlight |
| `⌘N` / `Ctrl+N` | Nouveau chat |
| `⌘W` / `Ctrl+W` | Fermer l'onglet |
| `⌘T` / `Ctrl+T` | Nouvel onglet |
| `⌘,` / `Ctrl+,` | Settings |
| `Esc` | Fermer l'overlay |
| `⏎` | Envoyer |
| `⇧⏎` | Nouvelle ligne |

---

## 5. Ce qui est simulé

- Le streaming est un `setTimeout` avec des chunks.
- Les actions Git ne modifient pas de dépôt.
- Les notifications sont locales.
- Les sons sont synthétisés en Web Audio (bouton mute dans Settings→Appearance).
- La recherche est un filtrage local sur les mocks.
- Les fenêtres flottantes sont drag/resize en JS, sans persistance réelle entre rechargements
  (localStorage dans le prototype pour la démo).

---

## 6. Ce que le prototype ne prouve pas

- La performance réelle avec 36 000 parts.
- Le comportement exact du SSE et des reconnexions.
- La compatibilité Tauri / WebKit.
- Les notifications OS.
- L'accessibilité complète.
- Le rendu du verre sur toutes les plateformes (Safari/WebKit, Windows, Linux).

---

## 7. Ouvrir un écran directement

Le prototype accepte des paramètres d'URL pour les revues :

| URL | Écran |
|---|---|
| `/` | Chat · tri Date |
| `/?sort=project` | Sidebar triée par projet |
| `/?screen=empty` | Chat vide |
| `/?screen=onboarding` | Onboarding |
| `/?screen=unlock` | Déverrouillage |
| `/?spotlight=1` | Spotlight |
| `/?settings=appearance` | Settings · Appearance |
| `/?git=1` | Git · Changes |
| `/?studio=1` | Studio flottant |
| `/?notifications=on` | Pile de notifications |
| `/?model=1` | Fenêtre modèle |
| `/?catalog=1` | Catalogue modèles & providers |
| `/?composer=1` | Menu + du composer |
| `/?recrafter=1` | Mode Recrafter actif |
| `/?info=1` | Fenêtre Info |
| `/?fullaccess=1` | Confirmation Full Access |
| `/?projectpicker=1` | Project picker |
| `/?screen=chat` (mobile) | Chat mobile |
| `/?screen=inbox` (mobile) | Inbox mobile |
| `/?screen=spaces` (mobile) | Spaces mobile |
| `/?screen=settings` (mobile) | Settings mobile |

## 8. Captures

Les captures finales sont dans [`assets/`](assets/) :

- `chat.png`, `sort-project.png`, `empty-chat.png`, `read-only.png`, `spotlight.png`, `studio.png`
- `notifications.png`, `settings.png`, `providers.png`, `git.png`, `model-picker.png`, `model-catalog.png`
- `composer-menu.png`, `recrafter.png`, `info.png`
- `onboarding.png`, `unlock.png`, `full-access.png`, `project-picker.png`
- `mobile-chats.png`, `mobile-chat.png`, `mobile-inbox.png`, `mobile-spaces.png`, `mobile-settings.png`, `mobile-sort-project.png`

### Sources des assets

- Icônes d'interface : [Lucide](https://lucide.dev) (`lucide-static`, ISC).
- Logos providers/modèles : [LobeHub Icons](https://github.com/lobehub/lobe-icons)
  (`@lobehub/icons-static-svg`, MIT).
- Typo : Instrument Sans (OFL), JetBrains Mono (OFL).
- `icons.js` est généré depuis ces sets ; ne pas redessiner les logos à la main.
- Les marques appartiennent à leurs détenteurs ; vérifier leurs guidelines avant publication.

## 9. Fichiers

```
docs/design-v2/prototype/
  index.html
  icons.js          # généré : Lucide + LobeHub
  styles.css
  app.js
  assets/
    favicon.svg
    fonts/InstrumentSans-Variable.woff2
    fonts/JetBrainsMono-400.woff2
```
