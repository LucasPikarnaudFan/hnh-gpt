# Mémoire, stockage et chargements

## Lire les chronologies

Le parcours d'une ressource dépend de sa provenance. Une lecture directe du jeu peut bloquer le fil qui la demande. Pour un chargement en file, les travailleurs de la couche HNH traitent les requêtes. Le cache peut éviter la décompression. Les textures peuvent ensuite passer par un détuilage, une copie et la publication d'une vue. Lors du dessin, la disponibilité du pipeline constitue une autre condition. Certaines de ces étapes s'exécutent en parallèle.

| Point de mesure | Preuve recherchée | Limite |
|---|---|---|
| Lectures de fichiers et traitement des requêtes | Durée des lectures synchrones, volume lu, profondeur maximale de file, travailleurs en activité | Le cache système peut répondre sans lecture physique |
| Décompression et cache | Coûts zlib et BCPack sur les travailleurs, réutilisation, échecs | Plusieurs travailleurs peuvent progresser simultanément |
| Textures, copies et budget | Niveaux perdus et récupérés, réserve, transferts, marge minimale | Un changement de niveau peut être volontaire |
| Création des pipelines | Création locale, attente d'un autre fil, état des caches, blocages longs | Un même blocage peut apparaître dans plusieurs tables |
| Présentation et incident | Heure de fin de la fenêtre, durée d'image, marqueur visuel, omissions | La coïncidence temporelle seule ne permet pas de conclure |

[M] Les tables gardent les compteurs Windows et les chiffres publiés par le moteur avec leur précision d'origine. Le temps `timestamp_us` est relatif à la session. Pour Windows, il désigne le cycle de mesure. Pour le moteur, il correspond à l'écriture du message, généralement en fin de fenêtre. La cadence, les délais de publication et la conversion entre horloges limitent la précision des rapprochements. Un compteur absent ou une cellule vide signifie que l'observation manque. Une valeur nulle publiée est conservée.

## Mémoire système et processus

| Table | Mesures et calculs |
|---|---|
| `ram` | [M] `total_B` désigne la RAM physique visible de Windows, `available_B` la RAM disponible. `commit_B`, `commit_limit_B` et `commit_peak_B` décrivent l'engagement système. [C] `commit_free_B` est la limite diminuée de l'engagement. Les compteurs système sont convertis en octets à partir de `page_B`. |
| `ram` | [M] `working_B` est la mémoire résidente du processus, y compris les pages partagées. `private_B` est son engagement privé. `private_working_B` et `shared_commit_B` dépendent des compteurs étendus du système. `virtual_B` inclut les réservations d'espace virtuel si Windows accepte la structure de compteurs correspondante. Ces grandeurs se recoupent. |
| `ram` | [M] Les pics `working_peak_B`, `private_peak_B` et `virtual_peak_B` remontent au lancement du processus. Le pic d'engagement système peut précéder le test. [C] Pour suivre les trente minutes, calculer les extrêmes dans la phase de jeu, puis la différence entre le dernier et le premier échantillon de cette phase. |
| `pagination` | [M] Les entrées et sorties de pages par seconde, les opérations par seconde et le pourcentage d'utilisation des fichiers de pagination concernent la machine entière. [C] `ram.page_faults` est la différence de `page_faults_total` pendant `fault_interval_us`. Elle englobe les défauts de pages résolus sans disque. Les entrées depuis des fichiers mappés peuvent aussi engendrer du trafic. |

Les sources sont les compteurs de performances système, les compteurs de mémoire du processus et, si compatible, la requête native ProcessVmCounters. Les sondes demandent le droit de consulter les compteurs du processus. Elles ne lisent pas le contenu de ses pages. L'enquête n'ajuste aucune politique d'allocation ou de pagination.

## Lectures et décompression

- [M] `stockage` conserve les cumuls de GetProcessIoCounters depuis le lancement du processus. Les octets de lecture, d'écriture et des autres opérations incluent les E/S servies par le cache, les périphériques et d'autres canaux. L'identification du disque physique du jeu reste [I].
- [C] `read_B` et `read_ops` sont les différences entre observations successives. Le débit `read_Bps` vaut `read_B × 1 000 000 / interval_us`. La taille moyenne `read_mean_B` vaut `read_B / read_ops` si le nombre d'opérations est positif. Même convention pour les écritures. Le premier point, les remises à zéro et les durées non positives ne produisent aucun débit.
- [M] `lectures` relève les disques physiques dans leur ensemble. Les durées moyennes `disk_read_s` et `disk_write_s` sont en secondes par opération et restent vides sans activité correspondante. `disk_queue` est un instantané. `disk_avg_queue` est une moyenne. Les sondes PDH de cette table et de `pagination` demandent deux relevés valides espacés d'au moins une seconde en détail et de deux secondes sinon. Les deux cadences peuvent alterner.
- [M] `config_streaming` signale les réglages et l'initialisation observés, dont le nombre de travailleurs et les réserves du cache. Les messages du module de compatibilité DirectStorage renseignent sur sa propre activité. [I] Ils ne certifient ni l'utilisation de l'API native Microsoft ni une décompression sur le GPU.
- [M] `requetes` décrit les accès cumulés au cache zlib. [C] `misses = requests − hits` et `hit_pct = 100 × hits / requests` pour des compteurs cohérents. Pour un intervalle, différencier les deux compteurs avant d'effectuer la division. Le dernier point publié peut précéder la fin de la collecte. Un échec du cache ne signifie pas que le stockage a été sollicité.

