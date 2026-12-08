---
title: Mise à niveau depuis une version précédente
layout: default
parent: Accueil
nav_order: 1.5
---

# Mise à niveau depuis une version précédente
{: .no_toc }

Ce qui change lors d'une mise à niveau depuis une ancienne version, et comment se comportaient les versions précédentes. Les nouveaux utilisateurs peuvent ignorer cette page.

## Table des matières
{: .no_toc .text-delta }

1. TOC
{:toc}

---

## Mise à niveau depuis la v1 {#from-v1}

Lancez le programme d'installation par-dessus la v1. Les profils, les associations avec vos casques et les fichiers de firmware sont repris : inutile d'associer à nouveau le casque.

- La page **Prêt à installer** du programme d'installation indique les versions antérieures qu'il désinstallera d'abord (la v1, ou toute 2.0.x).
- Si la v1 est en cours d'exécution, le programme d'installation vous demande de la fermer.
- Le programme d'installation désinstalle la v1, mais conserve le dossier des paramètres.
- Un adaptateur qui a déjà WinUSB (installé avec Zadig) le conserve.
- Si **Démarrer avec Windows** était activé, Windows démarre désormais la nouvelle version.
- À son premier démarrage, la v2 copie les paramètres de la v1 dans `%APPDATA%\BlueCaster\backup\v1\` avant de les lire.
- Si les seuls adaptateurs sous WinUSB ont été configurés avec la v1, le programme de désinstallation n'en a aucune trace. **Rétablir le pilote Bluetooth d'origine** est alors désactivée par défaut.

## Mise à niveau depuis la 2.0.x (A2DP Windows Bridge) {#from-2x}

BlueCaster 3.0.0 est le nouveau nom d'A2DP Windows Bridge. Lancez le programme d'installation par-dessus la 2.0.x installée. Le programme d'installation supprime automatiquement l'ancienne version et conserve vos paramètres.

- L'entrée du menu Démarrer et celle de **Démarrer avec Windows** sont renommées « BlueCaster ».
- Au premier démarrage, la 3.0.0 renomme le dossier `%APPDATA%\A2DPWB` en `%APPDATA%\BlueCaster` et range ses fichiers dans des sous-dossiers (voir [Paramètres et fichiers](architecture#settings-and-files)).
- `backup\v2\` contient une copie des paramètres et des associations de la 2.0.x. Pour revenir à la 2.0.2, recopiez ces fichiers dans `%APPDATA%\A2DPWB`.
- Le casque peut continuer à afficher l'ancien nom Bluetooth « A2DPWB » jusqu'à ce que vous l'associiez de nouveau.
- La 3.0.0 a renommé le canal nommé du cœur. Les outils qui communiquent avec le cœur doivent utiliser le nouveau nom (voir [Intégration (IPC)](integration)).

## Paramètres des versions précédentes {#usage-earlier}

### Profils et réglages des codecs {#profiles-merge}

- Si vos réglages d'avant la 2.0.2 choisissaient un codec pour un appareil, la sélection automatique démarre désactivée.
- Une qualité enregistrée par une version précédente et que le codec n'a plus (Standard / Mobile d'aptX Adaptive, niveaux inférieurs d'AAC, ...) est chargée comme Haute.
- Un aptX Adaptive réglé sur Faible latence par une version précédente apparaît sur la carte **aptX Adaptive LL**.
- Les versions précédentes permettaient de créer plusieurs profils pour un même appareil. Au premier démarrage d'une version dotée de l'écran Codecs, BlueCaster garde le profil utilisé en dernier (sinon le premier) et y fusionne les autres.
- La fusion conserve les réglages de codec des autres profils (qualité, fréquence d'échantillonnage, profondeur de bits, ABR, configuration SBC) pour leurs codecs. Leurs noms, sources de sortie et tailles de paquets ne sont pas conservés.
- Le `profiles.json` d'origine est enregistré une fois sous `profiles-before-codecs.json` dans le dossier des paramètres.
- L'**Ordre de la sélection automatique…** des préversions 2.0.2 (un ordre pour tous les appareils, en mode développeur) n'est plus utilisé : chaque appareil a désormais son propre ordre.

### Repli sur un autre codec {#codec-fallback-earlier}

- Les versions précédentes avaient à la place l'option **Utiliser un autre codec pris en charge si celui-ci n'est pas disponible**. Le repli est désormais toujours actif.
- Certaines préversions de la 2.0.2 se repliaient sur le codec situé juste sous celui choisi, plutôt que sur le meilleur.

### Taille max. des paquets média {#max-packet-earlier}

- La taille des paquets était auparavant un réglage du profil (sous **Avancé**). Un appareil garde la valeur du profil conservé pour lui (voir [Profils et réglages des codecs](#profiles-merge)).
- Les profils enregistrés par une v1 antérieure à la 1.1 reprennent la valeur qui était alors définie globalement.

### Codec LE Audio {#le-audio-earlier}

- Les versions précédentes utilisaient LC3 LL par défaut et ne l'enregistraient pas quand il était choisi. Un appareil qui utilisait LC3 LL démarre donc maintenant avec LC3.
- Un appareil réglé sur LC3 le garde.

### Démarrer avec Windows {#autostart-v1}

L'installation de la v2 par-dessus la v1 active **Démarrer dans la zone de notification**, car la v1 démarrait toujours dans la zone de notification.

### Volume {#volume-earlier}

Les versions précédentes permettaient à un appareil de suivre le volume d'un autre périphérique de sortie (en mode développeur). Ce choix n'est plus utilisé.

### Associations {#pairings-v1}

La v2 lit les clés de liaison enregistrées par la v1 : les casques associés avec la v1 se reconnectent donc sans nouvelle association.

## Matériel avec les versions précédentes {#hardware-earlier}

- **Dongle RTL8761B générique (0BDA:A729)** : détecté automatiquement depuis la 2.0.2. Dans les versions précédentes, choisissez RTL8761BU comme puce.
- **Realtek RTL8852BE intégré (0BDA:4853)** : reconnu depuis la 2.0.2-beta.1.
- **ASUS BT400** : signalé sur la v1 (1.0.12–1.0.17) sous Windows 10 22H2.
- **Adaptateur « MA530 »** : signalé sur la v1.0.9. **Dongles UGREEN Bluetooth 5.4 et 6.0** : signalés sur la 2.0.1.
- **Grado GW100x** : la 1.0.9 n'avait pas d'encodeur aptX Adaptive et envoyait de l'aptX classique.
- **LHDC V5** : confirmé pour la première fois à 1000 kbps / 192 kHz sur la v1.1.1-beta.1 ([#50](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/50)). La v2 utilise le même encodeur.
- **aptX Adaptive** : confirmé pour la première fois avec des EarFun Air Pro 4+ en 48 kHz sur la 2.0.2-beta.6 ([#86](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/86)).
- **OPPO Enco Free4** : la demande unique de Hi-Res de la 2.0.2-beta.18 n'est pas encore confirmée sur ces écouteurs.
- **Huawei FreeBuds Pro 4** : ne proposaient que SBC et AAC sur la 1.0.16. Les versions suivantes les passent en mode « priorité à la qualité sonore » quand LDAC est choisi.
- **Huawei FreeBuds Neo** : ne proposaient que SBC et AAC sur la 2.0.1. LDAC fonctionne depuis la 2.0.2-beta.13.
- **EDIFIER W820NB** : LDAC échouait sur la 1.0.16. Une correction est arrivée dans la 1.0.17, mais n'est pas encore confirmée.
- **EncoDeck** : le relais RFCOMM pour les réglages des écouteurs nécessite BlueCaster 2.0.2-beta.10 ou ultérieur.

## Rapports sans fil reçus jusqu'ici {#wireless-reports}

### Bogues de l'application qui ressemblaient à des problèmes radio {#wireless-app-bugs}

Tous sont corrigés dans la version actuelle :

- La 2.0.1 envoyait l'audio plus vite que le temps réel quand un câble virtuel le livrait en retard. On entendait alors une seconde de son, puis une seconde de silence, en alternance.
- Après Déconnecter > Connecter, le flux saccadait jusqu'au redémarrage de l'application.
- Une pile Bluetooth restée dans un état périmé refusait de se connecter après une veille, une longue session ou de nombreux redémarrages.
- Avant la 2.0.2, Déconnecter conservait la liaison : le casque ne pouvait donc pas se connecter à un téléphone.

### Ce que les rapports se sont avérés être {#reports}

Tous les rapports liés au sans-fil reçus jusqu'ici, regroupés selon leur cause réelle.

| Cause | Rapports | Exemples |
|:--|:--|:--|
| **Environnement** : la radio, l'emplacement, un autre appareil | Environ un tiers | Wi-Fi 2,4 GHz sur les mêmes canaux, un récepteur de souris gaming à côté de l'adaptateur, un second adaptateur Bluetooth actif, la double connexion et une application du casque en cours d'exécution, un débit sans marge sur des écouteurs true wireless, un signal faible de petits écouteurs, un fichier de firmware qui était une page web enregistrée |
| **Casque** : ce qu'il propose à un PC | Environ un quart | LDAC seulement après le mode qualité sonore de Huawei, LHDC V5 limité à 400 kbps par le mode propre du casque, le Hi-Res réglé par le protocole d'OPPO, un codec réservé au téléphone |
| **Application** : un bogue dans BlueCaster, tous corrigés | Un peu moins de la moitié | Audio envoyé plus vite que le temps réel avec un câble virtuel, saccades après Déconnecter > Connecter, une pile Bluetooth périmée après une veille ou de nombreux redémarrages, la liaison conservée après Déconnecter, un casque qui se connecte en premier pris pour une mauvaise clé, un cache de codecs qui masquait LDAC, des adaptateurs non reconnus (une puce, une classe USB, une liaison de pilote pas encore active) |

Ce qui ressort :

- **Saccades et coupures se répartissent à peu près à égalité** entre l'application (bogues de synchronisation dans la 2.0.1 et les premières bêtas de la 2.0.2) et l'environnement. Les deux cas d'interférences mesurés se ressemblent : le débit envoyé tombe à 550 à 800 kbps, la file d'envoi se remplit, et la carte des canaux de l'adaptateur passe à 79 sur 79.
- **Les problèmes de connexion venaient surtout de l'application**, presque tous sur un même chemin : le casque qui ouvre lui-même la connexion après avoir été allumé. L'émulateur Bluetooth ne peut pas reproduire ce cas : ces correctifs reposent donc sur les journaux des utilisateurs.
- **« Codec absent » et « débit bloqué », c'était le casque** qui décidait de ce qu'il propose à un PC, en général sous l'influence de son application.
- Certains problèmes **ressemblaient à de la radio mais n'en étaient pas** : silence en AAC sur un modèle (le format des trames), la sortie Windows laissée sur le câble virtuel après l'extinction du casque, quelques secondes de son sur les haut-parleurs pendant qu'un changement de codec reconnecte, et du son aussi sur un casque filaire (le fonctionnement du Bouclage système).

### Constats à l'origine de la liste de vérifications {#wireless-findings}

- **Second adaptateur et double connexion** : un testeur de longue date a désigné ces deux causes pour les connexions instables et les changements de codec. Les changements de codec sont devenus bien plus fluides une fois l'application du casque déconnectée.
- Un casque a refusé une première connexion tant qu'il restait connecté à un téléphone avec LE Audio activé.
- Sur un PC sans adaptateur Wi-Fi pour guider l'AFH, un récepteur de souris gaming placé à côté de l'adaptateur limitait la liaison à environ 750 kbps. L'adaptateur marquait jusqu'à 46 des 79 canaux comme mauvais. Sur cette liaison, tout débit supérieur à 500 kbps provoquait des coupures, alors que l'ABR n'en avait aucune.
- Des écouteurs à un mètre de l'adaptateur avaient encore un signal faible. Cela suffisait à provoquer une coupure toutes les quelques minutes près de la limite de débit.
- Au-delà du bitpool 36, SBC XQ devenait muet sur des écouteurs d'entrée de gamme dont la capacité SBC autorisait 53. Sur les mêmes écouteurs, LHDC V5 se coupait de façon aléatoire alors que LDAC restait stable.
- Une liaison propre supporte un débit élevé : l'adaptateur intégré d'un portable a diffusé du LDAC 990 kbps pendant 5 minutes sans perdre un seul paquet.
