# Änderungen

## 1.6.2

### Allgemein
- Dunkler Modus. In den Einstellungen gibt es die neue Zeile „Darstellung“ mit System, Hell und Dunkel; „System“ folgt dem Gerät. Im Dunkeln sind auch die 3D-Ansicht (Grund, Raster, Skizzenlinien) und das Logo dunkel gehalten.
- Die App ist nach dem Start schneller zu sehen: Die Shader der 3D-Ansicht und der Vorschaubilder werden nebenher vorbereitet, die Startseite wartet nicht mehr darauf.
- Wie lange der Start dauert, steht jetzt Schritt für Schritt im Protokoll und als zweite Zeile bei „Bildrate anzeigen“.
- Bausteine aktualisiert: Rust 1.101, die Oberfläche (egui 0.38) und viele weitere Bibliotheken der App und des CAD-Kerns.

### Android
- „System“ bei der Darstellung folgt auch auf dem Handy und Tablet dem Gerät, beim Start und bei jedem Wechsel.
- Die App wird mit den aktuellen Android-Werkzeugen gebaut (Gradle 9.9, Android-Plugin 9.5). Die Ziel-Stufe bleibt Android 16 (API 36), die Mindestversion Android 11.

### iPad
- „System“ bei der Darstellung folgt dem Gerät, beim Start und jedes Mal, wenn die App wieder nach vorn kommt.

## 1.6.1

### Allgemein
- Einstellungen, Tipps, Tastenkürzel und „Über FormPly3D“ schließen sich mit einem Tipp oder Klick neben das Fenster. Dahinter löst dieser Tipp nichts mehr aus: Wer bisher das X knapp verfehlte, drückte den Knopf darunter (zum Beispiel „Importieren …“), und das Fenster blieb offen. Das Sync-Fenster und das Referenzbild schließen sich weiter nur mit dem X.

## 1.6.0

### Sync
- Eine Datei, deren Name sich auf einem Gerät nicht anlegen lässt, hält den Abgleich dort nicht mehr auf. Das betrifft unter Windows Namen mit ? oder :, sehr lange Namen und eine Datei, die dort steht, wo ihr Ordner hingehört. Bisher blieb jeder Lauf an dieser Datei stehen: Nichts Neueres kam an, nichts ging hoch. Jetzt wird sie auf diesem Gerät übersprungen und im Protokoll mit Namen genannt.
- Ein Konflikt bei einem sehr langen Dateinamen hält den Abgleich nicht mehr auf: Der Name der Kopie („Name (Konflikt Datum)“) wird am Ende gekürzt, damit das Gerät sie anlegen kann. Bisher blieb jeder Lauf daran stehen, ab etwa 225 Zeichen.
- Die Einstellungen des Abgleichs (sync.json) und der App (app.json) werden in eine Kopie geschrieben, die dann die Datei ersetzt. Ein Absturz mitten im Schreiben hinterlässt die alten Einstellungen statt einer halben Datei, die wie „keine Einstellungen“ gelesen würde.
- Eine in IPv6 verpackte IPv4-Adresse (::ffff:192.168.1.5) gilt nicht mehr als eigenes Netz.

### Allgemein
- Großer Versionssprung auf 1.6.0 wegen umfangreicher Änderungen am Code.
- Die Workflows auf GitHub heißen „FormPly3D Windows“, „FormPly3D Mac“, „FormPly3D Android“ und „FormPly3D iPad“, ihre Läufe „Version v1.6.0 - FormPly3D Windows“ usw.

## 1.0.10

### Sync
- Sync prüft zuerst, ob unter der Adresse wirklich ein FormPly3D Sync Server antwortet. Antwortet etwas anderes (falscher Port, Router, fremde Webseite), steht dort „Dies ist kein FormPly3D Sync Server.“, und weder Passwort noch Anmeldung werden gesendet.
- Das Sync-Fenster fragt deshalb zuerst nur nach der Adresse und danach nach dem Konto. Gespeichert wird die Adresse erst, wenn der Server stimmt.
- Auch vor jedem Abgleich wird geprüft. Dateien und Anmeldung bleiben erhalten, der Abgleich läuft von selbst weiter, sobald der richtige Server antwortet. Stimmt die gespeicherte Adresse nicht mehr, lässt sie sich nach „Pausieren“ ohne Abmelden ändern.
- Nach „Pausieren“ oder „Abmelden“ ändert eine verspätete Antwort des Servers nichts mehr. Sie konnte die Anzeige überschreiben oder eine laufende Anmeldung noch abschließen.

