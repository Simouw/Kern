# 04 — Components

Chaque composant est décrit par son anatomie, ses états et son comportement. Les valeurs
visuelles viennent de [03 — Visual system](03-visual-system.md).

---

## 1. Shell

### Sidebar

- **Anatomie :** Space selector, search, sort switch, chat groups, footer.
- **Largeur :** 280 px desktop, 260 px laptop, tiroir < 820 px.
- **Fond :** verre chrome sur `--bg-sidebar`.
- **États :** default, scrolled (hairline en haut), collapsed (72 px, glyphes seulement).
- **Comportement :** clic sur un chat ouvre un onglet ; clic droit ouvre le menu.

### Sort switch

- **Anatomie :** label `Sort`, deux segments `Date` (horloge) et `Project` (dossier).
- **Forme :** segmented control 24 px, fond inset, rayon 9.
- **États :** actif (fond clair, texte primary), hover, focus.
- **Comportement :** bascule instantanément les groupes ; persisté dans `localStorage`.
- **Mode Date :** Space actif, `Pinned` + groupes temporels.
- **Mode Project :** tous les projets avec chats, header projet, pinned en premier.

### Project group header

- **Anatomie :** glyphe du Space, nom, count de chats.
- **Forme :** row 30 px, label uppercase 10,5 px, glyph 22 px.
- **État actif :** texte primary, glyph coloré.
- **Comportement :** purement informatif ; le Space selector reste la navigation.

### Tabs

- **Anatomie :** avatar modèle 20 px + glyph d'état, titre, close.
- **Forme :** pilule, 35 px, verre, rayon 999.
- **États :** default, hover, active (fond `--bg-active`, texte primary), dragging, pinned.
- **Comportement :** scroll horizontal, drag reorder, close, `⌘W`, `⌘T`.
- **Overflow :** fade sur les bords, pas de menu caché.

### Header

- **Anatomie :** titre, Space, capsule d'actions (bell, Studio, Git, Info, grid, plus, Settings).
- **Hauteur :** 52 px.
- **Fond :** transparent, puis verre au scroll.
- **Règle :** Settings est à droite de plus ; pas de pill Full Access dans le header.
- **Comportement :** titre renommable, Space cliquable, bell ouvre la pile.

---

## 2. Chat

### User bubble

- **Anatomie :** texte, heure au survol, menu contextuel.
- **Forme :** rayon 20, fond verre clair, largeur max 560.
- **Alignement :** droite.
- **Actions :** Copy, Edit, Retry, Branch.

### Agent message

- **Anatomie :** label `Kern` + heure, markdown, blocs de code, tool lines, changes, actions.
- **Forme :** plat, pas de bulle, pleine largeur de la colonne.
- **Actions :** Copy, Retry, Branch.
- **Streaming :** curseur, auto-follow.

### Tool summary line

- **Anatomie :** chevron, icône, label, durée, statut.
- **Exemples :** `Explored 6 files · 3 searches`, `Edited 2 files · +42 −8`,
  `Ran 3 commands · 2 passed, 1 failed`.
- **États :** collapsed, expanded, running, failed.
- **Comportement :** clic déplie inline une liste compacte d'appels avec output replié.

### Thinking

- **Anatomie :** bouton `Thinking` avec icône, durée.
- **Comportement :** disclosure inline, texte plus petit, scroll si long.
- **État :** caché par défaut.

### Code block

- **Anatomie :** langue, bouton copier, code.
- **Forme :** fond `--bg-inset`, rayon 12, padding 12, mono 13/20.
- **États :** default, hover, copied.
- **Highlighting :** oui, thème sombre monochrome + accents discrets.

### Changes button

- **Anatomie :** icône diff, `Changes`, nombre de fichiers, `+add`, `−del`, chevron.
- **Forme :** ligne cliquable, pas un gros bouton.
- **Comportement :** ouvre Git plein écran.

### Approval card

- **Anatomie :** header (outil + risque), commande/chemin, contexte, actions.
- **Actions :** Allow, Deny, Deny with note, Full Access.
- **États :** pending, allowed, denied, expired.
- **Forme :** carte inline, bordure d'attention, fond `--bg-elevated`.
- **Minimal :** pas de JSON, pas de diff, pas de cwd sauf si utile.

### Queue chip

- **Anatomie :** texte tronqué, compteur, menu.
- **Forme :** pilule, 28 px, verre.
- **Actions :** Edit, Send now, Move up/down, Steer, Delete.
- **Overflow :** 3 chips + `+N`.

### Composer

- **Anatomie :** textarea, modèle inline, `+`, Send/Stop.
- **Forme :** barre flottante, verre, rayon 24, 760 px max.
- **États :** default, focus, typing, busy, disabled, read-only.
- **Comportement :** auto-grow jusqu'à 200 px, Entrée envoie, Shift+Entrée nouvelle ligne,
  brouillon persisté.
