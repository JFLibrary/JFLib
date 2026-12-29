# 10. Effects

The crate `fx` holds the effects and adjustments of paint.net, such as blur or colour correction. You need it when
your app edits images. All effects work the same way: find one by its name, set its parameters, render.

## Apply an effect to an image

```rust
fx::use_all(); // once (App::init): register every built-in effect

let Ok(src) = img_core::meta::surf_convert(sf, gfx::FMT_ARGB) else { return }; // straight ARGB
let Some(desc) = fx::find("gaussian_blur") else { return };
let mut params = fx::Params::default();
fx::defaults(desc, &mut params);
params.set_i(0, 8); // "radius": property 0 lives in slot 0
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
    // show / store `out`
}
```

Step by step:

1. `surf_convert` makes a copy in straight ARGB, where the colours are not multiplied by the alpha. Effects need that.
2. `fx::find` looks the effect up by its name.
3. `fx::defaults` fills in the defaults. `set_i` then changes one value.
4. `prepare` runs once, if the effect has it. Its result `aux` goes into the arguments.
5. `render` writes the result for the rectangle `roi`. It returns 0 when all went well.
6. `convert` turns the result into premultiplied `FMT_PARGB`, the form images are shown in.

## What describes an effect

`FxDesc` holds everything about an effect:

| Field | Meaning |
|---|---|
| `name` | its key in ASCII, for `fx::find` |
| `flags` | the `FXF_*` flags |
| `props` | its parameters as a list of `FxProp`. Each has a type (`FP_*`), a slot, a range, a default and choices. |
| `prepare` | calculates statistics and lookup tables once, before rendering |
| `render` | calculates the pixels |

The header of the crate in [API.md](../API.md) explains the whole contract. The files
`legacy/ASMLIB/docs/modules/EFFECTS_*.md` of the assembly version describe the algorithms.

## Render on several threads

`render` may run on several threads at once, each with a rectangle of its own. The rectangles must not overlap. The
output never depends on how you split the image. The two flags in the table are the exceptions: such an effect gets bands
over the full width, or the whole image in one call.

| Name | What it is for |
|---|---|
| `fx::tiles` | splits one surface into several `Dst` |
| `FXF_BANDS` | flag of an effect that wants bands over the full width |
| `FXF_WHOLE` | flag of an effect that wants the whole image in one call |
| `FxArgs::job` | lets you cancel. It takes a `fx::Cancel`, and `plat::JobCtl` is one. |

## Limit an effect to a selection

Pass the selection mask as `FxArgs::sel`. Then blend the result back through the mask with
`gfx::straight::lerp_mask_row`.

## Add effects of your own

`fx::register(&GROUP)` adds a group of your own effects. JFPainter also takes effects from plugins, through its plugin
ABI, see [chapter 14](14-plugins.md).