### iPad
- Sync: Nach einem Update der App meldete der Abgleich „Ordner nicht gefunden“ und blieb stehen. iPadOS verschiebt den Ordner der App bei jedem Update; FormPly3D nimmt jetzt immer den aktuellen.
- „Zuletzt geöffnet“ zeigt die Designs auch nach einem Update der App.
- Ein nach einem Update wiederhergestelltes Design lässt sich wieder normal speichern. Es zeigte noch auf den alten Ordner der App.
- Das Sync-Fenster nennt den Ordner beim Namen statt mit dem internen Pfad. Auf Android stand dort „Auf meinem iPad“.

### Oberfläche
- Die Links in „Über FormPly3D“ (Webseiten, Impressum, Datenschutz, Quellcode, Fehler melden, Lizenzen) und „Buy me a coffee“ öffnen den Browser. Bisher passierte beim Antippen nichts, auf keinem Gerät.
- Startseite: Neben der Wolke steht der wirkliche Stand („Gleicht ab …“, „Synchronisiert“ oder „Sync-Fehler“). Bisher stand dort auch bei einem Fehler „Synchronisiert“.

## 1.0.9

### Sync
- Als Server-Adresse reicht die Adresse ohne https:// oder http:// (etwa 192.168.178.30:9090). Zuerst wird https probiert, auch mit eigenem Zertifikat (dann erscheint wie bisher der Fingerabdruck), danach http, das aber nur im eigenen Netz. Nach dem Verbinden merkt sich FormPly3D die vollständige Adresse.
- Unverschlüsseltes http geht nur noch im eigenen Netz und im VPN, überall sonst ist https nötig. Kontoname und Passwort gehen damit nicht mehr lesbar durchs Internet. Eine früher eingetragene http-Adresse im Internet verbindet nicht mehr.

### Oberfläche
- „Über FormPly3D“: Links zu Impressum und Datenschutz.

## 1.0.8

### Bedienung
- Ein Maßfeld markiert seine Zahl jetzt auch, wenn ein Werkzeug sich öffnet und das Feld von selbst den Cursor bekommt (ein Maß in der Skizze antippen, eine Kante zum Abrunden antippen). Bisher wurde das Getippte dort an die alte Zahl angehängt.
- Dieselbe Meldung erscheint wieder, wenn sie zweimal hintereinander fällig ist, zum Beispiel „Radius geändert“ bei der zweiten Änderung.
- Schlägt ein Werkzeug nach „Fertig“ erst beim Rechnen fehl, öffnet es sich wieder mit seiner Auswahl und seinen Werten. Der Wert ist markiert und lässt sich gleich berichtigen; bisher musste alles neu gewählt werden.

### Verlauf
- Lässt sich ein Schritt nach einer Änderung nicht mehr berechnen (etwa eine Abrundung, deren neuer Radius zu groß ist), sagt FormPly3D das und nennt den Grund. Bisher fehlte der Schritt im Modell, ohne dass etwas gemeldet wurde. Der Schritt trägt im Verlauf ein Warndreieck.
- Kreismuster, Muster in Reihe und weitere Schritte zeigen ihre Felder auf Deutsch („Anzahl“, „Winkel“ …); Winkel stehen mit Gradzeichen da (360°).
- Am Rechner lässt sich ein Schritt per Ziehen an eine andere Stelle im Verlauf verschieben. Eine Stelle, an der ein Schritt nicht mehr berechnet werden könnte, lehnt FormPly3D ab.
- Mit Strg+Klick lassen sich mehrere Schritte wählen und zusammen aus- oder einschalten.

### Druckprüfung
- Die Druckprüfung sagt auch, ob das Modell auf den eingestellten Drucker passt, und sonst, um wie viel es zu groß ist.

### Speichern
- Ein Design speichert jetzt sein Anzeige-Netz mit. Damit zeigt FormPly3D Vault das Design als drehbare 3D-Vorschau. Die Datei wird dadurch etwas größer. Kein Netz liegt bei, wenn beim Speichern eine Skizze offen ist, ein Schritt fehlerhaft ist oder das Modell mehr als 100.000 Dreiecke hat.

