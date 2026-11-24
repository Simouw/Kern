# 02 — Experience architecture

## 1. Shell

```
┌──────────────────────────────────────────────────────────────────────────────┐
│  traffic lights (hover)                                                       │
│ ┌──────────────┐ ┌──────────────────────────────────────────────────────────┐ │
│ │ Sidebar      │ │ Tabs · glass pills                                       │ │
│ │ 280 px       │ ├──────────────────────────────────────────────────────────┤ │
│ │              │ │ Header · title · Space · bell · tools · new chat          │ │
│ │ Space ▼      │ ├──────────────────────────────────────────────────────────┤ │
│ │ Search       │ │                                                          │ │
│ │ Pinned       │ │ Chat · colonne centrée 760 px                            │ │
│ │ Today        │ │                                                          │ │
│ │ Yesterday    │ │                                                          │ │
│ │ …            │ │                                                          │ │
│ │              │ │ Queue chips                                              │ │
│ │ Footer       │ │ Composer · barre flottante                               │ │
│ └──────────────┘ └──────────────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────────────────────┘
        ▲ notification stack (top-right, floating)       ▲ Studio (floating)
```

- **Sidebar :** 280 px, verre chrome, redimensionnable plus tard. Se replie à 72 px ou disparaît
  sur mobile.
- **Stage :** tout le reste. Une seule colonne de chat, largeur de lecture 720–760 px.
- **Overlays :** tabs et header restent dans le stage ; notifications, Studio, Info et modèle
  flottent au-dessus.
- **Plein écran temporaire :** Git et Settings remplacent le stage, avec un bouton retour.

---

## 2. Sidebar

### 2.1 Structure

1. **Space selector** (haut) : glyphe + nom + chevron. Ouvre un menu de Spaces.
2. **Search field** : ouvre le Spotlight universel. Affiche `⌘K`.
3. **Sort switch** : `Date` / `Project`.
4. **Chats** : groupés par date ou par projet selon le switch.
5. **Footer** : uniquement l'état de connexion local.

### 2.2 Tri

- Switch segmenté sous la recherche : `Date` (icône horloge) et `Project` (icône dossier).
- **Date** : Space actif seulement, avec `Pinned` puis `Today`, `Yesterday`,
  `Previous 7 days`, `Older`.
- **Project** : tous les Spaces qui ont des chats, avec un header par projet
  (glyphe, nom, nombre de chats). Les chats pinned passent en premier dans leur projet et
  portent un petit pin avant l'heure.
- Le header du projet actif est mis en évidence (texte primary).
- Le mode est persisté (`localStorage`) et s'applique aussi à la liste de chats du stage.
- Sur mobile, le même switch apparaît sous le header `Chats`.

### 2.3 Ligne de chat

- Avatar du modèle à gauche (30 px), avec le logo exact de la compagnie du modèle.
- Glyph d'état animé à droite avant l'heure : crayon (Working), cloche (Needs attention),
  check (Done), alerte (Failed), rien (Idle).
- Titre + heure. Pas de point de couleur.
- Aucun coût, preview ou projet : ces informations vivent dans Info.
- Clic : ouvre un onglet.
- Clic droit / appui long : menu contextuel (Pin, Read/Unread, Archive, Rename, Duplicate,
  Export, Delete).
- En mode Project, un petit pin précède l'heure pour les chats épinglés.
- Survol : fond `glass-hover`, pas d'actions visibles.

### 2.4 Space selector

- Un Space = un projet/dossier.
- Seul le Space actif est affiché dans la sidebar.
- Menu : liste des Spaces, `Add project…`, `Manage Spaces…`.
- Chaque Space a un glyphe monochrome + une couleur désaturée (exception contrôlée à l'accent
  monochrome). La couleur apparaît dans le glyphe, la ligne active et l'onglet actif, jamais
  en fond plein.

### 2.5 Footer

- Uniquement l'état de connexion local (`Local · connected` / `Offline`) avec une icône check.
- Plus de bouton Settings ni de bell ici : ils vivent dans la barre d'outils du header.

---

## 3. Tabs