- **Menu + :** Attach file, Attach image, Agent, **Recrafter** (toggle), Studio selection,
  Permissions.
- **Recrafter actif :** chip `Recrafter · project inventory` au-dessus du composer, placeholder
  dédié, scan projet ajouté au prochain run.

### Model selector

- **Anatomie :** logo du modèle + nom + chevron.
- **Forme :** texte discret, pas un bouton lourd.
- **Comportement :** ouvre la fenêtre modèle.

### Model row

- **Anatomie :** logo provider + logo modèle en badge, nom, provider, contexte, tags, check.
- **Forme :** ligne 48 px, logo stack 30 px, rayon 9.
- **Comportement :** sélectionne le modèle ; les modèles non configurés sont désactivés.
- **Couleurs :** logos en couleur de marque dans le picker/catalogue, monochromes dans le chrome.

### Model picker

- **Anatomie :** recherche, `Favorites`, `Recent`, `More models`, footer.
- **Forme :** fenêtre flottante 460×560.
- **Footer :** bouton sticky `Browse all models & providers` + count.

### Model catalog

- **Anatomie :** sidebar providers, recherche, groupes provider, model rows, `Add provider`.
- **Forme :** plein écran, header verre.
- **Comportement :** filtrer par provider, sélectionner un modèle, gérer un provider.
- **Statut :** check sur les providers connectés.

---

## 3. Attention

### Notification card

- **Anatomie :** icône, titre, détail, Space, âge, actions.
- **Forme :** carte en verre, 360 px, rayon 20.
- **Actions :** Allow, Deny, Open.
- **États :** pending, resolved, dismissed.
- **Persistence :** reste jusqu'à action.

### Notification pill

