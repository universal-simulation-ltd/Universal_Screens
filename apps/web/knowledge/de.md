Universal Screens knowledge base, German. Same articles, ids and order as en.md; see en.md for the format. The app's interface is in English, so the names of its buttons and menus are kept as they appear on screen.

---
id: what-is-screens
group: Grundlagen
title: Was ist Universal Screens?
summary: Ein Handy oder ein Browser als Präsentationsfernbedienung, Touchpad, Spiegel, Fernsteuerung oder zusätzlicher Bildschirm für deinen Computer.
---
Mit Universal Screens kann ein anderes Gerät den Bildschirm, die Maus und die Tastatur deines Computers nutzen. Es besteht aus zwei Teilen.

- **Der Host** läuft auf dem Computer, den du erreichen möchtest: einem Mac, einem Windows-PC oder einem Linux-Rechner. Er zeigt einen QR-Code und eine 4-stellige PIN und nimmt nur Verbindungen an, solange sein Fenster geöffnet ist.
- **Ein Client** ist das, womit du dich verbindest: die Handy-App oder ein Webbrowser auf einem anderen Gerät.

## Was du damit tun kannst

- **Clicker:** eine Präsentationsfernbedienung mit Tasten für vor, zurück und schwarzen Bildschirm sowie Vorschauen deiner Folien.
- **Trackpad:** Das Handy wird zum Touchpad, um den Zeiger zu bewegen, zu tippen und zu scrollen.
- **Mirror:** Du siehst den Bildschirm des Computers, ohne ihn zu steuern.
- **Remote control:** Du siehst den Bildschirm und steuerst ihn mit Maus und Tastatur.
- **Second screen:** Das Handy wird zum zusätzlichen Bildschirm. Unter Windows braucht der PC dafür einen installierten Treiber für virtuelle Bildschirme.

Die Handy-App bietet alle fünf. Der Browser-Client bietet Remote control, Mirror und Clicker.

---
id: connecting
group: Grundlagen
title: Wie verbinde ich mich mit meinem Computer?
summary: QR-Code scannen, einen Computer in der Nähe wählen oder Adresse und PIN eintippen.
---
Starte zuerst den Host auf dem Computer. Dein Gerät und der Computer müssen im selben Netzwerk sein, es sei denn, du nutzt einen Fernzugriffscode (siehe unten).

## Den QR-Code scannen

Tippe in der Handy-App auf **Scan to connect** und richte die Kamera auf den QR-Code im Fenster des Hosts. Der Code enthält die Adresse des Computers und die PIN, du musst also nichts eintippen. Er kann auch das WLAN des Computers enthalten: Ab Android 10 bittet die App dann darum, diesem Netzwerk beizutreten, und Android zeigt vorher eine eigene Bestätigung an.

## Computer in der Nähe

Solange der Verbindungsbildschirm geöffnet ist, listet die Handy-App die Hosts auf, die sie in deinem Netzwerk findet. Tippe auf einen und gib seine PIN ein, die der Host in seinem Fenster anzeigt.

## Von Hand eingeben

In der Handy-App gibt es unter **Advanced** Felder für die Adresse des Hosts (etwa 192.168.1.20:9000) und seine PIN. Der Browser-Client fragt sie auf seiner Hauptseite ab.

## Gespeicherte Rechner

Jeder Rechner, mit dem du dich verbindest, wird gespeichert, beim nächsten Mal genügt also ein Tippen. In der Handy-App kannst du einen gespeicherten Rechner umbenennen, ausblenden oder löschen, und **Remember next time?** erspart dir die Wahl des Modus.

## Aus einem anderen Netzwerk

**Advanced ▸ Remote access** im Fenster des Hosts (Mac, Windows oder Linux) gibt dir einen Code. Gib ihn im Browser-Client unter **Remote (across networks)** ein, zusammen mit der PIN des Hosts. Die Verbindung läuft über den Relay-Server von UNI·SIM, rechne also mit mehr Verzögerung als im eigenen Netzwerk.

---
id: the-pin
group: So funktioniert es
title: Wozu dient die PIN?
summary: Sie koppelt ein Gerät beim ersten Mal mit dem Host. Erlaubst du die einfache Verbindung, kommt das Gerät danach ohne sie wieder.
---
Ein Gerät braucht die 4-stellige PIN des Hosts, wenn es sich zum ersten Mal verbindet. Wenn du den QR-Code scannst, wird sie automatisch eingetragen.

