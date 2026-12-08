---
title: Coupures et problèmes de connexion
layout: default
parent: Accueil
nav_order: 2.4
---

# Coupures et problèmes de connexion
{: .no_toc }

Le son se coupe ou s'arrête, la connexion échoue, ou le débit est plus bas que prévu ? Vérifiez les causes courantes ci-dessous avant de [signaler le problème](#reporting).

## Table des matières
{: .no_toc .text-delta }

1. TOC
{:toc}

## À vérifier d'abord {#checklist}

La plupart des rapports de « mauvaise connexion » reçus jusqu'ici venaient de l'une de ces causes. Le Bluetooth partage la bande des 2,4 GHz avec le Wi-Fi et d'autres appareils sans fil, et les écouteurs ont de toutes petites antennes.

{: .note }
Testez une vérification à la fois et écoutez quelques minutes entre deux. Si les coupures cessent, vous avez trouvé la cause. Le formulaire de rapport de bogue a une case pour chaque vérification.

### 1. Désactivez les autres adaptateurs Bluetooth de ce PC

Le Bluetooth intégré du PC continue d'émettre à côté de l'adaptateur de BlueCaster. L'application du casque sur le PC peut aussi se connecter par l'adaptateur intégré, ce qui donne au casque une seconde liaison.

**Que faire** : désactivez l'adaptateur intégré dans le Gestionnaire de périphériques, au moins le temps du test. L'Accueil affiche un avertissement quand BlueCaster détecte un autre adaptateur actif.

### 2. Ne laissez au casque qu'une seule connexion

Chaque connexion consomme du temps d'antenne. Tant que le multipoint (double connexion) est activé, certains casques proposent aussi moins de codecs ou un débit plus bas. Les casques Sony désactivent le LDAC. L'application du casque compte aussi, même si vous ne l'utilisez que pour la batterie ou l'égaliseur.

**Que faire**, pour le test :

1. Désactivez la double connexion dans l'application du casque.
2. Désactivez le Bluetooth du téléphone.
3. Fermez l'application du casque sur le téléphone et sur le PC.
4. Reconnectez-vous depuis BlueCaster.

### 3. Déplacez l'adaptateur

- Utilisez un **port USB 2.0** ou un court câble de rallonge USB. Les ports USB 3 rayonnent du bruit dans la bande des 2,4 GHz.
- Tenez l'adaptateur **à l'écart des autres récepteurs sans fil**, comme les dongles de souris, de clavier et de casque.
- Gardez l'adaptateur **en vue du casque**. Une rallonge qui remonte l'adaptateur sur le bureau aide plus que tout le reste.

### 4. Éloignez le Wi-Fi 2,4 GHz de la liaison

Mettez ce PC en Wi-Fi 5 ou 6 GHz. Si possible, faites de même pour le téléphone et les appareils proches.

Avec l'AFH sur Auto, BlueCaster indique à l'adaptateur d'éviter le canal Wi-Fi 2,4 GHz de ce PC. Si le PC est en filaire, n'a pas de Wi-Fi ou n'est pas sur le réseau 2,4 GHz du routeur :

1. Trouvez le canal du routeur sur sa page d'administration, ou avec une application d'analyse Wi-Fi.
2. Si le canal change automatiquement, fixez un canal dans le routeur.
3. Saisissez le canal sous **Adaptateur > Radio > Éviter les canaux Wi-Fi > Manuel**, par exemple `6` ou `11`.

Dans un rapport, les pertes en LDAC 990 kbps sont passées d'environ 1 700 paquets en 5 minutes à 33 en 15 minutes. Voir [Qualité de liaison et AFH](usage#link-quality).

### 5. Laissez de la marge à la liaison

Une liaison Bluetooth transporte un peu plus de 1 Mbps dans le meilleur des cas. LDAC 990 kbps, LHDC V5 900 ou 1000 kbps et SBC XQ à un bitpool élevé ne laissent presque rien pour les retransmissions. Les écouteurs true wireless relaient aussi l'audio d'un écouteur à l'autre.

**Que faire** :

- Essayez l'**ABR**, ou un cran plus bas : LDAC 660, LHDC V5 500, SBC XQ bitpool 29 à 36.
- Si les coupures persistent en **SBC ou AAC**, le débit n'est pas en cause.
- Associez le casque à un téléphone et essayez le même codec et le même débit au même endroit. Si le son se coupe là aussi, la limite vient du casque.

### 6. Mettez BlueCaster à jour

Plusieurs saccades qui semblaient venir de la radio étaient des bogues de l'application, corrigés dans la version actuelle ([Mises à jour](usage#updates)).

## Lire la Qualité de liaison {#link-quality}

