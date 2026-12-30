# Upgrading an app to a new JFLib

While JFLib is 0.x, a release that raises the middle number may break an app ([VERSIONING.md](VERSIONING.md)
says what counts); 0.2.2 and 0.2.3 do so too, although their numbers do not say it. This page says for such a
release what an app has to change, in the order in which you meet it. What is new without breaking anything is in the [changelog](../CHANGELOG.md).

## From 0.2.2 to 0.2.3

`cargo update` brings 0.2.3 to every app that asks for `jflib = "0.2"`. To stay on 0.2.2 until there is time for
the steps below, write `jflib = "=0.2.2"` and `jflib-build = "=0.2.2"`.

Most apps are done with the new version alone: of three programs that use JFLib from crates.io, two build unchanged,
the third needed four small changes, three of them for SSH. The parts with changes are SSH, `datastore`, the
widgets of diagram editors (`ui.shape_edit`, the stencil panel, the ruler) and `diagram_core`.

### 1. Before you start

- **Copy the folder of a `datastore` store.** The first open with 0.2.3 converts it, and 0.2.2 cannot read the result.
- **Update the tool with the app:** `cargo install cargo-jflib`. `cargo jflib web` refuses an app whose `jflib`
  is newer than the tool.
- **Programs that talk to each other with `netchan`:** update servers and the rendezvous before the clients
  ([below](#netchan)).

### 2. The numbers

```toml
[dependencies]
jflib = "0.2.3"

[build-dependencies]
jflib-build = "0.2.3"
```

A program that names single crates (`jflib-ui`, `jflib-netpkt`, ...) sets all of them to the same version:
they fit together only so.

### 3. What the compiler reports

Run `cargo check` and look the message up here.

#### SSH

`netpkt::ssh::Config`, `Event`, `Request`, `AuthMethod` and `KeyPair` can grow now (`#[non_exhaustive]`).

| Message | Change |
| --- | --- |
| `cannot create non-exhaustive struct using struct expression` for `ssh::Config` | make it from the default and set its fields |
| `non-exhaustive patterns: _ not covered` in a `match` over `Event`, `Request`, `AuthMethod` or `KeyPair` | add `_ => {}` |
| `cannot find Transport in ssh` | the server side is `netpkt::ssh::Core::server` |
| `cannot find MSG_... in ssh` | the numbers were the inside of `Transport`; `Core` speaks the protocol and gives `Event`s |

```rust
let mut config = netpkt::ssh::Config::default();
config.ident = String::from("SSH-2.0-MyServer_1");
config.methods = String::from("publickey,password");
```

`R::skip` returns the bytes it skips, `Core::send_ext` how many it took, as `Core::send` does.

#### datastore

The records are in a file now and no longer in memory, so reading them can fail.

| Message | Change |
| --- | --- |
| `this method takes 2 arguments but 1 argument was supplied` in the closure of `Store::write` | it gets a `View`: `view.get(collection, id)?` instead of `data.get(collection).and_then(\|c\| c.get(id))` |
| `cannot find type Data in datastore` | `View` has `get`, `contains`, `ids`, `list`, `scan`, `find`, `range` and `count` |
| `expected bool, found Result` at `Store::drop_index` | it can fail: `store.drop_index(collection, name)?` |
| `missing field cache_bytes in initializer of Options` | end the literal with `..Options::default()` |

```rust
store.write(|view, tx| {
    let Some(mut item) = view.get("items", id)? else { return Ok(()) };
    item.insert("done", Value::Bool(true));
    tx.put("items", id, item);
    Ok::<(), StoreError>(())
})?;
```

#### Widgets of `ui`

| Message | Change |
| --- | --- |
| `missing field order in initializer of SeModel` | `order: &[]`: the order of `shapes`, as before |
| `expected (String, String), found String` at `ui.shape_edit_sems` | the closure returns the name and a description: `(name, String::new())` |
| `missing field other_kinds in initializer of StencilPanel` | `other_kinds: 0` |
| `missing fields changed and editing in initializer of StencilLabels` | what a screen reader says of a stencil that can be edited and of one that was changed; `""` where there is none |
| `missing fields after, back and edits in initializer of CompItem` | end the literal with `..CompItem::default()` |
| `missing field lang in initializer of Fmt` | end the literal with `..Fmt::default()` |
| `Origin`, `OriginCancel`, `OriginReset` not covered (`RulerEv`) | add `_ => {}`; they come only with `ui.ruler_ex` |
| `DroppedData`, `TileKey` not covered (`StencilEvent`) | add `_ => {}`; they come only from a stencil with `SD_EDITABLE` |

#### Drawings: `diagram_core`, `diagram_io`

| Message | Change |
| --- | --- |
| `ItemKind::Soft(_)` not covered | a blurred, transparent or inner shadow: draw its `parts` blurred by `sigma()`, or leave it out |
| `Paint::Pattern { .. }` not covered | a hatch with a transparent colour; filling with `back` is a fair stand-in |
| `missing field adjust` (`ImageItem`), `names` or `notice` (`stencil::Built`) | `Adjust::default()`; the library fills in the others |
| `datagraphic::Item` is no longer `Eq` or `Ord` | compare with `==`, sort by a field |

`stencil::CATEGORIES` and `template::REGISTERS` have more entries: take them as slices, not as arrays of a fixed
length.

#### Other places

| Message | Change |
| --- | --- |
| `missing field local_unicast in initializer of dns::Config` | end the literal with `..Config::default()` |
| `missing field deflate in initializer of ws::ClientConfig` | end the literal with `..ClientConfig::default()` |
| missing fields in `netchan::ServerConfig` or `ClientConfig` | end the literal with `..ServerConfig::default()` or `..ClientConfig::default()` |
| `netchan::reliable::Receiver::message` gives a pair | the first part says whether it is one of netchan's own control messages; `Client` and `Server` keep those to themselves |
| `missing field animation_values in initializer of gltf::Limits` | end the literal with `..Limits::DEFAULT` |

### 4. What behaves differently

These compile as before. Go through the parts your app uses.

#### Stored data

- **`datastore`:** a store of 0.2.2 or older is converted at its first open, which needs the memory of all its records once.
  An id has at most 1000 bytes, a record 16 MiB of JSON. A store that holds more does not open; with
  `Options::repair` it does, without those records, which `Recovery::repaired` names.
- **JPEG XL:** a file whose colour profile is larger than 16 MiB is refused, by the reader and the writer.

#### Network

- **Names under `.local`** go to the local network (mDNS) and no longer to the name servers, if the app has the
  permission `net.mdns query`. Without that line nothing changes. `dns::Config::local_unicast` sends them to the
  name servers all the same.
- **SSH** prefers `mlkem768x25519-sha256` and `hmac-sha2-256-etm@openssh.com`, refuses RSA keys under 2048 bits,
  and ends a connection whose server shows another host key later on.
- **UDP on Windows:** a client's IPv6 socket (the unspecified address, port 0) reaches IPv4 addresses too, as on
  the other systems.
- <a id="netchan"></a>**`netchan`:** a message larger than one packet is sent in pieces, which 0.2.2 does not
  understand: it drops them over UDP and ends a WebSocket connection. While one side is still on 0.2.2, set
  `max_unreliable` to 0. A rendezvous on 0.2.2 ends the link of a client that asks it for an introduction.

#### The interface

- **Drag and drop:** `effects: 0` allows every effect; it meant copy and move in some places. A source that must not
  be linked names what it allows: `DE_COPY | DE_MOVE`.
- **WinUI menus** without icons have no empty column at the left. An entry that can have a check mark but has none at
  first needs `CF_CHECKABLE` (`cmd_state`) or `ST_CHECKABLE` (`menu_item`), or its menu shifts when the mark comes.
- **Scroll bars** of WinUI, Classic, KDE and macOS no longer lie over the content of a list or a view: it is narrower
  by the bar's width.
- **`number_box_f`, `slider_f`:** a range such as 1 to 600 in steps of 10 snaps to 1, 10, 20 and no longer to 1, 11,
  21. `RG_FREE` takes what is typed as it is.
- **`capabilities()` on macOS and iOS** no longer names services these systems lack. An app that asks it hides them now.
- **Microphone:** new, and only with the permission `audio.input`.

#### Android

- **Apps target API 36** (Android 16), as Google Play asks. The build needs `platforms;android-36` of the SDK.
- **An app with an `AndroidManifest.xml` of its own** adds `android:enableOnBackInvokedCallback="true"` to
  `<application>`. Back works without it too; only the system's preview of the back gesture is missing on Android 13
  to 15.

#### Tests and agents

- **Positions in test scripts:** `expect ... rect` names other numbers where lists and menus became narrower (above).
- **Test scripts** refuse words they do not know, where they used to ignore them. Two modifiers are two words:
  `click "Save" ctrl shift`, not `ctrl+shift`.
- **`plat::write_stdout`** goes to standard error in a session with `--agent-json` or `--agent-mcp`, so that standard
  output has nothing but the responses.

#### The game engine

- **`physics`** settles contacts at the edges of flat meshes differently: a recording or a checksum of 0.2.2 does not
  play back the same.
- **`render3d`:** pictures differ where smoke, clouds or anti-aliasing over time are on.

### 5. At the end

`cargo jflib test` runs your scripts against the new version. If something here is missing or wrong, please
[open an issue](https://github.com/JFLibrary/JFLib/issues): the next one who upgrades will be glad.
