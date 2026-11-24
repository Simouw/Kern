# 03 — Visual system

## 1. Intention

Une app Apple-like, mais pas une imitation d'iOS. Le langage est **monochrome, sombre,
minéral** : des gris profonds, du verre fumé, une typographie néo-grotesque précise, des
squircles, des ressorts. La couleur est rare et toujours fonctionnelle : états, Space, données.

Trois mots : **calme, dense, tactile.**

---

## 2. Palette

### 2.1 Surfaces

| Token | Valeur | Usage |
|---|---|---|
| `--bg-canvas` | `#08090B` | Fond derrière les couches |
| `--bg-sidebar` | `#0E1014` | Sidebar solide (sous le verre) |
| `--bg-surface` | `#13161B` | Surface de contenu |
| `--bg-elevated` | `#191D23` | Cartes, lignes surélevées |
| `--bg-hover` | `#20252D` | Hover |
| `--bg-active` | `#272D36` | Actif / sélection |
| `--bg-inset` | `#060709` | Zones creuses, code, inputs |

Pas de noir pur `#000` : les gris profonds évitent le contraste dur et gardent de la matière.

### 2.2 Texte

| Token | Valeur | Usage |
|---|---|---|
| `--text-primary` | `#F5F5F7` | Titres, corps |
| `--text-secondary` | `#A1A1A6` | Métadonnées, labels |
| `--text-tertiary` | `#6E6E73` | Placeholder, hints |
| `--text-quaternary` | `#48484A` | Désactivé |
| `--text-inverse` | `#08090B` | Sur accent clair |

### 2.3 Bordures

| Token | Valeur |
|---|---|
| `--border-faint` | `rgba(255,255,255,0.06)` |
| `--border-soft` | `rgba(255,255,255,0.10)` |
| `--border-strong` | `rgba(255,255,255,0.16)` |
| `--border-highlight` | `rgba(255,255,255,0.22)` |

### 2.4 Accent

L'accent est **monochrome** : le blanc cassé `#F5F5F7`. Les boutons primaires sont blancs,
le texte dessus est presque noir. Aucune couleur de marque.

```
--accent: #F5F5F7;
--accent-hover: #FFFFFF;
--on-accent: #08090B;
```

Les logos de marque peuvent être en couleur dans le model picker et le catalogue : c'est du
contenu de marque, pas une couleur d'accent. Dans le chrome (sidebar, onglets, toolbar), ils
sont monochromes.

### 2.5 États

Couleurs iOS désaturées, jamais fluorescentes :

| État | Valeur | Usage |
|---|---|---|
| `--state-working` | `#7AA7D9` | Working |
| `--state-attention` | `#E0B15C` | Needs approval / answer |
| `--state-danger` | `#E07A72` | Failed / destructive |
| `--state-success` | `#74C69D` | Done / passed |
| `--state-neutral` | `#8E8E93` | Idle / reviewed |

Les points de statut font 6 px. Les badges utilisent un fond à 12 % de la couleur et un texte
à 80 %.

### 2.6 Couleurs de Space

Exception contrôlée au monochrome : six teintes désaturées, utilisées uniquement pour le
glyphe, la ligne active et l'onglet actif.

| Nom | Valeur |
|---|---|
| blue | `#7A9CC6` |
| teal | `#74B3A8` |
| violet | `#A08CC6` |
| amber | `#C6A472` |
| rose | `#C68C9C` |
| green | `#8FBF8A` |

Jamais en fond plein, jamais en texte long, jamais en gradient.

---

## 3. Typographie

### 3.1 Famille

**Instrument Sans** (OFL), base de la typo custom. Les letterforms seront légèrement
customisées plus tard (terminaisons, `a`, `g`, `K`). Pour le prototype, on utilise la variable
font officielle.

Fallback : `-apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif`.
Mono : **JetBrains Mono** pour le code.

### 3.2 Échelle

| Token | Taille / ligne | Poids | Usage |
|---|---|---|---|
| `--type-display` | 34 / 40 | 600 | Écrans d'accueil, titres rares |
| `--type-title` | 24 / 30 | 600 | Titre de Settings, Git |
| `--type-headline` | 17 / 22 | 600 | Titre de chat, sections |
| `--type-body` | 14 / 22 | 400 | Corps, messages |
| `--type-body-strong` | 14 / 22 | 550 | Emphase |
| `--type-callout` | 13 / 19 | 400 | Métadonnées, lignes d'outils |
| `--type-caption` | 12 / 16 | 500 | Labels, badges |
| `--type-micro` | 11 / 14 | 550 | Uppercase labels, tracking 0.04em |
| `--type-mono` | 13 / 20 | 400 | Code |

