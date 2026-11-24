# Kern — prototype

Ouvrir `index.html` directement, ou :

```bash
cd docs/design-v2/prototype
python3 -m http.server 4173
```

Puis `http://localhost:4173`.

## Écrans directs

- `/?sort=project` — sidebar triée par projet
- `/?screen=empty` — chat vide
- `/?screen=onboarding` — onboarding
- `/?screen=unlock` — déverrouillage
- `/?spotlight=1` — Spotlight
- `/?settings=appearance` — Settings
- `/?git=1` — Git
- `/?studio=1` — Studio
- `/?notifications=on` — pile de notifications
- `/?model=1` — fenêtre modèle
- `/?catalog=1` — catalogue modèles & providers
- `/?composer=1` — menu + du composer
- `/?recrafter=1` — mode Recrafter actif
- `/?info=1` — fenêtre Info
- `/?fullaccess=1` — confirmation Full Access
- `/?projectpicker=1` — project picker
- `/?screen=readonly` — session importée

Mobile (viewport étroit) :

- `/?screen=chat`
- `/?screen=inbox`
- `/?screen=spaces`
- `/?screen=settings`

## Notes

- Données mockées, aucune requête réseau, aucun secret.
- Les actions Git, providers, pièces jointes et recherche universelle sont simulées.
- Les fonts sont locales (`assets/fonts`), les icônes sont des SVG inline.
- `icons.js` est généré depuis **Lucide** (ISC) et **LobeHub** (`@lobehub/icons-static-svg`, MIT).
- Les logos de marque restent la propriété de leurs détenteurs ; usage d'identification.
- Les captures sont dans `../assets/`.
