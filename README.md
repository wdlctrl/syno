# syno

Your Android phone and your PC, working as one. Local-first, end-to-end encrypted, no account.

Inspired by [NectarLink](https://github.com/thtbee/nectarlink), built with the UI design language from [akoue player](https://github.com/wdlctrl/akoue).

## Architecture

```
syno/
├── core/                    # Shared Rust core (MPL-2.0)
│   ├── syno-protocol/      # Protocol definitions, CBOR messages, capabilities
│   ├── syno-core/          # Identity, trust store, sessions, capability matrix, features
│   ├── syno-cli/          # Terminal device for testing pairing and connection
│   └── syno-ffi/           # UniFFI bindings for Android (Kotlin) and desktop
├── desktop/                # Tauri 2 + Vue 3 desktop app (GPL-3.0)
│   ├── src/                # Vue 3 + TypeScript frontend
│   └── src-tauri/          # Rust backend
└── android/                # Kotlin + Compose Android app (GPL-3.0)
    ├── app/                # Main app module
    └── build-core.sh       # Builds the Rust core and Kotlin bindings (run by Gradle)
```

## Status

Working between PCs and Android on the same network: pairing by code or QR, reconnection, text and image clipboard, files both ways, phone status on the PC (battery, storage, memory, temperature, Wi-Fi signal), and phone notifications on the PC, with dismiss, actions and replies, media controls for what is playing on the phone, ringing the phone to find it, silent mode and flashlight, browsing the phone’s folders to download and upload files, seeing the apps installed on the phone, and a shelf of texts and files kept on every device that has it on. Everything else under Features is planned. Early Android drafts for those features are kept, unbuilt, in `android/_esboco/`.

## Features

- **Pairing**: QR code or 6-digit code, mutual TLS authentication
- **Clipboard**: Text, images, encrypted history (passwords excluded by default)
- **Files**: Bidirectional transfer at Wi-Fi speeds, automatic resume when the connection drops, file manager access
- **Notifications**: Mirror, reply, actions, live updates
- **Calls**: Incoming/outgoing, history, contacts
- **Messages**: SMS, MMS, RCS, WhatsApp, Telegram, Signal unified inbox
- **Screen Mirroring**: Up to 120fps, H.264/HEVC, recording
- **Phone Apps**: Run Android apps in windows on PC (requires ADB)
- **Input**: Keyboard, touchpad, air mouse, voice typing, presentation remote
- **Camera**: Phone as webcam, photo capture, document scan
- **Audio**: Phone as speaker/mic, PC audio to phone
- **Media Controls**: Play/pause, next/previous, volume
- **System**: Battery, find device, lock/sleep/wake PC
- **Privacy**: Local network only, E2E encrypted (QUIC/TLS 1.3), no cloud

## Tech Stack

### Core (Rust)
- **Protocol**: QUIC via `iroh` (relays, public DNS and port mapping disabled), TLS 1.3 via `rustls`
- **Discovery**: mDNS
- **Serialization**: CBOR via `serde_cbor`
- **Crypto**: Ed25519 device keys, SPAKE2 pairing
- **Storage**: `redb` (embedded)
- **FFI**: `uniffi` for Kotlin/Swift/TypeScript bindings

### Desktop (Tauri 2)
- **Frontend**: Vue 3 + TypeScript + Vite
- **UI**: Custom CSS matching akoue player design (JetBrains Mono + Inter, OLED black, orange accents)
- **Patterns**: Panorama navigation (Zune Metro style), home dashboard, bottom drawers, `>` filter

### Android (Kotlin + Compose)
- **UI**: Jetpack Compose Material 3 with custom Syno theme
- **State**: `SynoRepository` owns the Rust core and exposes a `StateFlow`
- **Service**: one `connectedDevice` foreground service keeps the connection in the background
- **Sending**: button in the app or the system Share menu. Android does not let apps read the clipboard in the background.

## Building

### Prerequisites
- Rust 1.78+ (via `rustup`)
- Node.js 20+ (for desktop)
- Android SDK 37, NDK 26, JDK 17 (for Android)
- Tauri 2 CLI: `cargo install tauri-cli`

### Core
```bash
cd core
cargo build --release --workspace
```

### Desktop
```bash
cd desktop
npm install
npm run tauri dev
# Or build:
npm run tauri build
```

### Android
```bash
cd android
./gradlew assembleDebug                          # arm64 + x86_64
./gradlew assembleDebug -Psyno.abis=arm64-v8a    # phones only, faster
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

Gradle cross-compiles the core and generates the UniFFI bindings on every build. Needs the Rust Android targets (`rustup target add aarch64-linux-android x86_64-linux-android`).

## Development

### Project Structure

#### Core Protocol (`core/syno-protocol/`)
- `Capability` enum (43 capabilities)
- `DeviceInfo`, `PairingRequest/Response`
- `Message` enum (all wire messages)
- CBOR serialization

#### Core Identity (`core/syno-core/src/identity.rs`)
- Ed25519 signing keys (device identity)
- Device ID derived from the public key

#### Core Trust (`core/syno-core/src/trust.rs`)
- Device database with capabilities
- Allow/block lists per capability
- Connection tracking

#### Core Sessions (`core/syno-core/src/session.rs`)
- QUIC session management
- Capability negotiation (Hello/HelloAck)
- One session per device

#### Core Transport (`core/syno-core/src/transport.rs`)
- LAN-only endpoint, mDNS discovery, reconnection
- Handshake and message routing

#### Core Files (`core/syno-core/src/files.rs`)
- One QUIC stream per file, so messages keep flowing during a transfer
- Written to a `.part` file first; existing files are never overwritten and names from the network are sanitised
- If the connection drops, both sides wait up to 5 minutes and continue where they stopped. Closing the app on the sending side ends the transfer
- Received files go to `Downloads/syno`. On Android 8 and 9 this needs the storage permission:
  without it they wait in the app's own external folder and move once it is granted

#### Core Pairing (`core/syno-core/src/pairing.rs`)
- 6-digit code and QR ticket over SPAKE2

#### Core Features (`core/syno-core/src/features.rs`)
- Per-device, per-capability enable/disable
- Mutual capability detection
- Elevated/ADB requirement tracking

### Adding a New Capability

1. Add to `Capability` enum in `syno-protocol/src/lib.rs`
2. Add `requires_elevated()` / `requires_adb()` logic
3. Add message variants in `Message` enum
4. Map the messages in `required_capability` (`transport.rs`) and add it to `Capability::implemented()`
5. Add UI in desktop (Vue) and Android (Compose)
6. Add service/permission handling in Android

### UI Design System

Both platforms share the same design language from akoue player:

- **Colors**: Pure black (`#000000`) background, `#0C0C0E` surface, orange `#FF5500` accent (`#FF7733` for small text on desktop)
- **Typography**: JetBrains Mono (technical/console), Inter (body)
- **Navigation**: Panorama (Zune Metro) horizontal tabs with oversized titles
- **Interactions**: Swipe-to-reveal actions, bottom drawers, tactile sliders
- **Components**: Console-style search, badges, toggles, cards

## Security Model

- **Device identity**: one Ed25519 keypair per device, generated on first run. The device ID is derived from the public key.
- **Pairing**: SPAKE2 bound to both device keys, using a 6-digit code or a 128-bit secret in the QR. Single use, valid for 2 minutes, closed after 5 wrong attempts.
- **Transport**: QUIC with TLS 1.3, mutually authenticated by the device keys. Only paired devices can open a session. There is no second encryption layer per message.
- **Network**: no relay, public DNS or router port mapping. Connections from outside the local network are refused.
- **Key storage**: unencrypted in `syno.redb`, readable only by the file owner (Unix). On Android it sits in the app's private storage and is excluded from backups. Android Keystore, DPAPI, Keychain and Secret Service are not integrated yet.
- **Notifications and media**: off until turned on in both devices and allowed in Android settings. Apps muted on the phone are never sent. The PC keeps both in memory only. Actions that Android marks as needing an unlocked phone are not offered.
- **Capabilities**: per device and per feature. Only text clipboard and phone status are enabled when pairing; a peer cannot enable features on this device. File transfer must be turned on in both devices; after that, files from the paired device are saved without asking.

## Testing the connection

```bash
cargo build -p syno-cli
./target/debug/syno-cli --data /tmp/a listen        # terminal 1: shows a code
./target/debug/syno-cli --data /tmp/b pair <code>   # terminal 2
./target/debug/syno-cli --data /tmp/b send "hello"
cargo test -p syno-core                             # automated tests
```

## License

- Core libraries (`core/`): [MPL-2.0](core/LICENSE)
- Desktop & Android apps: [GPL-3.0-or-later](LICENSE) with an [app store exception](LICENSE-EXCEPTION.md)
- Protocol spec & docs: [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines.

## Acknowledgments

- [NectarLink](https://github.com/thtbee/nectarlink) - Original inspiration and architecture reference
- [akoue](https://github.com/wdlctrl/akoue) - UI design language
- [iroh](https://github.com/n0-computer/iroh) - QUIC transport
- [Tauri](https://tauri.app/) - Desktop framework
- [Jetpack Compose](https://developer.android.com/jetpack/compose) - Android UI toolkit