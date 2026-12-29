# 26. Command trees: `base::cmdtree`

Network devices with an IOS-like console have a command line of their own kind. You may shorten every word, `?`
lists what can follow, and Tab completes. `base::cmdtree` gives your app such a command line. You describe the commands
as a tree, and it reads the lines the user types.

What it understands:

| Input | Effect |
|---|---|
| `sh ip int br` | any prefix of a keyword works, as long as only one keyword fits |
| `?` | lists what may follow, with a help text |
| Tab | completes the word |
| `no ...` | negates a command |
| a wrong word | gives an error with a `^` under the first wrong character |

The code is [`lib/base/cmdtree.rs`](../../lib/base/cmdtree.rs). The large example is JFNetworker's IOS-like console
(`crates/jfn_sim/cli/ios.rs` in [JFNetworker](https://github.com/JFLibrary/JFNetworker)), the small one the group `cmdtree`
of `apps/coretest`.

## Describe the commands

The tree holds no actions. Each command gets a value of your own type `C`, usually an enum. Your app matches on it
later and does the work.

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum C { Enable, ShowRoute, Hostname, Interface, IpAddr, Shutdown }

let mut t: Tree<C> = Tree::new();
let exec = t.mode("#", "Commands at the privileged level:", None, None);
let conf = t.mode("(config)#", "Commands for the whole device:", Some(exec), Some("Undo a setting or restore its default"));
let ifm = t.mode("(config-if)#", "Commands for this interface:", Some(conf), Some("Undo a setting or restore its default"));
t.add(exec, "enable", "Switch to the privileged level", Some(C::Enable), 0);
t.add(exec, "show", "Display the state of the device", None, 0);
t.add(exec, "show ip", "IPv4 state", None, 0);
t.add(exec, "show ip route", "Routes this device knows", Some(C::ShowRoute), 0);
t.add(conf, "hostname", "Give the device a name", None, F_NO);      // "no hostname" too
t.add(conf, "hostname WORD=name", "The new name", Some(C::Hostname), 0);
t.add_no(conf, "hostname", C::Hostname);                            // the no-form ends early
t.add(conf, "interface NAME=if", "", Some(C::Interface), 0);        // names from the app
t.add(ifm, "ip address A.B.C.D=addr MASK=mask", "The network mask", Some(C::IpAddr), 0);
t.add(ifm, "shutdown", "Switch the interface off", Some(C::Shutdown), F_NO);
```

| Argument of `add` | Meaning |
|---|---|
| mode | the mode the command belongs to |
| path | the words of the command. The help text belongs to the last one. |
| help | the text for `?` |
| command | your value, or `None` while the command is not complete |
| flags | `F_NO`: it can be negated. `F_HIDDEN`: help and Tab do not show it. 0: neither. |

Paths with the same beginning share it. Calling `add` for a path that exists only sets its help, command and flags.

### Add modes

A mode is a level of the console with a prompt and commands of its own. The arguments of `mode` are the end of the
prompt, the title of its help list, the mode to fall back to and the help text of its `no`.

An IOS-like console tries a line that fails in a configuration submode again in the global configuration. The mode only
names its parent, `mode_info(m).parent`. Your app decides when to try again.

`find_mode(prompt)` finds a mode by its prompt. So a part of the app that adds its own modes later needs no fixed mode
number. JFNetworker's access-list modes do this.

### Use parameters

A word of a path is a keyword or a parameter. With `=` you give its value a key, under which you read it later.
`trunk=mode` stores the keyword `trunk` under the key `mode`.

| Parameter | Takes |
|---|---|
| `<lo-hi>` | a number in this range |
| `A.B.C.D` | an IPv4 address |
| `MASK` | a netmask. The value is its length. |
| `A.B.C.D/nn` | an IPv4 address with prefix length |
| `X:X:X:X::X` | an IPv6 address, as text of RFC 4291 2.2. `Parsed::ip6` gives its 16 bytes. |
| `X:X:X:X::X/<0-128>` | an IPv6 address with prefix length. Read it with `Parsed::prefix6`. |
| `H.H.H` | a MAC address |
| `WORD` | one word |
| `LINE` | the rest of the line |
| `NAME` .. `NAME9` | a name from a list your app gives through the trait `Names`, its interfaces for example. A `*` in a name is a number: `"Loopback*"`. |

A later value of a key hides an earlier one, so `name WORD=name` reads as the word. `cmdtree::parse_ipv6` reads an IPv6
address on its own.

### Allow options in any order

`also(mode, path, target)` says that the words after `target` may follow `path` too. With it a user can type options in any
order, as in `ping X repeat 5 size 100 df-bit`.

## Read a line

```rust
match t.parse(conf, line, &names) {
    Ok(p) if p.cmd == C::Hostname => set_name(if p.no { "Router" } else { p.text("name").unwrap_or("") }),
    Ok(p) => run(p),
    Err(e) => out(&e.render(prompt.len(), line)),   // "% Invalid input detected at '^' marker."
}
```

The result holds your command in `cmd` and whether the line began with `no` in `no`. The values are read by their key.

### How words are matched

* Case is ignored.
* A whole keyword wins over a longer one that begins the same way, such as `ip` over `ipv6`.
* `WORD` and `LINE` take only what no keyword takes.
* The type of a name may be shortened, and it may stand apart from its number: `Gi 0/0/0`.

### Show errors

`Error::render(col, line)` writes the console text. `col` is the length of the prompt, so that the marker stands under the
right character.

| Error | Meaning |
|---|---|
| `Error::Invalid(byte)` | the first character that nothing accepts. For `show ip routee` it is the second `e`. |
| `Ambiguous` | several keywords fit: `% Ambiguous command:  "s"` |
| `Incomplete` | the line ends too early |

`Ambiguous` and `Incomplete` appear as the usual short `%` lines. `knows_first` tells an unknown first word from a later
error. An IOS-like EXEC looks such a word up as a host name.

## Answer `?` and Tab

```rust
out(&t.help(ifm, "ip address 10.0.0.1 ", &names).render(prompt.len(), line));   // "?" after a line
let c = t.complete(conf, "int gi", &names);   // c.line == Some("int GigabitEthernet")
```

`Help::render` writes the list:

* The labels are in ASCII order. Parameters and interface types with a capital letter come before the lowercase
  keywords.
* The help texts start two spaces after the longest label.
* `<cr>` appears when the line may end here.
* For an empty line the title of the mode comes first.
* For a partly typed word it lists what the word may become: `show  shutdown  `.

> **Tip:** Write help texts, mode titles and status lines in your own words. Only the command words, their syntax,
> configuration lines and the short `%` errors should follow the original. This is JFNetworker's rule, see its README.