- Pilules en verre, hauteur 35 px, rayon 999.
- Contenu : avatar du modèle (20 px) + glyph d'état, titre tronqué, bouton close au survol.
- **Par Space.** Changer de Space change la barre d'onglets.
- **Illimités**, avec scroll horizontal et ombres de fade aux extrémités.
- Réorganisation par drag.
- Persistés par Space au redémarrage.
- Fermer le dernier onglet affiche la **liste des chats** du Space (pas un écran vide).
- Un onglet peut être épinglé : il reste à gauche et ne se ferme pas par accident.
- `⌘T` nouveau chat, `⌘W` fermer l'onglet actif.

---

## 4. Header du chat

- Titre du chat à gauche, Space / projet en petit dessous.
- Groupe d'actions fixe en haut à droite, dans une capsule de verre :
  **bell · Studio · Git · Info · grid · plus · Settings**.
- `Settings` est à droite du `plus`. `Studio`, `Git` et `Info` sont des boutons directs, plus
  de menu « outils » pour eux.
- Le bouton `grid` ouvre le menu `More` : Full Access, Keyboard shortcuts, Onboarding.
- Le bouton `bell` affiche un dot ambre, pas un compteur. Le compteur est dans la pilule
  `Needs you` et dans l'onglet Inbox mobile.
- Pas de pill Full Access dans le header. L'état Full Access est visible dans Settings →
  Permissions et dans le menu More.
- Pas de statut, modèle ou agent : ils sont sur la ligne d'onglet / le composer / Info.

Hauteur : 52 px. Fond transparent qui devient verre au scroll. Sur mobile, le header du chat
ne garde que `bell` et `plus` ; Settings est dans la tab bar.

---

## 5. Chat

### 5.1 Colonne

- Largeur max 760 px, centrée.
- Padding horizontal 24 px desktop, 16 px mobile.
- Les messages utilisateur sont des bulles à droite, largeur max 560 px.
- Les messages de l'agent sont à plat, pleine largeur de la colonne, avec un petit label
  `Kern` et l'heure discrète.
- Aucun avatar permanent : le monogramme K apparaît une fois en début de réponse, discret.

### 5.2 Messages

- **User :** bulle en verre clair, texte, heure au survol, menu contextuel (Copy, Edit, Retry,
  Branch).
- **Agent :** texte markdown, blocs de code inline, listes, tableaux. Pas de bulle.
- **Erreur :** ligne inline avec icône, message, bouton `Retry`.
- **Streaming :** curseur fin, pas de saut de layout, auto-follow si l'utilisateur est en bas.

### 5.3 Activité des outils

Ligne résumée, cliquable, qui se déplie inline :

```
⌄ Explored 6 files · 3 searches                    12s
⌄ Edited 2 files · +42 −8                          4s
⌄ Ran 3 commands · 2 passed, 1 failed              18s
```

Déplié : liste compacte des appels, avec input/output repliés. Pas de cartes, pas de ledger,
pas de tours groupés.

### 5.4 Thinking

Bouton discret `Thinking` sur la réponse. Ouvre un disclosure inline avec le raisonnement,
en texte plus petit et plus doux. Caché par défaut.

### 5.5 Changes

Sous la réponse, un bouton :

```
Changes · 5 files · +128 −42        →
```

Ouvre Git en plein écran. Pas de diff inline, pas de Review séparé.

### 5.6 Code

- Tout inline, avec syntax highlighting, langue, bouton copier.
- Pas de fenêtre Code.
- Les diffs ne sont pas rendus dans le chat ; ils vivent dans Git.

### 5.7 Approbation

Carte inline dans le flux, au moment de la demande :

```
┌────────────────────────────────────────────────────────────┐
│  Shell · execute                              Risk: high   │
│  $ npm test                                                │
│  in ~/code/app                                             │
│                                                            │
│  [ Allow ]  [ Deny ]  [ Deny with note… ]   Full Access →  │
└────────────────────────────────────────────────────────────┘
```

- `Full Access` ouvre une feuille de confirmation et active le mode global.
- `Deny with note` déplie un champ inline.
- La carte reste dans le flux après la décision, avec l'état `Allowed` / `Denied`.

### 5.8 Queue

- Chips au-dessus du composer, max 3 visibles + `+2`.
- Clic sur une chip : menu `Edit`, `Send now`, `Move up/down`, `Steer`, `Delete`.
- `Steer` injecte le message dans le run courant si le backend le permet.
- La queue est persistée.

