# SENTINELIS Runtime Atlas — Sécurité industrielle et ingénierie temps réel pour QNX 8.0

[English documentation](README.md)

**Auteur et responsable du projet :** Sébastien TOUILLEUX  
**Licence :** [Apache-2.0](LICENSE) · **Plateforme :** hôte Linux / cible QNX 8.0

## Présentation

SENTINELIS Runtime Atlas est une plateforme libre de sécurité industrielle et d'ingénierie temps réel pour QNX 8.0. Elle réunit dans un même environnement de travail local la découverte des systèmes, la cartographie industrielle interactive, l'analyse des échéances temporelles, la revue des politiques de sécurité et la qualification du runtime fondée sur des preuves. **Deadline Inspector** est intégré à l'application.

Un convoyeur dispose de 100 ms pour réagir. Son contrôleur et son variateur peuvent respecter leurs échéances locales alors que la ligne dépasse son délai global. **Quel maillon faut-il examiner en premier ?** Et deux contrôleurs autorisés individuellement peuvent-ils dépasser un budget de procédé partagé ? Runtime Atlas permet d'étudier ces deux questions à partir de preuves traçables.

La version de laboratoire est **0.1.0-rc.1**. Les paquets Rust et Studio déclarent **0.1.0**. Consultez le [guide de démarrage](docs/G10-DEMARRAGE-FR.md) ou passez directement au [codelab du convoyeur sous QNX 8](docs/codelab/conveyor.md).

### Fonctionnalités

- **Découvrir et comprendre :** recueillir des observations bornées sur des cibles QNX autorisées, distinguer les processus et sockets observés des équipements déclarés et explorer leurs relations dans une carte interactive.
- **Diagnostiquer le comportement temps réel :** corréler les événements applicatifs, comparer les échéances locales et globales, projeter les retards observés sur la topologie et signaler l'incertitude lorsque la corrélation ou les horloges ne permettent pas de conclure.
- **Examiner les frontières de sécurité :** modéliser les dépendances, workflows et menaces ; compiler les intentions de politique de canal pour revue, sans activation automatique.
- **Assurer la médiation des effets cumulés :** étudier les budgets de commande partagés à l'aide du modèle hôte et du runtime expérimental QNX qualifié séparément.
- **Préserver les preuves :** importer et exporter les octets originaux des traces, examiner les empreintes SHA-256 et signatures Ed25519, et reproduire les contrôles indépendamment.

### Périmètre d'utilisation réelle

L'environnement d'ingénierie est destiné au développement autorisé, aux investigations en laboratoire, aux essais d'intégration et à l'évaluation de systèmes QNX. Le runtime natif démontré met en œuvre un actionneur simulé qualifié dans une machine QNX 8 isolée. Son adaptation à un procédé physique exige une intégration distincte, une analyse des dangers, une qualification de sécurité et de temporalité propre à la cible, puis une recette opérationnelle. Le logiciel ne revendique ni certification de sûreté, ni aptitude à la production pour un contrôle critique, ni garantie de temps d'exécution maximal, ni résistance démontrée à une coupure électrique brutale.

À terme, le projet vise l'intégration industrielle réelle et davantage de configurations cibles, tout en préservant les frontières d'autorisation et la traçabilité des preuves. Les démonstrations fournies ne pilotent aucun équipement physique.

Les exécutables `aegis-*`, les types de politique, les identifiants de protocole et les schémas préservent la compatibilité avec les preuves enregistrées. Compilez ensemble le cœur hôte et l’interface depuis ces sources.

## Essayer sous Linux

Prérequis : Git, une chaîne Rust stable récente avec Cargo, Python 3.11 ou ultérieur, Node.js 22 avec npm, un compilateur C et un navigateur moderne. OpenSSL et OpenSSH sont nécessaires pour les exercices de signature et les accès autorisés aux cibles. La première compilation télécharge les dépendances. Depuis la racine du dépôt :

```sh
sh scripts/launch_studio.sh
```

