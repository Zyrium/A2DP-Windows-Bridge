---
title: Funktioniert mit
layout: default
parent: Startseite
nav_order: 2.6
---

# Funktioniert mit
{: .no_toc }

Apps anderer Anbieter, die laut Nutzern oder den Autoren der Apps mit BlueCaster funktionieren.

{: .warning }
Diese Werkzeuge sind **nicht Teil von BlueCaster**. Das BlueCaster-Projekt entwickelt, testet und unterstützt sie nicht und übernimmt keine Verantwortung für sie. Melden Sie Probleme beim Projekt des jeweiligen Werkzeugs.

## Inhalt
{: .no_toc .text-delta }

1. TOC
{:toc}

## Apps und Werkzeuge

| Werkzeug | Was es mit BlueCaster tut | Voraussetzungen | Lizenz | Gemeldet von |
|:--|:--|:--|:--|:--|
| [EncoDeck](https://github.com/TIANLI0/EncoDeck) | Steuerung von Ohrhörern und Kopfhörern für OPPO, Sony, HUAWEI, Xiaomi und andere ([Details](#encodeck)) | EncoDeck 1.11.0 oder neuer | GPL-3.0 | Sein Autor, [#194](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/194) |

### EncoDeck

- Zeigt den Akkustand an und stellt Geräuschunterdrückung, EQ und Gesten über die Bluetooth-Verbindung von BlueCaster ein.
- Zeigt Streamstatus und Codec an, startet und stoppt Profile, stellt die Lautstärke ein und hilft bei der WinUSB-Zuweisung.
- Die Einstellungen der Ohrhörer wurden bisher nur im Emulator ausprobiert.

## Ein Werkzeug hinzufügen

Kennen Sie ein Werkzeug, das mit BlueCaster funktioniert? Schreiben Sie uns in einem [Issue](https://github.com/SeiyaFunaokaJP/BlueCaster/issues) Name, Link, Lizenz, was das Werkzeug tut und welche Versionen Sie ausprobiert haben. Ein Eintrag hier ist keine Empfehlung.

## Für Autoren von Werkzeugen

Werkzeuge kommunizieren mit dem Kern über dieselbe Named Pipe wie das BlueCaster-Fenster. [Integration (IPC)](integration) beschreibt das Protokoll, die Methoden für Werkzeuge, das RFCOMM-Passthrough und die Kompatibilitätsregeln. Das Protokoll kann sich zwischen Versionen noch ändern.
