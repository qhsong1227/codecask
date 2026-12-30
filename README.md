# Codecask

[简体中文](README.zh-CN.md)

Codecask is an authenticator app: one-time sign-in codes for Android and iOS, from one codebase. Everything stays on the phone: no account, no server. The interface is written with [nsh](https://github.com/longbridge/nsh/), used as a plain dependency.

- Add accounts by scanning an `otpauth://totp` QR code, with codes of 6 to 8 digits, or by typing the key, for the usual 6 digits every 30 seconds. The list shows accounts only, and a code appears once you open its account.
- Unlock with a password, fingerprint or face. The app isn't granted nsh's network capability and its code makes no requests; nsh's Android packages still declare the `INTERNET` permission, which an app cannot remove. New versions are shown in the browser, and your version isn't sent to the server.
- English, Simplified and Traditional Chinese; light and black themes. Both follow the system until you choose.
- Not supported: approve-a-sign-in prompts, counter-based codes (HOTP) and other apps' bulk export codes. Scanning one says why.

## Security design

| What | How |
|---|---|
| Accounts | Encrypted with a random data key (AES-256-GCM) in one file |
| Password | A key from Argon2id seals the data key; the phone's secure storage (Android Keystore, iOS Keychain, not transferable) seals it again |
| Password rule | At least 10 characters, with upper- and lowercase letters, a number and a special character |
| Fingerprint or face | Another copy of the data key, released by the system after a match; void once the enrolled fingerprints or face change |
| Wrong passwords | After 5 in a row, a wait of 30 seconds that doubles each time, up to 1 hour |
| Leaving the app | Locks after 60 seconds; can be at once or 5 minutes |
| Screenshots | Blocked on Android; on iOS the app covers itself in the app switcher |

**Moving to a new phone.** Off by default. Once "Move with system backup" is on, the file also holds the data key sealed by the password alone, so a restored backup opens with the password. While it is off, the data opens on this phone only. There is no export, and a forgotten password cannot be recovered.

A rooted or jailbroken phone is outside this design: whoever controls the system can read the accounts while the app is unlocked, and reset the wait after wrong passwords.

The code has had no independent security audit. Please report a vulnerability privately through this repository's Security tab.

## Development

You need Rust and the nsh 0.11 command line; for Android, the SDK (`platforms;android-36`, `build-tools`), NDK and a JDK; for iOS, a Mac with Xcode.

```sh
nsh check                             # types
nsh test                              # interface tests
(cd ext/vault-native && cargo test)   # encryption, codes, QR parsing
nsh package --target android          # Android package
nsh package --target ios              # iOS, on a Mac
```

To install your own iPhone build, sign it with your Apple account and pass your own identifier with `--id`. It runs for 7 days with a free account, or up to a year with a paid developer account. After that, build it again with the same account and identifier and install it over the old one; deleting the app first erases its accounts.

After changing Java under `ext/vault-native/android/src`, run `ext/vault-native/android/build.sh` (needs `ANDROID_HOME`); `build.sh test` also checks QR reading. After changing dependencies, run `python3 scripts/licenses.py`.

Running on a desktop is for development only: there the device key is an ordinary file.

## License

Copyright 2026 qhsong1227. [Apache License 2.0](LICENSE). The other open-source parts are listed in the app under Settings > Open-source licenses.