Die PIN beweist, dass dein Gerät hereindarf, und beim Verbinden wird sie nie gesendet. Die einzige Ausnahme: Der QR-Code eines Hosts der Version 0.8 oder älter wird mit einem Handy gescannt, auf dem die App nicht installiert ist. Mehr dazu steht im Artikel darüber, was dein Netzwerk verlässt. Ist ein Gerät gekoppelt, merken sich Gerät und Host einander. Der Computer fragt dann **Allow easy connect?** Sagst du Ja, verbindet sich dieses Gerät von da an ohne PIN wieder, auch wenn sich die PIN ändert. Mit **Not now** braucht es jedes Mal die PIN. Der Artikel zur Verschlüsselung erklärt, wie das funktioniert.

## Jedes Mal eine neue PIN

Sofern du keine eigene wählst, erzeugt der Host bei jedem Start eine neue PIN mit dem sicheren Zufallszahlengenerator des Computers. Auf einem Mac oder Windows-PC wählt **Actions ▸ Regenerate PIN** sofort eine neue.

## Eine eigene wählen

Geräte mit einfacher Verbindung verbinden sich ohnehin ohne PIN wieder. Eine eigene PIN hilft, wenn du neue Geräte koppeln möchtest, ohne jedes Mal eine neue PIN vom Bildschirm abzulesen, und für Apps der Version 0.3 und älter, die weiterhin bei jeder Verbindung die aktuelle PIN brauchen. Du legst sie mit **Actions ▸ Use my own PIN** auf einem Mac oder Windows-PC fest, unter Linux unter **Settings**. Standardmäßig ist das ausgeschaltet. 0000 ist nicht erlaubt, weil es in der Verbindung „keine PIN“ bedeutet. Eine selbst gewählte PIN gilt, bis du sie änderst, für jeden, der sie kennt.

## Gekoppelte Geräte

**Actions ▸ Paired devices** auf einem Mac oder Windows-PC, unter Linux unter **Settings**, listet die Geräte auf, die mit dem Computer gekoppelt sind. Ein Häkchen bedeutet einfache Verbindung: Entfernst du das Häkchen bei einem Gerät, braucht es wieder die PIN. **Forget all paired devices** sorgt dafür, dass jedes von ihnen die PIN wieder eingeben muss. Tu das, wenn ein gekoppeltes Handy oder ein gekoppelter Computer verloren geht oder nicht mehr dir gehört. Jedes Mal, wenn sich ein Gerät per einfacher Verbindung verbindet, zeigt der Computer das in seinem Fenster an, auf einem Mac oder Windows-PC zusätzlich als Mitteilung. Klicke auf **Manage paired devices** oder auf die Mitteilung, um diese Liste zu öffnen.

Solange ein Gerät die einfache Verbindung hat, läuft der Host auf einem Mac oder Windows-PC weiter, wenn du das Fenster schließt (im Dock auf einem Mac, minimiert in der Taskleiste unter Windows), und er startet, wenn du dich am Computer anmeldest, damit sich dein Handy jederzeit verbinden kann. Zwei Schalter unter **Paired devices** schalten beides jeweils aus. Unter Linux ist es genauso, mit minimiertem Fenster.

## Falsche Eingaben

Die ersten drei falschen PINs hintereinander kosten nichts, damit ein Tippfehler dich nicht aussperrt. Danach nimmt der Host 1 Sekunde lang keine Verbindungen an, dann 2, jedes Mal doppelt so lange bis zu 5 Minuten. Die richtige PIN setzt den Zähler zurück, ebenso eine Stunde ohne falsche PIN. Die Pause gilt für alle: Solange jemand weiter rät, müssen auch deine eigenen Geräte warten.

## Wer sie kennt

Wer die PIN oder ein Foto des QR-Codes hat, kann ein Gerät koppeln und den Computer steuern. Nur du kannst die einfache Verbindung erlauben, und zwar am Computer, daher braucht ein Gerät, das du nicht zugelassen hast, beim nächsten Mal wieder die PIN. Nachdem du deinen Bildschirm mit jemandem geteilt hast, erzeuge eine neue PIN und lass gekoppelte Geräte vergessen, die du nicht kennst.

