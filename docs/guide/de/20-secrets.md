# 20. Geheimnisse (Passwörter, Tokens, Schlüssel)

Passwörter, Tokens und Schlüssel gehören nicht in eine Einstellungsdatei. `plat::secret` legt sie in den Geheimnisspeicher
des Betriebssystems. Du brauchst dieses Kapitel, wenn deine App „Passwort merken“ anbietet oder ein Anmelde-Token behält.
Alle Einzelheiten stehen in [SECRETS.md](../../SECRETS.md).

## Ein Passwort speichern, lesen und löschen

Trag `secrets` in die `PERMISSIONS` der App ein. Dann:

```rust
use plat::secret::{secret_available, secret_delete, secret_get, secret_set};

if secret_available() && self.remember {
    if let Err(e) = secret_set("imap.example.org", &self.user, self.password.as_bytes()) {
        self.error = Some(format!("Das Passwort wurde nicht gespeichert ({e})."));
    }
}
let saved: Option<Vec<u8>> = secret_get("imap.example.org", &self.user);
```

Der Wert bleibt, bis du ihn löschst, auch wenn die App beendet ist. Lösche ihn, wenn sich der Benutzer abmeldet:

```rust
if let Err(e) = secret_delete("imap.example.org", &self.user) {
    self.error = Some(format!("Das Passwort ist noch gespeichert ({e})."));
}
```

| Funktion | Was sie tut |
|---|---|
| `secret_available()` | sagt, ob es einen Speicher gibt. Biete „merken“ nur dann an. |
| `secret_set(service, account, value)` | speichert einen Wert oder ersetzt ihn |
| `secret_get(service, account)` | liest einen Wert. `None` bei einem fehlenden Eintrag und auch nach einem Fehler. |
| `secret_get_checked(service, account)` | liest einen Wert und unterscheidet einen fehlenden Eintrag von einem Fehler |
| `secret_delete(service, account)` | entfernt einen Wert |

Ein Eintrag gehört zur App (`vfs::app_id()`), zu einem Dienst und zu einem Konto. Übergib `""` als Konto, wenn es nur
einen Wert je Dienst gibt. Werte sind Bytes, höchstens 64 KiB.

## Wenn ein Aufruf scheitert oder wartet

| Fall | Was passiert |
|---|---|
| Es gibt keinen Speicher | Typisch für WSL, ein minimales Linux oder eine Seite ohne sicheren Kontext. Jeder Aufruf scheitert mit `SecretError::Unavailable`. Es wird nie stattdessen in eine einfache Datei geschrieben. |
| Der Schlüsselbund ist gesperrt | Der Benutzer wird gebeten, ihn zu entsperren. Der Aufruf wartet auf die Antwort, höchstens fünf Minuten. |
| Der Benutzer schließt diesen Dialog | `SecretError::Dismissed` |

> **Tipp:** Ruf die Funktionen aus einem `plat::Job` auf, wenn das Fenster in der Zwischenzeit weiterzeichnen soll.

## Wovor der Speicher schützt

Er schützt vor anderen Benutzern und vor gestohlenen Festplatten. Er schützt nicht vor Schadsoftware, die unter dem
Benutzer läuft: Auch andere Programme desselben Benutzers können den Speicher lesen.

Im Browser schützt er vor anderen Ursprüngen (Origins) und davor, dass jemand die Daten des Profils ausliest. Er schützt
nicht vor der Seite selbst, denn jedes Skript mit dem Ursprung der Seite kann den Schlüssel benutzen.

## Unterschiede zwischen den Plattformen

| System | Speicher |
|---|---|
| Windows | die Anmeldeinformationsverwaltung (Credential Manager) |
| Linux | der Secret Service: gnome-keyring, KWallet oder KeePassXC |
| macOS, iOS | der Schlüsselbund |
| Android | der Android Keystore |
| Browser | IndexedDB. Der Web-Host verschlüsselt die Werte mit einem WebCrypto-Schlüssel, der sich nicht exportieren lässt. |

## Testen

| Befehl | Was er testet |
|---|---|
| `plattest --test secret` | den echten Speicher. Seine Einträge entfernt er danach wieder. |
| `tools/platshared/secret_bus.py` | einen nachgebauten Secret Service in WSL |