### Sonde de chargements G0

Quand elle est active, la sonde écrit deux séries qui se recouvrent. Utiliser uniquement `chargements.scope = 5s` pour calculer des totaux. `duree_s` donne la durée réelle de la fenêtre. La série `image` décrit certaines images lentes selon le seuil configuré, avec `dt_ms` arrondi par la source. Une image lente peut appartenir à l'une des fenêtres de cinq secondes. Pendant le préchargement, les détails image peuvent manquer.

| Champs de `chargements` | Interprétation |
|---|---|
| `lu_mo`, `ds_lu_mo`, `fic_lu_mo` | [M] Fichiers lus au total, par les travailleurs, puis directement par le jeu, en millions d'octets. [C] `read_MBps` divise le total par `duree_s`. |
| `fic_n`, `fic_lu_ms`, `fic_avg_ms` | [M] Nombre et durée cumulée des lectures synchrones. [C] Moyenne en millisecondes par lecture synchrone. |
| `requetes`, `ouvriers_ms`, `inflate_ms`, `bcpack_ms` | [M] Requêtes et durées cumulées des travailleurs, dont l'inflation zlib et le dépaquetage BCPack. La somme des temps de travailleurs peut dépasser la durée de la fenêtre. |
| `lots`, `lot_moy_ms`, `lot_max_ms` | [M] Délais entre la soumission et le retour d'état des lots. Interpréter les durées uniquement si des lots ont été achevés. |
| `file_max`, `en_cours_max`, `sondages` | [M] Pics de requêtes en attente après soumission et en cours, puis nombre de vérifications d'état en attente. |
| `attente_ds_ms`, `attente_pleine_ms`, `attente_fermeture_ms` | [M] Vérifications d'état avec attente, file pleine et fermeture de file. |
| `attente_jeu_ms`, `attente_jeu_max_ms`, `attente_image_ms` | [M] Borne basse de l'union des attentes du jeu, maximum individuel, puis somme sur les fils d'image ou d'envoi. [I] La part réellement bloquante pour la présentation requiert une dépendance vérifiée. |

`decompression` détaille les mêmes fenêtres par travailleur. Les rôles P, E, S, F, W et Q désignent respectivement image, envoi ou présentation, vérification d'état, fichier, travailleur et attente de file. `worker_id` est un numéro anonyme local à cette sonde. La valeur 0 regroupe les fils dépassant les emplacements du moteur. Ce numéro ne permet pas une jointure directe avec les identifiants CPU. La source omet les compteurs nuls dans les détails individuels. `dslu` et `ficmo` sont en millions d'octets. `fic`, `req` et `son` sont des nombres. Les autres champs sont en millisecondes, notamment `inf` et `bcp` pour les décompressions.

## Mémoire graphique et textures

