# Erzeugt von stencils/make_smart_home.py (JD34) -- nicht von Hand ändern.
# Shape-Daten jedes Geräts der Gebäudeautomation (JD34, SH-E05) und das Feld der Adresse unter dem Namen.
# Der Text des Masters ist „Name\n{fld 0}“: Feldzeile 0 zeigt Prop.Address.  Der Text steht in der Schrift
# der Verbinder-Liste (Linien-Formatvorlage Connector im Master, QuickStyleType 3, Schriftmatrix 100 wie die
# Arbeitsfluss-Symbole, JD27): dunkel auf der Seite auch in Designs, die auf Shapes weiß schreiben (Kontrast).
# Die Gruppe nimmt die Linien-Formatvorlage Connector nur für ihren Text; BeginArrow und EndArrow 0 schreibt
# der Master selbst (plans_common, bei Connector).
[Shape]
TxtHeight = 10 mm
TxtHeight.us = 0.4 in
QuickStyleType = 3
QuickStyleFontMatrix = 100
QuickStyleFillMatrix = 100
QuickStyleLineMatrix = 100

[Field]
Row  Value = Prop.Address; Format = "@"; Type = 0

[Property]
Address: Type = 0
         Label.de = "Adresse"
         Label.en = "Address"
         Label.es = "Dirección"
         Label.it = "Indirizzo"
         Label.fr = "Adresse"
         Prompt.de = "Physikalische Adresse (KNX: Bereich.Linie.Teilnehmer, z. B. 1.1.5) oder Netzwerkadresse"
         Prompt.en = "Physical address (KNX: area.line.device, e.g. 1.1.5) or network address"
         Prompt.es = "Dirección física (KNX: área.línea.dispositivo, p. ej. 1.1.5) o dirección de red"
         Prompt.it = "Indirizzo fisico (KNX: area.linea.dispositivo, ad es. 1.1.5) o indirizzo di rete"
         Prompt.fr = "Adresse physique (KNX : zone.ligne.appareil, p. ex. 1.1.5) ou adresse réseau"
         Value = ""
Medium: Type = 1
        Label.de = "Medium"
        Label.en = "Medium"
        Label.es = "Medio"
        Label.it = "Mezzo"
        Label.fr = "Support"
        Prompt.de = "Über welches Medium das Gerät kommuniziert"
        Prompt.en = "The medium the device communicates over"
        Prompt.es = "Medio por el que se comunica el dispositivo"
        Prompt.it = "Mezzo con cui comunica il dispositivo"
        Prompt.fr = "Support par lequel l'appareil communique"
        Format.de = "KNX TP;KNX RF;KNX IP;Zigbee;Thread;WLAN;Ethernet;Bluetooth LE"
        Format.en = "KNX TP;KNX RF;KNX IP;Zigbee;Thread;Wi-Fi;Ethernet;Bluetooth LE"
        Format.es = "KNX TP;KNX RF;KNX IP;Zigbee;Thread;Wi-Fi;Ethernet;Bluetooth LE"
        Format.it = "KNX TP;KNX RF;KNX IP;Zigbee;Thread;Wi-Fi;Ethernet;Bluetooth LE"
        Format.fr = "KNX TP;KNX RF;KNX IP;Zigbee;Thread;Wi-Fi;Ethernet;Bluetooth LE"
Room: Type = 0
      Label.de = "Raum"
      Label.en = "Room"
      Label.es = "Sala"
      Label.it = "Stanza"
      Label.fr = "Pièce"
      Prompt.de = "Raum, in dem das Gerät sitzt"
      Prompt.en = "Room the device is in"
      Prompt.es = "Sala donde está el dispositivo"
      Prompt.it = "Stanza del dispositivo"
      Prompt.fr = "Pièce où se trouve l'appareil"
      Value = ""
Function: Type = 0
          Label.de = "Funktion"
          Label.en = "Function"
          Label.es = "Función"
          Label.it = "Funzione"
          Label.fr = "Fonction"
          Prompt.de = "Was das Gerät schaltet, misst oder steuert"
          Prompt.en = "What the device switches, measures or controls"
          Prompt.es = "Qué conmuta, mide o controla el dispositivo"
          Prompt.it = "Cosa commuta, misura o controlla il dispositivo"
          Prompt.fr = "Ce que l'appareil commute, mesure ou commande"
          Value = ""
Manufacturer: Type = 0
              Label.de = "Hersteller"
              Label.en = "Manufacturer"
              Label.es = "Fabricante"
              Label.it = "Produttore"
              Label.fr = "Fabricant"
              Prompt.de = "Hersteller des Geräts"
              Prompt.en = "Manufacturer of the device"
              Prompt.es = "Fabricante del dispositivo"
              Prompt.it = "Produttore del dispositivo"
              Prompt.fr = "Fabricant de l'appareil"
              Value = ""
Product: Type = 0
         Label.de = "Produkt"
         Label.en = "Product"
         Label.es = "Producto"
         Label.it = "Prodotto"
         Label.fr = "Produit"
         Prompt.de = "Typ oder Bestellnummer"
         Prompt.en = "Type or order number"
         Prompt.es = "Tipo o referencia"
         Prompt.it = "Tipo o codice d'ordine"
         Prompt.fr = "Type ou référence"
         Value = ""
