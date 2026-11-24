# Kern — Design v2

**Statut :** intégré dans la production. L'UI Kern remplace l'ancienne interface dans `ui/` ;
le prototype reste la référence visuelle et interactive. L'interface GPUI a été supprimée.

**Nom de travail :** **Kern** (à vérifier juridiquement avant publication).

---

## La thèse en une page

Kern est une **salle de contrôle locale pour agents de codage**, mais son écran principal
n'est pas un dashboard : c'est **le chat**. On ouvre l'app, on reprend la conversation là où
on l'a laissée, et l'attention (approbations, échecs, runs terminés) apparaît comme un signal
discret — une pile de notifications, un dot, un avatar de modèle avec état — jamais comme un
écran qui remplace le travail.

Le produit doit donner la sensation d'une **vraie app Apple** : sobre, rapide, tactile,
lisible, avec du liquid glass fumé sur les couches qui flottent, des squircles, des ressorts
et une typographie précise. Pas un dashboard dark de plus, pas un IDE, pas un mur de cartes.

> **Promesse :** *Ask, watch, approve, continue.*
> Demander, regarder l'agent travailler, approuver ce qui est sensible, continuer.

---

## Décisions verrouillées

| Sujet | Décision |
|---|---|
| Client | UI web SolidJS dans `ui/`, desktop Tauri frameless en cible principale, navigateur en fallback. Aucun client GPUI. |
| Langue | Anglais uniquement. |
| Thème | Dark only. |
| Palette | Gris profonds, accent monochrome, couleurs d'état iOS désaturées. Couleur de Space et logos de marque en exceptions contrôlées. |
| Identité | Kern, monogramme K découpé, Instrument Sans customisée, icônes d'interface Lucide (ISC), logos de marque LobeHub (MIT), monogramme K custom. |
| Matière | Liquid glass marqué, 3 matériaux (chrome, flottant, feuille), squircles iOS, ombres douces. |
| Shell | Split view sidebar + chat, Space actif seul, sélecteur en haut, onglets en pilules de verre. |
| Tri sidebar | Switch segmenté **Date / Project**. Date = Space actif, groupes Pinned/Today/… ; Project = tous les projets, chats groupés par projet, pinned en premier avec pin. Persisté. |
| Barre d'outils | En haut à droite : bell, Studio, Git, Info, grid, plus, Settings. Settings à droite du plus. Pas de pill Full Access dans le header. |
| Attention | Dot sur la bell, count dans la pilule et l'onglet Inbox mobile. Pile persistante à l'ouverture, bloquants par défaut, notifications OS pour bloquants + done. |
| Chat | Bulles utilisateur, agent à plat, colonne centrée, outils en lignes résumées, Thinking caché, code inline. |
| Statuts | Avatar du logo du modèle + glyph d'état animé : Working (crayon + ring), Needs attention (cloche), Done (ZZZ), Failed (alerte). |
| Composer | Barre flottante minimale, modèle inline, menu + (fichiers, images, agent, Recrafter, Studio, permissions). |
| Outils | Studio unique par projet/Space (pas par chat), Git plein écran, Settings plein écran, Info/modèle/notifications flottants. |
| Modèles | Favoris d'abord, puis récents et suggestions. Bouton bas « Browse all models & providers » vers le catalogue complet. Logos provider + modèle réels. |
| Recrafter | Mode togglable dans le menu + (inventaire projet/site en lecture seule), pas un onglet Studio. |
| Supprimé | Review/diff dédié, tours groupés, palette de commandes. |
| Recherche | Spotlight flottant universel. |
| Mobile | Chats / Inbox / Spaces / Settings. Pas de Studio ni de Git. |
| Onboarding | Provider → projet → chat, skippable. |
| Permissions | Allow / Deny / Full Access global avec confirmation explicite. |
| Mouvement | Springs iOS, expressif mais rapide. |
| Sons | Inspirés d'Apple, subtils, synthétisés ou pack custom. |

---

## Documents

| Document | Contenu |
|---|---|
| [01 — Product brief](01-product-brief.md) | Vision, utilisateurs, principes, parcours, anti-goals. |
| [02 — Experience architecture](02-experience-architecture.md) | Shell, navigation, écrans, états, clavier, mobile. |
| [03 — Visual system](03-visual-system.md) | Tokens, typo, couleurs, verre, rayons, icônes, motion, sons, copy. |
| [04 — Components](04-components.md) | Anatomie et comportement de chaque composant. |
| [05 — Backend gaps](05-backend-gaps.md) | Ce qu'il faut ajouter au moteur/API pour tenir la promesse. |
| [06 — Prototype](06-prototype.md) | Comment ouvrir et tester le prototype. |
| [07 — Open questions](07-open-questions.md) | Ce qui reste à trancher ou à vérifier. |

---

## Ce que le prototype couvre