---
id: encryption
group: So funktioniert es
title: Ist die Verbindung verschlüsselt?
summary: Ja, Ende-zu-Ende. Beim Verbinden wird deine PIN nie gesendet, und aus einem Mitschnitt der Verbindung lässt sie sich nicht ermitteln.
---
Ja. Sobald dein Gerät den Host erreicht, führen beide einen Handshake aus dem Noise Protocol Framework aus, einem veröffentlichten Entwurf für verschlüsselte Verbindungen. Alles danach läuft durch den verschlüsselten Tunnel: das Bild des Bildschirms sowie deine Tastenanschläge und Texte.

## Welche Rolle die PIN spielt

Wenn sich ein Gerät zum ersten Mal verbindet, koppelt es sich mit der PIN an den Host. Die Kopplung verwendet SPAKE2, einen passwortgestützten Schlüsselaustausch: Jede Seite bezieht die PIN in einen neuen Austausch von Schlüsseln ein, sodass beide beweisen können, dass sie dieselbe PIN kennen, ohne sie zu senden oder irgendetwas, das sich allein aus der PIN berechnen lässt. Wer die Verbindung mitschneidet, kann mit dem Mitschnitt die PIN nicht erraten. Wer live rät, hat pro Verbindung einen Versuch, und die Pause des Hosts nach falschen PINs begrenzt diese Versuche.

Beim Koppeln tauschen Host und Gerät dauerhafte Schlüssel aus und merken sich einander. Sobald du die einfache Verbindung erlaubst, verwenden spätere Verbindungen diese Schlüssel statt der PIN, sodass sich das Gerät ohne PIN wieder verbindet, und wer keinen dieser Schlüssel hat, kann sich nicht in die Verbindung einschalten. Jede Verbindung erzeugt außerdem neue Einmalschlüssel, sodass ein Mitschnitt unlesbar bleibt, selbst wenn ein Schlüssel oder die PIN später bekannt wird.

## Über den Relay-Server

Mit einem Fernzugriffscode läuft die Verbindung über den Relay-Server von UNI·SIM. Browser und Host verschlüsseln trotzdem Ende-zu-Ende, der Server reicht also nur verschlüsselte Daten weiter, die er nicht lesen kann.

## Ältere Versionen

Version 0.3 und älter koppelten anders, mit einem Schlüssel, der allein aus der PIN berechnet wurde. Wer eine solche Verbindung mitschnitt, konnte alle 10.000 PINs am Mitschnitt ausprobieren und deine finden. Aktuelle Hosts lassen diese älteren Apps weiterhin herein, damit nichts aufhört zu funktionieren, und protokollieren eine Warnung, wenn sich eine verbindet. Aktualisiere sie.

Eine aktuelle Handy- oder Desktop-App fällt nie auf das ältere Verfahren zurück: Ist der Host Version 0.3 oder älter, bittet sie dich, den Host zu aktualisieren. Der Browser-Client nutzt das ältere Verfahren nur, wenn der Host meldet, dass er nichts anderes kann, vermerkt das im Sitzungsprotokoll und tut es nie bei einem Host, mit dem er sich schon einmal auf die aktuelle Weise gekoppelt hat. Versionen aus der Zeit vor der Verschlüsselung verbinden sich ohne sie, und auch das steht im Protokoll.

## Für technisch Interessierte

Die Kopplung führt SPAKE2 (Ed25519-Gruppe) über die PIN aus, danach Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s mit einem aus dem SPAKE2-Ergebnis abgeleiteten Schlüssel als Pre-Shared Key. Beim Wiederverbinden läuft Noise_XX_25519_ChaChaPoly_BLAKE2s mit den gespeicherten Schlüsseln. Version 0.3 und älter verwendeten Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s mit einem aus der PIN abgeleiteten Schlüssel als Pre-Shared Key.

---
id: what-leaves-your-network
group: Datenschutz und Sicherheit
title: Was verlässt dein Netzwerk?
summary: Dein Bildschirm geht nur an das gekoppelte Gerät. Hier ist alles andere, und wohin es geht.
---
Dein Bildschirm wird nie zu UNI·SIM hochgeladen. In deinem eigenen Netzwerk geht er direkt vom Host an das gekoppelte Gerät und nirgendwo anders hin.

## Was in deinem Netzwerk bleibt

- Das Bild des Bildschirms, deine Tastenanschläge und deine Maus- und Toucheingaben.
- Die Ankündigung des Hosts an Geräte in der Nähe, mit seinem Namen und Port, damit Handys im selben Netzwerk ihn auflisten können.
- Die Liste der letzten Verbindungen des Hosts, die du über sein Menü Actions löschen kannst.

