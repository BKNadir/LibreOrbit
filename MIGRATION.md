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
  `ship_module_diff` 0 différence ; `inventory_diff` est passé à 0 le 30-11 (voir « Écarts connus »).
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
  `start_world`) et `change_map` : arrêt du monde, `JumpToServerCommand`, `login_batch('entry', first=False)`.
  **`JumpRequest` suit `world.jump`** : portail le plus proche à `JUMP_RADIUS` (600), vérification de niveau et de la
  clé d'argent (5-4), `JumpInitiatedCommand`, puis le changement de carte 3,05 s après (`JumpDone`) avec la position
  d'arrivée du portail (retour/centre). Le tail enregistré (portails arène/événement/Echoes, balise, assets de la
  station) n'est envoyé que sur la carte enregistrée, **1-1** ; les autres cartes reçoivent leurs portails réels du
  template et l'état « équipement prêt » calculé sur place. **Reste** : `world.check_gates` (balise/portail proche),
  les portails extras par carte (arène, événements, Echoes) et les portails à fenêtre/payants. Vérifié : saut réel
  2-1 (portail 150000183) → 2-2 → retour, cartes [5, 6, 5]. `ExpeditionBackRequest` est débloquée.
  `ApotheosisProgressRequest` et `PublicWorldBossRequest` restent BLOQUÉES (événements non portés, voir PARITY.md).
- [x] **7. Bus d'événements** — `lo_game::progression` : trait `Progression`, `Bus` ordonné, `Counters` (rangs via
  `ranks::event`, id `npc_id`, morts par cause) et `Achievements` (`Achievement.event`). La carte publie
  `SessionMsg::Events` ; la tâche de carte les renvoie à la session par un canal, qui applique le bus puis le
  moteur de quêtes (`Quests::accept`/`event`/`complete`/`cancel`, `QuestCompleted` renvoyé au bus). La session
  seule écrit le profil et paie les récompenses (`shop.reward`) ; `broken`/`fail` couvrent les restrictions et
  `tick` (5 s) les échéances et la liste. Les passes (Season Pass, Battle Pass, quêtes Unity des récompenses
  quotidiennes) sont appelés après les compteurs et avant les quêtes, puis les succès, dans l'ordre de
  `game.py`'s `ach_event`. **Reste à faire** : astuces (`event_tips`), événement `asset` et
  `quest_state_events`.
- [x] **8. Scénario solo vert** (simulation) — `lo-testkit::scenario` : les 10 étapes passent sur `MapState`/
  `MapRegistry` à horloge fixe. **Reste à faire** : le même scénario sur le réseau (client simulé → serveur) et la
  comparaison avec OpenOrbit.

## Jalon « identique à OpenOrbit » (goal du 2026-11-28)

- [x] **1. Environnement OpenOrbit** — `pyproject.toml` d'OpenOrbit ne déclare aucune dépendance (le venv système est
  indisponible : `python3-venv`/`ensurepip` absents, sans effet) ; `tools/game_diff/compare.py` tourne avec le python3
  système. Seule différence : une ligne de démarrage propre à la machine (« payment buttons: could not listen on 443 »),
  ajoutée aux lignes de démarrage ignorées. Sortie : `steps version,keepalive,version: 6 messages / 6, 8 log lines,
  0 differences`.
- [x] **2. Conformité architecture** — un seul état du monde, possédé par la tâche de carte (`lo-world::MapState`) :
  aliens (déjà), **boîtes, minerais et mines** (état, visibilité `AddBox`/`AddOre`/`RemoveCollectable`, collecte par
  hash, expiration), et non plus le `World` de session. La session ne garde que le **plan de départ** (données
  `npc.json`/`items.json`/`map_layout`, construit une fois à `enter_map`) et parle à la carte par `MapCmd`/`SessionMsg`
  (`AddBox`/`AddOre`/`AddMine`, `BoxCheck`/`TakeBox`/`HarvestOre`, `NpcInfo`/`NpcNames`, `PositionOf`). Plus
  d'`Arc<Mutex<World>>` ni de seconde simulation. `lo-game::world` ne garde que le constructeur de plan
  (`MapPlan`) ; le code mort de l'ancienne simulation (`step`, `think`, `visible_msgs`, `send`, `take`,
  `#[allow(dead_code)]`) est supprimé. Les vérifications de station et les prix de raffinage sont des fonctions pures
  sur la position du profil (`world::in_station`, `world::trade_info`). Scénario réseau vert (11 tirs, 1 objet,
  500 crédits, cartes [5, 6, 5]) ; `game_diff version,login,ready` inchangé (les seuls écarts sont ceux des événements
  actifs, voir étapes 8 et suivantes). `lo-server` porte l'assemblage (`libreorbit serve`).
- [x] **3. Combat sans valeurs en dur** — `lo-game::combat` calcule le tir depuis les données : dégâts = lasers
  équipés (`items.json` + `lasers.rs::hit`) × multiplicateur de munition × tirage `damage_random` ; portée =
  `combat.laser_range` × `range_factor` ; cadence = `laser_interval_sec` ; roquettes = `rockets.<id>.damage`,
  `rocket_ranges`, `rocket_cooldown_ms` (`AttackRocketRequest` branchée) ; bouclier absorbé avant les PV. Les aliens
  tirent à leur `range` (ou `npc_range`/`npc_fixed_range`) toutes les `npc_attack_interval_sec`. `Configure` transmet
  `sight_range`, `harvest_distance` et `box_sight`/`box_drop` à la carte. **Mines** : le plan de départ retient les
  mines des champs de `map_layout::mine_spots` avec le `typeId` d'`items.json` (`Ctx.mine_type`) ; la carte envoie
  les `AddMineCommand` à chaque vaisseau qui entre.
- [x] **4. Butin chiffré** — récompenses d'aliens (`npc.json`), tirage des boîtes (`lo-game::loot` : unique, packages,
  clés), `BONUS_BOX` depuis `npc.json` `bonus_boxes`, clé vérifiée/consommée/refusée (`missing_message`), compteur HUD
  (`key_line`), ligne `0|LM|ST|LOT|<loot>|<n>` ; vérifié en réseau (munition ×5). **Achat automatique de la clé verte** :
  `Profile::gameplay` lit `settings.gameplaySettingsModule` avec les défauts de `player_profile.py` ; sans clé,
  `CollectBoxRequest` envoie `msg_booty-key-green_auto_buy_not_active` ou achète la clé à la boutique
  (`shop.buy(quick=true)`, `resource_booty-key`) puis envoie `msg_booty-key-green_no_uridium_for_auto_buy` si le
  compte ne suffit pas ; la boîte reste au sol dans les deux cas. Tests : `lo-game/tests/auto_buy_key.rs` (prix
  débité, clé stockée, achat silencieux sans uridium) et `Profile::gameplay`. **Boîtes à clé en jeu** : le plan de
  départ appelle `LOOT.spawns` (motifs de carte de `boxes.json` × calendrier × `box_abundance`) et la carte les
  fait apparaître comme les `BONUS_BOX`. Test réseau
  `green_key_is_bought_and_a_keyed_box_collected` : sur 2-2 (carte 6, après le portail), une boîte `PIRATE_BOOTY` est
  collectée et la clé débitée (100 000 → 98 575 uridium, remise Premium 5 %).
- [x] **5. IA des aliens (noyau solo)** — `lo-world::alien` porte le cœur de `world.py`'s `npc_think` : un alien
  agressif repère un vaisseau à `npc_notice_distance` × `npc_notice`, le poursuit jusqu'à sa distance de garde
  (`keep`), et seul un alien engagé tire ; être touché engage un alien non agressif (`npc_retaliating`). La tâche de
  carte émet elle-même les `ShipCreateCommand`/`MoveCommand`/`ShipRemoveCommand` des aliens, et un alien tué revient
  après `respawn_sec` × `npc_respawn` avec le même id. Le `World` de session ne simule plus et n'envoie plus ses NPCs
  (il garde leurs données pour les questions de la session). Tests `map_sim` : poursuite et tir, riposte, respawn.
  **Reste hors périmètre solo** : le reste d'`alien.py` (invocations, kamikaze, capsules, fuite à bas PV, bots) et les
  vagues de portes (`n.hunt`, qui demandent `gates.rs`/`arena.py`).
- [x] **6. Mort et réparation** — les dégâts viennent de `npc.json` (plus de valeur de test) ; `ShipDestroyedCommand` +
  `KillScreenPostCommand`, réparation (PV/bouclier restaurés) et retour en station, testés dans `map_sim` et en réseau.
- [x] **7. Scénario en Rust** — `crates/lo-testkit/tests/network_scenario.rs` (serveur réel + `lo-probe`) : connexion,
  15 tirs, 1 alien tué, 1 objet ramassé, 400 crédits, cartes [5, 6, 5] ; `tools/scenario/run.py` supprimé.
