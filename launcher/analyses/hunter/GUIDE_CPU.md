# C23 • Chronologie CPU et dépendances des fils

## Ce que permettent les mesures

[M] Chaque relevé juxtapose les compteurs d’ordonnancement de Windows et un échantillon de l’état du processus suivi. [C] Les écarts entre deux relevés quantifient le travail CPU observé dans cet intervalle. Leur résolution dépend de Windows, même lorsque le fichier exprime les durées en microsecondes. Le temps consommé peut apparaître par paliers. Une valeur nulle mesurée sur un intervalle ne prouve donc pas l’absence de travail bref.

Le point de repère commun aux trois tables est **timestamp_us**, horloge monotone fournie par le collecteur. **wall_us** mesure la durée depuis le relevé précédent. Rattacher les écarts à la fenêtre ouverte au début et fermée à la fin, de timestamp_us − wall_us à timestamp_us. Les états instantanés se rapportent à la fin de la fenêtre, à la durée d’acquisition près. Les appels Windows sont successifs. Leurs lectures ne sont pas simultanées. Ne pas distribuer les écarts à parts égales entre les images ni attribuer l’activité d’un fil à une seule image.

Une cellule vide signifie « non mesuré ». Le premier point établit une référence. Après une interruption, un redémarrage du processus, une régression d’horloge ou de compteur, les écarts concernés restent vides tant qu’une nouvelle paire valide manque. Un échantillon retardé peut couvrir une fenêtre plus longue que prévu. **detail** vaut 1 quand le collecteur demande le détail, 0 sinon. La cadence est décidée par le collecteur.

## Dictionnaire des tables

### cpu_global

| Champ | Interprétation |
|---|---|
| status | baseline pour l’initialisation des écarts du processus, ok avec écarts, unavailable si la cible ou la lecture est indisponible. Les compteurs système sont indépendants. |
| system_pct, p_pct, e_pct | [C] Occupation de tous les processeurs logiques, puis des groupes P et E, toutes applications confondues. Pour chaque ensemble, 100 × somme des busy_100ns / somme des total_100ns. Toute partie manquante invalide la moyenne correspondante. |
| process_kernel_us, process_user_us | [C] Temps noyau et utilisateur de la cible. Compteurs cumulatifs Windows soustraits puis divisés par 10. |
| process_cpu_us | [C] Somme noyau et utilisateur du processus. Les fils s’exécutent en parallèle, cette durée peut dépasser wall_us. |
| process_cores, process_pct | [C] process_cpu_us / wall_us en équivalents de processeurs logiques, puis 100 × process_cores / nombre de processeurs logiques actifs dans Windows. Ce rapport ignore les écarts de débit entre P, E et les voies SMT. |
| thread_count | [M] Nombre de fils présents lors de l’instantané. |
| active_threads, top_thread_pct | [C] Nombre de fils avec un écart CPU strictement positif et maximum des cpu_pct disponibles. Inclut tous les rôles, y compris les fils auxiliaires. |
| context_switches | [C] Somme des écarts observables par fil. Les fils apparus ou terminés entre deux lectures rendent ce total partiel. |

### cpu_par_coeur

Une ligne par **processeur logique**, tous processus confondus. [M] group_id et logical_id repèrent le processeur dans Windows. Les lignes qui partagent group_id et core_id appartiennent au même cœur physique. [M] efficiency_class est la classe Windows. [E] Quand il y a deux classes, core_type affecte P à la classe la plus performante et E à l’autre. U indique que la séparation reste inconnue. Reconstruire la charge d’un cœur physique en regroupant les lignes de ses voies logiques et en pondérant par total_100ns.

[C] total_100ns = écart du temps noyau Windows incluant l’inactivité + écart du temps utilisateur. busy_100ns = total_100ns − écart du temps inactif. busy_pct = 100 × busy_100ns / total_100ns. Ces temps proviennent des compteurs globaux par processeur logique. Les systèmes à groupes de processeurs multiples ne sont pas couverts par cette table.

[M] mhz, max_mhz et limit_mhz indiquent les fréquences courante, maximale et limite déclarées par Windows via la gestion d’alimentation. Ces valeurs peuvent rester nominales malgré le turbo ou les états de repos. [I] Fréquence effective, température, puissance, limitations thermiques et électriques non établies par ces compteurs.

### cpu_par_fil

