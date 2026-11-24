# 01 — Product brief

## 1. Le produit en une phrase

**Kern est une app locale, chat-first, pour diriger et superviser des agents de codage à travers
plusieurs projets.**

L'agent lit, modifie et vérifie du code dans un workspace réel. L'interface ne remplace pas le
chat : elle rend l'état de l'agent, les décisions à prendre et les outils de coding accessibles
sans jamais transformer l'écran en dashboard.

---

## 2. Pour qui

### 2.1 Le solo builder (principal)

Travaille sur plusieurs dépôts, lance des agents en parallèle, veut voir ce qui bloque et
reprendre vite. Il connaît le code, pas forcément l'UI de l'agent. Il veut une app qu'il peut
laisser ouverte toute la journée.

### 2.2 Le tech lead / reviewer (secondaire)

Doit approuver des actions sensibles, comprendre ce qui a changé, et éviter qu'un agent
parte dans une mauvaise direction. Il veut des décisions lisibles, pas des logs.

### 2.3 Le frontend / design engineer

Utilise Studio pour voir le rendu réel, sélectionner un élément et annoter un changement.
Il veut un aller-retour visuel rapide, pas un éditeur de design complet.

### 2.4 Le nouveau

Ouvre l'app pour la première fois. Il n'a ni projet ajouté, ni provider configuré. Il doit
comprendre en trois étapes comment démarrer, sans lire un manuel.

---

## 3. La promesse d'expérience

1. **J'ouvre, je reprends.** L'app s'ouvre sur le dernier chat. Rien à retrouver.
2. **Je vois ce qui m'attend.** Un dot sur la bell, une pile de notifications, et l'avatar du
   modèle avec un glyph d'état (crayon, cloche, Zzz, alerte).
3. **Je demande.** Le composer est là, minimal, rapide, avec le modèle visible.
4. **Je regarde.** L'agent travaille ; les outils sont résumés, le détail est à un clic.
5. **J'approuve.** Une carte inline dit exactement quoi, où, avec quel risque.
6. **Je continue.** Le chat reste fluide ; les outils s'ouvrent en couches, sans casser le fil.
7. **Je vérifie.** Un bouton Changes m'emmène dans Git, avec les stats.
8. **Je reviens.** Les onglets, le scroll et les brouillons sont là.

---

## 4. Principes

### 4.1 Le chat est la maison

L'écran par défaut est une conversation. Pas un dashboard, pas une inbox plein écran, pas une
grille de projets. L'attention est un signal, pas un lieu.

### 4.2 Une action principale par contexte

Un seul bouton primaire visible. Le reste vit dans le menu +, le menu contextuel ou la
recherche. On ne répète jamais la même action à trois endroits.

### 4.3 Les outils sont des couches

Studio flotte au-dessus du chat. Git et Settings prennent l'écran temporairement. Info, modèle
et notifications sont des fenêtres flottantes. Aucun outil ne vole une colonne permanente au
chat.

### 4.4 Le verre est un matériau, pas une décoration

Le liquid glass sert à séparer les couches et à garder le contexte visible. Il ne traverse
jamais du texte. Le contenu (messages, code, diffs) reste sur des surfaces solides et lisibles.

### 4.5 Le mouvement explique, il n'amuse pas

Les ressorts iOS donnent du poids aux feuilles, aux onglets et aux notifications. Chaque
animation a une fonction : entrée, sortie, continuité, feedback. `prefers-reduced-motion` est
respecté.

### 4.6 Local et digne de confiance

Tout est local. Le token, les clés et les permissions ne quittent pas la machine. Les actions
sensibles sont lisibles et réversibles quand c'est possible.

### 4.7 On ne perd jamais le travail

Onglets, brouillons, queue, scroll et taille des fenêtres sont mémorisés. Une action destructive
demande une confirmation ou propose un undo.

### 4.8 La densité s'adapte, elle ne s'impose pas

La densité est automatique par défaut et réglable. On ne force pas 9 px de micro-labels pour
faire « pro ».

---

## 5. Parcours

### 5.1 Premier lancement

1. Écran de connexion au provider (OpenCode Console ou clé API), skippable.
2. Ajout d'un projet (dossier), skippable.
3. Premier chat, avec le composer prêt.

Si l'utilisateur skip, l'app reste utilisable : un chat vide avec un project picker.

### 5.2 Boucle quotidienne

1. Ouvrir l'app → dernier chat.
2. Lire le badge / la pile de notifications.
3. Approuver ou refuser une action.
4. Écrire une demande.
5. Regarder les lignes d'outils, ouvrir le détail si besoin.
6. Cliquer sur Changes → Git.
7. Ouvrir un nouvel onglet pour un autre projet.
8. Fermer l'app ; tout est restauré.

### 5.3 Plusieurs projets

Le Space selector en haut de la sidebar change de projet. Chaque Space a ses onglets, ses chats
et ses couleurs. Un chat ne peut appartenir qu'à un Space.

### 5.4 Vérifier un changement

Le message de l'agent affiche un bouton `Changes · 5 files · +128 −42`. Il ouvre Git en plein
écran, sur le worktree. Git est un client complet : Changes, History, Branches, PRs, Issues,
Releases.

### 5.5 Studio

Le bouton Studio ouvre une preview flottante du vrai projet. On clique un élément, un popover
s'ouvre, on écrit une note, on l'attache au chat. La preview est **unique par projet/Space** :
elle reste ouverte pour tous les chats du même projet, et se souvient de sa taille.

Recrafter n'est pas un onglet Studio : c'est un **mode de chat** dans le menu `+`, pour
inventorier un projet ou un site en lecture seule.

### 5.6 Approbation

Une carte inline apparaît dans le chat : outil, commande/chemin, risque, `Allow`, `Deny`,
`Deny with note`, `Full Access`. `Full Access` ouvre une confirmation explicite et active le
mode global sans confirmations.

---

## 6. Anti-goals

- Pas un IDE : pas d'éditeur de code, pas de LSP, pas de terminal intégré.
- Pas un dashboard : pas de grille de métriques, pas de homepage marketing.
- Pas un ledger de supervision : pas de tours groupés, pas de Review séparé.
- Pas un outil cloud : pas de compte, pas de sync, pas de télémétrie.
- Pas un éditeur de design : Studio observe et annote, il ne remplace pas Figma.
- Pas de gamification : pas de streaks, pas de confettis, pas de sons permanents.
- Pas de surcharge : pas de 12 boutons dans une barre, pas de micro-labels illisibles.

---

## 7. Critères de réussite

- Un nouvel utilisateur ajoute un projet et envoie un premier message sans aide.
- Un utilisateur quotidien retrouve son dernier chat et son onglet en moins d'une seconde.
- Une approbation est comprise sans ouvrir de documentation.
- Le passage chat → Git → chat ne perd ni scroll ni brouillon.
- L'app tient 8 heures ouvertes sans ralentir, avec plusieurs centaines de messages.
- La sensation subjective : « ça ressemble à une app Apple », pas « à un dashboard de dev ».