- [x] **8. Comparaison finale** — `game_diff version,login,ready` : **382/382 messages, 21 lignes de log, 0 différence**
  (7 messages ne diffèrent que par l'horloge). L'ordre a été établi en instrumentant OpenOrbit avec `--keep` : après le
  bundle et les messages de `world.start`, la session envoie l'`ACG` d'`achievement.sync`, le `QuestCondition` de
  `season.event('login')`, les quatre messages de `daily_rewards.unity_event('login')`, le `QuestCondition` de
  `pass_event('level')`, puis l'`event notice` de `tips.event_tips`, et enfin les `MapAsset` de `check_gates` et les
  valeurs du vaisseau (`apply_stats`, premier tick du monde). Le tail enregistré est scindé (`ready_tail_parts`) autour
  de ces envois ; `Achievement::advance` produit les `0|A|ACG`, `Season::event`/`DailyRewards::unity_event` avancent les
  quêtes avec `quest_tracker`, et `event_maps::specs` alimente `tips::event_tips`. Restent hors de ce chemin : l'appel
  d'achievement et le jeton d'Armurerie à la fin d'une quête Season, et la récursion « N quêtes Battle Pass » (sans
  effet sur le `ready`).
  **Ce 0 tient aussi avec Infiltration ouvert** depuis le port de `infiltration.py` (voir l'item 9) ; la carte de la
  manche est tirée au hasard (`random.choice` / `Rng`), donc `game_diff` la compare par forme
  (`msg_infiltration_spawned_map_single|%MAP%|<map>` et la ligne de log), comme les positions de minerais ; c'est
  documenté dans `tools/game_diff/compare.py`, pas masqué.
- [x] **9. Infiltration** — `lo-game::infiltration` porte l'état de manche (`extra_events.json`) : classes X-2..X-8,
  équipe de 6, 600 s, créneaux 19-22 h, boss caché 25 %, scores par période du profil, statut, score de faction,
  fin/échappement, tick de 1 s branché dans la session. Quand le joueur est sur la carte de la manche, la session pose
  les commandos restants (`AddAlien`, cachés/passifs, récompense ×2, `0|n|INV` au premier tir), compte leurs morts
  (`SessionMsg::AlienKilled`) et les retire à l'échappement (`MapCmd::RemoveAlien`). `game_diff version,login,ready` :
  **384/384, 23 lignes, 0 différence** quand l'événement est ouvert (la carte de la manche, tirée au hasard, est
  normalisée dans `compare.py`). `map_sim` couvre caché/passif/révélation/×2. Reste un test réseau dédié aux
  commandos (le scénario solo ne les rencontre pas forcément).

- [x] **10. `world.check_gates` et portails extras** — `lo-game::gate_check` porte `check_gates` : portail le plus
  proche (`JUMP_RADIUS` 600), zones de paix (portails, donneurs de quêtes, `map_layout.safe_zones`, DMZ de 4-5),
  `station_at`/`in_station` (avec `portal_hangar` et le délai hors combat de `out_of_combat_sec`), `hero_fighting` ;
  `BeaconCommand` (via `LoginMarkers::beacon`, donc le profil et l'équipement), `EquipReadyCommand` + texte
  `msg_equip_*`, `MapAssetActionAvailableCommand` du portail quitté/approché et l'astuce `JUMP_GATES`. La position
  vient de la tâche de carte (`MapCmd::PositionOf`, interpolée), le profil reste à la session ; le contrôle tourne au
  tick de 0,1 s et se tait pendant le saut et avant le `ReadyRequest` (comme OpenOrbit, qui ne construit le monde
  qu'alors). `world.jump` utilise désormais le portail annoncé par `check_gates` (et non la cible du `MoveRequest`) ;
  le saut retient `position.at_portal` pour la balise d'entrée. Les portails extras (`world.extra_gates`) sont
  produits par `lo-game::extra_portals` (`fit_gate`, `design_spot`, marges et écartement), `arena.rs`
  (Voyagers/Trinity), `expedition.rs` (Echoes), `vortex.rs` et `event_portals.rs` (portes d'événement, Fiesta,
  Mimesis, World Boss) ; ils remplacent le tail enregistré de 1-1 et apparaissent sur toutes les cartes. La carte
  n'annonce plus rien avant le `ReadyRequest` : ses paquets sont retenus puis `MapCmd::Resync` les renvoie (aliens,
  boîtes, minerais, mines, autres vaisseaux) ; les assets de station et les valeurs du vaisseau partent sur le premier
  tick (0,1 s), après la réponse aux requêtes immédiates du client. `tools/game_diff` `version,login,ready` :
  **380/380, 0 différence** (dont les quatre portails extras identiques octet pour octet et la balise de 1-1) ;
  après un saut vers 1-2, les balises et disponibilités de portail sont identiques. `network_scenario` : les deux
  tests passent en série (`--ignored --test-threads=1`), le client simulé renvoie désormais `ReadyRequest` après le
  changement de carte comme le vrai client.
  **Reste** : les portails de galaxy gates /
  astral / EBL / apotheosis / labyrinthe (leurs runs ne sont pas portés), les fenêtres des portails windowed
  (arène, Echoes, Vortex, Fiesta, World Boss, Mimesis) et le bundle d'entrée du changement de carte (assets retirés,
  fenêtres d'Assembly) — voir PARITY.md.

- [x] **11. Capture the Beacon** — `lo-game::ctb` porte `capture_beacon.py` : données (`extra_events.json`),
  `beacon(home, thief)` (1xy), zones, état horaire du profil (`ctb.slot`, `scores`, `winner`, `prize_until`,
  `sim_next`), score/positions de connexion, attachement à l'entrée d'une X-2 (`CTBSetHomeZonesCommand`,
  `CTBScoreUpdateCommand`, `AddBeaconCommand`), collecte par `CollectBoxRequest` (niveau 13, couleur, porteur unique,
  attente d'arrivée de 8 s), livraison dans la zone de sa propre X-2, perte à la mort, retour à la maison et
  livraisons simulées de l'heure. La session branche l'attachement au premier tick (comme `extra.attach`), le tick de
  0,1 s (`ctb_tick`) et la collecte ; `change_map` envoie aussi les `AssetRemoveCommand` de l'ancienne carte.
  Vérifié : `game_diff version,login,ready` toujours **380/380, 0 différence** ; après un saut 1-1 → 1-2 et
  `ReadyRequest`, les messages CTB (`CTBSetHomeZones`, `CTBScoreUpdate`, `AddBeacon`) ne figurent plus parmi les
  différences ; tests unitaires `ctb` (attachement, collecte, livraison, niveau). **Reste** : la lenteur du porteur
  (effets de statut), les raids de bots (`bot/tactics.py`) et la révélation du camouflage ; le bundle d'entrée du
  changement de carte et les événements du `ready` (Assembly, Battle Pass, EBL…) restent à part.

- [x] **12. `world.check_assets`** — `lo-game::assets` porte `load_assets` (objets de station de la compagnie du pilote,
  objets ennemis inutilisables, donneur de quêtes de la carte) et `check_assets` (`ASSET_RANGE` 500,
  `MapAssetActionAvailableCommand` à l'approche/au départ, `QuestGiversAvailableCommand`, station de réparation avec
  les coupons `gates.voucher` et `REPAIR_VOUCHERS` 10). La session le construit à l'entrée de la carte, l'envoie au
  premier tick (comme `check_assets`) et le vérifie au tick de 0,1 s. Le tail enregistré de 1-1 ne contient plus les
  quatre assets : ils sont produits à l'exécution (mêmes ids, états et indices), et les assets des autres cartes sont
  désormais annoncés. Vérifié : `game_diff version,login,ready` **380/380, 0 différence**, `hangar` 0 ; après un saut
  vers 1-2, plus aucune différence `MapAssetActionAvailable`. Reste le `QuestListCommand` du donneur de quêtes (module
  quêtes) et les événements du `ready`.

- [x] **13. Changement de carte** — `change_map` suit `game.py` : `mapId`/position/`at_portal` dans le profil, les
  `AssetRemoveCommand` de l'ancienne carte avec `JumpToServerCommand`, puis le bundle d'entrée
  (`login_batch('entry', first=False)`) passé par `with_systems` : liste de quêtes, adresse du tchat local, courrier
  non lu, passes, événements, Assembly et fenêtres, comme `with_quests` dans le fork. Le journal écrit
  `-> map change: <ancienne> -> <nouvelle>, login bundle (N messages, M octets)`. Le monde de la nouvelle carte n'est
  construit qu'au `ReadyRequest` (`start_world`), comme OpenOrbit : plus de paquets d'une carte que le client n'a pas
  chargée, et l'ordre des journaux (`world`, ore clusters) suit le fork. Vérifié : `game_diff version,login,ready`
  **380/380, 0 différence** ; `version,login,ready,jump,wait:4,ready,wait:1` : **733/733 messages, 0 différence**
  hormis la position du `MoveRequest` envoyé par la sonde (course d'entrelacement, identique des deux côtés) et les 11
  valeurs d'horloge tolérées ; journaux identiques (`map change`, `ready bundle`, `world`, ore clusters). Scénarios
  réseau verts en série.

- [x] **14. Spaceball** — `lo-game::spaceball` porte `spaceball.py` : données (`extra_events.json`), buts par
  compagnie (portails vers les X-5 sur 4-4), état du jour du profil (`scores`, `day`, `bonus_until`), attachement
  (`SpaceBallInitializeScoreCommand`), `lead` (compagnie et vitesse 1-3 selon les dégâts des 10 dernières secondes),
  score, `SpaceBallUpdateSpeed/ScoreCommand`, `msg_spaceball_company_scored`, retour de la balle au centre et boîtes
  `FROM_SPACEBALL` au but (un lot par boîte, contenu accordé par la session à la collecte). Côté carte : un alien
  `managed` (jamais détruit, jamais déplacé par l'IA) avec `MoveAlien`/`StopAlien`/`TeleportAlien`/`AlienPos`,
  `BoxPos` et `RemoveBox` ; les tirs reçus remontent à la session par `AttackHitCommand`. Le remplacement du
  `SpaceBallInitializeScoreCommand` enregistré (hors événement) est branché aux trois bundles. Vérifié :
  `tools/game_diff --map=16` (nouvelle option) : balle identique (nom, modèle saisonnier, position), init/score
  identiques ; `version,login,ready` reste **380/380, 0 différence**. **Reste** : les tirs des pilotes bots
  (`bot/tactics.py`), les boîtes Mayhem de la Space Cup, l'asset CBS de 4-4 (`cbs.py`) et le bonus de la compagnie
  gagnante dans `stats`.

- [x] **15. Astéroïdes CBS vacants** — `lo-game::cbs_assets` porte la partie de `cbs.show_assets`/`refresh_changed`
  qui annonce un astéroïde sans station : `AssetCreateCommand` type 35 (`userName`, `assetId` 157000000 + uid × 100,
  design 1, position en pourcentage de la carte). La session les envoie au démarrage du monde, après l'attachement des
  événements et avant l'astuce PvP, comme dans `start_world`. `tools/game_diff --map=16` devient **0 différence**
  (347/347) ; l'option `--map` ignore en revanche la population aléatoire d'aliens de chaque serveur (ids, positions,
  tirs), non comparable, et normalise l'uid de la balle. **Reste** : stations construites, modules et satellites,
  déflecteur, clans, combat de la station.

- [x] **16. Abilities des aliens (première tranche)** — `lo-world::abilities` porte les invocations et les
  comportements de `alien.py` lisibles depuis `alien_abilities.json` : `summon_on_hit` (premier délai après un calme,
  groupes et intervalle, limite d'aides vivantes, file d'attente), `summon_at_hp_threshold` (une fois par palier),
  `periodic_summon` (pendant le combat, limite par type), `spawn_on_death`, le kamikaze à seuil (`kamikaze_threshold` :
  attente, approche, explosion sur les PV restants, dégâts au vaisseau, disparition sans récompense, respawn si alien
  de carte) et la fuite à bas PV (`low_hp` : coin opposé, stationnement, régénération hors combat, retour).
  Le kind de chaque type (`tip`, abilities) accompagne l'alien ; la table de tous les types est envoyée à la carte
  (`MapCmd::Kinds`) avec `low_hp` et la taille de carte. Tests `crates/lo-world/tests/abilities.rs` (invocation sur
  coup, palier, mort, kamikaze, fuite/réparation). `game_diff ready` **380/380, 0 différence** et `--map=16`
  **347/347, 0 différence** ; scénarios réseau verts. **Reste** (tranches suivantes) : effets visuels de la
  lueur/essaim, salves de lanceur, `cloak_breaker`, `anger`, contrôles inversés.

- [x] **17. Panneau — réglages du jeu** — `lo-panel::settings_api` porte `/api/settings` (schéma, groupes,
  valeurs, défauts, presets, modèles, sauvegardes du profil actif, écriture nettoyée), `/api/settings/reset`,
  `/settings/presets`, `/settings/copy`, `/settings/save_template`, `/settings/delete_template`, `/settings/export_code`,
  `/settings/import_check` et `/settings/import_template`. Le schéma embarqué est réexporté du fork
  (`tools/settings_diff/export_schema.py`, 163 réglages) et `settings_diff` reste à **0 différence** (403 documents,
  1 278 600 valeurs). Nouvel outil `tools/panel_diff/compare.py` : les deux panneaux sur la même sauvegarde, jeton et
  POST avec `Origin`, **12 étapes, 0 différence** (les octets zlib du code d'export sont comparés décodés : les deux
  bibliothèques ne compriment pas à l'identique). **Reste** : `/api/settings/export_file` et `/import_file` (dialogues
  natifs, à adapter à un panneau sans fenêtre), la traduction des libellés (le panneau reste en anglais) et les autres
  points d'accès.

- [x] **18. Panneau — sauvegardes** — `lo-panel::saves_api` porte `/api/saves` (liste et résumés : pilote,
  compagnie, niveau et seuils `levels.json`, vaisseau, carte (`spacemap-config.xml`), EP/honneur/crédits/uridium,
  clan, drones, P.E.T., taille, sauvegarde active, corbeille, compagnies), `/api/saves/active`, `/rename`, `/note`,
  `/copy` (identifiant `slugify`, profil/réglages/web settings), `/delete` (corbeille datée, active suivante),
  `/undo` et `/empty_trash`. `tools/panel_diff` couvre maintenant **107 étapes, 0 différence** (horodatages
  normalisés). **`/api/saves/new`** aussi : profil neuf par `Profile::load` (`_migrate` compris), valeurs de départ,
  station d'accueil, meta et réglages source ; le profil écrit est identique octet pour octet à `profile_tool.py new`
  (taille comprise). Corrigé au passage : la fenêtre `xeno_resonator` manquait à `Profile::migrate` et les nouvelles
  fenêtres étaient insérées dans l'ordre inverse de `add_windows` (« après l'objet Return of Hero » recalculé à chaque
  insertion) ; fixture `gen_migrate.py` régénérée (16 cas). **`/api/saves/admin`** aussi : schéma du groupe `manager`,
  valeurs du profil avec défauts, écriture des seules clés admin. **`/api/calendar`** aussi : événements
  (`event_calendar`/`event_schedule`), périodes et plages actives, sessions nommées, prochaine période, catégories et
  fonctionnalités, conflits avec l'événement qui les supprime, état du panneau et tri. **`/api/events`** aussi : liste,
  cartes Season/Battle Pass (`pass_status`) et POST des choix (`all`/`type`, `changes`, conflits remis au calendrier).
  **`/api/status`** aussi (panneau seul) : ports lus dans `/proc/net/tcp`, sauvegarde active et `world_info`, résumé
  des réglages, événements annuels, avertissements (client, Wine/Proton, port 80), multi-client et état du panneau.
  **Copies de sécurité** aussi (`/api/backups`, `buy`, `restore`, `delete`, `note`, `new_save`) : résumés et notes,
  rotation `auto`/`before`, copie de sécurité avant restauration et nouvelle sauvegarde depuis une copie. **`/api/ports`**
  aussi (écoute `/proc/net/tcp`, propriétaire par inode, `ps`), comparé sans serveur ; le cas occupé dépend de la machine.
  **`/api/worlds` et `/api/world`** aussi : liste (standard + mondes personnalisés), couvertures, sauvegardes et leur
  monde, utilisateurs, résumé d'un monde avec les changements par section, liste d'objets de l'éditeur et monde par
  défaut d'une sauvegarde (`/api/saves/world`). **`/api/world/section?section=maps`** aussi (données standard + patches
  du monde via `GameData`, changements par carte), les sections `alien_spawns`, `auction`, `boxes`, `economy`, `events` et `quests`, le détail d'une quête, et `/api/world/map` (canevas d'une carte : aliens,
  portails, station, layout, minerais, changements) ; les autres sections répondent encore `Unknown section.`). **Reste** :
  `export`/`import` (zip et dialogues),
  l'éditeur de personnage, les sauvegardes (backups), les autres points d'accès.