### Meldungen
- Nach dem Löschen eines Körpers oder Referenzbilds heißt es „Rückgängig holt ihn zurück“ statt „Strg+Z …“: Die Taste gibt es auf dem iPad nicht.
- Eine Rundung, die nicht passt, nennt auch nach „Fertig“ den größten Radius, der geht.
- Ein Wert, der keine Zahl ist, wird so gemeldet (bisher „das geht so nicht“).

### Oberfläche
- iPad: Tastenkürzel heißen dort wie auf dem Mac (⌘ statt Strg). Ohne angeschlossene Tastatur zeigt das Menü keine Kürzel.
- Einstellungen: Das Fenster ist so hoch, wie seine Zeilen brauchen, und scrollt nur noch, wenn der Bildschirm dafür zu niedrig ist. Auf Laptops war die erste Zeile angeschnitten.
- Einstellungen: Der Name einer Einstellung steht auf Höhe ihrer Knöpfe, wie in FormPly3D Vault (bisher in der Mitte der Zeile).
- Der Maus-Hinweis unten rechts bleibt weg, solange unten eine Werkzeugleiste steht; er lief sonst über den Ansichtswürfel.

## 1.0.7

### Oberfläche
- Meldungen unten haben ein Häkchen (erledigt) oder ein Warndreieck (Fehler), damit man sie auch ohne Rot und Grün unterscheidet.
- Der Verlauf startet so, wie er zuletzt war (offen oder zu); beim Skizzieren beginnt die Werkzeugleiste unter dem Verlauf-Knopf.
- Das Fenster „Referenzbild“ öffnet sich rechts neben dem Verlauf statt darüber.
- In den Werkzeugleisten unten trennt ein grauer Strich „Abbrechen“ und „Fertig“ von den Werten darüber.
- Einstellungen: Ein grauer Strich trennt die einzelnen Einstellungen; das Fenster wird dadurch nicht höher. Im Info-Fenster stehen Striche über und unter dem Kaffee-Kasten, in den Nachfragen „Ungespeicherte Änderungen“ und „Wiederherstellen“ über den Knöpfen.
- Einheitliches Aussehen mit dem Vault und der Sync-Weboberfläche: Knöpfe in Fenstern mit runderen Ecken (14 px), alle gleich breit (bei zu langen Texten jeder so breit wie sein Text); die Nachfrage „Ungespeicherte Änderungen“ mit größerer Überschrift; auch das Sync-Fenster öffnet in der Bildschirmmitte.
- Knöpfe überall gleich angeordnet: Der Hauptknopf steht rechts, in Fenstern stehen die Knöpfe mittig (Ungespeicherte Änderungen, Wiederherstellen, Sync-Fenster mit Strich über den Knöpfen, Zertifikat bestätigen, Maßstab beim Referenzbild, Umbenennen, Punkt setzen mit dem Finger).
- Im Modell angetippt öffnen nur noch Rundung, Abschrägung und geprägter Text ihren Schritt im Verlauf. Die Flächen von Bohrung, Gewinde, Gehäuse, Rippe … lassen sich wieder direkt ziehen.

### Bedienung
- Ein Maßfeld markiert seine Zahl, sobald es aktiv wird (Klick, Antippen, Tab oder beim Öffnen eines Werkzeugs): Einfach die neue Zahl tippen, die alte wird ersetzt. Ein zweiter Klick setzt den Cursor an eine Stelle. Auf allen Geräten gleich.
- Strg+Z und Strg+Y in einem Eingabefeld machen dort die Eingabe rückgängig, nicht den letzten Schritt am Modell.
- Bei ungespeicherten Änderungen hält FormPly3D immer an der Nachfrage an, auch wenn Strg+N gehalten oder währenddessen eine Datei ins Fenster gezogen wird.
- Werte im Verlauf ändern: Winkel und Anzahlen bekommen beim Eintippen keine Längeneinheit mehr angehängt.
- „Fertig“, während noch gerechnet wird, schließt das Werkzeug nicht mehr, als hätte es geklappt: Es bleibt offen mit dem Hinweis „Einen Moment, es wird noch gerechnet“.
- Passt eine Rundung nicht, gilt die Meldung immer für den gerade eingetippten Wert, nicht für den davor.

### Sync
- Ist der Server nicht erreichbar, versucht FormPly3D es von selbst wieder, erst nach 5 Sekunden, dann in wachsenden Abständen bis zu 5 Minuten; „Jetzt abgleichen“ versucht es sofort.
- Ein abgebrochener Download oder eine volle Festplatte überspringt ein Design nicht mehr dauerhaft; es kommt beim nächsten Abgleich.
- Gelöschte Designs lassen sich 60 Tage lang in der Weboberfläche des Servers wiederherstellen (FormPly3D Sync 1.0.7).

