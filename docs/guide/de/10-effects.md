# 10. Effekte

Die Crate `fx` enthält die Effekte und Korrekturen von paint.net, etwa Weichzeichner oder Farbkorrekturen. Du brauchst
sie, wenn deine App Bilder bearbeitet. Alle Effekte funktionieren gleich: per Namen suchen, Parameter setzen, rendern.

## Einen Effekt auf ein Bild anwenden

```rust
fx::use_all(); // einmal (App::init): alle eingebauten Effekte registrieren

let Ok(src) = img_core::meta::surf_convert(sf, gfx::FMT_ARGB) else { return }; // ARGB mit normalem Alpha
let Some(desc) = fx::find("gaussian_blur") else { return };
let mut params = fx::Params::default();
fx::defaults(desc, &mut params);
params.set_i(0, 8); // "radius": Eigenschaft 0 liegt in Slot 0
let roi = [0, 0, src.w, src.h];
let args = fx::FxArgs::new(&src, roi, &params);
let aux = match desc.prepare {
    Some(prepare) => match prepare(&args) {
        Ok(a) => a,
        Err(_) => return,
    },
    None => None,
};
let args = fx::FxArgs { aux: aux.as_deref(), ..args };
let mut out = gfx::Surface::new(src.w, src.h, gfx::FMT_ARGB);
let mut dst = fx::Dst::of_surface(&mut out, roi);
if (desc.render)(&args, &mut dst) == 0 {
    img_core::meta::convert(&mut out, gfx::FMT_PARGB);
    // `out` anzeigen oder speichern
}
```

Schritt für Schritt:

1. `surf_convert` erstellt eine Kopie in ARGB mit normalem Alpha: Die Farben sind nicht mit dem Alphawert
   multipliziert. Das brauchen die Effekte.
2. `fx::find` sucht den Effekt nach seinem Namen.
3. `fx::defaults` trägt die Standardwerte ein. `set_i` ändert danach einen Wert.
4. `prepare` läuft einmal, falls der Effekt es hat. Sein Ergebnis `aux` kommt in die Argumente.
5. `render` schreibt das Ergebnis für das Rechteck `roi`. Es gibt 0 zurück, wenn alles gut ging.
6. `convert` wandelt das Ergebnis in `FMT_PARGB` um, die mit Alpha multiplizierte Form, in der Bilder angezeigt werden.

## Was einen Effekt beschreibt

`FxDesc` enthält alles über einen Effekt:

| Feld | Bedeutung |
|---|---|
| `name` | sein Schlüssel in ASCII, für `fx::find` |
| `flags` | die `FXF_*`-Flags |
| `props` | seine Parameter als Liste von `FxProp`. Jeder hat einen Typ (`FP_*`), einen Slot, einen Bereich, einen Standardwert und Auswahlmöglichkeiten. |
| `prepare` | berechnet einmal vor dem Rendern Statistiken und Nachschlagetabellen |
| `render` | berechnet die Pixel |

Der Kopf der Crate in [API.md](../../API.md) erklärt den ganzen Vertrag. Die Dateien
`legacy/ASMLIB/docs/modules/EFFECTS_*.md` der Assembler-Version beschreiben die Algorithmen.

## In mehreren Threads rendern

`render` darf in mehreren Threads gleichzeitig laufen, jeder mit einem eigenen Rechteck. Die Rechtecke dürfen sich nicht
überlappen. Das Ergebnis hängt nie davon ab, wie du das Bild aufteilst. Ausnahmen sind die beiden Flags in der
Tabelle: Ein solcher Effekt bekommt Streifen über die volle Breite oder das ganze Bild in einem Aufruf.

| Name | Wozu es da ist |
|---|---|
| `fx::tiles` | teilt eine Surface in mehrere `Dst` auf |
| `FXF_BANDS` | Flag eines Effekts, der Streifen über die volle Breite will |
| `FXF_WHOLE` | Flag eines Effekts, der das ganze Bild in einem Aufruf will |
| `FxArgs::job` | erlaubt das Abbrechen. Es nimmt ein `fx::Cancel`, und `plat::JobCtl` ist eines. |

## Einen Effekt auf eine Auswahl begrenzen

Übergib die Auswahlmaske als `FxArgs::sel`. Mische das Ergebnis danach mit `gfx::straight::lerp_mask_row` durch die
Maske zurück ins Bild.

## Eigene Effekte hinzufügen

`fx::register(&GROUP)` fügt eine Gruppe eigener Effekte hinzu. JFPainter nimmt außerdem Effekte aus Plugins an, über
seine Plugin-ABI, siehe [Kapitel 14](14-plugins.md).