- [M] `vram_pools` livre les bilans du moteur, généralement toutes les 900 images. Dans cette table, les noms d'origine en `_mb` et les colonnes en `_mib` expriment tous des Mio tronqués. `budget_samples`, `over_target_samples`, `at_budget_samples`, `min_headroom_mb` et `window_refused` couvrent la fenêtre écoulée. Une marge négative est possible. La cible du moteur peut être inférieure au budget Windows.
- [M] Les familles comprennent les textures créées comme objets, dont les cibles de rendu, les textures chargées à la demande, les copies, le tas alimenté par le jeu, la géométrie, le ray tracing et les autres groupes effectivement nommés. Une famille absente reste inconnue. `pipelines` compte les créations et chargements cumulés. `moved`, `moved_mb`, `dropped` et `no_room` sont les cumuls de compactage. [C] `heap_free_mib` vaut la différence entre la capacité des tas mutualisés et l'espace utilisé. [I] La taille du plus grand espace contigu libre reste inconnue, donc la fragmentation aussi.
- [M] Si le bilan détaillé est actif, `memoire_hote` fournit les totaux de la couche, ses réserves libres, les comptes système locaux et partagés, les classes de mémoire et l'état du tas à écritures combinées. Le moteur le publie environ toutes les dix secondes ou au franchissement de budget. `crossing` marque le franchissement. `unattributed_mib` est une différence comptable qui peut inclure le pilote, les pipelines, les descripteurs, la présentation et la reconstruction. Les arrondis et les instants de mesure peuvent provoquer un écart signé.
- [M] `reserves` suit les tas carte, transfert vers la carte, retour, partagé et tuiles. Les tailles des tas vides sont en Mio. Les attentes d'accès aux réserves sont cumulées en nombre et en microsecondes. `allocations` distingue les réservations d'espace virtuel, les placements mutualisés, les décisions d'allocation et les bilans RAM des ressources hôtes par le champ `event`. Les valeurs de disposition `last_*` décrivent la dernière disposition. [I] Le journal ne fournit pas un événement par allocation et libération.
- [M] `transferts_directs` contient des moyennes par image sur la dernière fenêtre, en MB décimaux. Les événements `tas` et `objet` séparent les écritures en place et les écritures mises en file. `direct_pct` porte sur le nombre d'opérations. `attentes_maj` mesure les attentes publiées par cette voie en nanosecondes. `routes_buffers` et `copies_directes` décrivent les décisions cumulées et la taille mappée courante. Ces compteurs ne mesurent pas la bande passante physique du bus.
- [M] `textures` consigne les paramètres réellement annoncés, les changements de pression et les compteurs optionnels des destinations de chargement. `mipmaps` donne les changements de niveaux depuis la ligne précédente. `lod_down` et `lod_up` dénombrent les transitions. `lost_levels` et `gained_levels` mesurent leur amplitude. `evicted` et `evicted_bytes` concernent le cache mip du moteur. [I] Les évictions du gestionnaire vidéo Windows, la résidence par ressource, les copies identiques, le détail des rechargements et le temps de détuilage ne sont pas établis par ces compteurs.

## Shaders, pipelines et blocages

Les points `demarrage` et `phases` de `statistiques_shaders` décrivent des cumuls. Sélectionner le dernier point disponible ou calculer leurs différences. [C] `shader_hit_pct` divise les succès de traduction en cache par les recherches abouties ou manquées. `blob_use_pct` rapporte les créations utilisant une entrée de pipeline préexistante à l'ensemble des créations avec ou sans cette entrée. `pending_writes` est une profondeur instantanée. `statistiques_pipelines` détaille la sélection, la soumission, le préchargement et la vidange de la file. Les durées de ces étapes se chevauchent parfois. `cache_pilote` distingue les vues mappées de l'action sur l'ensemble résident. `variantes` inventorie les substitutions annoncées par étape, sans contenu ni empreinte de shader.

[M] `compilations` sépare, par fenêtre, les appels qui ont pris en charge la fabrication locale du pipeline (`local_count`, `local_us`) et les appels servis par une autre voie (`other_count`, `other_us`). Ces durées incluent l'accès au résultat. `blocages_pso` détaille les appels d'au moins 50 ms, arrondis par défaut à la milliseconde entière. Le numéro `source_frame` appartient au moteur. L'ordinal anonyme `shader_group` rapproche des combinaisons de shaders qui peuvent correspondre à plusieurs états de pipeline. `pso_manquants` compte des recherches infructueuses par catégorie. [I] Le nombre de pipelines uniques, les recompilations, les préchargements inutilisés et la durée pure de compilation du pilote restent indéterminés.

Les agrégats d'attentes de pipelines, les détails des longues attentes et les événements de traduction peuvent décrire le même travail. Ne jamais additionner ces sources.

## Enquête sur un incident

1. Retrouver la fenêtre qui contient le marqueur ou l'image lente et conserver les fenêtres adjacentes. Repérer l'heure de publication de chaque sonde et son intervalle. Conserver séparément les phases de démarrage et de jeu.
2. Pour un flou ou un changement de niveau, comparer les pertes de niveaux, les promotions, les omissions et la pression du pool aux mêmes indicateurs sur un passage sans incident et de charge comparable. Un niveau absent en cours de chargement reste une hypothèse [H].
3. Pour une saccade, rechercher une attente du fil d'image, un lot tardif, une création de pipeline ou une file saturée. Un volume décompressé élevé peut coïncider avec une progression normale. Une hausse de la latence disque globale justifie de contrôler les autres applications.
4. Pour un scintillement, des points noirs ou la disparition d'un objet, comparer aussi les omissions, les états indisponibles, les résolutions et la reconstruction. [I] Les mesures numériques n'identifient ni le contenu visible d'une texture ni le défaut exact à l'écran. Seule une reproduction ciblée permet de tester une cause visuelle.