### Android (Beta)
- Schlägt das Speichern eines Fotos fehl, bleibt kein leerer Eintrag in der Galerie zurück.
- Die APK ist jetzt mit einem festen Schlüssel signiert: Ein Update installiert sich über die alte Fassung, ohne sie erst entfernen zu müssen. Wer selbst ohne Schlüssel baut (`FORMPLY_KEYSTORE`), bekommt wie bisher eine mit dem Testschlüssel signierte APK.

### Kern und Sicherheit
- Die nie genutzte Signatur für Designs (OpenPGP/GnuPG) und die Plugin-Verwaltung sind aus dem Kern entfernt; damit braucht FormPly3D rund 150 Fremdbibliotheken weniger. Früher signierte Dateien öffnen sich weiter ganz normal.
- Bibliotheken aktualisiert; keine bekannten Sicherheitslücken.
- GitHub-Abläufe laufen nur noch mit den Rechten, die sie brauchen.
- Herausgeber „Peter Schäfer (RetroPeter)“ in Setup und Programm.

## 1.0.6

### Android (Beta)
- FormPly3D gibt es jetzt auch für Android-Handys und -Tablets (ab Android 11), mit dem vollen Funktionsumfang und FormPly3D Sync. Auf dem Handy zeigt die App die Oberfläche quer und so groß, dass alle Werkzeuge ohne Scrollen Platz haben; auf dem Tablet dreht sie sich frei.
- Öffnen und Exportieren über die Android-Dateiauswahl, Bilder auch aus der Galerie; die Designs liegen im privaten Speicher der App. Zahlenfelder bekommen das eigene Ziffernfeld statt der Android-Tastatur.
- Auf Geräten mit Qualcomm-Adreno-Grafik baut der Prozessor die Körper (deren Grafiktreiber stürzt beim GPU-Weg ab).
- Bricht die App ab, zeigt sie die Meldung beim nächsten Start zum Kopieren.
- Die APK baut GitHub auf Knopfdruck (Actions → Android-Build).