### 3.3 Règles

- Tracking négatif sur les grandes tailles : `-0.02em` display, `-0.01em` titres.
- Pas d'italique sauf raisonnement.
- Pas d'uppercase partout : uniquement les micro-labels.
- Les nombres sont tabulaires dans Info, Usage, Git.
- Largeur de lecture : 65–75 caractères.

---

## 4. Espacement

Grille de 4 px :

`4 · 8 · 12 · 16 · 20 · 24 · 32 · 40 · 48 · 64`

- Padding de la sidebar : 12 px.
- Padding de la colonne de chat : 24 px (desktop), 16 px (mobile).
- Gap entre messages : 28 px.
- Gap entre sections : 32 px.
- Hauteur de ligne de chat : 44 px.
- Hauteur de contrôle : 32 px (sm), 36 px (md), 44 px (touch).

---

## 5. Rayons

Squircles iOS, pas des coins arrondis uniformes.

| Token | Valeur | Usage |
|---|---|---|
| `--radius-xs` | 8 px | Badges, petits contrôles |
| `--radius-sm` | 12 px | Inputs, boutons |
| `--radius-md` | 16 px | Cartes |
| `--radius-lg` | 20 px | Fenêtres flottantes |
| `--radius-xl` | 24 px | Composer, sheets |
| `--radius-2xl` | 28 px | Grandes feuilles |
| `--radius-pill` | 999 px | Pills, tabs, badges |

Pour les squircles réels : `border-radius` + masque SVG ou `corner-shape: squircle` quand
supporté. L'icône d'app utilise un masque squircle 28 px.

---

## 6. Verre

Trois matériaux, jamais plus de trois couches de blur simultanées.

### 6.1 Chrome

Sidebar, header au scroll, tab bar.

```
background: rgba(14,16,20,0.62);
backdrop-filter: blur(40px) saturate(180%);
border: 1px solid rgba(255,255,255,0.10);
box-shadow: inset 0 1px 0 rgba(255,255,255,0.06);
```

### 6.2 Flottant

Fenêtres Studio, Info, modèle, notifications.

```
background: rgba(20,24,30,0.72);
backdrop-filter: blur(32px) saturate(170%);
border: 1px solid rgba(255,255,255,0.12);
box-shadow:
  0 24px 80px rgba(0,0,0,0.55),
  0 2px 8px rgba(0,0,0,0.35),
  inset 0 1px 0 rgba(255,255,255,0.08);
```

### 6.3 Feuille

Settings, Git, sheets plein écran.

```
background: rgba(12,14,18,0.82);
backdrop-filter: blur(48px) saturate(190%);
border: 1px solid rgba(255,255,255,0.08);
box-shadow: 0 40px 120px rgba(0,0,0,0.65);
```

### 6.4 Règles

- Le verre ne traverse jamais du texte de message ou du code.
- Pas de blur sur les surfaces de contenu.
- Réduire l'intensité quand la fenêtre perd le focus.
- `prefers-reduced-transparency` : remplacer par des surfaces solides.

---

## 7. Profondeur

| Token | Valeur |
|---|---|
| `--shadow-card` | `0 12px 32px rgba(0,0,0,0.35)` |
| `--shadow-float` | `0 24px 80px rgba(0,0,0,0.55), 0 2px 8px rgba(0,0,0,0.35)` |
| `--shadow-sheet` | `0 40px 120px rgba(0,0,0,0.65)` |
| `--shadow-inset` | `inset 0 1px 0 rgba(255,255,255,0.06)` |

Pas d'ombre sur les éléments plats. Pas de glow.

---

## 8. Icônes

### 8.1 Icônes d'interface

- **Lucide** (ISC), grille 24 px, stroke 1.8 px, caps et joins arrondis.
- Tailles : 13, 15, 17, 18, 20 px.
- Couleur héritée du texte.
- Pas de remplissage sauf états actifs.
- Le set couvre : chat, plus, search, bell, settings, folder, git-branch, sparkles, arrow,
  chevron, close, pin, archive, trash, check, alert, shield, clock, play, stop, refresh,
  target, columns, expand, minimize, code, file, diff, terminal, cpu, paperclip, image,
  pencil, copy, retry, external, lock, globe, command, grid, list, inbox, filter, volume,
  eye, zap, layers, database, key, wallet, gauge, keyboard, panel, moon, sun, info, scan…