Ouvrez [Studio sur l'interface locale](http://127.0.0.1:8787). Arrêtez-le avec Ctrl+C. Après compilation, `sh scripts/launch_studio.sh --offline` réutilise le cœur et l'interface construits. Pour choisir un autre port local libre, ajoutez `--port 8877`. Conservez le serveur sur l'interface de boucle locale.

### Investigation de trois minutes sans machine invitée

1. Dans **Inventory**, utilisez **Load inventory** pour ouvrir [conveyor.synthetic.json](examples/conveyor.synthetic.json). Ce site fictif comporte huit nœuds, cible comprise, et dix relations. Ses trois identifiants d'étape correspondent aux exemples temporels.
2. Ouvrez **Deadline Inspector → Open timing workbench → End-to-end timing**. Sélectionnez **Synthetic reference** : 55 ms pour une échéance de 100 ms. Sélectionnez ensuite **Synthetic sensor delay** : 115 ms ; les deux étapes en aval respectent toujours leurs budgets locaux.
3. Choisissez **Show on map** sur le contrôleur. Examinez l'événement et le premier retard observé sur le capteur. Revenez avec **Return to trace**, puis sélectionnez **Different clocks**. Un résultat indéterminé interdit toute attribution entre horloges incompatibles.
4. Dans **QNX policy**, collez le contenu de [l'exemple à cinq rôles](examples/runtime-channel-policy.aegis) dans **Policy source**, puis choisissez **Compile policy source**. Examinez les quatre connexions autorisées et les trois accès directs à interdire. L'export est un fragment destiné à la revue.
5. Dans **Verification**, choisissez **Run dosing demo**. Deux contrôleurs demandent douze doses de dix unités. Le modèle hôte en accepte dix et en refuse deux, limitant le total à 100. Le total de 120 sans médiation est une comparaison arithmétique.

Le [codelab QNX 8](docs/codelab/conveyor.md) explique comment compiler une sonde, importer ses propres mesures et vérifier un export. Aucune capture confidentielle de laboratoire ni image fournisseur n'est nécessaire pour explorer l'application.

## Architecture

| Couche | Responsabilité |
| --- | --- |
| [Collecteur QNX](collectors/qnx-inventory.sh) et [importateur Python](scripts/discover.py) | Recueillir par SSH des observations bornées sur une cible autorisée et conserver leurs limites de visibilité. |
| [Cœur Rust](crates/aegis-core/src) et [service HTTP local](scripts/studio_server.py) | Valider l'inventaire, simuler les workflows, analyser les dépendances et examiner les intentions de politique. |
| [Studio](studio/src) et [Deadline Inspector](modules/deadline-inspector) | Explorer les équipements, processus et sockets, corréler les horodatages, projeter les événements sur la carte et exporter des rapports liés aux octets d'entrée. |
| [Sonde temporelle](modules/deadline-inspector/qnx/chain-probe/chain_probe.c) | Mesurer un événement simulé avec une horloge monotone et deux transmissions réelles par pipes POSIX dans un processus QNX. |
| [Runtime expérimental](qnx/runtime) et [machine à états Rust](crates/aegis-runtime) | Utiliser les identités de canaux QNX, la messagerie synchrone et une configuration signée pour assurer la médiation de commandes simulées. |

Une relation topologique peut être déclarée, observée ou inférée ; elle n'accorde aucun droit automatiquement. L'éditeur représente les intentions indépendamment de la politique système complète. Le Guard est le seul rôle applicatif prévu pour atteindre l'actionneur simulé. Chaque contrôleur dispose de 70 unités, leur budget partagé vaut 100 et chaque commande est limitée à 10. L'isolation native exige une politique approuvée et chargée ainsi que des refus de permission sur un canal vivant.

## Compilation et essais QNX 8

Le laboratoire a utilisé QNX SDP 8, `qcc` avec `gcc_ntox86_64` 12.2.0 et QNX 8.0.0 x86-64 sous QEMU/KVM. L'interface hôte fonctionne indépendamment du SDK. Utilisez votre propre installation sous licence et un script d'environnement de confiance, accessible par un chemin sans espaces.

```sh
. "$HOME/qnx800/qnxsdp-env.sh"  # adapter à votre installation
out=$(mktemp -d "$HOME/chain-lab.XXXXXXXX")
qcc -Vgcc_ntox86_64 -std=c11 -O2 -Wall -Wextra -Werror \
  modules/deadline-inspector/qnx/chain-probe/chain_probe.c -o "$out/chain-probe"
```

Pour compiler facultativement le runtime, installez une chaîne nightly compatible avec `rust-src`. La chaîne testée expose la cible `x86_64-pc-qnx`. Le script vérifie la cible et utilise les dépendances verrouillées.

```sh
rustup component add rust-src --toolchain nightly
AEGIS_QNX_RUST_TARGET=x86_64-pc-qnx sh qnx/runtime/build.sh
```

Pour préparer une VM isolée, suivez le [guide QEMU](docs/codelab/conveyor.md#prepare-a-disposable-qemu-guest). Consultez le [guide de découverte](docs/G02-LAB-RUNBOOK.md), le [protocole natif](docs/G06-QNX-LAB.md) et la [signature hors ligne](docs/G08-EVIDENCE-DEPLOYMENT.md). Utilisez une machine invitée jetable, une console de récupération indépendante et des clés d'hôte vérifiées. Ces commandes ne chargent aucune politique et ne démarrent pas le runtime.

## Preuves et limites

| Source | Résultat démontré |
| --- | --- |
| Inventaire QNX et recette Studio archivée | Une machine invitée hébergeait six systèmes logiques. La capture contenait 332 nœuds, 576 relations, 281 éléments industriels déclarés, 25 processus de simulation observés et 94 sockets TCP industriels en écoute. Visibilité des processus partielle. La sonde des bibliothèques a émis 30 diagnostics malgré un code de sortie nul. |
| Traces temporelles applicatives QNX enregistrées | Dix références respectent 100 ms ; dix événements volontairement retardés dépassent cette limite. Les deux étapes aval respectent leurs limites locales. Deux contrôles modifiés hors ligne donnent un résultat indéterminé. |
| Essais hôte | Exemple de budget, modèle de fautes, exploration bornée, contrôles de signature et jeux de tests navigateur synthétiques reproductibles. |
| Isolation noyau QNX | Dans une machine invitée dédiée QNX 8 x86-64, les deux contrôleurs et l'observateur ont reçu EPERM sur le canal vivant du simulateur. Le Guard a atteint ce même canal avant et après les contrôles. La politique installée était immuable et les cinq identités non-root. |
| Budget et récupération QNX | L'oracle indépendant vérifie 22 cas. Sur douze demandes de dix unités, dix réussissent et deux dépassent le budget partagé. Guard et simulateur indiquent chacun 100 unités, sans réservation résiduelle. Une campagne autonome reproduit le résultat. Lors d'un timeout distinct, le Guard se verrouille avec 10 unités réservées. Après réconciliation, une nouvelle époque signée accepte une nouvelle demande. |
| Périmètre et limites | Le [rapport de qualification](docs/G09-QUALIFICATION.md) concerne un compteur simulé sur une configuration QEMU. Consulter les [conditions de persistance QNX6](docs/EPOCH-PERSISTENCE.md) et l'[avertissement résiduel du SDK](docs/NATIVE-ELF.md). |

Les mesures ont été réalisées dans un véritable environnement QNX 8.0.0 sous QEMU/KVM. Voir aussi les [extraits IPC](modules/deadline-inspector/fixtures/traceprinter/qnx8-ipc-excerpts-provenance.md). Le [parcours Studio](docs/STUDIO-FINAL-POLISH.md) et les [contrôles hors ligne](docs/B3-OFFLINE-QUALIFICATION.md) décrivent les procédures correspondantes. Les mesures temporelles proviennent d'une expérience applicative simulée distincte. Les identifiants relient les étapes à l'équipement, sans démontrer une causalité physique, une latence maximale ou une sûreté industrielle. La provenance d'un import est déclarée par le fichier ; son empreinte permet de contrôler les mêmes octets.

## Reproduire les contrôles

```sh
cargo test --locked --workspace
cargo test --locked --manifest-path modules/deadline-inspector/Cargo.toml
python3 -m unittest discover -s tests
node --test modules/deadline-inspector/tests/ui/*.test.js studio/chain-analysis.test.cjs studio/tests/*.test.mjs
```

Après compilation de Studio, exécutez `cd studio`, `npx playwright install chromium` puis `node tests/discovery-browser.mjs`, sur un hôte disposant des dépendances Chromium et du port local 18787 libre. Cette régression utilise des réponses de cible simulées. La [qualification hôte](docs/G09-QUALIFICATION.md) décrit les contrôles étendus. Les [outils hors ligne](docs/B3-OFFLINE-QUALIFICATION.md) examinent les preuves acquises séparément.

## Auteur et origines

Projet créé et dirigé par **Sébastien TOUILLEUX**. Voir [AUTHORS.md](AUTHORS.md) et [NOTICE](NOTICE) pour les attributions. Le projet repose sur des composants d'audit et d'interface développés antérieurement par l'auteur. Les travaux du concours ont réuni dans un environnement unique la découverte QNX, la navigation industrielle, la projection temporelle, la revue des politiques, la préparation signée du runtime et les tests de régression. Deadline Inspector conserve sa [licence](modules/deadline-inspector/LICENSE), sa [notice](modules/deadline-inspector/NOTICE) et ses [mentions tierces](modules/deadline-inspector/THIRD_PARTY_NOTICES.md).

## Licence

Les contributions originales à Runtime Atlas sont distribuées sous [Apache License 2.0](LICENSE). Consultez [NOTICE](NOTICE) et les [mentions tierces](THIRD_PARTY_NOTICES.md). Les logiciels, images et marques QNX ainsi que les composants tiers restent soumis à leurs propres conditions. Obtenez les outils QNX séparément. La distribution source exclut le SDK, les images de VM, les inventaires confidentiels de laboratoire et les clés de signature.

La [revue de publication](docs/PUBLICATION-GATE.md) et les [consignes de sécurité](SECURITY.md) distinguent les contrôles de publication et de déploiement.