**Diagnostic > Qualité de liaison** (et le graphique de l'Accueil) indique si le problème vient de la radio, du PC ou de l'application. Joignez à votre rapport une capture d'écran prise pendant le problème.

| Ce que vous voyez | Ce que cela signifie | Cause probable |
|:--|:--|:--|
| **Signal par rapport à l'idéal** vers -25 dB ou moins | 0 est le niveau idéal de l'adaptateur. À -30, le son passe encore, mais sans aucune marge | Radio : distance, votre corps, emplacement de l'adaptateur |
| **File d'envoi** pleine, **Paquets abandonnés avant envoi** en hausse, débit inférieur à celui du codec | La liaison ne peut pas transporter ce débit pour l'instant | Interférences, ou débit trop élevé |
| **Saut de fréquence (AFH)** qui varie fortement, ou bloqué à 79 alors que des paquets sont perdus | L'adaptateur marque des canaux comme mauvais | Interférences : Wi-Fi, autres récepteurs, un second adaptateur Bluetooth |
| **Audio perdu à la capture** en hausse, l'Accueil indique **PC occupé** | Le PC n'a pas livré l'audio à temps | Le PC : charge, le périphérique de capture, un câble virtuel |
| Tout semble normal, mais le son est muet ou saccade | La liaison et le PC vont bien | L'application ou le casque : signalez-le avec le paquet de diagnostic |

Le PC ne voit pas ce qui arrive au casque. Le [test avec récepteur pair](advanced#receiver) le mesure avec un PC Linux.

## Ce que le casque décide {#headphones}

Le casque indique à BlueCaster les codecs et les débits qu'il accepte, et BlueCaster s'y conforme, comme Android. « Seulement 400 kbps » ou « LDAC absent » n'est donc souvent pas un problème de liaison. Pour voir ce que propose le casque, lisez [Vérifier ce que propose votre casque](usage#codec-fallback).

- Les **Huawei FreeBuds** ne proposent LDAC qu'en mode « privilégier la qualité sonore », avec la multiconnexion désactivée. BlueCaster demande ce mode quand vous choisissez LDAC avec la sélection automatique désactivée.
- Les **casques LHDC V5** fixent un débit maximal, souvent selon le mode choisi dans leur application (par exemple 400 kbps en mode 96 kHz, 1000 kbps en mode 192 kHz).
- **Écouteurs OPPO** : BlueCaster demande le Hi-Res quand LHDC V5 diffuse avec l'ABR désactivé, puis se reconnecte une fois. Pas encore confirmé sur de vrais écouteurs.
- L'**ABR** maintient LHDC V5 à 400 kbps ou moins, comme sur Android.
- Un codec que le casque **réserve à un autre appareil** reste absent tant que cet appareil est connecté ([détails](usage#sep-in-use)).

## La connexion échoue {#connecting}

L'erreur affichée sur l'Accueil indique ce qui s'est passé. [Délais de connexion dépassés](usage#connection-timeouts) explique chaque message. Les messages liés à la radio :

| Message | Cause | Que faire |
|:--|:--|:--|
| **L'appareil n'a pas répondu** (Page Timeout) | L'appareil est éteint, hors de portée ou pas en mode d'association. Ou bien l'adaptateur n'a pas de firmware chargé | Allumez l'appareil, rapprochez-le ou mettez-le en mode d'association. **Adaptateur** indique l'état du firmware |
| **La connexion s'est coupée aussitôt** | Conditions radio, ou le casque est occupé avec un autre appareil | Réessayez, ou déplacez l'adaptateur |
| **Échec de l'authentification**, ou `signaling connection failed (0x66)` dans le journal | Le casque a gardé la clé d'une association précédente, en général avec le Bluetooth de Windows | Voir les étapes ci-dessous |
| `(0x67)` dans le journal | Le casque est occupé avec un autre appareil, par exemple un téléphone avec LE Audio activé | Voir les étapes ci-dessous |

En cas d'erreur de clé ou d'appareil occupé :

1. Déconnectez les autres appareils.
2. Désactivez LE Audio dans l'application du casque.
3. Mettez le casque en mode d'association et connectez-vous une fois.

Vérifiez aussi :

- **Adaptateur Realtek sans firmware** : la recherche ne trouve rien et chaque connexion dépasse le délai. Vérifiez que le fichier de firmware est un vrai `.bin`, et non une page web enregistrée.
- **Le casque ne se connecte pas au téléphone** : **Déconnecter** le libère. Si vous changez d'appareil en éteignant puis en rallumant le casque, désactivez **Reconnecter automatiquement**.

## Signaler {#reporting}

Si les vérifications n'ont pas permis de trouver la cause, ouvrez un [rapport de bogue](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/new?template=bug_report.yml) et cochez ce que vous avez essayé. Pour nous aider à trouver la cause :

1. Dans **Diagnostic > Signaler un problème**, réglez **Journalisation détaillée** sur **Détaillée (debug)**, puis reproduisez le problème.
2. Le **paquet de diagnostic** : **Paquet de diagnostic > Enregistrer…** avec **Inclure les captures HCI** activé, puis **Signaler sur GitHub**.
3. Une **capture d'écran de Qualité de liaison** prise pendant le problème.
4. Si le problème se produit aussi en **SBC ou AAC**, et à un **débit plus bas**.
5. Vos réponses aux questions du formulaire sur la double connexion, les autres adaptateurs Bluetooth et le Wi-Fi.
