# 07 — Open questions

Ce qui reste ouvert après les huit rounds de décisions.

---

## 1. Marque

| Question | Statut |
|---|---|
| **Kern** est-il disponible juridiquement ? | À vérifier (marque, domaine, npm, GitHub). |
| Trois pistes de monogramme K | À produire : diagonale fine, cran, deux chevrons. |
| Customisation d'Instrument Sans | À définir : `a`, `g`, `K`, terminaisons, chiffres. |
| Wordmark | À définir : `Kern` en 600, tracking -0.03em, ou un dessin custom. |
| Icône d'app | K dans un squircle de verre, ou K seul. À tester en 16/32/128 px. |

---

## 2. Produit

| Question | Statut |
|---|---|
| Ordre onboarding | Provider → projet → chat (choisi), mais skippable. |
| Que se passe-t-il si on skip le provider ? | Chat vide + bandeau `Connect a provider`, ou app bloquée ? Proposition : chat vide + bandeau. |
| Full Access : audit log ? | Recommandé côté serveur, pas encore spécifié. |
| Full Access : badge permanent ? | **Résolu** : retiré du header. État visible dans Settings → Permissions et dans le menu More. |
| Barre d'outils directe | **Résolu** : bell, Studio, Git, Info, grid, plus, Settings. À tester en 1024 et 820 px ; prévoir un overflow système si nécessaire. |
| Tri sidebar | **Résolu** : switch Date / Project. Date = Space actif + groupes temporels ; Project = tous les projets avec chats. Persisté. À valider sur 20+ projets. |
| Sessions importées | Composer désactivé + Adopt. Où afficher le badge `Imported` ? |
| Duplicate / Export | Backend à faire. Formats : Markdown, JSON ? |
| Suppression de chat | Confirmation ou undo toast ? Proposition : confirmation + undo. |
| Archives | Section séparée ou filtre ? Proposition : filtre dans la sidebar. |
| Favoris / Pinned | Une seule notion ou deux ? Proposition : `Pinned` uniquement. |
| Couleur de Space | Six teintes désaturées. Palette à valider sur captures. |
| Instructions projet | Backend à faire. Format : markdown libre. |
| Modèle par défaut du Space | Backend à faire. |

---

## 3. Chat

| Question | Statut |
|---|---|
| Retry / Edit / Branch | Backend à faire. Priorité ? |
| Attach file / image | Backend à faire. Priorité ? |
| Queue Edit / Reorder / Steer | Backend à faire. Priorité ? |
| Streaming | Curseur + chunks. Vitesse de simulation à régler. |
| Markdown | Support complet (tableaux, listes, links) ou minimal ? Proposition : complet. |
| Syntax highlighting | Thème monochrome + accents discrets. Bibliothèque à choisir (Shiki, Prism, highlight.js). |
| Longues conversations | Virtualisation. Seuil : 200 messages ? |
| Recherche dans le chat | `⌘F` avec highlights. À implémenter. |
| Sons | Synthèse Web Audio. 5 sons. À valider à l'oreille. |
| Haptics | Plus tard (GPUI/mobile natif). |
| Statuts animés | **Corrigé** : ring rotatif supprimé ; animations one-shot au changement d'état ; seul le chat actif en Working garde un `breathe` léger. À tester avec 20+ sessions actives. |

---

## 4. Outils

| Question | Statut |
|---|---|
| Studio | **Résolu** : flottant 560×430, unique par projet/Space, conservé entre les chats du même Space. |
| Studio sur mobile | Pas disponible. |
| Recrafter | **Résolu** : mode togglable dans le menu +, pas un onglet Studio. |
| Modèles | **Résolu** : favoris d'abord, footer `Browse all models & providers`, catalogue provider/model avec logos exacts. |
| Catalogue | Afficher tous les providers (avec check connecté) ou seulement les providers souscrits ? Proposition : tous, avec check. |
| Git | Client complet. Sections à valider. |
| Git destructive | Double-clic. À valider. |
| Git AI message | Garder le bouton `AI message` ? Proposition : oui, dans la commit box. |
| GitHub | PR/issues/releases. Garder tel quel ? |
| Settings | 10 sections. À valider. |
| Providers | Catalogue complet + recherche. À valider. |
| Connection | Device flow + clé API. QR code ? Proposition : QR optionnel. |
| Usage | Trois jauges. Où les afficher ? Settings + Info ? |

---

## 5. Technique

| Question | Statut |
|---|---|
| Framework UI | Rester en SolidJS ou migrer ? Proposition : rester en SolidJS pour la v1. |
| CSS | CSS modules, vanilla, Tailwind ? Proposition : CSS custom properties + CSS modules. |
| Glass performance | Limiter à 3 couches. Tester sur WebKit/Linux. |
| Fonts | Instrument Sans OFL, à embarquer. Vérifier la licence. |
| Icônes UI | **Résolu** : Lucide (`lucide-static`, ISC), stroke 1.8, 24 px grid. |
| Logos de marque | **Résolu** : LobeHub (`@lobehub/icons-static-svg`, MIT). Vérifier les guidelines/trademarks avant publication. |
| Assets de production | Utiliser les assets officiels des marques si leurs guidelines l'exigent ; conserver les notices ISC/MIT. |
| Tauri | Fenêtre frameless, traffic lights au survol, plugins notification/dialog. |
| GPUI | Portage après validation web. Le design system doit être portable en tokens. |
| Tests visuels | Playwright screenshots sur 1440, 1280, 1024, 390. |
| Accessibilité | Bases : focus, contraste, reduced motion. Le reste plus tard. |

---

## 6. Décisions à ne pas rouvrir sans raison

- Chat-first, pas dashboard.
- Pas de Review, pas de tours groupés, pas de palette.
- Pas de colonne permanente pour les outils.
- Pas de noir pur.
- Pas de couleur d'accent.
- Pas de surcharge de boutons.
- Pas de fenêtre Code.
- Pas de Studio/Git sur mobile.
- Tri Date / Project conservé ; pas de tri alphabétique ou par modèle pour l'instant.

---

## 7. Prochaine étape

1. Valider le prototype et les trois pistes de monogramme.
2. Choisir les priorités backend (queue, recherche, Full Access, notifications).
3. Créer une branche `design/kern-v2`.
4. Implémenter le shell et le chat dans `ui/` derrière un flag.
5. Migrer écran par écran, en gardant l'ancienne UI jusqu'à parité.
