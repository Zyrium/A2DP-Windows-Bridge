---
title: Compatible avec
layout: default
parent: Accueil
nav_order: 2.6
---

# Compatible avec
{: .no_toc }

Applications tierces qui fonctionnent avec BlueCaster, signalées par des utilisateurs ou par les auteurs de ces applications.

{: .warning }
Ces outils **ne font pas partie de BlueCaster**. Le projet BlueCaster ne les crée pas, ne les teste pas, ne les prend pas en charge et décline toute responsabilité à leur sujet. Signalez les problèmes au projet de l'outil concerné.

## Table des matières
{: .no_toc .text-delta }

1. TOC
{:toc}

## Applications et outils

| Outil | Ce qu'il fait avec BlueCaster | Prérequis | Licence | Signalé par |
|:--|:--|:--|:--|:--|
| [EncoDeck](https://github.com/TIANLI0/EncoDeck) | Contrôle des écouteurs et casques pour OPPO, Sony, HUAWEI, Xiaomi et d'autres ([détails](#encodeck)) | EncoDeck 1.11.0 ou ultérieur | GPL-3.0 | Son auteur, [#194](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/194) |

### EncoDeck

- Affiche la batterie et règle le contrôle du bruit, l'égaliseur et les gestes via la liaison Bluetooth de BlueCaster.
- Affiche l'état du flux et le codec, démarre et arrête les profils, règle le volume et aide à attribuer WinUSB.
- Les réglages des écouteurs n'ont été essayés que dans l'émulateur jusqu'ici.

## Ajouter un outil

Vous connaissez un outil qui fonctionne avec BlueCaster ? Dites-le-nous dans une [issue](https://github.com/SeiyaFunaokaJP/BlueCaster/issues) en indiquant son nom, un lien, sa licence, ce qu'il fait et les versions essayées. Figurer ici n'est pas une recommandation.

## Pour les auteurs d'outils

Les outils communiquent avec le cœur par le même canal nommé que la fenêtre de BlueCaster. La page [Intégration (IPC)](integration) décrit le protocole, les méthodes destinées aux outils, le relais RFCOMM et les règles de compatibilité. Le protocole peut encore changer d'une version à l'autre.