- [x] **19. Aliens — capsules de l'Emperor Sibelon et disparition** — `lo-world::abilities` porte le reste
  d'`alien.py` autour des Emperors, avec les messages `SessionMsg::Selection` (les valeurs de l'alien ciblé suivent
  les coups et les soins, filtrées par la cible de chaque session), `SessionMsg::Log` (une ligne de `gs.log` écrite
  par les sessions de la carte) et `SessionMsg::Deselect` (la cible perdue quand l'alien disparaît). **Capsules** :
  une fois accéléré (`speed_skill`), l'Emperor dépose une capsule (`AssetCreateCommand` type 45 `BUFF_CAPSULE`,
  dessins 33/34/35) toutes les `interval_sec` jusqu'à `count`, à au moins 2 500 unités du joueur (`far_spot`) ; il
  marche vers la plus proche (au-delà de `harvest_distance`) et la collecte après `collect_ms`
  (`StartCapsuleCollectCommand`, `StopCapsuleCollectCommand`/`AssetRemoveCommand`) : `hp`/`shield` rendent 10 % du
  maximum, `damage` ajoute 10 % de dégâts et pose `weakness` 10 % sur les vaisseaux pendant 1 h (source `kapsul_<id>`,
  levée à sa mort) ; `EmperorSibelonBuffRingCommand` (rayon 300) suit la collecte. Une capsule disparaît si un joueur
  approche à `harvest_distance` ou si son propriétaire meurt, et elle est réannoncée au rechargement de carte
  (`resync`). **Disparition** (`disappear`, Emperor Lordakium) : les pertes de coque s'additionnent ; à `damage`,
  l'alien se téléporte dans un anneau de `distance` autour du joueur, perd la cible, laisse `fake` copies (1 PV,
  même modèle, `explode_on_death`, `uncounted` : ni récompense, ni boîte, ni respawn, ni événement), se soigne de
  `hp_sec`/`shield_per_sec` par seconde tant qu'il reste caché (un coup reçu lève `hidden`) et les copies
  disparaissent après `fake_lifetime_sec`. Tests `lo-world` (téléport/copies/désélection/expiration, soin caché,
  copie qui explose, faiblesse, capsules déposées puis collectées) ; `game_diff login/ready` **380/380, 0
  différence**, scénarios réseau verts en série, fmt/clippy/workspace/release verts. **Simplifié** : la faiblesse
  s'applique à tous les vaisseaux de la carte (une session par carte dans OpenOrbit), les journaux de la carte sont
  écrits par chaque session, et les copies n'envoient pas de `ShipRemoveCommand` explicite (la vue les retire).
  **Reste** : salves de lanceur et roquettes spéciales, `cloak_breaker` (camouflage du joueur), `anger` (2ᵉ
  attaquant), `reverse_controls`/`reverse_shot`/`slowing_shots`, invulnérabilité pendant les invocations, effets
  visuels.

