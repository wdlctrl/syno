# Contributing to syno

Build instructions and an overview of the code are in the [README](README.md). What is planned, and in which order, is in the [roadmap](ROADMAP.md) (in Portuguese).

## Before you start

For anything larger than a small fix, open an issue first so we can agree on the approach.

## Making a change

- Interface text and code comments are in Brazilian Portuguese.
- A feature is only announced to other devices (`Capability::implemented()`) once it works end to end.
- Every feature can be turned on and off per device. Ask for new Android permissions only when the user turns the feature on.
- syno only talks to devices on the local network. Do not add relays, telemetry or accounts.

## Before sending it

```bash
cargo test -p syno-core
(cd desktop && npx vue-tsc --noEmit)
(cd android && ./gradlew assembleDebug)
```

Connection, file and Android changes also need a test on a real phone. Say in the pull request what you tested.

## Security problems

Do not open a public issue. Use "Report a vulnerability" in the repository's Security tab.

## License

By contributing, you agree to license your work under the license of the part you change, including the app store exception for the apps. See the [License section](README.md#license).
