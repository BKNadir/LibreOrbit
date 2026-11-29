# Interfaces du panneau

Les interfaces ne sont **pas versionnées** : elles vivent dans `frontend/` à la racine du dépôt, une copie
locale ignorée par git (`.gitignore`). Pour l'interface d'OpenOrbit, copier `server/panel/ui` d'OpenOrbit dans
`frontend/openorbit/`.

Le panneau d'administration (`lo-panel`, à venir) sert une interface web choisie parmi les dossiers
de `frontend/`. Chaque interface est un dossier autonome de fichiers statiques qui parle au panneau par la même
API HTTP ; on peut donc en ajouter une sans toucher au serveur.

| Dossier | Contenu |
| --- | --- |
| `openorbit/` | l'interface d'OpenOrbit, copiée telle quelle (`server/panel/ui`, commit `5511c73`) |

## Règles

* Une interface ne contient que des fichiers statiques : `index.html` à la racine, puis ses scripts,
  styles, traductions et images.
* Elle n'utilise que l'API décrite dans [`docs/panel-api.md`](panel-api.md). Si une nouvelle
  interface a besoin d'un nouveau point d'accès, on l'ajoute à l'API, pas en contournant le panneau.
* `openorbit/` reste la copie d'OpenOrbit : elle sert de référence de compatibilité. Les améliorations (actions
  en lot de l'éditeur, etc.) vont dans la nouvelle interface ou, pendant la transition, dans un correctif
  séparé et documenté.

## Écarts de la copie locale `openorbit/` (adaptation pour LibreOrbit)

Seuls deux fichiers diffèrent de `server/panel/ui`. **Ce sont les deux seuls fichiers du front versionnés** dans
le dépôt (exceptions du `.gitignore`) ; le reste de la copie reste local :

* `index.html` : titre et marque LibreOrbit, chargement de `libreorbit.js` avant `panel.js`.
* `libreorbit.js` (ajouté) :
  * **réservé à LibreOrbit** : la page reste masquée tant que `/api/ping` n'a pas répondu depuis LibreOrbit. Le
    panneau Python d'OpenOrbit (en-tête `Server: DarkOrbitPanel/… Python/…`), un autre serveur ou une ouverture
    du fichier en local affichent « Cette interface ne fonctionne qu'avec LibreOrbit ». Les ports ne changent pas ;
    le panneau de LibreOrbit n'envoie pas d'en-tête `Server` ;
  * couche de compatibilité : les points d'accès pas encore portés répondent une erreur claire et les pages qui
    en dépendent sont masquées.

Pour refaire la copie : copier `server/panel/ui` d'OpenOrbit dans `frontend/openorbit/` **sans écraser** ces deux
fichiers (ou les restaurer ensuite avec `git checkout -- frontend/openorbit`). Les autres restent identiques octet
pour octet, ce que vérifie `tools/parity/gen.py`.
