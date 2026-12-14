# Démarrage rapide — laboratoire SENTINELIS Runtime Atlas
Version 0.1.0-rc.1. Voir les [résultats et limites](../README.md#evidence-and-limits). Utilisez uniquement une VM de laboratoire autorisée, sans équipement physique.

## Préparer le SSD
Choisissez un répertoire existant sur le volume déjà monté, accessible en écriture et permettant l'exécution des fichiers. Aucun formatage ni changement de montage. Clonez le dépôt avec Git. Créez un répertoire de rapports à côté du clone, et non à l'intérieur. Les prérequis sont Git, Rust/Cargo, Python 3.11+, Node.js 22+, npm, compilateur C, OpenSSL et OpenSSH. La première compilation exige Internet. Ne placez aucune clé privée dans les sources ni dans les rapports.

Depuis le clone :
```sh
python3 scripts/prepare_rc.py --workspace "/chemin/vers/rapports" --launch
```
Le script vérifie les prérequis et le dépôt, exécute la qualification hôte, limite Cargo à deux tâches par défaut, conserve les rapports par révision et démarre Studio sur http://127.0.0.1:8787. Ctrl-C arrête le serveur. Un port occupé n'est pas libéré de force. Pour relancer hors ligne : `sh scripts/launch_studio.sh --offline`.

## Compilation et découverte réelles
En option, ajoutez `--sdk-env "/chemin/vers/qnxsdp-env.sh"` (SDK QNX 8 et nightly Rust avec rust-src déjà installés) pour tenter la compilation native. Le rapport native-build.txt conserve les résultats et le manifeste preparation.json les empreintes des binaires si la compilation aboutit. Aucun transfert, installation ou démarrage automatique dans la VM.
Pour collecter les inventaires, ajoutez `--target qnxuser@127.0.0.1 --port 2222 --identity "/chemin/vers/cle-ssh"` uniquement si ce compte est autorisé et la clé d'hôte SSH vérifiée indépendamment. Les captures restent privées. Une erreur de compilation ou de découverte interrompt la préparation : conserver les journaux, ne pas forcer.

## Essayer Studio
Chargez la démonstration synthétique intégrée, enrichissez la topologie, déclarez les sujets et dépendances, compilez un workflow, simulez, préparez un fragment de politique, lancez la vérification bornée, puis consultez les preuves. Les quatre espaces sont accessibles depuis le bandeau. Les démos ne sont pas des captures QNX réelles.

## Qualification native finale
Suivre les instructions anglaises complètes : [G06](G06-QNX-LAB.md), [G08](G08-EVIDENCE-DEPLOYMENT.md), [G09](G09-QUALIFICATION.md), [codelab](codelab/README.md). Intégrer le fragment à la politique complète de votre VM de laboratoire avec console de récupération, vérifier les types et droits, signer hors cible, lancer les processus non-root, mesurer les refus du noyau et vérifier les résultats avec l'oracle. Aucun chargement automatique de politique. La réussite du script hôte ne suffit pas pour autoriser la publication.

### SDK sur un volume dont le nom contient des espaces
Conserver le chemin symbolique sans espace vers le SDK. Le lanceur ne le résout plus vers son chemin physique et crée un alias temporaire privé si nécessaire. Les erreurs natives sont désormais affichées dans le terminal et enregistrées dans native-build.txt. Vérifiez la compilation avec votre propre installation du SDK.