- Fichier `icons.js` généré depuis `lucide-static` (ISC), avec les paths officiels.
- Les icônes de Space restent un glyphe monochrome custom dans un squircle de 24 px.

### 8.2 Logos de marque

- **Logos exacts** des providers et des modèles, pas de redessin approximatif.
- Source : `@lobehub/icons-static-svg` (MIT) — OpenAI, Anthropic, Claude, Gemini, Google,
  DeepSeek, Groq, Mistral, xAI, OpenRouter, NVIDIA, Qwen, Kimi/Moonshot, Meta, Alibaba,
  OpenCode.
- **Chrome** : logos monochromes (`currentColor`) dans les avatars de chat et les onglets.
- **Picker / catalogue / Settings → Providers** : logos en couleur de marque.
- Provider logo en badge 9 px sur le logo modèle 18 px dans les rows.
- Les marques restent la propriété de leurs détenteurs ; usage d'identification uniquement.
  Vérifier les guidelines de marque avant publication.

### 8.3 Avatars d'état

- Avatar 30 px sidebar, 20 px onglet : fond verre, logo modèle exact.
- Anneau d'état : Working bleu, Attention ambre, Done vert, Failed rouge.
- Overlay : crayon (Working), cloche (Attention), check (Done compact), Zzz (Done sidebar),
  alerte (Failed).
- Glyph de ligne 13 px dans une pastille 20 px à droite du titre, pour une lecture immédiate.
- Pas de point de couleur seul : l'état est toujours doublé par une icône et un libellé
  accessible.

---

## 9. Mouvement

### 9.1 Courbes

| Token | Courbe | Usage |
|---|---|---|
| `--spring-sheet` | `cubic-bezier(0.32, 0.72, 0, 1)` | Feuilles, fenêtres |
| `--spring-soft` | `cubic-bezier(0.22, 1, 0.36, 1)` | Apparitions |
| `--spring-bounce` | `cubic-bezier(0.34, 1.56, 0.64, 1)` | Pression, notifications |
| `--ease-standard` | `cubic-bezier(0.2, 0.8, 0.2, 1)` | Hover, couleurs |

### 9.2 Durées

| Durée | Usage |
|---|---|
| 120 ms | Press, hover, couleur |
| 180 ms | Message, fade, tool disclosure |
| 280 ms | Tab morph, changement de section |
| 420 ms | Feuille, fenêtre flottante, notification |
| 600 ms | Transition plein écran exceptionnelle |

### 9.3 Cas

- **Press :** scale 0.97, 120 ms.
- **Tab switch :** crossfade 180 ms + indicateur qui glisse en 280 ms.
- **Sheet :** translateY 100% → 0, spring-sheet, 420 ms; backdrop fade 180 ms.
- **Notification :** drop-in depuis le haut, spring-bounce, stagger 60 ms.
- **Message :** fade + translateY 4 px, 180 ms.
- **Streaming :** curseur pulse 1 s, pas de layout shift.
- **Sidebar collapse :** width 280 → 72, spring-soft, 280 ms.
- **Working :** crayon one-shot 560 ms au changement d'état. Pour le chat actif uniquement,
  un `breathe` très léger sur le crayon (1.8 s, opacité 0.62 → 1, rotation −3° → 3°).
- **Needs attention :** cloche one-shot 720 ms au changement d'état, puis badge statique.
- **Done :** check pop 320 ms + `Zzz` one-shot 820 ms, puis `Zzz` statique à 55 %.
- **Failed :** shake 420 ms au changement d'état, puis badge statique.
- **Aucun ring rotatif** : le cercle conique a été supprimé.
- **Une seule animation continue** : le crayon du chat actif en Working.
- **Reduced motion :** aucune animation d'état ; opacity seulement, 120 ms, pas de translation.

### 9.4 Audit motion des statuts

Le cercle conique qui tournait autour de l'avatar Working a été retiré. Ce n'était pas une
animation de symbole Apple mais un **spinner custom** : rotation infinie, `mask-composite`
fragile, bruit visuel sur chaque ligne, et confusion avec un indicateur de progression.