| Champ | Interprétation |
|---|---|
| thread_id | Ordinal local à la session. Un changement d’identité ou de date de création reçoit un nouvel ordinal. Ne pas joindre les sessions par cet identifiant. |
| role | [E] Catégorie issue d’une correspondance stricte avec les descriptions de fils reconnues dans PC43. inconnu si non lisible ou sans correspondance. |
| kernel_us, user_us, cpu_us | [C] Écarts CPU du fil en µs, puis somme. Les fils terminés avant la lecture peuvent manquer. Le cumul peut différer de process_cpu_us. |
| cpu_pct | [C] 100 × cpu_us / wall_us. Un seul fil peut approcher 100 même si process_pct est faible. Les dépassements ponctuels dus à la granularité ne sont pas écrêtés. |
| context_switches | [C] Écart du compteur d’ordonnancement du fil. Une commutation n’établit ni migration ni cause de blocage. |
| state, wait_reason | [M] Codes Windows instantanés de l’état du fil et, uniquement pour l’état 5, de la raison d’attente. États courants 1 prêt, 2 en exécution, 3 en attente de démarrage sur le processeur, 5 en attente. Raisons courantes 4 temporisation, 5 suspension, 6 requête utilisateur, 15 file. Conserver les autres codes numériques sans interprétation forcée. |
| priority | [M] Priorité dynamique Windows à l’instant de lecture. |
| affinity_group, affinity_mask | [M] Groupe et masque entier des processeurs autorisés au dernier relevé des métadonnées. Le bit i désigne logical_id i. Lecture au premier passage du fil, actualisée en mode détail. L’affinité autorisée ne précise pas le processeur réellement occupé. |

Comparer les ouvriers **traduction** entre eux sur les mêmes fenêtres. Afficher pour chaque fil le temps consommé et les états de fin de fenêtre. Une dispersion peut refléter des tailles de tâches différentes ou une file vide. Vérifier la file de travail et les jalons de production avant d’interpréter un déséquilibre. [I] Le différentiel entre durée murale et temps CPU ne sépare pas les attentes de verrou, de dépendance, de temporisation ou de disponibilité du processeur. L’attente active consomme du temps CPU.

## Dépendances possibles dans PC43

La lecture fonctionnelle de la couche HNH identifie le chemin suivant. Les branches asynchrones dépendent des options réellement actives. Les flèches représentent des dépendances possibles entre producteurs et consommateurs, sans établir la durée de blocage de l’image.

~~~mermaid
flowchart LR
  A[Jeu et préparation] --> B[Enregistrement des listes]
  B --> C[Lots de traduction]
  C --> D[Listes traduites]
  E[Préparation des pipelines] --> D
  F[Chargement et transferts] --> D
  D --> G[Soumission ordonnée]
  G --> H[File graphique]
  H --> I[Signaux de fin]
  I --> J[Réutilisation des ressources]
  J --> B
  G --> K[Présentation]
  K --> L[Régulation de cadence]
  L --> A
~~~

- **principal** désigne le fil d’entrée du titre. Les phases de simulation et d’enregistrement peuvent résider sur d’autres fils. Les noms réservés au profileur interne ne suffisent pas à les identifier sous Windows.
- **traduction** désigne les ouvriers qui peuvent traiter des portions de listes pendant leur enregistrement. **pipelines**, **cache_pipeline**, **scan_pso** et **verification_shader** distinguent des tâches de préparation possibles. Leur présence ne prouve pas qu’une compilation bloque un dessin.
- **soumission** désigne l’ouvrier de soumission anticipée lorsqu’il existe. La conservation de l’ordre des appels et les points de vidage de la file peuvent sérialiser la progression. Selon le mode, la présentation peut aussi dépendre de cet ouvrier. **attente_valeur**, **attente_differee**, **relais** et **fin_gpu** suivent des fils auxiliaires distincts.
- **stockage**, **chargement**, **textures**, **detuilage**, **transfert**, **liberation** et **memoire** suivent des activités de ressources. Les noms d’ouvriers ne permettent pas d’identifier la ressource demandée.
- **cadence** et **dxgi** sont des pistes à recouper avec les jalons de présentation. Leurs échantillons ne datent pas les images affichées.

[H] L’ordre des soumissions du titre, la clôture des listes et les attentes de réutilisation sont des points à vérifier avant de conclure à une limitation héritée de la console. Chercher dans une même fenêtre la fin des listes, la disponibilité des pipelines, les soumissions et les signaux de fin. [I] Sans ces jalons liés à une image, impossible de déduire laquelle de ces étapes retarde réellement la fin du rendu. Le calcul du chemin critique requiert aussi les chevauchements. Ne pas additionner des durées concurrentes.

## Collecte et confidentialité

Les compteurs de processus, fils et cœurs proviennent d’instantanés Windows via NtQuerySystemInformation sur Windows x64. La sonde vérifie la taille des structures et la correspondance avec le processus visé. Seuls les compteurs de la cible sont exploités. Le tampon temporaire contenant l’instantané système est effacé après lecture. La sonde lit les métadonnées des fils de la cible avec un droit de requête limité. Elle ne lit pas la mémoire privée du jeu, ne change pas les affinités et ne suspend aucun fil. Les descriptions brutes, adresses, dates de création et identifiants système des processus et fils sont exclus de la sortie.
