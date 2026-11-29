# Migration vers l'architecture cible

Référence obligatoire : `Obsidian/LibreOrbit/LibreOrbit - Architecture Rust.md`, à relire avant tout développement
(voir l'en-tête de `CLAUDE.md`). Ce fichier ne décrit que l'ordre du travail ; en cas de doute, la note fait foi.

Chaque étape se termine avec `cargo test`, `cargo clippy --all-targets` (aucun avertissement) et `cargo fmt --all
--check` verts, et les comparaisons concernées à zéro différence. Les étapes 1 à 3 sont du rangement pur (aucun
changement de comportement) ; l'étape 4 fixe les conventions que tout le reste copiera.

## Étapes

- [x] **1. Workspace** — créer les crates vides et déplacer le code existant sans le modifier : protocole →
  `lo-protocol`, handlers → `lo-net` / `lo-game`, outils de diff → `lo-testkit`. Aucun changement de comportement.
  *Fait* : `lo-net` extrait de `lo-game` (`Config`, `Game`, `Session`, `run`), exemples déplacés dans `lo-testkit`,
  crates cibles `lo-data`, `lo-world`, `lo-store`, `lo-client`, `lo-bots`, `lo-server` créées vides.
  `ship_module_diff` : 869 requêtes, 0 différence.
- [x] **2. Types communs** — `lo-core` (ids, `Clock`, `Rng`, `GameEvent`) et `lo-data` (`GameData` immuable) ;
  remplacer les accès directs aux JSON.
  *Fait* : `GameData`/`World` déplacés de `lo-core` vers `lo-data`, tous les imports mis à jour ; `lo-core` expose
  `Clock`, `Rng` (mêmes tirages que `random`), `GameEvent` et les ids (`MapId`, `PlayerId`, `EntityId`, `SaveId`).
  `ship_module_diff` 0 différence ; `inventory_diff` conserve un écart préexistant (voir « Écarts connus »).
- [x] **3. Profil et persistance** — `Profile` + `SaveStore` (`JsonFileStore`), avec `integrity` et journal
  d'interventions présents dès maintenant.
  *Fait* : trait `SaveStore` (`load`/`save`/`append_log`/`log`) et `JsonFileStore` sur `save/slots/<slot>/profile.json`
  (écriture atomique) ; `Profile` porte `integrity: Integrity` et `server_id`, hors du JSON pour garder l'octet-pour-octet ;
  journal d'interventions dans `audit.jsonl` à côté de la sauvegarde.
- [x] **4. Squelette du monde** — `MapState`, une tâche par carte, tick fixe de 0,1 s (10 Hz, relevé dans `world.py`),
  `MapRegistry`, `Join`/`Leave`, déplacement et visibilité : le joueur entre en carte et voit les autres.
  *Fait* : crate `lo-world` (`MapState`, `Mover`, `MapCmd`/`SessionMsg`, `MapHandle`, `MapRegistry`, tâche de carte à
  10 Hz, visibilité à 1 500 unités) ; la session rejoint sa carte au démarrage du monde, lui transmet ses
  `MoveRequest`, reçoit ses paquets par le canal d'écriture et quitte la carte à la déconnexion. Tests `map_sim`
  (deux joueurs se voient, les mouvements sont relayés, le départ est annoncé) ; login réel vérifié (285 messages).
- [x] **5. Combat et aliens** — lasers, roquettes, dégâts, mort, `alien.py`, butin, boîtes, minerais, `ShipStats`.
  *Fait* : `lo-world::stats` (`ShipStats::compute`), `alien` (kinds, errance, `think`), `combat` (dégâts, portée,
  recharge, mort, `GameEvent::Kill`, récompense envoyée à la session), `loot` (boîtes et minerais, `BoxCollected`/
  `OreMined`) ; `MapCmd::Attack`/`Collect`/`SpawnAlien` traités par la tâche de carte. Tests `map_sim` : alien tué en
  deux tirs, rechargement, récompense reçue, boîte et minerai collectés. La session de jeu garde sa simulation
  actuelle jusqu'à sa réécriture (parité) ; la carte est la référence pour le scénario (étape 8).
- [x] **6. Portails et `change_map`** — `Portal`, `MapCmd::UsePortal`, `GameEvent::PortalUsed` +
  `SessionMsg::ChangeMap`, dégâts/mort/réparation et `MapRegistry::transfer`. La session a `enter_map` (extrait de
  `start_world`) et `change_map` : arrêt du monde, `JumpToServerCommand`, `login_batch('entry', first=False)` ;
  `JumpRequest` saute par le premier portail de la carte (vérifié 5 → 6 → 5). `ExpeditionBackRequest` est débloquée.
  `ApotheosisProgressRequest` et `PublicWorldBossRequest` restent BLOQUÉES (événements non portés, voir PARITY.md).
- [x] **7. Bus d'événements** (socle) — `lo_game::progression` : trait `Progression`, `Bus` ordonné, adaptateur
  `Counters` (compteurs de rangs via `ranks::event`) ; les événements de la carte sont publiés à la session
  (`SessionMsg::Events`) et appliqués au profil. **Reste à faire** : brancher quêtes, succès, passes et astuces comme
  abonnés (leurs fonctions existent, les adaptateurs restent à écrire).
- [x] **8. Scénario solo vert** (simulation) — `lo-testkit::scenario` : les 10 étapes passent sur `MapState`/
  `MapRegistry` à horloge fixe. **Reste à faire** : le même scénario sur le réseau (client simulé → serveur) et la
  comparaison avec OpenOrbit.

## Jalon « identique à OpenOrbit » (goal du 2026-11-28)

- [x] **1. Environnement OpenOrbit** — `pyproject.toml` d'OpenOrbit ne déclare aucune dépendance (le venv système est
  indisponible : `python3-venv`/`ensurepip` absents, sans effet) ; `tools/game_diff/compare.py` tourne avec le python3
  système. Seule différence : une ligne de démarrage propre à la machine (« payment buttons: could not listen on 443 »),
  ajoutée aux lignes de démarrage ignorées. Sortie : `steps version,keepalive,version: 6 messages / 6, 8 log lines,
  0 differences`.
