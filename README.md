<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/bilder/titel-dunkel.webp">
    <img src="docs/bilder/titel-hell.webp" width="100%" alt="Hauswart. Programme gründlich entfernen und den Rest aktuell halten, in einem Fenster. Für Windows 11.">
  </picture>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-11-0078D4?style=flat-square" alt="Windows 11">
  <img src="https://img.shields.io/badge/Stand-Etappe_1_im_Bau-15233F?style=flat-square" alt="Stand: Etappe 1 im Bau">
  <img src="https://img.shields.io/badge/Rust_und_Tauri_2-15233F?style=flat-square" alt="Rust und Tauri 2">
  <img src="https://img.shields.io/badge/Deutsch,_English,_Français,_Italiano-15233F?style=flat-square" alt="Deutsch, Englisch, Französisch und Italienisch">
</p>

<p align="center">
  <a href="#warum">Warum</a> &nbsp;·&nbsp;
  <a href="#so-läuft-das-entfernen-ab">Entfernen</a> &nbsp;·&nbsp;
  <a href="#reste-mit-beleg">Reste</a> &nbsp;·&nbsp;
  <a href="#updates-und-neue-apps">Updates</a> &nbsp;·&nbsp;
  <a href="#deine-daten">Deine Daten</a> &nbsp;·&nbsp;
  <a href="#fahrplan">Fahrplan</a>
</p>

> [!IMPORTANT]
> **Es gibt noch nichts zum Herunterladen.** Das Design steht, die erste Etappe ist im Bau. Diese Seite beschreibt, was Version 1 können soll. Die Bilder stammen aus dem klickbaren Entwurf, und die installierten Programme darin sind erfunden.

Hauswart soll die eine App sein, mit der du deinen PC in Ordnung hältst. Du siehst alle Programme, wirfst raus, was du nicht mehr brauchst, und bringst den Rest auf den neuesten Stand.

«Hauswart» ist ein Arbeitstitel und kann sich noch ändern.

## Warum