### Zeichnen
- Drücken, ziehen, loslassen zeichnet mit Maus, Pencil und Finger (Linie, Bogen, Rechteck, Kreis, Langloch, Vieleck); auch die Wölbung eines Bogens wird beim Loslassen gesetzt. Klicken, klicken geht weiter.
- Rechtsklick bricht den begonnenen Schritt ab, ist keiner begonnen, geht es zurück zu „Auswählen“. Auf dem Tablet dasselbe mit zwei Fingern tippen oder dem ✕ im Hinweis.
- Einrasten oben rechts: Raster 1, 0,5 oder 0,1 mm oder aus (in Zoll 1/16"). Ohne Raster wird nicht mehr auf ganze Millimeter gerundet.
- Linien und Bögen rasten am Rand von Kreisen und Bögen ein, an ihren Viertelpunkten und tangential vom Startpunkt der Linie aus.
- Punkte der anderen Skizzen fangen auch: Enden, Ecken und Mittelpunkte, auf die Ebene der offenen Skizze gelegt (nur Einrasten, keine Verknüpfung).
- Der Startpunkt liegt genau dort, wo man drückt; das Raster greift nur, wenn nichts in der Nähe ist.
- Gelber Mittelpunkt mit einem Zeichenwerkzeug: kurz antippen oder ziehen zeichnet von dort aus, lange drücken verschiebt die Form. Angetippt zeigt die Leiste unten X und Y des Mittelpunkts und die Größe (Ø, R, Länge oder Breite und Höhe) zum direkten Eintippen.
- Mit dem Pencil gezeichnet, bewegt der Finger in Skizzen nur noch die Ansicht; zwei Finger verschieben die halb gezeichnete Form nie.
- Kreise und Bögen werden glatt gezeichnet.

### iPad und Tablet
- Bild einfügen: „Aus Fotos“ oder „Aus Dateien“.
- Ein Tipp ins Leere beendet kein Werkzeug mehr (Extrudieren, Bewegen, Abrundung …): Das macht nur „Fertig“.
- Das Ziffernfeld erscheint mittig über dem Feld, das es füllt, und bleibt verschiebbar.
- Einstellungen und Tipps sind größer und unter der Titelleiste nicht mehr abgeschnitten; Grafikschnittstelle und Tastenkürzel-Hinweise nur, wo es sie gibt.
- Der iPad-Build aus dem ZIP-Download von GitHub lädt FormPly3D-Core selbst nach.

### Oberfläche
- Der Verlauf steht jetzt links in voller Höhe neben den Werkzeugen und lässt sich dort ein- und ausblenden; die Elemente (Körper) stehen rechts in der kleinen Karte.
- Eine Rundung, Abschrägung, ein geprägter Text, eine Bohrung oder ein Gewinde im Modell angetippt öffnet ihren Schritt im Verlauf zum Ändern; der geöffnete Schritt ist markiert.
- Referenzbilder stehen im Verlauf, mit Auge und Papierkorb. Im Fenster „Referenzbild“ lässt es sich auf Boden, Vorne oder Seite legen; in einer offenen Skizze eingefügt, liegt es auf deren Ebene.
- Knöpfe haben auch ohne Maus eine hellgraue Fläche. In den Leisten unten stehen „Abbrechen“ und „Fertig“ immer in einer eigenen Zeile in der Mitte.
- Die Messleiste trennt die Werte mit Strichen.

### Abrundung und Abschrägung
- Angrenzende Kanten, die ohne Knick weiterlaufen (rund um eine Box mit runden Ecken), werden mit abgerundet und jetzt auch hell markiert und mitgezählt; „Angrenzende mitnehmen“ schaltet das ab.
- Ist eine Rundung zu groß, sagt die Leiste, wie groß sie höchstens sein darf.
- Ein schon bemaßter Kreis, Bogen oder eine Linie lässt sich direkt neu bemaßen, ohne „Das würde die Skizze überbestimmen“.

### Bild und Zeichnung
- Bild speichern legt das Bild auf iPad und Android direkt in Fotos bzw. die Galerie (Album FormPly3D).
- In der Zeichnung als PDF halten die Ansichten 10 mm Abstand zum Rahmen und zum Schriftfeld.

### Verbesserungen
- Meldungen des Kerns kommen auf Deutsch und nennen die Bedingung („widerspricht Abstand“) statt interner Nummern.
- Designs, die mit älteren Versionen gespeichert wurden, öffnen wieder (auch über Sync auf dem iPad).
- Das Einstellungsfenster ist höher.
- Im Mac-Build auf GitHub laufen keine Tests mehr mit (Zeitlimit); die Tests laufen im Windows-Build.

## 1.0.5

### Neue Oberfläche
- Links stehen die Werkzeuge in Gruppen (Skizze, Einfügen, Konstruieren, Transformation, Erstellen, Ändern); ein Klick zeigt die Werkzeuge der Gruppe an ihrer Stelle in der Leiste, mit Namen und dem Tipp beim Drüberfahren.
- Konstruieren: neben der Ebene jetzt auch Achse und Punkt. Sie werden mit dem Design gespeichert und stehen bei Rotation, Muster, Spiegeln und Messen zur Wahl; in Skizzen rasten Punkte ein.
- Die Leisten scrollen nie: Wird es eng, werden die Knöpfe kleiner, dann kommt eine zweite Spalte.
- Die Werkzeuge tragen die üblichen CAD-Namen, etwa Abrundung, Abschrägung, Gehäuse, Rotation, Vereinigung, Subtrahieren, Schnittmenge, Körper teilen, Prägen, Langloch, Beschneiden.
- Oben links der Schriftzug mit dem Projekt-Menü (Neu, Öffnen, Importieren, Zuletzt geöffnet, Tipps, Einstellungen, Über); in der Mitte die Titel-Pille mit Projekte, Name, Sync und „⋯“ (Speichern, Umbenennen, An Slicer senden, Exportieren, Bild, PDF, DXF).
- Rechts Einrasten, Anzeige (Darstellung, Bauraum, Einpassen), Bild speichern und Verlauf; Schnittansicht und Messen in der Mitte des rechten Rands. Rückgängig und Wiederholen unten links.
- Elemente (die Körper) links und Verlauf rechts lassen sich getrennt öffnen.
- Die Namen neben den Knöpfen lassen sich in den Einstellungen ausschalten.
- Projekte: eine Startseite mit den zuletzt geöffneten Designs und den Vorlagen.
- Unter der Titel-Pille steht, was als Nächstes zu tun ist; unten rechts für ein paar Sekunden die Maus-Hilfe (nach dem Start und bei jeder neuen Skizze).
- Beim Schließen mit ungespeicherten Änderungen fragt das Programm nach; es startet immer mit der Startseite.

### Eigener Kern
- Der CAD-Kern ist jetzt FormPly3D-Core, ein eigenes Repository (Git-Submodul unter `third_party/core`). Die Anpassungen für das iPad (Apple Pencil, Bildschirmgröße, Handballen) und das feinere Raster stecken direkt darin; ein Patch muss nicht mehr eingespielt werden.

### Verbesserungen
- Neu: Druckprüfung (rechts unter Messen) zeigt Überhänge rot und zu dünne Wände gelb; Winkel und Mindestwandstärke sind einstellbar, „Zeigen“ dreht die Ansicht zur Stelle.
- Die roten, grünen und blauen Achsen reichen genau bis an den Körper, der sie verdeckt.
- Gelöschte Körper stehen im Verlauf mit Namen, etwa „Körper 3 gelöscht“.
- Grundkörper landen rechts neben den vorhandenen Körpern statt im Ursprung.
- Doppelklick ins Leere passt die Ansicht wieder ein.
- Messen nimmt die Fläche oder Kante des Körpers, den man sieht, auch wo sich Körper berühren.
- Die Tipps-Liste öffnet oben.
- Gehäuse zeigt eine Live-Vorschau, sobald Flächen zum Öffnen gewählt sind.
- Eingeblendete Skizzen sind auch im Körper zu sehen: dort, wo er sie verdeckt, zart.
- Doppelklick auf einen Körper markiert im Verlauf den Schritt, der ihn erzeugt hat (der Verlauf öffnet sich dafür).
- Druckprüfung: Das Druckbett liegt am tiefsten Punkt des Modells (nicht mehr fest bei Z = 0), dünne Stellen werden an mehreren Punkten jeder Fläche gemessen und nur einmal pro Körper berechnet. „Zeigen“ schaut bei Überhängen von unten hin. Neu oder Öffnen schaltet sie aus.
- Messen bleibt beim Körper, der beim Antippen zu sehen war, auch wenn sich die Ansicht danach dreht.
- Designs heißen nur noch `.formply`.
- Slicer und andere Programme öffnen Dateien unter Windows über den Explorer: Zeichen wie & oder % im Dateinamen stören nicht mehr.

### Sync
- Fehlen im Ordner mehr als die Hälfte der abgeglichenen Dateien (ab 10), löscht der Sync sie nicht einfach auf dem Server, sondern fragt: „Vom Server zurückholen“ oder „Trotzdem löschen“. Ein fehlender Ordner (abgezogenes Laufwerk) gilt nicht als leer.
- Eine beschädigte Datei auf dem Server hält den Abgleich nicht mehr auf; sie wird übersprungen und im Protokoll genannt.
- Unveränderte Dateien werden nicht bei jedem Abgleich neu gelesen (Größe und Zeit genügen).
- Eine Datei, die während des Hochladens noch geschrieben wird, kommt beim nächsten Abgleich.
- Hat ein anderes Gerät dieselbe Datei neu angelegt, wird die eigene Fassung zur neuen Version statt zu einem zweiten Eintrag.
- Die Anmeldung am Server liegt jetzt im Schlüsselbund des Systems statt in `sync.json` (wird beim ersten Start übernommen). Abmelden wartet nicht mehr auf den Server.
- Während des Abgleichs zeigt das Fenster, wie viele Dateien schon hoch- und heruntergeladen sind.

## 1.0.1

### Zeichnen und Bewegen
- Zeichenwerkzeuge und die Pfeile von Bewegen rasten in 1-mm-Schritten ein, unabhängig vom Zoom (in Zoll 1/16″). Mit gedrückter Alt-Taste geht es frei.
- Bewegen: Die Leiste ist klarer, „Verschieben X Y Z“ und „Drehen … ° um X Y Z“.
- Doppelklick auf einen Körper wählt ihn ganz aus und öffnet Bewegen; Doppelklick ins Leere passt die Ansicht ein.
- Ein Klick ins Leere wirkt wie „Fertig“ bei Bewegen, Gewinde, Skalieren, Prägen und Fläche versetzen (wie schon bei Abrunden, Fase, Ziehen usw.). Werkzeuge, die mehrere Dinge nacheinander wählen, bleiben offen.
- Maße in der Skizze lassen sich mit der Maus oder dem Pencil verschieben: an Linien weg von der Linie, an Kreisen und Bögen rundherum.
- Ein angetipptes Kreismaß lässt sich unten als Durchmesser oder Radius eingeben.
- Ein Vieleck nimmt beim Verschieben seinen Hilfskreis mit.

### iPad
- Doppeltippen auf einen Körper (Finger oder Pencil) öffnet Bewegen; einfaches Tippen wählt wie bisher die Fläche.
- Der Pencil dreht beim Zeichnen nie die Ansicht; zieht er nach dem ersten Punkt (etwa der Mitte eines Vielecks), endet die Form dort, wo er abgehoben wird.
- Zwei Finger verdreht drehen die Ansicht wie einen Drehteller.
- Die untere Eingabeleiste steht in der Bildschirmmitte und weicht nur der Werkzeugleiste aus (auch unter Windows und auf dem Mac).

### Mac
- FormPly3D läuft auf dem Mac (Apple-Chip und Intel): Einstellungen unter „Application Support“, ⌘ und ⇧ in Tastenkürzeln, zwei Finger auf dem Trackpad verschieben die Ansicht. `scripts/build-macos.sh` baut FormPly3D.app und eine DMG.

### Sync
- Dateien über der Grenze des Servers (FormPly3D Sync: 1 GB) werden übersprungen und gemeldet, statt den Abgleich abzubrechen; lehnt der Server einen Upload ab, steht seine Meldung im Protokoll.
- Anmeldung an Servern vor FormPly3D Sync 1.0 klappt wieder (der App-Name geht nur an Server, die ihn kennen).
- Der Hinweis für ältere Server nennt jetzt FormPly3D Sync 1.0.
- Der Sync-Client kommt jetzt aus dem Repo FormPly3D Sync und ist derselbe wie im Vault.

### Installation und Info
- Der Windows-Installer richtet FormPly3D für alle Benutzer ein (Startmenü, Dateizuordnung, „Apps“-Eintrag); die Einträge einer älteren Installation pro Benutzer werden entfernt.
- Info-Fenster mit Link auf www.FormPly3D.de; Lizenzliste heißt jetzt `THIRD_PARTY_LICENSES.md`, Name und Logo regelt `NOTICE.md` (wie bei Vault und Sync).

### Dateien
- Ein Modell, das in ein leeres Design importiert wird, liegt mittig auf der Druckplatte; ist es größer als der Bauraum, sagt das die Statuszeile.
- Umbenennen auf einen Namen, den es schon gibt: Ein Hinweis erscheint direkt unter dem Feld, mit „Ersetzen“ zum bewussten Überschreiben.

## 1.0.0

Erste Veröffentlichung.

### Oberfläche
- Neue, größere Piktogramme für alle Werkzeuge, im eigenen Stil.
- Extrudieren „Automatisch“: eine Form, die keinen Körper berührt, wird ein eigener Körper.
- Einstellungen mit Auswahl-Pillen und kurzen Hinweisen; Info-Fenster mit Zweckbestimmung, Links und Spenden-Knopf.
- Windows installiert nach `C:\Programme\FormPly3D`; eine alte Installation in AppData wird entfernt.
- Lizenzen aller verwendeten Bausteine in `THIRD_PARTY_NOTICES.md`.

### Sync
- Kanäle (FormPly3D Sync 1.0): FormPly3D liest und schreibt nur noch den Kanal `design`
  (Abfragen mit `channel=design`, Schreiben mit `X-FormPly-Channel: design`).
- Die verschlüsselten Metadaten tragen den Kanal; Items eines anderen Kanals werden
  übersprungen und im Protokoll vermerkt.
- Live-Änderungen anderer Kanäle lösen keinen Abgleich mehr aus.
- Anmeldung nennt dem Server die App („FormPly3D“) für die Geräteliste.
- Sync-Einstellungen: Speicheranzeige „Designs: X MB“, Hinweis bei Servern vor 1.0.
- Ältere Server laufen unverändert weiter.

### Bedienung
- Verdeckte Kanten lassen sich nicht mehr antippen; Messen an runden Kanten mit Durchmesser.
- Esc beim Linienzeichnen behält die fertigen Teilstücke; keine doppelten Maße mehr.
- Ausrichten nur auf einen anderen Körper; Muster startet mit der Körpergröße als Abstand.
- Hilfslinien gestrichelt, rechte Leiste breiter, weitere Meldungen auf Deutsch.