- **Anatomie :** bell, compteur, `Needs you`.
- **Forme :** pilule en verre, 34 px, top-right sous le header.
- **Comportement :** clic ouvre la pile ; masquée sur mobile (le badge de l'onglet Inbox suffit).

### Notification stack

- **Anatomie :** 3 cartes max visibles, compteur, `View all`, close.
- **Position :** top-right, sous le header.
- **Animation :** drop-in spring, stagger 60 ms.
- **Comportement :** `View all` ouvre un panneau avec filtres ; la pile se referme après une action.

### Badge

- **Header bell :** dot ambre 7 px, sans chiffre.
- **Notification pill :** count 18 px, cercle ambre, texte sombre.
- **Mobile tab bar :** count 15 px sur l'onglet Inbox.
- **Comportement :** pas de badge numérique sur la bell du header.

### Model avatar + state glyph

- **Avatar :** logo exact du modèle, 30 px sidebar, 20 px onglet, rayon 9/6, fond verre.
- **Anneau :** Working bleu, Attention ambre, Done vert, Failed rouge.
- **Overlay :** crayon (Working), cloche (Attention), check compact (Done tab), Zzz (Done sidebar),
  alerte (Failed).
- **Glyph de ligne :** icône 13 px dans une pastille 20 px, à droite du titre.
- **Animations :** one-shot au changement d'état — crayon 560 ms, cloche 720 ms, check pop 320 ms,
  Zzz 820 ms, alerte shake 420 ms. Seul le chat actif en Working a un `breathe` continu très léger
  sur le crayon. Pas de ring rotatif.
- **Accessibilité :** `aria-label` avec état + modèle ; toutes les animations d'état sont coupées
  en reduced motion.

---

## 4. Spotlight

- **Anatomie :** champ, sections, rows, footer.
- **Forme :** fenêtre centrée 640 px, verre sheet, rayon 24.
- **Sections :** Chats, Messages, Files, Commands, Actions.
- **Row :** icône, titre, extrait, Space, raccourci.
- **Comportement :** flèches, Entrée, Esc, clic extérieur.
- **État vide :** `No results` + suggestions.

---

## 5. Studio

### Floating preview

- **Anatomie :** header (Studio, nom du projet, Live, select, refresh, expand, close), iframe, hint.
- **Forme :** fenêtre flottante 560×430, verre flottant, rayon 20.
- **Comportement :** drag, resize, **mémoire par projet/Space**, z-order. Rester ouvert pour tous
  les chats du même Space ; suivre l'état du Space quand on en change.
- **États :** starting, live, error, stopped.

### Annotation popover

- **Anatomie :** sélecteur, champ note, Attach, Cancel.
- **Position :** près de l'élément sélectionné, clamp dans la fenêtre.
- **Comportement :** Entrée attache, Esc ferme.

### Recrafter mode

- **Anatomie :** toggle dans le menu +, chip au-dessus du composer, scan projet dans le run.
- **Forme :** chip pilule, icône scan-search, label `Recrafter`, sous-label `project inventory`.
- **Comportement :** mode togglable, pas un onglet Studio. Inventaire en lecture seule du projet
  ou du site.

---

## 6. Git

### Git header

- **Anatomie :** back, repo, branche, upstream, ahead/behind, fetch, pull, push, refresh.
- **Forme :** 56 px, hairline.

### Git sidebar

- **Sections :** Changes, History, Branches, Pull requests, Issues, Releases.
- **État actif :** fond `--bg-active`, texte primary.

### File row

- **Anatomie :** code statut, chemin, +/−, actions stage/unstage/discard.
- **Forme :** 36 px, hover, actif.
- **Comportement :** clic ouvre le diff.

### Diff

- **Anatomie :** header fichier, lignes, couleurs add/del, hunk.
- **Forme :** fond inset, mono 13/20.
- **Comportement :** scroll horizontal, copier.

### Commit box

- **Anatomie :** textarea, AI message, Commit, Commit & push.
- **Forme :** carte, rayon 16.
- **États :** idle, generating, committing, success, error.

### Destructive action

- **Comportement :** double-clic de confirmation. Le bouton affiche `Click again to confirm`
  pendant 3 s.

---

## 7. Settings

### Settings sidebar

- **Sections :** General, Spaces, Appearance, Providers, Connection, Usage, Permissions,
  Shortcuts, Notifications, About.
- **Forme :** 240 px, verre chrome, rows 36 px.

### Settings block

- **Anatomie :** titre, description, rows.
- **Forme :** carte transparente, hairline entre rows.
- **Rows :** label, hint, contrôle à droite.

### Control row

- **Contrôles :** toggle, select, input, segmented, button, slider.
- **Comportement :** sauvegarde immédiate, toast discret.

---

## 8. Overlays

### Floating window

- **Anatomie :** header drag, contenu, resize handle.
- **Forme :** verre flottant, rayon 20, ombre float.
- **Comportement :** drag, resize, z-order, mémoire, close.
- **Z-index :** notifications > floating windows > chat.

### Sheet

- **Anatomie :** backdrop, panel, header, contenu.
- **Forme :** verre sheet, rayon 28 en haut, plein largeur mobile.
- **Comportement :** slide up spring, Esc, clic backdrop.

### Confirmation dialog

- **Anatomie :** titre, message, actions.
- **Forme :** petite fenêtre 420 px, verre flottant.
- **Tone :** danger pour destructif, primary pour le reste.
- **Full Access :** titre `Turn on Full Access?`, warning, `Cancel`, `Turn on`.

### Toast

- **Anatomie :** icône, message, action, close.
- **Forme :** pilule en verre, bas centre, 360 px max.
- **Durée :** 3 s, pause au hover, pas de toast pour chaque événement.

---

## 9. Empty states

- **Aucun chat :** monogramme discret, `No chats yet`, `New chat`.
- **Chat vide :** composer centré, placeholder `Ask Kern to build, fix, review…`.
- **Aucun projet :** project picker ouvert.
- **Aucun provider :** bandeau inline `Connect a provider`.
- **Recherche vide :** `No results`, suggestions.
- **Git absent :** `Not a repository`, `Initialize repository`.
- **Preview error :** carte avec statut HTTP, message, `Retry`.

---

## 10. Icon button

- **Forme :** 32 px, rayon 10, icône 18.
- **États :** default, hover (`--bg-hover`), active (`--bg-active`), disabled (40 %).
- **Accessibilité :** `aria-label` obligatoire.

## 11. Button

- **Variantes :** primary (blanc), secondary (verre), ghost (transparent), danger.
- **Hauteurs :** 28 / 32 / 36 / 44.
- **Forme :** rayon 12, texte 13/500.
- **États :** default, hover, pressed (scale 0.98), disabled, loading.

## 12. Input

- **Forme :** fond inset, bordure soft, rayon 12, hauteur 36.
- **États :** default, focus (bordure highlight), error (bordure danger), disabled.
- **Label :** au-dessus, 12/500, secondaire.

## 13. Toggle

- **Forme :** 44×26, rayon 999, knob 22.
- **États :** off, on (accent blanc), disabled.
- **Comportement :** sauvegarde immédiate, feedback sonore optionnel.

## 14. Segmented control

- **Forme :** fond inset, rayon 10, segment actif en verre clair.
- **Usage :** filtres, densité, mode.
- **Comportement :** indicateur qui glisse.

## 15. Badge

- **Forme :** pilule, 20 px, texte 11/600.
- **Tones :** neutral, attention, danger, success, info.
- **Usage :** statut, compteur, label.

## 16. Space glyph

- **Forme :** squircle 24 px, glyphe monochrome, couleur du Space en accent.
- **Usage :** Space selector, ligne de chat, onglet.
- **Comportement :** jamais en fond plein.

## 17. Monogram

- **Forme :** K découpé, monochrome, fond squircle glass.
- **Tailles :** 20 (inline), 32 (header), 64 (empty state), 128 (app icon).
- **Découpes proposées :** diagonale fine, cran, deux chevrons, barre curseur.