- [x] **20. Aliens — salves de lanceur et roquettes spéciales** — `lo-world` suit `alien.rocket` : un alien dont
  la roquette est un `launcher` envoie la salve entière en un `HellstormAttackCommand` (`currentLoad = count`,
  `rocketType` = type de l'ECO-10, lu dans `items.json` et transmis par `MapCmd::Rockets`) et les dégâts tombent à
  l'arrivée de la dernière roquette (`salvo_time` : `max(1, distance/500)` + 0,3 + 0,5 × (count−1)/count). Les
  roquettes spéciales (Hexor, `rockets`) sont tirées au hasard dans `items.json` : leur uid part dans la ligne
  `0|v|…` et leur effet (`slow` 30 % 5 s pour la DCR-250, `frozen` 2 s pour la R-IC3) est posé sur le vaisseau à
  l'impact. Tests `lo-world` (salve et son `currentLoad`, uid et gel de la R-IC3) ; `game_diff login/ready`
  **380/380, 0 différence**, scénarios réseau verts en série, fmt/clippy/workspace/release verts. **Reste** : les
  messages de statistiques du joueur quand un effet s'ajoute (jauge de vitesse), qui demandent le modèle des
  effets de joueur ; `cloak_breaker`, `anger`, contrôles inversés et tirs ralentissants.

- [x] **21. Aliens — contrôles inversés, tirs ralentissants, dispersion** — `lo-world` porte les derniers
  comportements de joueur d'`alien.py` observables sans le modèle des statistiques : `reverse_controls` (sous
  `hp_ratio` ou `shield_ratio`, visuel 27 `MIRRORED_CONTROLS` activé puis fermé à la fin du dernier allongement,
  journal `<nom> reversed the controls (<sec> s)`), `reverse_shot` (au tir laser qui touche, `cooldown_sec`),
  `slowing_shots` (à portée, `speed_limit` ou `slow` sur le vaisseau, source `slow_<tip>` renouvelée, visuel texte
  optionnel) et `summons_scatter_on_death` (les invocations du mort cessent de poursuivre et disparaissent après un
  `lifetime_sec` tiré au hasard, sur les chemins de mort par combat et par poison). Tests `lo-world` (inversion et
  fermeture du visuel, inversion/ralentissement au tir, dispersion puis disparition) ; `game_diff login/ready`
  **380/380, 0 différence**, scénarios réseau verts en série, fmt/clippy/workspace/release verts. **Reste** :
  `cloak_breaker` (camouflage du joueur), `anger` (2ᵉ attaquant), messages de statistiques du joueur, effets
  visuels et invulnérabilité pendant les invocations.

