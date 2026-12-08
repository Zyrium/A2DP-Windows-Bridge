---
title: Umstieg von früheren Versionen
layout: default
parent: Startseite
nav_order: 1.5
---

# Umstieg von früheren Versionen
{: .no_toc }

Was sich beim Update von einer älteren Version ändert und wie sich frühere Versionen verhalten haben. Neue Nutzer können diese Seite überspringen.

## Inhalt
{: .no_toc .text-delta }

1. TOC
{:toc}

---

## Umstieg von v1 {#from-v1}

Führen Sie das Installationsprogramm über v1 aus. Profile, Kopfhörer-Kopplungen und Firmwaredateien werden übernommen. Sie müssen die Kopfhörer also nicht erneut koppeln.

- Die Seite **Bereit zur Installation** nennt die früheren Versionen, die zuerst deinstalliert werden (v1 oder eine beliebige 2.0.x).
- Läuft v1 noch, fordert das Installationsprogramm Sie auf, es zu schließen.
- Das Installationsprogramm deinstalliert v1, behält aber den Einstellungsordner.
- Ein Adapter, der bereits WinUSB hat (über Zadig), behält es.
- War **Mit Windows starten** eingeschaltet, startet Windows jetzt die neue Version.
- Beim ersten Start kopiert v2 die Einstellungen von v1 nach `%APPDATA%\BlueCaster\backup\v1\`, bevor es sie einliest.
- Wurden alle Adapter mit WinUSB unter v1 eingerichtet, hat das Deinstallationsprogramm keine Aufzeichnung dazu. **Den ursprünglichen Bluetooth-Treiber wiederherstellen** ist dann standardmäßig ausgeschaltet.

## Update von 2.0.x (A2DP Windows Bridge) {#from-2x}

BlueCaster 3.0.0 ist der neue Name von A2DP Windows Bridge. Führen Sie das Installationsprogramm über der installierten 2.0.x aus. Das Installationsprogramm entfernt die alte Version automatisch und behält Ihre Einstellungen.

- Der Startmenüeintrag und der Eintrag für **Mit Windows starten** heißen danach „BlueCaster“.
- Beim ersten Start benennt 3.0.0 den Ordner `%APPDATA%\A2DPWB` in `%APPDATA%\BlueCaster` um und sortiert die Dateien in Unterordner (siehe [Einstellungen und Dateien](architecture#settings-and-files)).
- `backup\v2\` enthält eine Kopie der Einstellungen und Kopplungen von 2.0.x. Um zu 2.0.2 zurückzukehren, kopieren Sie diese Dateien zurück nach `%APPDATA%\A2DPWB`.
- Die Kopfhörer zeigen möglicherweise weiterhin den alten Bluetooth-Namen „A2DPWB“ an, bis Sie sie erneut koppeln.
- 3.0.0 hat die Named Pipe des Kerns umbenannt. Werkzeuge, die mit dem Kern kommunizieren, müssen den neuen Namen verwenden (siehe [Integration (IPC)](integration)).

## Einstellungen aus früheren Versionen {#usage-earlier}

### Profile und Codec-Einstellungen {#profiles-merge}

- Haben Einstellungen von vor 2.0.2 für ein Gerät einen Codec gewählt, startet die automatische Auswahl ausgeschaltet.
- Eine von einer früheren Version gespeicherte Qualität, die der Codec nicht mehr hat (Standard / Mobil bei aptX Adaptive, die niedrigeren Stufen von AAC, ...), wird als Hoch geladen.
- Ein aptX Adaptive, das eine frühere Version auf niedrige Latenz gestellt hat, erscheint auf der Karte **aptX Adaptive LL**.
- In früheren Versionen konnten Sie für ein Gerät mehrere Profile anlegen. Beim ersten Start einer Version mit der Seite Codecs bleibt das zuletzt verwendete Profil erhalten (sonst das erste), und die übrigen werden damit zusammengeführt.
- Dabei bleiben die Codec-Einstellungen der übrigen Profile (Qualität, Abtastrate, Bittiefe, ABR, SBC-Einstellung) für ihre Codecs erhalten. Ihre Namen, Ausgabequellen und Paketgrößen gehen verloren.
- Die ursprüngliche `profiles.json` wird einmalig als `profiles-before-codecs.json` im Einstellungsordner gesichert.
- Die **Reihenfolge der Automatik…** aus den Vorabversionen von 2.0.2 (eine Reihenfolge für alle Geräte, im Entwicklermodus) wird nicht mehr verwendet: Jedes Gerät hat jetzt seine eigene Reihenfolge.

### Ausweichen auf einen anderen Codec {#codec-fallback-earlier}

- Frühere Versionen hatten stattdessen die Option **Einen anderen unterstützten Codec verwenden, wenn dieser nicht verfügbar ist**. Das Ausweichen ist jetzt immer eingeschaltet.
- Einige Vorabversionen von 2.0.2 wichen auf den nächsten Codec unterhalb des gewählten aus statt auf den besten.

### Max. Mediapaketgröße {#max-packet-earlier}

- Früher war die Paketgröße eine Profileinstellung (unter **Erweitert**). Ein Gerät behält den Wert des Profils, das für es erhalten blieb (siehe [Profile und Codec-Einstellungen](#profiles-merge)).
- Von v1 vor 1.1 gespeicherte Profile übernehmen den Wert, der damals global eingestellt war.

### LE-Audio-Codec {#le-audio-earlier}

- Frühere Versionen verwendeten LC3 LL als Standard und speicherten es bei der Wahl nicht. Ein Gerät, das LC3 LL hatte, startet jetzt mit LC3.
- Ein auf LC3 gestelltes Gerät behält es.

### Mit Windows starten {#autostart-v1}

Wird v2 über v1 installiert, wird **Im Infobereich starten** eingeschaltet, da v1 immer im Infobereich startete.

### Lautstärke {#volume-earlier}

In früheren Versionen konnte ein Gerät (im Entwicklermodus) der Lautstärke eines anderen Ausgabegeräts folgen. Diese Auswahl wird nicht mehr verwendet.

### Kopplungen {#pairings-v1}

v2 liest die Verbindungsschlüssel, die v1 gespeichert hat. Mit v1 gekoppelte Kopfhörer verbinden sich daher ohne erneutes Koppeln.

## Hardware-Hinweise aus früheren Versionen {#hardware-earlier}

- **Generischer RTL8761B-Dongle (0BDA:A729)**: seit 2.0.2 automatisch erkannt. Wählen Sie in früheren Versionen RTL8761BU als Chip.
- **Eingebauter Realtek RTL8852BE (0BDA:4853)**: seit 2.0.2-beta.1 erkannt.
- **ASUS BT400**: gemeldet unter v1 (1.0.12–1.0.17) mit Windows 10 22H2.
- **Adapter „MA530“**: gemeldet unter v1.0.9. **UGREEN-Dongles Bluetooth 5.4 und 6.0**: gemeldet unter 2.0.1.
- **Grado GW100x**: 1.0.9 hatte keinen aptX-Adaptive-Encoder und sendete klassisches aptX.
- **LHDC V5**: zuerst bei 1000 kbps / 192 kHz unter v1.1.1-beta.1 bestätigt ([#50](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/50)). v2 verwendet denselben Encoder.
- **aptX Adaptive**: zuerst an EarFun Air Pro 4+ bei 48 kHz unter 2.0.2-beta.6 bestätigt ([#86](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/86)).
- **OPPO Enco Free4**: Die einmalige Hi-Res-Anforderung aus 2.0.2-beta.18 ist an diesen Ohrhörern noch nicht bestätigt.
- **Huawei FreeBuds Pro 4**: boten unter 1.0.16 nur SBC und AAC an. Neuere Versionen schalten sie in den Modus „Klangqualität zuerst“, wenn LDAC gewählt ist.
- **Huawei FreeBuds Neo**: boten unter 2.0.1 nur SBC und AAC an. LDAC funktioniert seit 2.0.2-beta.13.
- **EDIFIER W820NB**: LDAC schlug unter 1.0.16 fehl. Eine Korrektur kam mit 1.0.17, ist aber noch nicht bestätigt.
- **EncoDeck**: Das RFCOMM-Passthrough für die Einstellungen der Ohrhörer erfordert BlueCaster 2.0.2-beta.10 oder neuer.

## Bisherige Berichte zur Funkverbindung {#wireless-reports}

### App-Fehler, die nach Funkproblemen klangen {#wireless-app-bugs}

Alle sind im aktuellen Release behoben:

- 2.0.1 sendete Audio schneller als in Echtzeit, wenn ein virtuelles Kabel es verspätet lieferte. Das klang wie abwechselnd eine Sekunde Ton und eine Sekunde Stille.
- Nach Trennen > Verbinden stotterte der Stream, bis die App neu gestartet wurde.
- Ein veralteter Bluetooth-Stack verweigerte die Verbindung nach dem Energiesparmodus, einer langen Sitzung oder vielen Neustarts.
- Vor 2.0.2 hielt Trennen die Verbindung, sodass sich die Kopfhörer nicht mit einem Smartphone verbinden konnten.

### Was hinter den Berichten steckte {#reports}

Alle bisherigen Berichte zur Funkverbindung, gruppiert nach der Ursache, die sich am Ende herausstellte.

| Ursache | Berichte | Beispiele |
|:--|:--|:--|
| **Umgebung**: Funk, Position, ein anderes Gerät | Etwa ein Drittel | 2,4-GHz-WLAN auf denselben Kanälen, ein Gaming-Maus-Empfänger neben dem Adapter, ein zweiter aktiver Bluetooth-Adapter, Doppelverbindung und eine laufende Kopfhörer-App, eine Bitrate ohne Reserve auf True-Wireless-Ohrhörern, ein schwaches Signal kleiner Ohrhörer, eine Firmware-Datei, die eine gespeicherte Webseite war |
| **Kopfhörer**: was sie einem PC anbieten | Etwa ein Viertel | LDAC erst im Klangqualitätsmodus von Huawei, LHDC V5 durch den Modus der Kopfhörer auf 400 kbps begrenzt, Hi-Res über das Protokoll von OPPO eingestellt, ein für das Smartphone reservierter Codec |
| **App**: ein Fehler in BlueCaster, alle behoben | Knapp die Hälfte | Mit einem virtuellen Kabel schneller als in Echtzeit gesendetes Audio, Stottern nach Trennen > Verbinden, ein veralteter Bluetooth-Stack nach dem Energiesparmodus oder vielen Neustarts, eine nach dem Trennen gehaltene Verbindung, Kopfhörer, die zuerst verbinden und für einen falschen Schlüssel gehalten wurden, ein Codec-Cache, der LDAC verbarg, nicht erkannte Adapter (ein Chip, eine USB-Klasse, eine noch nicht aktive Treiberbindung) |

Was auffällt:

- **Stottern und Aussetzer verteilen sich etwa gleichmäßig** auf die App (Timing-Fehler in 2.0.1 und den ersten 2.0.2-Betas) und die Umgebung. Die beiden gemessenen Störungsfälle zeigen dasselbe Bild: Die gesendete Bitrate fällt auf 550 bis 800 kbps, die Sendewarteschlange läuft voll, und der Adapter markiert 79 von 79 Kanälen.
- **Verbindungsprobleme lagen meist an der App**, fast alle im selben Ablauf: Die Kopfhörer bauen nach dem Einschalten selbst die Verbindung auf. Der Bluetooth-Emulator kann diesen Ablauf nicht nachstellen. Diese Korrekturen beruhen daher auf den Protokollen der Nutzer.
- **Bei „Codec fehlt“ und „Bitrate hängt fest“ entschieden die Kopfhörer**, was sie einem PC anbieten, meist gesteuert durch ihre Begleit-App.
- Manche Probleme **sahen nach Funk aus, waren es aber nicht**: Stille mit AAC bei einem Modell (das Frame-Format), die Windows-Ausgabe, die nach dem Ausschalten der Kopfhörer auf dem virtuellen Kabel blieb, einige Sekunden Ton aus den Lautsprechern, während ein Codec-Wechsel neu verbindet, und Ton auch auf kabelgebundenen Kopfhörern (so funktioniert System-Loopback).

### Erkenntnisse hinter der Checkliste {#wireless-findings}

- **Zweiter Adapter und Doppelverbindung**: Ein langjähriger Tester nannte diese beiden als Ursachen für instabile Verbindungen und Probleme beim Codec-Wechsel. Codec-Wechsel liefen deutlich reibungsloser, sobald die Begleit-App getrennt war.
- Ein Paar Kopfhörer lehnte die erste Verbindung ab, solange es noch mit einem Smartphone mit eingeschaltetem LE Audio verbunden war.
- Der Empfänger einer Gaming-Maus steckte neben dem Adapter, und der PC hatte keinen WLAN-Adapter, nach dem sich AFH hätte richten können. Die Verbindung schaffte nur etwa 750 kbps, und der Adapter markierte bis zu 46 der 79 Kanäle als schlecht. Auf dieser Verbindung setzte alles über 500 kbps aus, während ABR ohne Aussetzer lief.
- Ohrhörer, die einen Meter vom Adapter entfernt waren, hatten trotzdem ein schwaches Signal. Nahe der Bitratengrenze reichte das für einen Ausfall alle paar Minuten.
- SBC XQ über Bitpool 36 verstummte auf günstigen Ohrhörern, deren SBC-Fähigkeiten bis 53 reichten. Auf denselben Ohrhörern setzte LHDC V5 sporadisch aus, während LDAC stabil lief.
- Eine saubere Verbindung schafft hohe Bitraten durchaus: Der integrierte Adapter eines Notebooks streamte LDAC 990 kbps 5 Minuten lang ohne ein einziges verlorenes Paket.