- Shell complet : sidebar, Space selector, recherche, chats, onglets, header.
- Chat : messages, outils résumés, Thinking, code, changes, approbation, queue, composer.
- Pile de notifications et panneau « View all ».
- Spotlight de recherche.
- Studio flottant avec preview et annotation.
- Fenêtre modèle, fenêtre Info, confirmation Full Access.
- Project picker, onboarding, écran de déverrouillage.
- Git plein écran et Settings plein écran.
- Vue mobile avec tab bar.

Le prototype est **isolé** dans `prototype/` et n'importe aucun code de `ui/`.

---

## Implémentation réelle

L'application livrée monte `ui/src/kern/KernApp.tsx` et réutilise l'API, le SSE, la file
d'attente et les permissions existants. Les écrans Settings, Git et Studio des composants
historiques sont conservés comme logique métier, habillés par `kern.css`.

| Zone | État |
|---|---|
| Sidebar, chats, onglets, header, Spotlight | Implémenté |
| Chat, timeline, outils, Thinking, code, approbations, queue | Implémenté |
| Composer, modèles, favoris, catalogue, Recrafter | Implémenté |
| Notifications, pile, panneau, badge mobile | Implémenté |
| Project picker, onboarding, Full Access, Info, déverrouillage | Implémenté |
| Studio flottant, par projet, attachments et preview | Implémenté (backend session-scoped, le host suit le chat actif) |
| Settings (General, Spaces, Permissions, Shortcuts, Providers, Connection, Usage) | Implémenté |
| Git plein écran | Implémenté |
| Mobile (Chats, Inbox, Spaces, Settings) | Implémenté |

Le shell Tauri reste le client desktop. `crates/rcode-app` (GPUI) et ses assets ont été
supprimés du workspace.

---

## Changements après la revue

- **Barre d'outils directe** : Studio, Git, Info et Settings sont des boutons fixes à droite,
  dans une capsule avec la bell, le grid, le plus et Settings. Settings est à droite du plus.
- **Full Access retiré du header** : plus de pill redondante. L'état vit dans Settings →
  Permissions et dans le menu More.
- **Footer sidebar simplifié** : uniquement `Local · connected`.
- **Tri sidebar** : switch `Date / Project` sous la recherche. Date garde le Space actif et les
  groupes temporels ; Project affiche tous les projets avec leurs chats, pinned en premier.
- **Statuts repensés** : avatar du logo du modèle + glyph d'état (crayon, cloche, Zzz, alerte),
  plus un glyph de ligne pour une lecture immédiate. Fini les points de couleur.
- **Animations de statut corrigées** : le ring rotatif Working a été supprimé. Les animations
  sont **one-shot au changement d'état** ; seul le chat actif en Working garde un `breathe`
  très léger sur le crayon. Zzz et cloche restent statiques après l'animation.
- **Icônes et logos vérifiés** : Lucide pour l'interface, LobeHub pour les logos exacts des
  providers/modèles. Fini les icônes buggées et les initiales.
- **Sélection de modèle** : favoris d'abord, footer `Browse all models & providers`, catalogue
  complet avec logos provider + modèle, providers connectés marqués.
- **Studio unique par projet/Space** : il reste ouvert pour tous les chats du même projet.
- **Recrafter** : mode togglable dans le menu `+`, avec chip au-dessus du composer, pas un onglet
  Studio.
- **Badges de notification** : dot ambre sur la bell, compteur dans la pilule `Needs you` et
  l'onglet Inbox mobile.

---

## Captures

| Chat | Chat vide |
|---|---|
| ![Chat](assets/chat.png) | ![Empty chat](assets/empty-chat.png) |

| Tri · Date | Tri · Project |
|---|---|
| ![Sort by date](assets/chat.png) | ![Sort by project](assets/sort-project.png) |

| Spotlight | Studio |
|---|---|
| ![Spotlight](assets/spotlight.png) | ![Studio](assets/studio.png) |

| Notifications | Réglages |
|---|---|
| ![Notifications](assets/notifications.png) | ![Settings](assets/settings.png) |

| Git | Modèle |
|---|---|
| ![Git](assets/git.png) | ![Model picker](assets/model-picker.png) |

| Providers | Catalogue modèles |
|---|---|
| ![Providers](assets/providers.png) | ![Model catalog](assets/model-catalog.png) |

| Menu + | Recrafter |
|---|---|
| ![Composer menu](assets/composer-menu.png) | ![Recrafter](assets/recrafter.png) |

| Info | Session importée |
|---|---|
| ![Info](assets/info.png) | ![Read only](assets/read-only.png) |

| Onboarding | Unlock |
|---|---|
| ![Onboarding](assets/onboarding.png) | ![Unlock](assets/unlock.png) |

| Mobile · Chats | Mobile · Chat |
|---|---|
| ![Mobile chats](assets/mobile-chats.png) | ![Mobile chat](assets/mobile-chat.png) |

| Mobile · Inbox | Mobile · Spaces |
|---|---|
| ![Mobile inbox](assets/mobile-inbox.png) | ![Mobile spaces](assets/mobile-spaces.png) |

| Mobile · Tri projet | Mobile · Réglages |
|---|---|
| ![Mobile sort project](assets/mobile-sort-project.png) | ![Mobile settings](assets/mobile-settings.png) |
