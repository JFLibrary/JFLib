# 29. Scripts: `script` (compiler and VM)

JFScript is the scripting language of JFNetworker. You can build it into your own app too, for example so that users
write scripts for it. The files end in `.jfs`. Since 2026-11-09 the language has a repository of its own:
[JFLibrary/JFScript](https://github.com/JFLibrary/JFScript).

## Add JFScript to an app

The crate is called `jfscript`, and you use it as `script`. Name the repository in your `Cargo.toml`:

```toml
[dependencies]
script = { package = "jfscript", git = "https://github.com/JFLibrary/JFScript" }
```

## Read about the language

The page [docs/LANGUAGE.md](https://github.com/JFLibrary/JFScript/blob/main/docs/LANGUAGE.md) describes:

* the compiler and the VM. The VM counts fuel, a limit on how much a script may run.
* the standard library and modules
* the host interface, through which a script calls your app
* the debug interface and the language services for an editor

## Edit scripts in your app

The editor's side stays in JFLib:

| What | Where |
|---|---|
| colours for `.jfs` | `Highlighter::jfs()`, see [chapter 28](28-text-editors.md) |
| JFScript's language services in `ui.code_editor_with` | the example app `apps/editortest` |

## Details: one runtime

JFScript names `jflib-agent-core` from crates.io. JFLib's workspace takes that crate from itself, through
`[patch.crates-io]` in `Cargo.toml`. So `editortest` links one runtime only.