- [!] **2. Conformité architecture** — BLOQUÉ après trois tentatives : (1) audit : 1 `Arc<Mutex<world::World>>` et
  18 usages de `self.world` dans `lo-net` ; (2) leur migration exige que la carte produise les paquets de carte
  (NPCs, boîtes), la collecte et la position, donc de déplacer `world.py` ; (3) cette migration est la même que celle
  dont dépend l'étape 5 (`alien.py` importe `world.py`), non portée. Le reste est fait : écarts audités dans « LibreOrbit - Conformité architecture » (Obsidian) :
  `SaveStore` utilisé par la session (`Game.store`, `save_now`, `is_dirty`/`mark_saved`), file d'envoi bornée
  (`MAX_QUEUE` 1024, client lent déconnecté), `Progression` étendue (`Counters` + `Achievements`), `MapCmd`/`SessionMsg`
  complétés. Le `Arc<Mutex<World>>` de session reste : il disparaît aux étapes 3–6, quand combat/butin/IA passent dans
  la carte. `lo-server` (assemblage) est différé hors jalon solo.
- [!] **3. Combat sans valeurs en dur** — BLOQUÉ après trois tentatives sur les mines : (1) `map_layout::mine_spots`
  existe déjà en Rust ; (2) il manque leur envoi (`combat_items.field_mine` → `AddMineCommand {hash, x, y, typeId,
  maxSkill1, maxSkill5b}`) dans `World::start` ; (3) le `typeId` vient de `items.json` `mines`, que le `Ctx` du monde
  ne porte pas encore (il faudrait le câbler). Le reste est fait : `lo-game::combat` calcule le tir depuis les données : dégâts = lasers
  équipés (`items.json` + `lasers.rs::hit`) × multiplicateur de munition × tirage `damage_random` ; portée =
  `combat.laser_range` × `range_factor` ; cadence = `laser_interval_sec` ; roquettes = `rockets.<id>.damage`,
  `rocket_ranges`, `rocket_cooldown_ms` (`AttackRocketRequest` branchée) ; bouclier absorbé avant les PV. Les aliens
  tirent à leur `range` (ou `npc_range`/`npc_fixed_range`) toutes les `npc_attack_interval_sec`. `Configure` transmet
  `sight_range` et `harvest_distance` à la carte. **Mines : BLOQUÉ** — `combat_items.mine_spots` (champs de mines des
  cartes 5-1/5-3) n'est pas porté ; elles n'interviennent pas dans le scénario solo.