[Bulk Crap Uninstaller](https://github.com/Klocman/Bulk-Crap-Uninstaller) entfernt viele Programme auf einmal und findet Reste. [UniGetUI](https://github.com/Devolutions/UniGetUI) hält Programme aktuell und installiert neue. Beide sind gut in dem, was sie tun. Hauswart soll beides in einem Fenster zusammenbringen.

Beim Entfernen kommt noch etwas dazu: Manche Deinstaller öffnen ein eigenes Fenster, dann noch eins, und niemand sagt dir, ob du gerade das Richtige klickst. Das soll Hauswart lösen.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/bilder/welten-dunkel.webp">
  <img src="docs/bilder/welten-hell.webp" width="100%" alt="Von Bulk Crap Uninstaller: viele Programme auf einmal, Reste nach dem Entfernen, Einträge ohne Deinstaller. Von UniGetUI: alle Updates in einer Liste, neue Apps über winget, Suche im ganzen Katalog. Neu in Hauswart: Windows fragt einmal am Anfang, Anleitung bei fremden Fenstern, Sicherung vor jedem Löschen.">
</picture>

## Die Liste

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/bilder/programme-dunkel.webp">
  <img src="docs/bilder/programme-hell.webp" width="100%" alt="Programmliste mit sechs ausgewählten Programmen. Rechts steht, was beim Entfernen der Reihe nach passiert.">
</picture>

Alles, was installiert ist, steht in einer Liste: normale Programme, Spiele aus Steam und Apps aus dem Store. Die Spalte «Beim Entfernen» sagt dir schon vor dem Klick, ob ein Programm von selbst verschwindet oder ein eigenes Fenster öffnet.

Hauswart ist ein normales Fenster. Bereiche und Spalten ziehst du so breit, wie du sie brauchst.

## So läuft das Entfernen ab

1. **Du wählst aus und klickst einmal.** Rechts steht der ganze Ablauf, bevor etwas passiert.
2. **Windows fragt einmal nach.** Danach läuft ein Programm nach dem anderen durch.
3. **Zuerst kommt die Sicherung.** Lassen sich die Einstellungen eines Programms nicht sichern, bleibt es stehen und du erfährst den Grund.
4. **Öffnet ein Hersteller sein eigenes Fenster, sagt dir Hauswart, was du dort klickst.** Bei bekannten Fenstern nennt es den Knopf.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/bilder/fenster-dunkel.webp">
  <img src="docs/bilder/fenster-hell.webp" width="100%" alt="Ein Hersteller öffnet sein eigenes Fenster. Rechts steht gross: Klick im Fenster von Voltra auf Deinstallieren.">
</picture>

> [!NOTE]
> Einzelne Programme fragen von sich aus ein zweites Mal nach Adminrechten. Das kann Hauswart nicht verhindern. Wo es sich vorher erkennen lässt, steht es da.

Hast du es dir anders überlegt, holst du ein Programm unter «Verlauf» zurück. Hauswart installiert es über winget neu und legt deine Einstellungen wieder hin. Gibt es das Programm dort nicht, installierst du es selbst, und die Einstellungen liegen bereit. Ordner von Programmen und Spielen sichert Hauswart nicht, die wären zu gross.

## Reste mit Beleg

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/bilder/reste-dunkel.webp">
  <img src="docs/bilder/reste-hell.webp" width="100%" alt="Reste in Gruppen: Gehört sicher dazu, Einstellungen und Anmeldungen, Unklar. Bei jedem Fund steht eine Begründung.">
</picture>

Nach dem Entfernen bleiben oft Ordner und Einträge liegen. Hauswart zeigt bei jedem Fund, warum er zum Programm gehören soll. Angehakt ist nur, was einen klaren Beleg hat. In deinen Bildern und Dokumenten räumt die App nie auf.

Was du wegräumst, landet zuerst in der Sicherung und lässt sich zurückholen.

## Updates und neue Apps

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/bilder/updates-dunkel.webp">
  <img src="docs/bilder/updates-hell.webp" width="100%" alt="Neun Updates in einer Liste mit alter und neuer Version.">
</picture>

Alle Updates von winget stehen in einer Liste, und ein Klick installiert sie zusammen. Was du abwählst, bleibt abgewählt.

Auf der Seite «Installieren» findest du 40 beliebte Apps, nach Gruppen sortiert. Das hilft vor allem auf einem neuen PC. Fehlt etwas, suchst du im ganzen Katalog von winget.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/bilder/installieren-dunkel.webp">
  <img src="docs/bilder/installieren-hell.webp" width="100%" alt="Seite Installieren mit beliebten Apps, sortiert nach Browser, Kommunikation und Medien. Drei sind ausgewählt.">
</picture>

## Was sonst noch dazugehört

- **Treiber:** Version und Datum für Grafik, Chipsatz, Netzwerk und Ton. Lässt sich eine neuere Version nachsehen, steht sie da. Installiert wird im Programm des Herstellers.
- **Eigene KI, wenn du willst:** Du richtest deinen eigenen Zugang ein, und die KI erklärt dir unklare Reste. Sie wählt nichts aus und löscht nichts.
- **Vier Sprachen:** Deutsch, Englisch, Französisch und Italienisch.
- **Dein Aussehen:** hell oder dunkel, dazu jede Farbe für die Hervorhebungen. Der Standard ist Dunkelblau.
- **Einführung:** Beim ersten Start zeigt dir die App kurz, wo was ist.

Nicht in Version 1 sind Updates nach Zeitplan, andere Paketdienste neben winget und das Installieren von Treibern.

## Deine Daten

- Hauswart braucht kein Konto und sendet weder Statistik noch Fehlerberichte.
- Verbinden soll sich die App nur mit winget und seinen Quellen, mit Windows Update, mit den Produktseiten der Treiberhersteller und mit der KI, falls du eine einrichtest.
- Sicherungen bleiben auf deinem PC. Lesen können sie nur dein eigenes Konto und Admins.

## Fahrplan

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/bilder/fahrplan-dunkel.webp">
  <img src="docs/bilder/fahrplan-hell.webp" width="100%" alt="Fahrplan: Das Design ist fertig, Etappe 1 ist im Bau, die Etappen 2 bis 6 folgen.">
</picture>

Gebaut wird in sechs Etappen. Nach jeder gibt es etwas, das man benutzen kann.

| Etappe | Was danach geht | Fertig, wenn |
|---|---|---|
| **1. Liste** (im Bau) | Alle Programme sehen und durchsuchen, Einstellungen, vier Sprachen | die Liste in einer Sekunde dasteht und alle Einstellungen einen Neustart überstehen |
| **2. Updates und Installieren** | Updates und neue Apps mit einer Frage von Windows, dazu der Verlauf | gemischte Updates mit einer Frage durchlaufen und der Verlauf stimmt |
| **3. Entfernen** | Entfernen mit Sicherung, Nachprüfen und Zurückholen | kein Programm ohne geprüfte Sicherung verschwindet und eines samt Einstellungen zurückkommt |
| **4. Treiber** | Die Treiberseite | die Versionen mit denen des Herstellers übereinstimmen |
| **5. Reste** | Reste ansehen, danach auch wegräumen | die Tests zeigen, dass nichts Fremdes verschwindet |
| **6. KI und Abschluss** | Eigene KI, Einführung, fertige Installationsdatei | die Installationsdatei auf einem frischen Windows 11 läuft |

Reste wegräumen kommt absichtlich spät. Zuerst müssen Sicherung und Rückweg funktionieren. Termine gibt es keine.

## Technik

Hauswart wird neu in Rust geschrieben, mit [Tauri 2](https://tauri.app) für das Fenster und Svelte für die Oberfläche. Die App selbst läuft ohne Adminrechte. Braucht eine Aufgabe mehr Rechte, startet ein kleiner Helfer, und dafür fragt Windows nach.

Version 1 ist für Windows 11 mit 64 Bit und ein Konto mit Adminrechten gedacht.

## Ideen und Fragen

Schreib sie gern in die [Diskussionen](https://github.com/AbbadonTRD/Hauswart/discussions). Besonders hilfreich: Welches Programm lässt sich bei dir schlecht entfernen, und welches Fenster kam dabei?

## Dank

- [Bulk Crap Uninstaller](https://github.com/Klocman/Bulk-Crap-Uninstaller) von Marcin Szeniak, Apache License 2.0. Seine Regeln, wie man Programme erkennt und entfernt, sind das Vorbild für Hauswart. Wo Code danach entsteht, steht die Herkunft in der Datei.
- [UniGetUI](https://github.com/Devolutions/UniGetUI) von Martí Climent, heute gepflegt von Devolutions, MIT License. Es ist das Vorbild für den Umgang mit Updates.

<sub>Hauswart ist ein unabhängiges Projekt und gehört nicht zu Bulk Crap Uninstaller, UniGetUI, Devolutions oder Microsoft. Alle Namen und Marken gehören ihren Inhabern.</sub>
