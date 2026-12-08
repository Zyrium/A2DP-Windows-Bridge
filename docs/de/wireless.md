---
title: Aussetzer und Verbindungsprobleme
layout: default
parent: Startseite
nav_order: 2.4
---

# Aussetzer und Verbindungsprobleme
{: .no_toc }

Der Ton setzt aus oder bricht ab, eine Verbindung kommt nicht zustande, oder die Bitrate ist niedriger als erwartet? Prüfen Sie die häufigen Ursachen unten, bevor Sie ein Problem [melden](#reporting).

## Inhalt
{: .no_toc .text-delta }

1. TOC
{:toc}

## Zuerst prüfen {#checklist}

Die meisten Berichte über eine „schlechte Verbindung“ gingen bisher auf eine dieser Ursachen zurück. Bluetooth teilt sich das 2,4-GHz-Band mit WLAN und anderen Funkgeräten, und Ohrhörer haben winzige Antennen.

{: .note }
Prüfen Sie einen Punkt nach dem anderen und hören Sie dazwischen jeweils einige Minuten zu. Hören die Aussetzer auf, haben Sie die Ursache gefunden. Im Formular für Fehlerberichte gibt es zu jedem Punkt ein Kontrollkästchen.

### 1. Die anderen Bluetooth-Adapter in diesem PC ausschalten

Das integrierte Bluetooth des PCs sendet direkt neben dem Adapter von BlueCaster weiter. Auch die Kopfhörer-App auf dem PC kann sich über den integrierten Adapter verbinden. Die Kopfhörer haben dann eine zweite Verbindung.

**Was Sie tun können**: Deaktivieren Sie den integrierten Adapter im Geräte-Manager, zumindest für den Test. Start zeigt einen Hinweis an, wenn BlueCaster einen weiteren aktiven Adapter erkennt.

### 2. Die Kopfhörer nur mit einem Gerät verbinden

Jede Verbindung belegt Sendezeit. Bei eingeschaltetem Multipoint (Doppelverbindung) bieten manche Kopfhörer außerdem weniger Codecs oder eine niedrigere Bitrate an. Sony-Kopfhörer schalten LDAC ab. Auch die Begleit-App der Kopfhörer zählt, selbst wenn Sie sie nur für Akkustand oder Equalizer verwenden.

**Was Sie tun können**, für den Test:

1. Schalten Sie die Doppelverbindung in der Kopfhörer-App aus.
2. Schalten Sie Bluetooth am Smartphone aus.
3. Schließen Sie die Begleit-App auf dem Smartphone und auf dem PC.
4. Verbinden Sie erneut aus BlueCaster.

### 3. Den Adapter umstecken

- Verwenden Sie einen **USB 2.0-Anschluss** oder ein kurzes USB-Verlängerungskabel. USB-3-Anschlüsse strahlen Störungen im 2,4-GHz-Band ab.
- Halten Sie den Adapter **fern von anderen Funkempfängern**, etwa den Dongles von Maus, Tastatur und Headset.
- Halten Sie den Adapter **in Sichtweite der Kopfhörer**. Am meisten hilft ein Verlängerungskabel, mit dem der Adapter auf dem Schreibtisch liegt.

### 4. 2,4-GHz-WLAN von der Verbindung fernhalten

Verbinden Sie diesen PC mit einem 5- oder 6-GHz-WLAN. Wenn möglich, tun Sie dasselbe beim Smartphone und bei Geräten in der Nähe.

Steht AFH auf Automatisch, weist BlueCaster den Adapter an, den 2,4-GHz-WLAN-Kanal dieses PCs zu meiden. Wenn der PC per Kabel verbunden ist, kein WLAN hat oder nicht im 2,4-GHz-Netz des Routers ist:

1. Ermitteln Sie den Kanal des Routers auf seiner Verwaltungsseite oder mit einer WLAN-Analyse-App.
2. Wechselt der Kanal von selbst, legen Sie im Router einen festen Kanal fest.
3. Tragen Sie den Kanal unter **Adapter > Funk > WLAN-Kanäle meiden > Manuell** ein, zum Beispiel `6` oder `11`.

In einem Bericht sanken die Verluste bei LDAC 990 kbps damit von etwa 1.700 Paketen in 5 Minuten auf 33 in 15 Minuten. Siehe [Verbindungsqualität und AFH](usage#link-quality).

### 5. Der Verbindung Reserven lassen

Eine Bluetooth-Verbindung überträgt unter besten Bedingungen etwas mehr als 1 Mbps. LDAC 990 kbps, LHDC V5 mit 900 oder 1000 kbps und SBC XQ mit hohem Bitpool lassen kaum Platz für Wiederholungen. True-Wireless-Ohrhörer leiten das Audio außerdem von einem Ohrhörer zum anderen weiter.

**Was Sie tun können**:

- Probieren Sie **ABR** oder eine Stufe niedriger: LDAC 660, LHDC V5 500, SBC XQ mit Bitpool 29 bis 36.
- Treten die Aussetzer auch mit **SBC oder AAC** auf, liegt es nicht an der Bitrate.
- Koppeln Sie die Kopfhörer mit einem Smartphone und probieren Sie an derselben Stelle denselben Codec mit derselben Bitrate. Setzt der Ton auch dort aus, liegt die Grenze bei den Kopfhörern.

### 6. BlueCaster aktualisieren

Mehrere Ruckler, die nach Funkproblemen klangen, waren Fehler in der App und sind im aktuellen Release behoben ([Updates](usage#updates)).

## Die Verbindungsqualität lesen {#link-quality}

**Diagnose > Verbindungsqualität** (und das Diagramm auf Start) zeigt, ob das Problem beim Funk, beim PC oder bei der App liegt. Machen Sie einen Screenshot, während das Problem auftritt, und hängen Sie ihn an Ihren Bericht an.

| Was Sie sehen | Was es bedeutet | Deutet auf |
|:--|:--|:--|
| **Signal zum Idealwert** bei etwa -25 dB oder weniger | 0 ist der ideale Pegel für den Adapter. Bei -30 kann der Ton noch spielen, aber ohne Reserve | Funk: Entfernung, Ihr Körper, Position des Adapters |
| **Sendewarteschlange** voll, **Vor dem Senden verworfen** steigt, Bitrate unter der des Codecs | Die Verbindung kann diese Bitrate gerade nicht übertragen | Störungen oder eine zu hohe Bitrate |
| **Frequenzsprungverfahren (AFH)** springt oder bleibt bei 79, während Pakete verloren gehen | Der Adapter markiert Kanäle als schlecht | Störungen: WLAN, andere Empfänger, ein zweiter Bluetooth-Adapter |
| **Bei Aufnahme verworfen** steigt, Start meldet **PC ausgelastet** | Der PC hat das Audio nicht rechtzeitig geliefert | Der PC: Auslastung, das Aufnahmegerät, ein virtuelles Kabel |
| Alles sieht normal aus, trotzdem Stille oder Stottern | Verbindung und PC sind in Ordnung | Die App oder die Kopfhörer: Melden Sie es mit dem Diagnosepaket |

Was bei den Kopfhörern ankommt, kann der PC nicht sehen. Der [Peer-Empfängertest](advanced#receiver) misst das mit einem Linux-PC.

## Was die Kopfhörer entscheiden {#headphones}

Die Kopfhörer teilen BlueCaster mit, welche Codecs und Bitraten sie akzeptieren, und BlueCaster hält sich daran, genau wie Android. „Nur 400 kbps“ oder „LDAC fehlt“ ist daher oft kein Verbindungsproblem. Was die Kopfhörer anbieten, sehen Sie unter [Prüfen, was Ihre Kopfhörer anbieten](usage#codec-fallback).

- **Huawei FreeBuds** bieten LDAC nur im Modus „Klangqualität bevorzugen“ bei ausgeschalteter Mehrfachverbindung an. BlueCaster fordert diesen Modus an, wenn Sie LDAC wählen und die automatische Auswahl ausgeschaltet ist.
- **LHDC-V5-Kopfhörer** geben eine maximale Bitrate vor, oft über den Modus in ihrer App (zum Beispiel 400 kbps im 96-kHz-Modus, 1000 kbps im 192-kHz-Modus).
- **OPPO-Ohrhörer**: Streamt LHDC V5 bei ausgeschaltetem ABR, fordert BlueCaster Hi-Res an und verbindet sich einmal neu. An echten Ohrhörern noch nicht bestätigt.
- **ABR** hält LHDC V5 bei höchstens 400 kbps, wie unter Android.
- Ein Codec, den die Kopfhörer **für ein anderes Gerät reservieren**, fehlt, solange dieses Gerät verbunden ist ([Details](usage#sep-in-use)).

## Verbinden schlägt fehl {#connecting}

Die Fehlermeldung auf Start sagt, was passiert ist. [Zeitüberschreitungen beim Verbinden](usage#connection-timeouts) erklärt jede Meldung. Die Meldungen, die mit dem Funk zu tun haben:

| Meldung | Ursache | Was Sie tun können |
|:--|:--|:--|
| **Das Gerät hat nicht geantwortet** (Page Timeout) | Das Gerät ist ausgeschaltet, außer Reichweite oder nicht im Kopplungsmodus. Oder der Adapter hat keine Firmware geladen | Schalten Sie das Gerät ein, bringen Sie es näher heran oder versetzen Sie es in den Kopplungsmodus. **Adapter** zeigt den Firmware-Status |
| **Die Verbindung brach sofort ab** | Funkbedingungen, oder die Kopfhörer sind mit einem anderen Gerät beschäftigt | Versuchen Sie es erneut oder stecken Sie den Adapter um |
| **Authentifizierung fehlgeschlagen**, oder im Protokoll steht `signaling connection failed (0x66)` | Die Kopfhörer haben noch einen Schlüssel aus einer früheren Kopplung, meist mit dem Windows-Bluetooth | Siehe die Schritte unten |
| Im Protokoll steht `(0x67)` | Die Kopfhörer sind mit einem anderen Gerät beschäftigt, zum Beispiel mit einem Smartphone mit eingeschaltetem LE Audio | Siehe die Schritte unten |

Bei einem Schlüsselfehler oder wenn die Kopfhörer beschäftigt sind:

1. Trennen Sie die anderen Geräte.
2. Schalten Sie LE Audio in der Kopfhörer-App aus.
3. Versetzen Sie die Kopfhörer in den Kopplungsmodus und verbinden Sie einmal.

Prüfen Sie außerdem:

- **Realtek-Adapter ohne Firmware**: Die Suche findet nichts, und jede Verbindung läuft in eine Zeitüberschreitung. Achten Sie darauf, dass die Firmware-Datei eine echte `.bin`-Datei ist und keine gespeicherte Webseite.
- **Kopfhörer verbinden sich nicht mit dem Smartphone**: **Trennen** gibt sie frei. Wenn Sie die Geräte wechseln, indem Sie die Kopfhörer aus- und wieder einschalten, schalten Sie **Automatisch wieder verbinden** aus.

## Melden {#reporting}

Haben die Prüfungen die Ursache nicht gefunden, öffnen Sie einen [Fehlerbericht](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/new?template=bug_report.yml) und haken Sie an, was Sie ausprobiert haben. Damit wir die Ursache finden:

1. Stellen Sie unter **Diagnose > Problem melden** die **Ausführliche Protokollierung** auf **Detailliert (debug)** und stellen Sie das Problem nach.
2. Das **Diagnosepaket**: **Diagnosepaket > Speichern…** mit eingeschaltetem **HCI-Mitschnitte einschließen**, dann **Auf GitHub melden**.
3. Ein **Screenshot der Verbindungsqualität**, während das Problem auftritt.
4. Ob es auch mit **SBC oder AAC** und bei einer **niedrigeren Bitrate** auftritt.
5. Ihre Antworten auf die Fragen im Formular zu Doppelverbindung, weiteren Bluetooth-Adaptern und WLAN.