La nouvelle règle suit `motion.md` et `sf-symbols.md` :

- **One-shot au changement d'état**, pas de boucle permanente : le feedback accompagne un
  événement, il ne tourne pas sans fin.
- **Une seule animation continue** : le crayon du chat actif en Working, pour dire « ça
  travaille maintenant ». Les autres chats Working gardent un badge statique bleu.
- **Anneau statique** de 1 px pour la couleur d'état, jamais animé.
- **Zzz statique** pour les chats Done, animé une fois au passage à Done.
- **Cloche** animée une fois à l'arrivée de l'attention, puis statique.
- **Reduced Motion** coupe toutes les animations d'état.

Références : `motion.md › Best practices` (« brevity and precision »), `sf-symbols.md ›
Animations` (Pulse, Breathe, Wiggle, Rotate ; « apply symbol animations judiciously »),
`progress-indicators.md › Best practices` (un spinner est pour une opération, pas pour un
avatar), `accessibility.md` (réduire les animations répétitives).

---

## 10. Sons

Inspirés d'Apple, très courts, jamais de boucle.

| Événement | Son | Durée |
|---|---|---|
| Send | blip montant doux, 520→660 Hz | 90 ms |
| Receive | deux notes douces, 440 + 660 Hz | 140 ms |
| Approval | cloche discrète, 880 Hz | 180 ms |
| Success | note haute, 1046 Hz | 120 ms |
| Error | thud bas, 180 Hz | 160 ms |

- Volume par défaut : 25 %.
- Désactivable par événement.
- Synthèse Web Audio (pas d'asset) ou pack custom plus tard.
- Jamais de son pour le streaming ou le scroll.

---

## 11. Copy

### 11.1 Ton

Minimal, confiant, humain. Pas de jargon inutile, pas d'exclamation, pas de majuscules
partout. Les labels font 1 à 3 mots.

### 11.2 Exemples

| Contexte | Copy |
|---|---|
| Nouveau chat | `New chat` |
| Projet | `Add project` |
| Provider | `Connect a provider` |
| Statut | `Working`, `Needs approval`, `Done`, `Failed` |
| Approbation | `Allow`, `Deny`, `Deny with note` |
| Full access | `Full Access` |
| Queue | `Queued` |
| Vide | `No chats yet` |
| Erreur | `Something went wrong.` + `Retry` |
| Studio | `Start preview` |
| Git | `Commit`, `Push`, `Pull` |

### 11.3 Interdits

- `Please`, `Sorry`, `Oops`.
- `Are you sure?` sans contexte.
- `Click here`.
- Les points d'exclamation.
- Les messages qui expliquent l'évidence.

---

## 12. Accessibilité (bases)

- Contraste texte principal ≥ 7:1, secondaire ≥ 4.5:1.
- Focus visible : outline 2 px blanc 60 %, offset 2 px.
- Cibles tactiles ≥ 44 px sur mobile.
- `prefers-reduced-motion` et `prefers-reduced-transparency`.
- Tous les boutons icône ont un `aria-label`.
- Le streaming n'est pas une région `aria-live` globale.
- Les couleurs d'état sont doublées par une icône ou un libellé.

---

## 13. Responsive

| Breakpoint | Comportement |
|---|---|
| ≥ 1280 px | Sidebar 280, chat 760, notifications 360, Studio flottant. |
| 1024–1279 px | Sidebar 260, chat fluide, Studio flottant plus petit. |
| 820–1023 px | Sidebar 240, notifications en overlay, Studio en sheet. |
| 640–819 px | Sidebar en tiroir, tabs scroll, header compact. |
| < 640 px | Mobile : tab bar, chat plein écran, sheets. |

---

## 14. Do / Don't

### Do

- Utiliser le verre pour séparer les couches, pas pour décorer.
- Garder une seule action primaire par écran.
- Laisser respirer les messages.
- Utiliser les couleurs d'état avec parcimonie.
- Animer les transitions qui expliquent un changement d'état.

### Don't

- Empiler plus de trois couches de blur.
- Mettre du verre derrière du code.
- Utiliser 10 px pour du texte de lecture.
- Répéter la même action dans le header, la sidebar et le menu.
- Ajouter une animation qui n'a pas de fonction.
- Utiliser une couleur de Space comme fond plein.