### 5.9 Composer

Barre flottante en verre, 760 px max, rayon 24, padding 10.

```
┌────────────────────────────────────────────────────────────────────┐
│  Ask Kern to build, fix, review…                                   │
│                                                                    │
│  [Model: GPT-5 ▾]      [+]                         [ Send ↑ ]     │
└────────────────────────────────────────────────────────────────────┘
```

- Modèle : sélecteur inline discret avec le logo du modèle, ouvre la fenêtre modèle.
- `+` : Attach file, Attach image, Agent, **Recrafter** (toggle), Studio selection, Permissions.
- Recrafter actif : chip `Recrafter · project inventory` au-dessus du composer, placeholder
  dédié, et un scan projet ajouté au prochain run.
- Entrée envoie ; Shift+Entrée ajoute une ligne.
- En cours : bouton Stop remplace Send.
- Read-only : composer désactivé, bouton `Adopt` à la place.
- Brouillon persisté par chat.

---

## 6. Attention

### 6.1 Pile de notifications

- **Par défaut : une pilule compacte** en haut à droite (`bell · 2 · Needs you`), pour ne pas couvrir le chat.
- Au clic, la pile s'ouvre : cartes en verre, empilées, persistantes, largeur 360 px.
- Par défaut : **bloquants uniquement** (approbation, question, échec).
- Actions : `Allow`, `Deny`, `Open`.
- `View all` ouvre un panneau avec les filtres `Needs you`, `Working`, `To review`, `All`.
- Dot ambre sur la bell du header (pas de compteur sur l'icône). Le compteur est dans la pilule
  `Needs you` et dans l'onglet Inbox mobile.
- La pile se referme après une action pour rendre le chat.
- Les runs terminés peuvent apparaître si l'option OS/done est activée.

### 6.2 Statut

- Avatar du modèle sur la ligne de chat et l'onglet, avec un anneau de couleur d'état.
- Glyph d'état animé : crayon (Working), cloche (Needs attention), check (Done), alerte (Failed).
- Done affiche aussi un petit `Zzz` au-dessus de l'avatar (le modèle dort).
- Libellé au survol.
- Détail dans Info.

### 6.3 Notifications OS

- Bloquants + done, configurables.
- Son optionnel.
- Badge d'app si la plateforme le permet.
- Do Not Disturb avec plage horaire.

---

## 7. Spotlight

- `⌘K` ou clic sur le champ de recherche.
- Fenêtre flottante centrée, 640 px, verre, rayon 24.
- Sections : `Chats`, `Messages`, `Files`, `Commands`, `Actions`.
- Navigation clavier, `⏎` ouvre, `Esc` ferme.
- Recherche universelle : chats, contenu des messages, fichiers, commandes et actions.
- Résultat : icône, titre, extrait, Space, raccourci.
- Pas de palette de commandes séparée : Spotlight est la recherche et l'accès rapide.

---

## 8. Studio

- Fenêtre flottante, 560×430 par défaut, redimensionnable, mémorisée par **projet/Space**, pas
  par chat.
- Si Studio est ouvert dans un chat, il reste ouvert pour tous les chats du même Space.
  Changer de Space affiche l'état Studio de ce Space ; revenir restaure l'état précédent.
- Header : `Studio`, nom du projet, `Live`, boutons select, refresh, expand, close.
- Preview iframe du vrai projet.
- Mode sélection : clic sur un élément → popover près de l'élément.
- Popover : sélecteur, note, `Attach to chat`, `Cancel`.
- Les annotations deviennent des chips dans le composer.
- **Pas d'onglet Recrafter dans Studio.** Recrafter est un mode de chat, dans le menu `+`.
- Erreur preview : carte avec HTTP status, message, `Retry`.
- Démarrage : `Start preview` auto, avec `Advanced` pour commande/port/upstream.

---

## 9. Git

- Plein écran temporaire, bouton retour vers le chat.
- Header : repo, branche, upstream, ahead/behind, fetch, pull, push, refresh.
- Sidebar : Changes, History, Branches, Pull requests, Issues, Releases.
- Changes : staged/unstaged, fichiers, diff, commit box, AI message, commit & push.
- Actions destructives : double-clic de confirmation.
- Tout le worktree.
- GitHub : statut, PR, issues, releases, token.
- Pas de lien d'attribution au tour.

---

## 10. Settings

Plein écran, sidebar de sections :

1. **General** — langue (English), comportement au lancement, token.
2. **Spaces** — liste, ajouter/renommer/retirer, Git init, instructions, couleur/icône,
   modèle/agent par défaut.
3. **Appearance** — densité, verre, mouvement, sons, taille du texte.
4. **Providers** — catalogue complet, recherche, clés, provider custom, refresh.
5. **Connection** — OpenCode Console device flow, clé API, orgs, logout.
6. **Usage** — rolling/weekly/monthly, budgets, warnings.
7. **Permissions** — Full Access global, règles, confinement.
8. **Shortcuts** — carte des raccourcis.
9. **Notifications** — OS, sons, badge, DND.
10. **About** — version, moteur, licences, diagnostics.

---

## 11. Fenêtres flottantes

- Info : modèle, agent, tokens, coût, queue, session id, dossier.
- Modèle : recherche, favoris, récents, providers, statut.
- Notifications : pile + panneau.
- Full Access : confirmation.
- Toutes : déplaçables, redimensionnables, empilables, position et taille mémorisées.
- Fermeture au clic extérieur seulement pour les popovers, pas pour les fenêtres persistantes.

---

## 12. Mobile

- Tab bar en bas : `Chats`, `Inbox`, `Spaces`, `Settings`.
- `Chats` : liste des chats du Space actif, titre + heure + point.
- `Inbox` : pile de notifications plein écran avec filtres.
- `Spaces` : liste des projets, ajout.
- `Settings` : sections simplifiées.
- Chat : plein écran, header compact, composer flottant, tabs en scroll horizontal.
- La tab bar de navigation est masquée dans un chat ; le bouton retour ramène à la liste.
- Pas de Studio ni de Git.
- Recherche : Spotlight plein écran.
- Les fenêtres flottantes deviennent des sheets plein écran si nécessaire (Info, modèle).

---

## 13. États

| État | Traitement |
|---|---|
| Aucun projet | Chat vide + project picker ouvert + bouton `Add project`. |
| Aucun provider | Bandeau inline dans le chat avec `Connect a provider`. |
| Aucun chat | Liste vide avec `New chat`. |
| Chat vide | Composer centré, placeholder, rien d'autre. |
| Session importée | Composer désactivé + `Adopt`. |
| Git absent | Écran Git avec `Initialize repository`. |
| Preview indisponible | Carte d'erreur Studio avec `Retry`. |
| Serveur offline | Bandeau inline + reconnexion automatique, pas de plein écran. |
| Erreur provider | Ligne inline dans le message + `Retry`. |
| Recherche vide | `No results` avec suggestions. |
| Chargement | Skeleton discret, pas de spinner plein écran. |

---

## 14. Clavier

Minimal macOS :

| Raccourci | Action |
|---|---|
| `⌘N` | Nouveau chat |
| `⌘T` | Nouvel onglet |
| `⌘W` | Fermer l'onglet |
| `⌘,` | Settings |
| `⌘K` | Spotlight |
| `⌘F` | Recherche dans le chat |
| `⏎` | Envoyer |
| `⇧⏎` | Nouvelle ligne |
| `Esc` | Fermer l'overlay |
| `⌘↩` | Envoyer sans fermer le composer (option) |

Les approbations sont cliquables mais pas encore mappées à `Y`/`N` dans le minimal.

---

## 15. Persistance

- Space actif, chat actif, onglets par Space.
- Brouillon par chat.
- Position de scroll par chat.
- Taille et position des fenêtres flottantes.
- Taille de la sidebar.
- Filtres de notifications.
- Dernière section Settings.
- Modèle par défaut par Space.

---

## 16. Performance

- Virtualisation de la timeline.
- Streaming incrémental, pas de refetch complet.
- Markdown et highlighting à la demande.
- Images et previews lazy.
- Pas de blur sur plus de 3 couches simultanées.
- Les fenêtres flottantes inactives réduisent leur blur.