## Was an UNI·SIM geht, und wann

- **Deine Universal ID, wenn du dich anmeldest.** Der Artikel zur Anmeldung nennt genau, was gespeichert wird.
- **Fernzugriff.** Eine Sitzung mit Fernzugriffscode läuft über den Relay-Server von UNI·SIM. Sie ist Ende-zu-Ende verschlüsselt, der Server kann sie also nicht lesen.
- **Cast to a browser screen.** Wenn die Handy-App auf diese Weise einen Browser-Tab steuert, laufen ihre Touchpad- und Clicker-Befehle über denselben Server. Sie sind auf dem Weg geschützt, aber nicht Ende-zu-Ende verschlüsselt. Es wird kein Bild deines Bildschirms gesendet.
- **Eine tägliche Zählung der Öffnungen, nur vom Browser-Client.** Wenn du den Browser-Client an einem Tag zum ersten Mal benutzt, zählt er eins zu einer anonymen Zahl hinzu, wie oft Screens an diesem Tag geöffnet wurde, wie es jede Web-App der Suite tut. Dabei wird keine ID gesendet, nie dein Konto und nichts über deinen Bildschirm, deine PIN oder deine Computer. Die Handy-Apps und der Host senden überhaupt keine Zählung.

In einem Netzwerk ohne Internetverbindung wird nichts davon gesendet, und Screens funktioniert genauso.

## Mit der Handykamera scannen

Der QR-Code des Hosts ist eine Webadresse. Wenn du ihn mit der Kamera des Handys scannst und die App nicht installiert ist, öffnet der Browser diese Seite, und die Website erhält die lokale Adresse des Hosts. Bei einem Host der Version 0.8 oder älter erhält sie auch die PIN. Ab der nächsten Version steht die PIN in dem Teil der Adresse, den Browser nie senden. Ein WLAN-Passwort, falls der Code eines enthält, stand schon immer dort.

---
id: signing-in
group: Datenschutz und Sicherheit
title: Was bringt die Anmeldung?
summary: Sie ist freiwillig. Angemeldet kannst du deine gespeicherten Rechner synchronisieren lassen, deine PINs aber nie.
---
Zum Verbinden brauchst du kein Konto. Mit der Anmeldung über deine Universal ID kennt ein neues Handy oder ein neuer Browser deine Rechner bereits, aber nur, wenn du sie synchronisieren lässt.

## Was synchronisiert wird

Die Synchronisierung ist ausgeschaltet, bis du im Anmeldefenster der Android-App oder des Browser-Clients **Sync saved computers to my account** ankreuzt. Die Anmeldung allein sendet keinen deiner Rechner. Ist sie eingeschaltet, sind das für jeden gespeicherten Rechner:

- seine Adresse in deinem Netzwerk
- der eigene Name und das Betriebssystem des Rechners
- der Name, den du ihm gegeben hast, falls vorhanden
- wann du zuletzt verbunden warst

Wenn du einen gespeicherten Rechner bei eingeschalteter Synchronisierung löschst, wird er auch aus deinem Konto entfernt. Entfernst du das Häkchen, endet die Synchronisierung, und deine gespeicherten Rechner werden aus deinem Konto gelöscht; auf dem Gerät bleiben sie.

## Was nicht

- **Die PIN.** Beim Anmelden und Synchronisieren wird sie nie gesendet, auch nicht verschlüsselt. Die Handy-App speichert sie mit jedem Rechner auf dem Handy. Der Browser-Client speichert sie überhaupt nicht. Was ein Gerät nach dem Koppeln behält, sind sein eigener Schlüssel und die Schlüssel der Computer, mit denen es gekoppelt ist, damit es sich ohne PIN wieder verbinden kann. Sie bleiben auf dem Gerät.
- In der Handy-App bleiben der gewählte Modus und die Frage, ob du einen Rechner ausgeblendet hast, auf dem Handy.
- Alles, was deinen Bildschirm betrifft.

## Auf dem Computer

Der Host meldet sich nur zur Identifizierung an. Er hat keine Liste von Rechnern zu synchronisieren, denn er ist selbst der Rechner: Seine letzten Verbindungen gehören zu diesem Computer, nicht zu dir. Der Host sendet weder eine Nutzerzahl noch Nutzungsdaten.

## Wo Konten angelegt werden

