# 14. Plugins

JFLib publishes no plugin ABI, the binary interface between an app and its plugins. An app that wants plugins defines its
own. The library helps it to load them safely.

## What the library gives a host

| Part of `plat` | What it does | Source |
|---|---|---|
| the loader | checks a plugin's library before it runs any of its code | `lib/plat/win_lib.rs`, `linux_elfload.rs` |
| the crash guard | wraps the calls into that library and catches a crash there | `lib/plat/plib.rs` |

[PERMISSIONS.md](../PERMISSIONS.md), "Plugins", explains how a host limits what its plugins may do.

## An example: JFPainter

JFPainter loads effects, file types and shapes from plugins (DLL or .so). It was called PaintCraft and part of this
repository until November 2026. Now [its own repository](https://github.com/JFLibrary/JFPainter) holds the plugin ABI, the
crate for plugins written in Rust and the plugins themselves. Read there:

* [`plugins/README.md`](https://github.com/JFLibrary/JFPainter/blob/main/plugins/README.md)
* [`docs/PLUGINS.md`](https://github.com/JFLibrary/JFPainter/blob/main/docs/PLUGINS.md)