- [x] **4. Butin chiffré** — récompenses d'aliens (`npc.json`), tirage des boîtes (`lo-game::loot` : unique, packages,
  clés), `BONUS_BOX` depuis `npc.json` `bonus_boxes` (devises → `gain_currency`, reste → `other_items`), clé vérifiée,
  consommée, refus avec `missing_message`, compteur HUD (`key_line`), ligne `0|LM|ST|LOT|<loot>|<n>`. Vérifié en
  réseau (munition ×5). **Reste** : l'achat automatique de clé (`autoBuyGreenBootyKeys`, `extras.auto_buy`) et le
  minuteur d'ouverture (`LOOT.OPEN_SEC`).
- [!] **5. IA des aliens** — BLOQUÉ après trois tentatives : (1) `alien.py` fait 956 lignes et 59 fonctions ;
  (2) aucun module Rust ne le porte (`grep` : seuls des fichiers qui le mentionnent) ; (3) il dépend de `world.py`
  (import circulaire ligne 87), de `settings`, `map_links`, `map_layout` et `legacy_protocol`, et son intégration exige
  d'abord la migration de `world.py` dans `lo-world`. `lo-world` ne fait qu'errer et tirer à portée.
- [x] **6. Mort et réparation** — les dégâts viennent de `npc.json` (plus de valeur de test) ; `ShipDestroyedCommand` +
  `KillScreenPostCommand`, réparation (PV/bouclier restaurés) et retour en station, testés dans `map_sim` et en réseau.
- [x] **7. Scénario en Rust** — `crates/lo-testkit/tests/network_scenario.rs` (serveur réel + `lo-probe`) : connexion,
  15 tirs, 1 alien tué, 1 objet ramassé, 400 crédits, cartes [5, 6, 5] ; `tools/scenario/run.py` supprimé.
- [!] **8. Comparaison finale** — BLOQUÉ sur le `ready` : `game_diff` sur `version,keepalive,version` et sur
  `version,login` (285/285 messages, 9 log lines) donne **0 différence** ; sur
  `version,login,ready` il en donne 45 : le bundle « ready » de LibreOrbit n'envoie pas encore les messages de modules
  non portés (CTB, SpaceBall, Infiltration, jumpgates, quêtes d'événement). Depuis, les paquets sont identiques
  (382/382) et il reste 9 lignes de `gs.log` produites par `game.py` `ach_event`/`pass_event` (callbacks
  `achievement.send`, `season.send`, `daily.send`), non portés.

## Critères de fin du jalon « jouable en solo »

Scénario de référence, rejoué par `lo-testkit::scenario` (simulation) et par `tools/scenario/run.py` (serveur réel :
connexion, vol, alien tué, collecte, portail, changement de carte, retour). La comparaison automatique avec
OpenOrbit reste à faire (voir « Reste à faire »).

- [x] Connexion (réseau + simulation)
- [x] Déplacement (réseau + simulation)
- [x] Tuer un alien (réseau + simulation)
- [x] Ramasser sa boîte (réseau + simulation)
- [x] Miner (simulation ; même chemin `HarvestRequest` que la collecte)
- [x] Sauter un portail (réseau + simulation)
- [x] Changer de carte (réseau + simulation)
- [x] Mourir (réseau, validé avec des dégâts de test, + simulation)
- [x] Réparer (réseau, validé avec des dégâts de test, + simulation)
- [x] Revenir en station (réseau + simulation)

Ensuite, hors jalon, dans l'ordre de la note : P.E.T. en jeu, panneau, client, modules restants par famille, tchat
complet, bots.

## Écarts connus (préexistants à la migration)

- `inventory_diff` — `shop_list` : le fork a fait évoluer `server/shop.py` après le commit de référence
  (`5511c73`) — vaisseaux admin/modérateur utilisables, audit complet, contenu du client 1.1.119 — sans que
  `shop.rs` suive. L'écart porte sur l'ordre/les prix d'une catégorie ; il n'est pas causé par la migration et sera
  traité avec les modules de la boutique.