- [x] **22. Aliens — invulnérabilité pendant les invocations** — `world.guarded` : tant qu'une invocation de
  l'alien (Battleray) est vivante, `lo-world::combat` ramène les dégâts à zéro (`AttackHitCommand` à 0, l'alien
  riposte et reste engagé) ; le premier coup, avant toute invocation, frappe normalement. Test `lo-world` (premier
  coup qui frappe et invoque, coups sans effet tant que l'invocation vit, dégâts de nouveau une fois morte) ;
  `game_diff login/ready` **380/380, 0 différence**, scénarios réseau verts en série, fmt/clippy/workspace/release
  verts. **Reste** : `cloak_breaker`, `anger`, `multi_target` (P.E.T.), messages de statistiques du joueur.

- [x] **23. Mort — tueur, cause et écran** — chaque coup d'alien passe son id et son nom à `MapState::hit`
  (laser, roquette, bombe collante, singularité, rayon de mort, explosion au contact, kamikaze, explosion à la
  mort) ; la radiation est la cause 2 et le reste la cause 4. `SessionMsg::Died` porte `killer_name` et `cause` ;
  la session construit l'écran avec `killerName` et `DestructionTypeModule.cause`, journalise
  `   player destroyed (<nom>): death screen` et, dès le deuxième écran, vide les options que le client garde
  (`KillScreenUpdateCommand`). `GameEvent::Died` nomme l'alien pour la raison des rangs et le carnet de bord. Test
  `lo-world` (message et événement) ; `game_diff login/ready` **380/380, 0 différence**, scénarios réseau verts en
  série, fmt/clippy/workspace/release verts. **Reste** : les options de réparation (station, portail, sur place,
  coupons), PvP, `XCP`.

- [x] **24. Mort — options de réparation** — l'écran de mort offre `world.repair_offers` : réparation gratuite à
  la station, au portail le plus proche (`death_screen.portal_uridium`) et sur place
  (`in_place_uridium`), prix multiplié par le réglage `repair_cost`, offertes si un coupon de réparation
  (`gates.voucher`) ou une carte à réparation gratuite (`free_repair`) s'applique ; textes localisés et
  remplacements `%COUNT%` selon `world.repair_options`, options conservées pour réafficher l'écran après un refus.
  `KillScreenRepairRequest` lit `selection.repairTypeValue` : station (plein, carte d'accueil), portail (plein au
  portail le plus proche du point de mort) ou sur place (`on_spot_hp` % des PV, bouclier vide,
  `on_spot_protection` secondes de protection) ; l'uridium est débité (`money_msgs`), le coupon consommé, la
  position et la coque écrites, la carte ranime le vaisseau (`MapCmd::Respawn`). Tests `lo-world` (renaissance,
  position, protection) ; `game_diff login/ready` **380/380, 0 différence**, scénarios réseau verts en série,
  fmt/clippy/workspace/release verts. La protection sur place envoie son visuel (33), se ferme à l'expiration et
  se lève au premier tir (`end_invuln(force=True)`, journal `attack protection ended`). Le rechargement après
  renaissance est porté (entrée 29). **Reste** : PvP, `XCP`.

- [x] **25. P.E.T. — lancement, arrêt et suivi en espace** — `lo-game::pet` expose les valeurs dérivées du profil
  (`uid`, `level`, `name`, `fuel`, `hp`/`shield` courants, `hp_max` avec les G-HP1 et l'AI-HP, `shield_max` avec
  les générateurs, leurs niveaux et le bonus PX01, `ship_type` par design ou niveau, `next_xp`, `lasers`) et les
  messages `PetInitializationCommand`, `PetStatusCommand`, `PetHeroActivationCommand`. `PetRequest`
  LAUNCH/DEACTIVATE/TOGGLE : lancement (P.E.T. passif, position à `follow_distance` du vaisseau décidée par la
  carte et renvoyée à la session, `0|A|STM|msg_pet_activated`), refus si détruit (`msg_pet_is_dead` + bouton de
  réparation) ou sans carburant (`msg_pet_no_fuel_to_launch`), arrêt
  (`PetDeactivationCommand`, `ShipRemoveCommand`, initialisation, `msg_pet_deactivated`) et arrêt automatique à la
  mort du vaisseau. `lo-world` porte l'entité P.E.T. (`MapCmd::PetActivate`/`PetDeactivate`) qui suit son
  vaisseau (`pet.follow` : derrière lui en mouvement, à `follow_distance` à l'arrêt, `MoveCommand` du P.E.T.) et
  disparaît avec lui au départ ou à la mort. Test `lo-world` (suivi derrière le vaisseau, arrêt) ; `pet_diff`
  **675 requêtes, 4 375 valeurs, 0 différence** ; `game_diff login/ready` **380/380, 0 différence** ; scénarios
  réseau verts en série ; fmt/clippy/workspace/release verts. **Reste** : gears et raccourcis
  (`PetGearActivationRequest`), carburant et HEAT en vol, collecte, combat, réparation/relance, XP/niveaux.

- [x] **26. P.E.T. — carburant en vol et HEAT au lancement** — `lo-game::pet` expose `fuel_msg`,
  `fuel_per_min` (taux du niveau × protocole AI-FU × `1 + 0,05 × niveau HEAT` × multiplicateur `pet_fuel` du
  panneau ; les multiplicateurs des gears viendront avec eux) et `heat_msg_for` (état HEATING/STABLE quand le
  P.E.T. est en l'air). La session consomme le carburant sur son tick de 100 ms (`pet.fuel_clock`), écrit le
  profil, envoie la jauge au plus toutes les 10 s, l'avertissement à 10 % (`msg_pet_running_out_of_fuel`) et, à
  sec, `PetFuelUpdateCommand`, `PetOutOfFuelCommand`, l'initialisation puis l'arrêt complet
  (`PetDeactivationCommand`, `ShipRemoveCommand`, `msg_pet_out_of_fuel`). Le lancement envoie aussi
  `PetHeatUpdateCommand` avec l'état actif et initialise la jauge de carburant. Test `lo-game` (messages
  d'espace : valeurs, `petMaxFuel` entier, taux de carburant du niveau 0) ; `pet_diff` **675 requêtes, 4 375
  valeurs, 0 différence** ; `game_diff login/ready` **380/380, 0 différence** ; scénarios réseau verts en série ;
  fmt/clippy/workspace/release verts. **Reste** : gears et raccourcis, collecte, combat, réparation/relance,
  XP/niveaux, hangar.

- [x] **27. P.E.T. — gears** — `lo-game::pet` expose `leveled('gears')`, `installed_gears` (type → loot, valeurs au
  niveau par `at_level`, niveau), `gear_list` (passif et garde toujours, puis les gears installés triés, utilisables
  si leur type travaille en espace et sans valeur `none`), `gear_msgs` (`PetGearAddCommand` par gear) et
  `select_msg` (`PetGearSelectCommand`). `PetGearActivationRequest` lit `gearTypeToActivate.typeValue` : un P.E.T.
  arrêté est d'abord lancé si le gear est utilisable (`launch_into`), puis le gear est sélectionné (`pet.gear`) et
  `PetGearSelectCommand` renvoyé ; un gear inutilisable renvoie la sélection courante. Le lancement envoie aussi la
  liste des gears et la sélection. Test `lo-game` (liste passif/garde/gear installé, messages) ; `pet_diff` **675
  requêtes, 4 375 valeurs, 0 différence** ; `game_diff login/ready` **380/380, 0 différence** ; scénarios réseau
  verts en série ; fmt/clippy/workspace/release verts. **Reste** : effets des gears (collecteurs, locators,
  Kamikaze, HP Link, balises, Heat Release), cooldowns et buffs, combat, réparation/relance, XP/niveaux, hangar.

- [x] **28. P.E.T. — XP et niveaux** — `lo-game::pet::gain_xp` donne au P.E.T. en espace sa part d'EP
  (`items.json` `pet.ep_share`, 5 %), avec les bonus `pet_ep` (boosters/protocoles) et le multiplicateur `pet_ep` du
  panneau ; il écrit `ep` et `level` (montée tant que le seuil du niveau suivant est atteint), renvoie
  `PetExperiencePointsUpdateCommand` et, à chaque niveau, `PetLevelUpdateCommand` (niveau, EP du suivant, design,
  `expansionStage` 1) puis `PetStatusCommand`, avec le journal `P.E.T. leveled up: <niveau>`. La session l'appelle
  dans le paiement des récompenses (`Reward`) quand le P.E.T. est en l'air. Test `lo-game` (500 EP sur 10 000,
  passage du niveau 1 et messages) ; `pet_diff` **675 requêtes, 4 375 valeurs, 0 différence** ; `game_diff
  login/ready` **380/380, 0 différence** ; scénarios réseau verts en série ; fmt/clippy/workspace/release verts.
  **Reste** : les autres sources d'EP (quêtes, boutique, boîtes) à brancher sur `gain_xp`, collecte, combat, effets
  des gears, réparation/relance, hangar.

- [x] **29. Mort — rechargement du client après renaissance** — `lo-game::bundles::gemi` expose `@gemi` seul
  (`ShipInitializationCommand` avec les valeurs et la position du profil) et la réparation au portail ou sur place
  envoie `world.reload_msgs` : `@gemi` puis les `AssetCreateCommand` de la carte (`templates.world_msgs`), et
  repasse `map_pending`/`map_ready` pour que le `ReadyRequest` du client reconstruise le bundle de préparation et
  que la carte se réannonce (`world.resend`). Non vérifié avec un vrai client dans cet environnement ; la séquence
  suit `world.reload_msgs` et le `ReadyRequest` de `game.py`. `game_diff login/ready` **380/380, 0 différence**,
  scénarios réseau verts en série, fmt/clippy/workspace/release verts.

- [x] **30. PvP — laser entre joueurs** — `MapCmd::ShipInfo` donne `(vivant, faction, nom)` d'un vaisseau et
  `lo-world::combat::attack_ship` porte `world.hero_laser` sur une cible joueur : portée et cadence, faiblesse du
  tireur, `AttackHitCommand` aux deux clients, mort de la victime (`ShipDestroyedCommand`, `Died` avec le nom du
  tueur et la cause 0, `KillerKind::Player`), explosion chez le tireur et `GameEvent::Kill` avec
  `VictimKind::Player` (compteurs de rangs/succès). La session route `AttackLaserRequest` vers un joueur et applique
  `player_combat.attack_error` pour ce qui ne dépend ni des clans, ni des groupes, ni des zones de paix :
  `company_pvp` du panneau, interdiction sur les cartes de départ (X-1/X-2 de la compagnie,
  `no_attack_on_start_maps`) et avertissement `friendlyfire` une fois. Test `map_sim` (deux joueurs, dégâts,
  mort, tueur et cause). `game_diff login/ready` **382/382, 0 différence**, scénarios réseau verts en série,
  fmt/clippy/workspace/release verts. **Reste** : récompenses PvP (`player_combat.on_kill` : honneur/EP par
  compteur quotidien, pénalité de compagnie), roquettes PvP, clans/groupes et zones de paix (DMZ), `XCP`.

- [x] **31. PvP — roquettes** — `AttackRocketRequest` sur un joueur passe par `player_combat.rocket` : mêmes
  vérifications que le laser (`pvp_allowed`), roquette ordinaire seulement (les roquettes spéciales n'ont pas
  encore d'effet côté joueur et sont ignorées), `MapCmd::Attack` avec le type 0 et le même chemin de dégâts/mort que
  le laser (`attack_ship`). Simplifié : pas de temps de vol ni de groupe de recharge côté carte (le laser et la
  roquette du joueur appliquent déjà les dégâts immédiatement), et les dégâts PvP utilisent `damage` (le
  `pvp_damage` de la BDR-1211 viendra avec les valeurs PvP). `game_diff login/ready` **382/382, 0 différence**,
  scénarios réseau verts en série, fmt/clippy/workspace/release verts. **Reste** : récompenses PvP, roquettes
  spéciales, clans/groupes/zones de paix, `XCP`.

- [x] **32. PvP — sélection d'un joueur** — `MapCmd::ShipSelection` renvoie les PV/bouclier vivants du vaisseau
  et leurs maxima ; `ShipSelectRequest` sur une cible qui n'est pas un alien envoie `ShipSelectionCommand`
  (`shipType` 0, valeurs vivantes, sans indication d'attaque) comme `world.player_selection`. Test `lo-world`
  (valeurs vivantes après un coup) ; `game_diff login/ready` **382/382, 0 différence**, scénarios réseau verts en
  série, fmt/clippy/workspace/release verts. **Reste** : récompenses PvP, roquettes spéciales, clans/groupes/zones
  de paix, `XCP`.

- [x] **33. PvP — récompenses et pénalité** — `SessionMsg::PlayerKilled` (victime, nom, classe, faction) part
  vers le tueur à la mort ; la session applique `player_combat.on_kill` : pour un ennemi, compteur quotidien par
  victime (`pvp_daily`) et facteur `push_step`/`push_threshold` (`msg_pusher_no_pushing` et
  `pusher_info_no_reward` au-delà), puis EP et honneur de `destroy_rewards` selon la classe de la victime
  (`ranks.json` `ship_points`), lignes `0|LM|ST|EP|…` et `0|LM|ST|HON|…` (et `pusher_info_less_reward` quand le
  facteur baisse) ; pour sa propre compagnie, `friendly_kills`, compteur `friendly`, honneur négatif doublé à chaque
  fois (`friend_honor`), crédits prélevés jusqu'à `friend_credits`, note `history_friendly_kill`, lignes HON/CRE et
  `friendlyfire`. La carte reçoit la classe du vaisseau (`MapCmd::ShipLoot`, envoyé après le `Join`). Test `map_sim`
  (message `PlayerKilled`). `game_diff login/ready` **382/382, 0 différence**, scénarios réseau verts en série,
  fmt/clippy/workspace/release verts. **Simplifié / reste** : pas de montée de niveau sur l'EP (le chemin de
  récompense existant ne la fait pas non plus), facteur Spaceball (4-4) et points de drones non portés, roquettes
  spéciales, clans/groupes/DMZ, `XCP`.

- [x] **34. P.E.T. — réparation d'un P.E.T. détruit** — `PetRequest` REPAIR_DESTROYED : `pet.repair` vérifie
  `repair_cost` (gratuit avec Premium/gratuit aux niveaux 0-2, sinon uridium × `service_price`), refuse avec
  `not_enough_uridium` et le bouton de réparation s'il manque de l'uridium, sinon débite (`repair_pet`), remet le
  P.E.T. vivant avec `repair_hp` (5 %) de ses PV et son bouclier plein, et renvoie `PetRepairCompleteCommand`,
  l'initialisation, le bouton et `money_msgs`. Test `lo-game` (2 500 PV sur 50 000, coût 0) ; `pet_diff` **675
  requêtes, 4 375 valeurs, 0 différence** ; `game_diff login/ready` **382/382, 0 différence** ; scénarios réseau
  verts en série ; fmt/clippy/workspace/release verts. **Reste** : achat de carburant au raccourci, effets des
  gears, collecte, combat, hangar.

- [x] **35. P.E.T. — achat de carburant** — `PetRequest` HOTKEY_BUY_FUEL : `fuel_buy` (1 000 unités pour 250 U, prix
  `service_price` du panneau) n'est possible qu'avec le P.E.T. en l'air
  (`log_msg_bought_fuel_hotkey_inactive`), avec de la place dans le réservoir
  (`log_msg_bought_fuel_hotkey_full`) et assez d'uridium (`not_enough_uridium`) ; sinon le carburant est ajouté,
  l'uridium débité (`buy_PETFUEL`), la jauge, `log_msg_bought_fuel_hotkey` et `money_msgs` envoyés, journal
  `   P.E.T. fuel bought: +1000 (250 U)`. Test `lo-game` (1 000 unités / 250 U) ; `pet_diff` **675 requêtes,
  4 375 valeurs, 0 différence** ; `game_diff login/ready` **382/382, 0 différence** ; scénarios réseau verts en
  série ; fmt/clippy/workspace/release verts. **Reste** : effets des gears, collecte, combat, hangar.

- [x] **36. P.E.T. — relance après changement de carte** — quand le client recharge la carte (`ReadyRequest`, l'ancien
  P.E.T. a quitté la carte précédente avec la session), une session dont le P.E.T. était en l'air le relance après
  le bundle de préparation (`pet.on_ready` : `pet_launch`, messages d'activation/statut/gears/HEAT, sans
  `msg_pet_activated`). Le P.E.T. reste arrêté après une mort. `game_diff login/ready` **382/382, 0 différence**,
  scénarios réseau verts en série, fmt/clippy/workspace/release verts. **Reste** : effets des gears, collecte,
  combat, hangar.

- [x] **37. P.E.T. — tir de garde** — `lo-game::pet::laser_damage` calcule le tir du P.E.T. (lasers équipés, part
  de dégâts du niveau, protocoles AI-LA/AI-AL, multiplicateur de munition, tirage) ; la session, sur son tick de
  100 ms, tire quand le gear est `GUARD`/`COMBO_GUARD` (2/12) et qu'un vaisseau a une cible, avec la cadence du
  laser, via `MapCmd::PetAttack`. La carte (`pet_attack`) vérifie le gear (`MapCmd::PetFighting`, envoyé au
  lancement et à chaque sélection), la portée depuis la position du P.E.T. et l'absorption du bouclier de l'alien,
  puis envoie `AttackLaserRunCommand` et `AttackHitCommand` au propriétaire ; à la mort : `ShipDestroyedCommand`,
  récompense, événement `Kill` et comptage Infiltration. Un P.E.T. relancé après une carte garde son gear. Test
  `lo-world` (tir, mort, messages) et `lo-game` (sans laser, 0 dégât) ; `pet_diff` **675 requêtes, 4 375 valeurs,
  0 différence** ; `game_diff login/ready` **382/382, 0 différence** ; scénarios réseau verts en série ;
  fmt/clippy/workspace/release verts. **Reste** : collecteurs/locators, Kamikaze/liens/balises, HEAT en vol,
  absorption du P.E.T. et sa destruction, hangar.

- [x] **38. P.E.T. — HEAT en vol** — `lo-game::pet` expose `add_heat` (bornes 0..maximum, `heat_time`, niveau
  changé), `heat_gain` (taux au repos, taux de combat en combat, protocole AI-AH, 10 % par gear/protocole),
  `heat_combat_sec`, `heat_now` et `hp_msg`. La session, une fois par seconde (`pet.next_second`), calcule le gain
  selon le combat (`combat_at` ou dernier tir du P.E.T. dans `combat_sec`) et l'ajoute : au changement de niveau,
  journal `   P.E.T. HEAT level <n> (<points> points)`, `PetHeatUpdateCommand` et `PetHitpointsUpdateCommand`
  (bonus de PV) ; sinon la jauge part au plus toutes les 5 s. Le tir de garde marque le dernier combat. Test
  `lo-game` (gain au repos, passage du niveau 1 à 75) ; `pet_diff` **675 requêtes, 4 375 valeurs, 0 différence** ;
  `game_diff login/ready` **382/382, 0 différence** ; scénarios réseau verts en série ;
  fmt/clippy/workspace/release verts. **Reste** : `stats_msgs` du vaisseau au changement de niveau, collecteurs et
  autres effets de gears, dégâts au P.E.T., hangar.

- [x] **39. P.E.T. — arrêt du tir et journal** — `PetLaserAttackStopCommand` et `AttackAbortLaserCommand` partent
  quand la cible disparaît ou change, quand le gear quitte le combat ou à l'arrêt du P.E.T. ; le premier tir sur
  une nouvelle cible journalise `   P.E.T. firing: <nom> (<n> lasers, <munitions>)`, et `pet_stop` envoie l'arrêt
  avant la désactivation. `game_diff login/ready` **382/382, 0 différence** ; scénarios réseau verts en série ;
  fmt/clippy/workspace/release verts.

- [x] **40. Apothéose — semaine et fenêtres de collecte** — `lo-game::apotheosis` porte `apotheosis.ensure` :
  l'événement actif (`event_calendar`), la semaine ISO (`week_id`), les fenêtres du lundi au samedi (ou tranches de
  deux heures avec « Session events always open ») et l'état du profil (`week`, `level`, `defeats`, `participation`,
  `last_hit`, `damage`, `windowed`, `points`, `state`) ; à l'ouverture d'une fenêtre, `state = collecting`, notice
  `kristallon_apotheosis_start_event` et journal `   Kristallon Apotheosis: collection started`, à la fermeture
  `finished` + `kristallon_apotheosis_not_completed`, et un état `boss` expiré repasse à `finished`. La session
  l'appelle au `ReadyRequest` (journal, notices remises au tick d'une seconde comme `extra.tick`) et à chaque tick
  d'événement. Test `lo-game` (fenêtre ouverte, semaine ISO, événement actif au calendrier) ; `game_diff
  login/ready` **382/382, 19 lignes de journal, 0 différence** ; scénarios réseau verts en série ;
  fmt/clippy/workspace/release verts. **Reste** : collecte (aliens, points, portail), combat du boss et
  récompenses, classement virtuel de la semaine.

- [x] **41. P.E.T. — collecteur automatique (`AUTO_LOOT`)** — `MapCmd::PetGear` porte le gear sélectionné et sa
  portée (`PetGear` remplace `PetFighting` ; la session envoie le gear au lancement et à chaque sélection, avec
  `pet.gear_value(..., "range")`). La carte (`pet.collect_step`) prend les boîtes à portée de la portée du gear
  autour du vaisseau, choisit la plus proche du P.E.T., l'y fait voler à 1,5 × sa vitesse et la collecte à
  l'arrivée sans vérifier la distance du joueur (`pet_take_box` : `BoxCollected`, `RemoveCollectableCommand`) ; le
  gear de combat (2/12) reste le seul à tirer. Test `lo-world` (boîte prise par le P.E.T.) ; `pet_diff` **675
  requêtes, 4 375 valeurs, 0 différence** ; `game_diff login/ready` **382/382, 0 différence** ; scénarios réseau
  verts en série ; fmt/clippy/workspace/release verts. **Reste** : collecteur de minerais (`AUTO_RESOURCE`),
  conditions de cargaison/boîtes de butin, locators, autres gears, dégâts au P.E.T., hangar.

- [x] **42. P.E.T. — collecteur de minerais (`AUTO_RESOURCE`)** — même sélection que les boîtes (portée du gear
  autour du vaisseau, la plus proche du P.E.T.), le P.E.T. vole au minerai à 1,5 × sa vitesse, attend le faisceau
  (`ores.harvest_sec`, 0,5 s, `ore_delay` porté par `PetGear`) puis récolte sans vérifier la distance du joueur
  (`pet_take_ore` : `OreMined`, `RemoveCollectableCommand`). Test `lo-world` (minerai récolté). `pet_diff` **675
  requêtes, 4 375 valeurs, 0 différence** ; `game_diff login/ready` **382/382, 0 différence** ; scénarios réseau
  verts en série ; fmt/clippy/workspace/release verts. **Reste** : faisceau visuel du collecteur, minerais
  occupés/conditions de cargaison, locators, Kamikaze/liens/balises, dégâts au P.E.T., hangar.

- [x] **43. P.E.T. — locators** — `MapCmd::LocatorTargets` donne les ids clients des PNJ hostiles et les types de
  minerais de la carte, `MapCmd::LocatorSpot` le point le plus proche de la cible choisie dans la portée du gear
  (`infinite_pet_range` du panneau en option) ; `lo-game::pet` ajoute `select_msg_opt` (`optionalParams` de la
  cible choisie) et `locator_msg` (`PetLocatorGearInitializationCommand`). La session garde `pet_locate` et
  `pet_targets_sent` : listes envoyées au lancement et à chaque sélection, rafraîchies toutes les 5 s si elles
  changent, et `PetGearLocatorUpdate` chaque seconde avec `(-1, -1)` sans cible. Tests `lo-game` (sélection et
  liste) et `lo-world` (listes et points). `pet_diff` **675 requêtes, 4 375 valeurs, 0 différence** ; `game_diff
  login/ready` **382/382, 0 différence** ; scénarios réseau verts en série ; fmt/clippy/workspace/release verts.
  **Reste** : Kamikaze, HP Link, balises, Heat Release, Repair/Combo Repair, Trade Pod, dégâts au P.E.T., hangar.

- [x] **44. P.E.T. — G-REP et recharge du bouclier** — `lo-game::pet` expose `out_of_combat_sec` (5 s),
  `shield_regen` (4 % par seconde) et `shield_msg`. Chaque seconde, hors combat (`combat_at` ou dernier tir du
  P.E.T.), le gear `REPAIR_PET` (9) soigne le P.E.T. de son `hp_sec` (`PetHitpointsUpdateCommand`) et le bouclier
  du P.E.T. remonte de `max(1, max × shield_regen)` (`PetShieldUpdateCommand`). Test `lo-game` (message de
  bouclier et cadences). `pet_diff` **675 requêtes, 4 375 valeurs, 0 différence** ; `game_diff login/ready`
  **382/382, 0 différence** ; scénarios réseau verts en série ; fmt/clippy/workspace/release verts. **Reste** :
  Combo Repair (soin du vaisseau), Kamikaze, HP Link, balises, Heat Release, Trade Pod, dégâts au P.E.T., hangar.

- [x] **45. P.E.T. — Combo Ship Repair (G-CSR2)** — chaque seconde, gear 11 : si le vaisseau est blessé hors
  combat, `now >= csr_end/csr_ready` et le carburant couvre `extra_fuel × pet_fuel`, la fenêtre de 5 s
  (`duration_sec`) s'ouvre, le carburant est débité et `AbilityEffectActivationCommand` (101, du P.E.T. au
  vaisseau) part ; pendant la fenêtre, le vaisseau est soigné de `hp_sec` (`HitpointInfoCommand`) et la carte suit
  (`MapCmd::HealShip`). Le refroidissement (`cooldown_sec`, 15 s) court après la fenêtre. Tests `lo-world` (soin de
  la carte, plafond) ; `pet_diff` **675 requêtes, 4 375 valeurs, 0 différence** ; `game_diff login/ready`
  **382/382, 0 différence** ; scénarios réseau verts en série ; fmt/clippy/workspace/release verts. **Reste** :
  `heal_msgs` (+HP), Kamikaze, HP Link, balises, Heat Release, Trade Pod, dégâts au P.E.T., hangar.

- [x] **46. P.E.T. — nombre de soin du Combo Repair** — le soin du G-CSR2 envoie aussi `heal_msgs`
  (`0|A|HL|<uid>|<uid>|HPT|<nouveau>|<gain>`, le nombre vert au-dessus du vaisseau) quand les PV montent, et
  `MapCmd::HealShip` reçoit le gain réel (plafonné), pas le `hp_sec` nominal. `pet_diff` **675 requêtes, 4 375
  valeurs, 0 différence** ; `game_diff login/ready` **382/382, 0 différence** ; scénarios réseau verts en série ;
  fmt/clippy/workspace/release verts. **Reste** : Kamikaze, HP Link, balises, Heat Release, Trade Pod, dégâts au
  P.E.T., hangar.

- [x] **47. P.E.T. — bouton du G-REP** — chaque seconde, si le gear 9 est installé, `PetGearActivationChangeCommand`
  (`gearType` 9) part quand l'état change : actif tant que le P.E.T. est blessé, inactif une fois plein
  (`pet.each_second`). `pet_diff` **675 requêtes, 4 375 valeurs, 0 différence** ; `game_diff login/ready`
  **382/382, 0 différence** ; scénarios réseau verts en série ; fmt/clippy/workspace/release verts. **Reste** :
  Kamikaze, HP Link, balises, Heat Release, Trade Pod, dégâts au P.E.T., hangar.

- [x] **48. P.E.T. — HP Link (visuel et durée)** — `lo-game::pet::link_visual` (modificateur 86, attribut le
  vaisseau lié). Sélectionner le gear 16 en espace ouvre le lien (`link_end = now + duration_sec`,
  `VisualModifierCommand` 86 actif) ; un autre gear ou la fin de la durée le ferme (`pet.end_link` : visuel
  inactif, retour au gear 2 par `PetGearSelectCommand`, `PetGearActivationChangeCommand` 16 inactive). Les dégâts
  transférés au P.E.T. (`link_take`) restent à porter avec les dégâts au P.E.T. `pet_diff` **675 requêtes, 4 375
  valeurs, 0 différence** ; `game_diff login/ready` **382/382, 0 différence** ; scénarios réseau verts en série ;
  fmt/clippy/workspace/release verts. **Reste** : transfert des dégâts de HP Link et de son cooldown (240 s),
  Kamikaze, balises, Heat Release, Trade Pod, dégâts au P.E.T., hangar.

- [x] **49. P.E.T. — HP Link, transfert des dégâts** — la carte porte les PV/bouclier du P.E.T. (`PetActivate`) et
  `MapCmd::PetLink` ; `hit` déduit les dégâts de coque du vaisseau lié des PV du P.E.T. (`pet.link_take`), envoie
  `SessionMsg::PetDamaged` (profil mis à jour) et, à zéro PV, retire l'unité et `PetDestroyed` (la session marque
  le P.E.T. détruit et envoie `ShipDestroyedCommand`, `ShipRemoveCommand`, `PetIsDestroyedCommand`,
  l'initialisation et le bouton de réparation, journal `   P.E.T. destroyed`). Le lien se ferme au changement de
  gear, à la fin de la durée ou à l'arrêt, et pose le cooldown de 240 s (`pet.ready[HP_LINK]`) qui empêche de le
  rouvrir. Test `lo-world` (transfert, destruction, dégâts restants au vaisseau). `pet_diff` **675 requêtes, 4 375
  valeurs, 0 différence** ; `game_diff login/ready` **382/382, 0 différence** ; scénarios réseau verts en série ;
  fmt/clippy/workspace/release verts. **Reste** : dégâts des aliens au P.E.T. (`multi_target`), Kamikaze,
  balises, Heat Release, Trade Pod, hangar.

- [x] **50. P.E.T. — sélection de l'unité** — `MapCmd::PetSelection` renvoie les PV/bouclier du P.E.T. du joueur et
  leurs maxima ; `ShipSelectRequest` sur l'identifiant du P.E.T. envoie `ShipSelectionCommand` avec son type
  (`pet.ship_type`) et ses valeurs (`pet.selection_msg`). Test `lo-world` (propriétaire, mauvais id, autre joueur).
  `pet_diff` **675 requêtes, 4 375 valeurs, 0 différence** ; `game_diff login/ready` **380/380, 0 différence**
  (fenêtre d'Apothéose refermée) ; scénarios réseau verts en série ; fmt/clippy/workspace/release verts. **Reste** :
  Kamikaze, balises, Heat Release, Trade Pod, `stats_msgs` HEAT, hangar.

- [x] **51. P.E.T. — Heat Release (G-HR1)** — `lo-game::pet::release_visual` (modificateur 107). Sélectionner le
  gear 20 en espace, hors cooldown et avec de la HEAT, ouvre 4 s de relâchement : chaque seconde la HEAT baisse de
  `heat_sec` (sans délai de refroidissement), le P.E.T. dépense `hp_sec` (jamais sous 1 PV), les aliens dans
  `range` prennent `damage_per_sec` (`MapCmd::PetBlast`, absorption du bouclier, morts et récompenses comme le tir),
  avec `PetHitpointsUpdateCommand`/`PetHeatUpdateCommand` ; le relâchement s'arrête à la fin, à HEAT nulle ou quand
  les PV ne suffisent plus (`end_release` : visuel fermé, retour au gear 2, `PetGearActivationChangeCommand` 20
  inactive, cooldown 60 s). Un autre gear choisit met fin au relâchement de la même façon. Test `lo-world` (blast
  autour du P.E.T.). `pet_diff` **675 requêtes, 4 375 valeurs, 0 différence** ; `game_diff login/ready` **380/380,
  0 différence** ; scénarios réseau verts en série ; fmt/clippy/workspace/release verts. **Reste** : Kamikaze,
  balises, Trade Pod, `stats_msgs` HEAT, hangar.

- [x] **52. P.E.T. — raccourcis de gear** — `pet.gear_request` est extrait dans `pet_gear_select` et `PetRequest`
  HOTKEY_GUARD (3) / HOTKEY_REPAIR_SHIP (5) y passent avec `launch_into` : le gear 12 (Combo Guard) s'il est
  installé sinon 2, ou le 11 (Combo Repair) sinon 9 ; un P.E.T. arrêté est d'abord lancé. `pet_diff` **675 requêtes,
  4 375 valeurs, 0 différence** ; `game_diff login/ready` **380/380, 0 différence** ; scénarios réseau verts en
  série ; fmt/clippy/workspace/release verts. **Reste** : Kamikaze, balises, Trade Pod, `stats_msgs` HEAT, hangar.

- [x] **53. P.E.T. — Kamikaze (G-KK1)** — sélection du gear 10 refusée sur les cartes de départ (STM
  `msg_pet_kamikaze-gear_not_on_start_maps`) et pendant le cooldown ; chaque seconde, si le vaisseau ou le P.E.T.
  est sous `threshold` et que le vaisseau a une cible, le P.E.T. explose (`MapCmd::PetKamikaze`) : tous les aliens
  à `range` prennent `damage` (absorption, morts, récompenses), l'unité est détruite (`PetDestroyed`, messages de
  destruction et bouton de réparation), le gear revient à 2, l'activation 10 s'éteint et le cooldown
  (`cooldown_sec`) démarre. Test `lo-world` (dégâts, destruction). `pet_diff` **675 requêtes, 4 375 valeurs,
  0 différence** ; `game_diff login/ready` **380/380, 0 différence** ; scénarios réseau verts en série ;
  fmt/clippy/workspace/release verts. **Reste** : vol vers la cible (charge) et effets des roquettes, balises,
  Trade Pod, `stats_msgs` HEAT, hangar.

- [x] **54. P.E.T. — charge du Kamikaze** — `MapCmd::PetCharge` : le P.E.T. vole à sa vitesse vers la cible du
  vaisseau (jusqu'à 4 jambes, `recharge`) et explose à portée (`range/2`) ou quand la cible disparaît, avec le blast
  Kamikaze (`PetKamikaze` : dégâts à `range`, destruction, cooldown). Le tir de garde n'est plus interrompu par la
  charge. Test `lo-world` (vol puis explosion). `pet_diff` **675 requêtes, 4 375 valeurs, 0 différence** ;
  `game_diff login/ready` **380/380, 0 différence** ; scénarios réseau verts en série ;
  fmt/clippy/workspace/release verts. **Reste** : balises (bonus du vaisseau), Trade Pod, Mega Mine,
  `stats_msgs` HEAT, hangar.

- [x] **55. `lo-server` — assemblage** — `lo-server::serve` porte le corps de `libreorbit serve` : un processus
  qui démarre le panneau, le web, le jeu et le tchat (options du jeu, du web et du panneau transmises), et
  `libreorbit` l'appelle. Vérifié après refactor : panneau 8077 (`/api/ping` 200), jeu 8081, tchat 7771, web 8090
  ouverts avec une sauvegarde réelle, arrêt propre ; `game_diff login/ready` **380/380, 0 différence**,
  `pet_diff` **675 requêtes, 4 375 valeurs, 0 différence**, scénarios réseau verts en série,
  fmt/clippy/workspace/release verts.

- [x] **56. P.E.T. — Mega Mine (G-MM1)** — sélection du gear 17 (une seule utilisation, le gear ne change pas) :
  `MapCmd::PetMine` pose une mine `pmm<uid>` (`AddMineCommand` typeId 19) à la position du P.E.T., armée après
  `arm_sec`, `pulses` salves espacées de `gap` ; chaque salve frappe les **joueurs ennemis** dans `range`
  (`AttackHitCommand` aux deux, mort, `PlayerKilled` pour les récompenses PvP), la mine retire `RemoveMineCommand`
  après la dernière. Cooldown `cooldown_sec`, journal `   P.E.T. Mega Mine (x, y)`. Simplifié : les membres de
  groupe/clan ne sont pas encore exclus (pas de groupes/clans), seuls les joueurs d'une autre compagnie sont pris.
  La vérification « cartes de départ / cooldown » du Kamikaze (entrée 53) est désormais réellement dans
  `pet_gear_select`. Test `lo-world` (mine, dégâts à un joueur ennemi). `pet_diff` **675 requêtes, 4 375 valeurs,
  0 différence** ; `game_diff login/ready` **380/380, 0 différence** ; scénarios réseau verts en série ;
  fmt/clippy/workspace/release verts. **Reste** : balises (bonus du vaisseau), Trade Pod, `stats_msgs` HEAT,
  hangar.

- [x] **57. P.E.T. — rafraîchissement après changement de hangar** — après un `HangarShipEquipmentRequest` réussi,
  si le P.E.T. est en espace, `lo-game::pet::refresh_msgs` plafonne ses PV/bouclier à leurs maxima, ramène le gear
  à 2 s'il n'est plus utilisable, et envoie `PetGearResetCommand`, `PetStatusCommand` puis `PetGearAddCommand` par
  gear (`pet.refresh`). Simplifié : le rechargement du design (recréation de l'unité) viendra avec le hangar des
  designs. Test `lo-game` (plafond, gear retombé, messages). `pet_diff` **675 requêtes, 4 375 valeurs,
  0 différence** ; `game_diff login/ready` **380/380, 0 différence** ; scénarios réseau verts en série ;
  fmt/clippy/workspace/release verts. **Reste** : balises (bonus du vaisseau), Trade Pod, `stats_msgs` HEAT,
  design en vol.

## Vérification contre le client DarkOrbit 1.1.119 (2026-11-29)

Source : vault Obsidian, notes « Données du client … » (client extrait ; `maps-config.xml` et `spacemap-config.xml` de
`data/` identiques aux TextAssets du client, MD5).

- **Portails** : les **108** portails du client sont tous retrouvés dans `map_links` (même cible, même compagnie, même
  visibilité ; 0 manquant, 0 différence). Le serveur en ajoute **7** (`990001`–`990007` : 5-4 et LoW, `EXTRA_GATES`),
  absents du client. Les designs des portails ajoutés par le tail enregistré sont valides (`306` Voyagers Ascent,
  `304` Trinity Trials, `300` Expedition/Echoes, `1` Standard).
- **Cartes** : 242 cartes dans le client, **38 navigables** dans `map_links` (seules celles avec géométrie `spacemap` ;
  3 cartes home 1-1/2-1/3-1). 182 entrées PNJ client ; le fork en ajoute pour les événements et les modes.
- **Types de PNJ** : les 70 types des règles de carte sont des ids `lib_ships` valides ; `ShipCreateCommand.typeId =
  tip` est correct, y compris `152`/`153` (modèles « streuner soldier » / « streuner specialist » ; `84` est le
  Streuner de base). Les deux espaces (spacemap `<npc id>` et `lib_ships`) ne sont pas confondus. La liste des **344
  ids `lib_ships`** du client (340 uniques + les assets à ids multiples 149/150/152/153) est dans
  `crates/lo-game/tests/fixtures/lib_ships_ids.json` ; le test refuse tout tip de carte qui n'en ferait pas partie.
- **Textes** : les **22** clés de la note client (les 12 émises par le serveur + les 10 conditionnelles ou côté
  client) sont dans les 5 515 clés `flashres`, donc restent `0|A|STM|…` (jamais `0|A|CSTM|…`). Formats confirmés :
  `jumplevelfalse|%!|N`,
  `msg_infiltration_spawned_map_single|%MAP%|<map>`, `msg_equip_ready/not_ready` via `0|n|MSG|3|2|<clé>|`.
  `jumpgate_failed_pvp_map` n'est pas déclenchable en solo (aucun autre pilote ; le verrou PvP des 4-X viendra avec le
  PvP). Les textes `msg_booty-key-green_auto_purchased`, `_received_p/_s` et `msg_infiltration_spawned_map_multi` ne
  sont pas émis par OpenOrbit non plus.
- Test `crates/lo-game/tests/client_data.rs` : chaque tip des règles de carte existe dans `npc.json`, chaque clé de
  texte émise existe dans `flashres_keys.json`.

Ensuite, hors jalon, dans l'ordre de la note : P.E.T. en jeu, panneau, client, modules restants par famille, tchat
complet, bots.

- Panneau : `/api/open_folder`, `/api/donate` et `/api/discord` répondent `{}` et valident le dossier demandé, mais
  n'ouvrent ni gestionnaire de fichiers ni navigateur (le panneau Rust n'a pas de fenêtre native ; le navigateur est
  l'interface). OpenOrbit lance `xdg-open`/le navigateur et échoue sans lui (500 dans un environnement sans `xdg-open`) :
  ces points ne sont pas comparés ni cochés dans PARITY.md.

- Données : 37 fichiers de `data/` étaient identiques en JSON mais pas octet pour octet au fork ; le code de partage
  d'un monde signe les octets (SHA-1), donc ils ont été recopiés depuis `../OpenOrbit-patch/server/data` (aucun
  changement de contenu, vérifié JSON égal) pour que les empreintes correspondent ; `data/**` et `cdn/**` sont marqués `-text` dans `.gitattributes` pour que Git conserve ces octets (CRLF) au lieu de les normaliser en LF.

## Données et client servis

`data/` (47 fichiers) et `cdn/` (30 fichiers) sont des copies **identiques octet pour octet** du checkout OpenOrbit de référence
(vérifié le 30-11 après recopie complète : bannières de saison téléchargées et XML de cartes compris). `frontend/openorbit/`
est versionné (169 fichiers) ; seul `index.html` est adapté à LibreOrbit (écart volontaire documenté).

## « LibreOrbit seul » (jeu, tchat, panneau)

`libreorbit serve <logs> [--port=8077]` démarre dans **un seul processus** le panneau, le serveur web, le serveur de jeu et le
tchat (`lo_net::run` démarre `lo-chat`). Vérifié le 30-11 avec une sauvegarde temporaire : panneau 8077 (`/api/ping` 200),
jeu 8081, tchat 7771 et web 8090 ouverts ; seul le port 80 (login web privilégié) n'a pas pu être ouvert sans droits root
dans cet environnement — même blocage que `web_diff`, à lever par `net.ipv4.ip_unprivileged_port_start=80`.

## Écarts connus (préexistants à la migration)

- Deux clés du protocole texte restent **BLOQUÉES** (`i` : renvoi d'une entité inconnue ; `XCP` : palladium -> énergie de
  portail) : elles demandent le monde (visibilité des aliens, trader pirate de 5-2), non porté. Elles sont marquées `[!]`
  dans PARITY.md, qui n'a plus aucune case `[ ]`.
- `web_diff` — ne peut pas tourner dans cet environnement : il exige le port 80 (le login web du jeu), non ouvrable sans
  privilèges (`net.ipv4.ip_unprivileged_port_start`) ; le message est « port 80 did not open ». À relancer sur une machine
  où le port 80 est autorisé.

- `inventory_diff` — corrigé le 30-11 : les itemIds venaient de la boutique enregistrée (`tpl_ids` lootId -> itemId du
  `HangarShipsCommand`), que `shop.rs` n'utilisait pas, et `contents()` n'acceptait pas les produits `captain_` (N.O.V.A.),
  si bien que la liste `extras` remplaçait les captains par des ressources. **841 requêtes, 29 807 valeurs, 0 différence.**
  L'écart `game_diff shoplists` sur `captain_captain-generic` est levé par la même correction : `game_diff`
  `version,shoplists` donne 24 messages, 26 lignes de journal et **0 différence**.