Screens kann sich nur bei einer bereits bestehenden Universal ID anmelden. Du legst sie kostenlos auf app.unisim.co.uk an, sodass eine vertippte E-Mail-Adresse nie versehentlich ein Konto erzeugt.

---
id: email-code-sign-in
group: Datenschutz und Sicherheit
title: Warum gibt es kein „Mit Google anmelden“?
summary: Screens meldet dich mit einem per E-Mail gesendeten Code an, der einzigen Methode, die in jedem Client funktioniert.
---
Zum Anmelden gibst du deine E-Mail-Adresse ein, erhältst einen 6-stelligen Code und tippst ihn ein. Es gibt kein Passwort.

## Warum nicht Google

Der Browser-Client wird von einem Rechner in deinem eigenen Netzwerk über eine einfache http://-Adresse geöffnet. Anders geht es nicht: Browser verhindern, dass eine sichere https://-Seite die Art lokaler Verbindung öffnet, über die der Client den Host erreicht. Google erlaubt seine Anmeldung aber nur auf sicheren Webadressen, die vorab bei Google registriert wurden, und eine Adresse in deinem Heim- oder Büronetzwerk kann das nie sein. Deshalb nutzt Screens überall den Code per E-Mail: in der Handy-App, im Browser und auf dem Computer.

## Nach der Anmeldung

Du bleibst auf diesem Gerät angemeldet, bis du dich abmeldest. Kann die Anmeldung nicht mehr erneuert werden, etwa weil das Konto gelöscht wurde, meldet die App dich auf diesem Gerät ab. Die Verbindung zu deinen Rechnern hängt nie davon ab.

---
id: saved-computers-file
group: Datenschutz und Sicherheit
title: Wie bringe ich meine gespeicherten Rechner auf ein anderes Gerät?
summary: Melde dich an und synchronisiere sie, oder speichere sie in einer Datei und öffne diese auf dem anderen Gerät. Die Datei enthält nie deine PINs.
---
Dafür gibt es zwei Wege, beide freiwillig. Mit deiner Universal ID angemeldet, kannst du sie über deine Geräte synchronisieren lassen; was dabei gespeichert wird, steht im Artikel zur Anmeldung. Oder du bringst sie ohne Konto selbst weiter, in einer Datei.

## So geht es

1. Wähle auf dem Gerät, das sie kennt, **Save saved computers to a file**. In der Android-App steht das unter Advanced, im Browser-Client unter den gespeicherten Verbindungen.
2. Bringe die Datei auf beliebigem Weg auf das andere Gerät: per E-Mail, über einen Cloud-Speicher oder auf einem USB-Stick.
3. Wähle auf dem anderen Gerät **Open a file of saved computers** und dann die Datei.

Beim Öffnen kommen die Rechner hinzu, die du dort noch nicht hast. Ein Rechner, den du schon hast, behält deine Fassung, außer der in der Datei wurde später benutzt. Gelöscht wird nichts. Die Android-App und der Browser-Client öffnen die Dateien des jeweils anderen.

## Was in der Datei steht

Für jeden gespeicherten Rechner:

- seine Adresse in deinem Netzwerk
- der eigene Name und das Betriebssystem des Rechners
- der Name, den du ihm gegeben hast, falls vorhanden
- wann du zuletzt verbunden warst

## Was nicht

- **Die PIN.** Sie steht nie in der Datei, auch nicht verschlüsselt. Die Handy-App speichert sie mit jedem Rechner auf dem Handy. Der Browser-Client speichert sie überhaupt nicht. Was ein Gerät nach dem Koppeln behält, sind sein eigener Schlüssel und die Schlüssel der Computer, mit denen es gekoppelt ist, damit es sich ohne PIN wieder verbinden kann. Sie bleiben auf diesem Gerät. Beim ersten Verbinden vom neuen Gerät aus gibst du also die PIN ein oder scannst den Code des Hosts.
- In der Handy-App bleiben der gewählte Modus und die Frage, ob du einen Rechner ausgeblendet hast, auf dem Handy.
- Alles, was deinen Bildschirm betrifft.

Die Datei nennt trotzdem die Adressen von Rechnern in deinem Netzwerk. Bewahre sie deshalb privat auf.

## Auf dem Computer

Der Host hat nichts weiterzugeben: Seine letzten Verbindungen gehören zu diesem Computer, nicht zu dir. Er sendet weder eine Nutzerzahl noch Nutzungsdaten.
