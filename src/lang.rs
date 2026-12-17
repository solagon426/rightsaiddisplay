//! German user interface. The source texts are English; everything else falls back to them.

use std::sync::LazyLock;

static GERMAN: LazyLock<bool> = LazyLock::new(system_is_german);

#[cfg(not(windows))]
fn system_is_german() -> bool {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|n| std::env::var(n).ok())
        .find(|v| !v.is_empty())
        .is_some_and(|v| v.starts_with("de"))
}

#[cfg(windows)]
fn system_is_german() -> bool {
    // The lower ten bits are the primary language, 7 = German
    unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() & 0x3FF == 7 }
}

/// Translates a text of the user interface if the system is set to German
pub fn tr(text: &str) -> &str {
    if *GERMAN { german(text).unwrap_or(text) } else { text }
}

fn german(text: &str) -> Option<&'static str> {
    TABLE.iter().find(|(en, _)| *en == text).map(|(_, de)| *de)
}

#[rustfmt::skip]
const TABLE: &[(&str, &str)] = &[
    ("Another program drives the display as well, so it flickers. Please quit or uninstall it:", "Ein anderes Programm steuert das Display ebenfalls, darum flackert es. Bitte beenden oder deinstallieren:"),
    ("PawnIO is running, but this processor reports no temperature (virtual machine or unsupported model).", "PawnIO läuft, aber dieser Prozessor meldet keine Temperatur (virtuelle Maschine oder nicht unterstütztes Modell)."),
    ("The settings window cannot open.", "Das Einstellfenster lässt sich nicht öffnen."),
    ("No page is selected, so the digits stay dark.", "Keine Seite gewählt, darum bleiben die Zahlen dunkel."),
    ("Show processor", "Prozessor anzeigen"),
    ("The lighting of the digits is set to Off.", "Das Licht der Zahlen steht auf „Aus“."),
    ("Solid color", "Einfarbig"),
    ("The brightness of the digits is at 0 %.", "Die Helligkeit der Zahlen steht auf 0 %."),
    ("Set to 100 %", "Auf 100 % stellen"),
    ("The brightness is at 0 %.", "Die Helligkeit steht auf 0 %."),
    ("Set to 65 %", "Auf 65 % stellen"),
    ("Reset this zone", "Diesen Bereich zurücksetzen"),
    ("Defaults", "Standard"),
    ("Reset everything to defaults", "Alles auf Standard zurücksetzen"),
    ("All settings go back to how they were after installation. Your profiles stay.", "Alle Einstellungen werden wie nach der Installation. Deine Profile bleiben erhalten."),
    ("Reset", "Zurücksetzen"),
    ("Cancel", "Abbrechen"),
    ("No graphics card readings", "Keine Werte von der Grafikkarte"),
    ("Brighter than the original software. The total current stays limited, so this mostly affects saturated colors and hardly white.", "Heller als mit der Originalsoftware. Der Gesamtstrom bleibt begrenzt, darum wirkt das vor allem bei kräftigen Farben, bei Weiß kaum."),
    ("0 = show every reading at once, higher = calmer", "0 = jede Messung sofort zeigen, höher = träger"),
    (":00", " Uhr"),
    ("Program", "Programm"),
    ("New versions are on GitHub:", "Neue Versionen gibt es auf GitHub:"),
    ("Use at your own risk.", "Nutzung auf eigene Gefahr."),
    ("Uninstall", "Deinstallieren"),
    ("Uninstall …", "Deinstallieren …"),
    ("Removes the program, the service and the start menu entry. You decide whether your settings stay.", "Entfernt Programm, Dienst und Startmenü-Eintrag. Ob deine Einstellungen bleiben, entscheidest du dabei."),
    ("Search for updates", "Nach Updates suchen"),
    ("Searching …", "Suche läuft …"),
    ("You have the latest version.", "Du hast die neueste Version."),
    ("New version:", "Neue Version:"),
    ("Update now", "Jetzt aktualisieren"),
    ("Release page", "Release-Seite"),
    ("Downloading …", "Wird geladen …"),
    ("Please confirm the Windows prompt.", "Bitte die Abfrage von Windows bestätigen."),
    ("The update is being installed. The window opens again afterwards.", "Das Update wird installiert. Danach öffnet sich das Fenster wieder."),
    ("Updates come straight from GitHub. Windows asks for administrator rights once. You can also download every version yourself:", "Updates kommen direkt von GitHub. Windows fragt dabei einmal nach Administratorrechten. Du kannst jede Version auch selbst herunterladen:"),
    ("Updating only works with the installed program. Please download the new version from GitHub.", "Aktualisieren geht nur beim installierten Programm. Bitte die neue Version von GitHub herunterladen."),
    ("Only the installed program can be uninstalled from here.", "Nur das installierte Programm lässt sich von hier aus entfernen."),
    ("No connection to GitHub. Is the computer online?", "Keine Verbindung zu GitHub. Ist der Rechner online?"),
    ("GitHub answered with an error.", "GitHub hat mit einem Fehler geantwortet."),
    ("GitHub limits the number of queries. Please try again in an hour.", "GitHub begrenzt die Zahl der Abfragen. Bitte in einer Stunde noch einmal versuchen."),
    ("No release found.", "Kein Release gefunden."),
    ("The answer from GitHub is not readable.", "Die Antwort von GitHub ist nicht lesbar."),
    ("The release has no Windows package.", "Der Release enthält kein Windows-Paket."),
    ("The release has no checksums.", "Der Release enthält keine Prüfsummen."),
    ("The download is too large.", "Der Download ist zu groß."),
    ("The download is damaged (checksum does not match). Please try again.", "Der Download ist beschädigt (Prüfsumme passt nicht). Bitte noch einmal versuchen."),
    ("The package cannot be saved.", "Das Paket lässt sich nicht speichern."),
    ("Cancelled at the Windows prompt.", "An der Abfrage von Windows abgebrochen."),
    ("Windows could not start the installer.", "Windows konnte den Installer nicht starten."),
    ("A bar that grows with a reading", "Balken, der mit einem Messwert wächst"),
    ("A colorful mix", "Bunt durcheinander"),
    ("A spot of light moving back and forth", "Lichtpunkt läuft hin und her"),
    ("All LEDs move through the colors together", "Alle LEDs wandern gemeinsam durch die Farben"),
    ("All colors side by side", "Alle Farben nebeneinander"),
    ("Assign every field as you like", "Jedes Feld frei belegen"),
    ("Aurora", "Polarlicht"),
    ("Blend smoothly", "Weich ineinander übergehen"),
    ("Blue", "Blau"),
    ("Bottom left", "Unten links"),
    ("Bottom right", "Unten rechts"),
    ("Breathe", "Atmen"),
    ("Bright head with a tail", "Heller Kopf mit Schweif"),
    ("Bright waves on a darker background", "Helle Wellen über einem dunkleren Grund"),
    ("Brightness", "Helligkeit"),
    ("CPU clock (MHz)", "CPU Takt (MHz)"),
    ("CPU from", "CPU ab"),
    ("CPU load (%)", "CPU Last (%)"),
    ("CPU load to the left, GPU load to the right", "CPU-Last nach links, GPU-Last nach rechts"),
    ("CPU power (W)", "CPU Leistung (W)"),
    ("CPU temperature", "CPU Temperatur"),
    ("CPU temperature and power need the PawnIO driver (pawnio.eu) and the installed service.", "CPU-Temperatur und Leistung brauchen den Treiber PawnIO (pawnio.eu) und den eingerichteten Dienst."),
    ("Campfire", "Lagerfeuer"),
    ("Change only the lighting, not the displayed readings.", "Ändern nur das Licht, nicht die angezeigten Werte."),
    ("Clock and date", "Uhr und Datum"),
    ("Color", "Farbe"),
    ("Color cycle", "Farbwechsel"),
    ("Color follows the load of the current page", "Farbe nach der Last der gezeigten Seite"),
    ("Color follows the temperature of the current page", "Farbe nach der Temperatur der gezeigten Seite"),
    ("Color stages", "Farbstufen"),
    ("Comet", "Komet"),
    ("Compensates for LEDs showing orange, pink etc. too pale. Slightly darker overall.", "Gleicht aus, dass LEDs Orange, Rosa usw. zu blass zeigen. Insgesamt etwas dunkler."),
    ("Confetti", "Konfetti"),
    ("Connected", "Verbunden"),
    ("Cores", "Kerne"),
    ("Corner", "Winkel"),
    ("Custom page", "Eigene Seite"),
    ("Custom text", "Eigener Text"),
    ("Cut", "Hart"),
    ("Day", "Tag"),
    ("Deep sea", "Tiefsee"),
    ("Delete", "Löschen"),
    ("Different brightness at night", "Nachts andere Helligkeit"),
    ("Digital rain", "Digitalregen"),
    ("Digits", "Zahlen"),
    ("Direction", "Richtung"),
    ("Disk (MB/s)", "Platte (MB/s)"),
    ("Disk used (%)", "Platte belegt (%)"),
    ("Display", "Anzeige"),
    ("Display connected", "Display verbunden"),
    ("Display pulses red and shows the hot page", "Display pulsiert rot und zeigt die heiße Seite"),
    ("Double beat", "Doppelschlag"),
    ("Double line", "Doppellinie"),
    ("Drifting areas of color", "Wabernde Farbflächen"),
    ("Driven by readings", "Nach Messwert"),
    ("Drops falling from the top", "Tropfen fallen von oben"),
    ("Duel", "Duell"),
    ("Effect", "Effekt"),
    ("Engine room", "Maschinenraum"),
    ("Every LED on its own: pick a color and paint in the preview", "Jede LED einzeln: Farbe wählen und in der Vorschau malen"),
    ("Every LED shows the load of one CPU core", "Jede LED zeigt die Last eines CPU-Kerns"),
    ("Every number is colored by its own value", "Jede Zahl färbt sich nach ihrem eigenen Wert"),
    ("Fade", "Blende"),
    ("Fill the zone with this color", "Bereich mit dieser Farbe füllen"),
    ("Fine tuning", "Feineinstellung"),
    ("Fire", "Feuer"),
    ("First color", "Erste Farbe"),
    ("First color: CPU, second color: GPU", "Erste Farbe: CPU, zweite Farbe: GPU"),
    ("Flames from below", "Flammen von unten"),
    ("Frames per second", "Bilder je Sekunde"),
    ("GPU clock (MHz)", "GPU Takt (MHz)"),
    ("GPU fan (%)", "GPU Lüfter (%)"),
    ("GPU from", "GPU ab"),
    ("GPU load (%)", "GPU Last (%)"),
    ("GPU memory (%)", "GPU Speicher (%)"),
    ("GPU power (W)", "GPU Leistung (W)"),
    ("GPU temperature", "GPU Temperatur"),
    ("Gradient", "Verlauf"),
    ("Graphics card", "Grafikkarte"),
    ("Green", "Grün"),
    ("Green and violet veils", "Grüne und violette Schleier"),
    ("Heartbeat", "Herzschlag"),
    ("Heat warning", "Hitzewarnung"),
    ("History", "Chronik"),
    ("Image", "Bild"),
    ("Large: download, small: upload, in Mbit/s", "Groß: Download, klein: Upload, in Mbit/s"),
    ("Light up units (°C, W, MHz, %)", "Einheiten beleuchten (°C, W, MHz, %)"),
    ("Lighting", "Licht"),
    ("Load", "Last"),
    ("Memory", "Arbeitsspeicher"),
    ("Meter", "Pegel"),
    ("Month", "Monat"),
    ("Neon city", "Neonstadt"),
    ("Network", "Netzwerk"),
    ("Night mode", "Nachtmodus"),
    ("No CPU temperature sensor found (k10temp or coretemp).", "Kein Temperaturfühler der CPU gefunden (k10temp oder coretemp)."),
    ("No display found (USB 0416:8001)", "Kein Display gefunden (USB 0416:8001)"),
    ("No page selected: the digits stay dark, only the lighting runs.", "Keine Seite gewählt: Zahlen bleiben dunkel, nur das Licht läuft."),
    ("No readings from the graphics card.", "Keine Werte von der Grafikkarte."),
    ("Off", "Aus"),
    ("One fixed color", "Eine feste Farbe"),
    ("Overwrite", "Überschreiben"),
    ("Pages", "Seiten"),
    ("Painted", "Selbst gemalt"),
    ("Per value", "Ampel"),
    ("Pick a color, then paint in the preview on the left.", "Farbe wählen, dann links in der Vorschau malen."),
    ("Plain", "Schlicht"),
    ("Presets", "Vorlagen"),
    ("Processor", "Prozessor"),
    ("Profiles", "Profile"),
    ("RAM used (%)", "RAM belegt (%)"),
    ("RAM used (GB)", "RAM belegt (GB)"),
    ("Rain", "Regen"),
    ("Rainbow", "Regenbogen"),
    ("Reading", "Messwert"),
    ("Readings", "Messen"),
    ("Red", "Rot"),
    ("Richer mixed colors", "Kräftigere Mischfarben"),
    ("SSD temperature", "SSD Temperatur"),
    ("Save", "Speichern"),
    ("Scrolls from five characters on. Some letters (K, M, W, X) can only be approximated.", "Ab fünf Zeichen als Laufschrift. Manche Buchstaben (K, M, W, X) gehen nur angenähert."),
    ("Second color", "Zweite Farbe"),
    ("Seconds", "Sekunden"),
    ("Show short names when switching (SSD, NET)", "Kurznamen beim Wechsel einblenden (SSD, NETZ)"),
    ("Single LEDs flash up", "Einzelne LEDs blitzen auf"),
    ("Slowly brightens and dims", "Wird langsam heller und dunkler"),
    ("Smooth the numbers", "Zahlen beruhigen"),
    ("Solid", "Einfarbig"),
    ("Sparkle", "Funkeln"),
    ("Speed", "Tempo"),
    ("Starry sky", "Sternenhimmel"),
    ("Switch every", "Wechsel alle"),
    ("Switched off", "Ausgeschaltet"),
    ("Switched on", "Eingeschaltet"),
    ("Temperature", "Temperatur"),
    ("Temperature in", "Temperatur in"),
    ("Temperature, MB/s, used", "Temperatur, MB/s, belegt"),
    ("Temperature, power, clock, load", "Temperatur, Leistung, Takt, Last"),
    ("Temperatures in °C, everything else in percent.", "Temperaturen in °C, alles andere in Prozent."),
    ("The latest readings as a moving trail of colors", "Die letzten Messungen als wandernde Farbspur"),
    ("The service is not running. Please install it once (see README).", "Der Dienst läuft nicht. Bitte einmal einrichten (siehe README)."),
    ("Ticker in the large field", "Laufschrift im großen Feld"),
    ("Time", "Uhrzeit"),
    ("Time, seconds, day and month", "Uhrzeit, Sekunden, Tag und Monat"),
    ("Top bar", "Leiste oben"),
    ("Top left", "Oben links"),
    ("Top right", "Oben rechts"),
    ("Two colors flowing into each other", "Zwei Farben fließen ineinander"),
    ("Update every", "Aktualisierung alle"),
    ("Used GB and percent", "Belegte GB und Prozent"),
    ("Wave", "Welle"),
    ("Whole display", "Ganzes Display"),
    ("Wipe", "Wischen"),
    ("Your profiles", "Eigene Profile"),
    ("Zone", "Bereich"),
    ("Zone stays dark", "Bereich bleibt dunkel"),
    ("above", "darüber"),
    ("clockwise", "im Uhrzeigersinn"),
    ("counterclockwise", "gegen den Uhrzeigersinn"),
    ("diagonal", "schräg"),
    ("downwards", "nach unten"),
    ("empty", "leer"),
    ("follows the CPU load", "folgt der CPU-Last"),
    ("from", "von"),
    ("from outside to the center", "von außen zur Mitte"),
    ("from the center outwards", "von der Mitte nach außen"),
    ("full at", "voll bei"),
    ("to the left", "nach links"),
    ("to the right", "nach rechts"),
    ("up to", "bis"),
    ("upwards", "nach oben"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Same word in both languages
    const SAME: [&str; 8] = ["Scanner", "Plasma", "SSD", "Extras", "Name", "Cockpit", "Party", "Download (Mbit/s)"];

    #[test]
    fn every_text_is_translated() {
        let sources = [(include_str!("window.rs"), "tr(\""), (include_str!("update.rs"), "problem(\"")];
        for (source, call) in sources {
            for part in source.split(call).skip(1) {
                let text = part.split('"').next().unwrap();
                assert!(german(text).is_some() || SAME.contains(&text), "missing: {text}");
            }
        }
        use crate::settings::{Direction, Effect, Metric, Page, ZONES};
        let names = Effect::LIGHTING.iter().chain(Effect::DRIVEN).flat_map(|e| [e.1, e.2]);
        let names = names.chain(Page::ALL.iter().flat_map(|p| [p.1, p.2]));
        let names = names.chain(Direction::ALL.iter().map(|d| d.1)).chain(Metric::ALL.iter().map(|m| m.1));
        let names = names.chain(ZONES).chain(crate::presets::PRESETS.iter().map(|p| p.0));
        for text in names {
            assert!(german(text).is_some() || SAME.contains(&text) || text == "Upload (Mbit/s)", "missing: {text}");
        }
    }
}
