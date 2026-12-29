# 20. Secrets (passwords, tokens, keys)

Passwords, tokens and keys do not belong into a settings file. `plat::secret` puts them into the operating system's own
secret store. You need this chapter when your app offers "remember my password" or keeps a login token.
[SECRETS.md](../SECRETS.md) has every detail.

## Save, read and delete a password

Add `secrets` to the app's `PERMISSIONS`. Then:

```rust
use plat::secret::{secret_available, secret_delete, secret_get, secret_set};

if secret_available() && self.remember {
    if let Err(e) = secret_set("imap.example.org", &self.user, self.password.as_bytes()) {
        self.error = Some(format!("Das Passwort wurde nicht gespeichert ({e})."));
    }
}
let saved: Option<Vec<u8>> = secret_get("imap.example.org", &self.user);
```

The value stays until you delete it, also after the app has ended. Do that when the user signs out:

```rust
if let Err(e) = secret_delete("imap.example.org", &self.user) {
    self.error = Some(format!("Das Passwort ist noch gespeichert ({e})."));
}
```

| Function | What it does |
|---|---|
| `secret_available()` | says whether there is a store. Offer "remember" only then. |
| `secret_set(service, account, value)` | stores a value or replaces it |
| `secret_get(service, account)` | reads a value. `None` for a missing entry and also after an error. |
| `secret_get_checked(service, account)` | reads a value and tells a missing entry from an error |
| `secret_delete(service, account)` | removes a value |

An entry belongs to the app (`vfs::app_id()`), a service and an account. Pass `""` as the account when there is one value
per service. Values are bytes, up to 64 KiB.

## When a call fails or waits

| Case | What happens |
|---|---|
| There is no store | Typical for WSL, a minimal Linux or a page without a secure context. Every call fails with `SecretError::Unavailable`. Nothing is ever written to a plain file instead. |
| The keyring is locked | The user is asked to unlock it. The call waits for the answer, at most five minutes. |
| The user dismisses that dialog | `SecretError::Dismissed` |

> **Tip:** Call the functions from a `plat::Job` when the window must keep drawing meanwhile.

## What the store protects against

It protects against other users and against stolen disks. It does not protect against malware that runs as the user:
other programs of the same user can read the store too.

In the browser it protects against other origins and against readers of the profile's storage. It does not protect
against the page itself, because every script of the page's origin can use the key.

## Differences between the platforms

| System | Store |
|---|---|
| Windows | the Credential Manager |
| Linux | the Secret Service: gnome-keyring, KWallet or KeePassXC |
| macOS, iOS | the keychain |
| Android | the Android Keystore |
| Browser | IndexedDB. The web host encrypts the values with a WebCrypto key that cannot be exported. |

## Test it

| Command | What it tests |
|---|---|
| `plattest --test secret` | the real store. It removes its entries again. |
| `tools/platshared/secret_bus.py` | a fake Secret Service in WSL |
