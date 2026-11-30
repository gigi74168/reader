# Licences des composants tiers

Reader est sous licence MIT (voir `LICENSE`). Il embarque les composants suivants.

## Modèle vocal : Supertonic 3 (Supertone Inc.)

- **Poids du modèle : licence OpenRAIL-M.** Gratuite et redistribuable, avec des
  **restrictions d'usage** : pas d'utilisation illégale, pas d'usurpation d'identité ni
  de deepfake trompeur, pas de désinformation, etc. Ce n'est donc pas une licence
  « open source » au sens strict de l'OSI. Texte complet : `licenses/Supertonic-3-OpenRAIL-M.txt`
  (installé aussi sous `voices/supertonic-3/MODEL_LICENSE`). En redistribuant Reader, vous devez le joindre
  et en respecter les restrictions.
- Code d'exemple et fichiers de configuration du modèle : licence MIT, Copyright (c) 2025 Supertone Inc.
  (`voices/supertonic-3/LICENSE`).
- Source : <https://github.com/supertone-inc/supertonic>. Conversion pour sherpa-onnx :
  <https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models>.

## Fenêtre de réglages (Windows)

- Police **SN Pro** (Tobias Whetton, Supernotes) : SIL Open Font License 1.1 —
  <https://github.com/supernotes/sn-pro> (texte : `assets/fonts/SNPro-OFL.txt`).
- Icônes **Papicons** (Association Papillon) : MIT — <https://icons.papillon.bzh>
  (texte : `licenses/Papicons-MIT.txt` ; tracés extraits par `scripts/papicons.py`).

## Moteur de synthèse

- **sherpa-onnx** (k2-fsa, Xiaomi) : Apache-2.0 — <https://github.com/k2-fsa/sherpa-onnx>
- **ONNX Runtime** (Microsoft, lié statiquement dans sherpa-onnx) : MIT — <https://github.com/microsoft/onnxruntime>

## Bibliothèques Rust

Liste générée avec `cargo metadata | python3 scripts/third-party.py`. Elle couvre toutes
les plateformes et inclut quelques outils utilisés seulement pendant la compilation
(ils ne sont pas livrés dans l'exécutable). Aucune dépendance n'est sous licence GPL.

- **MIT OR Apache-2.0** : aes 0.9.4, anyhow 1.0.105, arc-swap 1.9.5, async-broadcast 0.7.2, async-recursion 1.2.0, async-trait 0.1.92, base64 0.22.1, base64 0.23.1, bitflags 2.13.2, block-buffer 0.12.1, bumpalo 3.20.4, bzip2 0.6.1, cc 1.12.0, cfg-expr 0.20.11, cfg-if 1.0.5, cipher 0.5.2, cookie 0.18.3, core-foundation 0.10.1, core-foundation-sys 0.8.7, core-graphics 0.25.0, core-graphics-types 0.2.0, cpubits 0.1.1, cpufeatures 0.3.1, crc32fast 1.5.6, crossbeam-channel 0.5.17, crossbeam-queue 0.3.14, crossbeam-utils 0.8.23, crypto-common 0.2.2, dasp_sample 0.11.0, deranged 0.5.9, digest 0.11.3, directories 6.0.0, dirs 7.0.0, dirs-sys 0.5.0, displaydoc 0.2.7, dtoa 1.0.11, enumflags2 0.7.12, enumflags2_derive 0.7.12, errno 0.3.15, fdeflate 0.3.7, field-offset 0.3.6, find-msvc-tools 0.1.16, fixedbitset 0.5.9, flate2 1.1.11, form_urlencoded 1.2.3, futures-channel 0.3.34, futures-core 0.3.34, futures-executor 0.3.34, futures-io 0.3.34, futures-macro 0.3.34, futures-task 0.3.34, futures-util 0.3.34, getrandom 0.2.17, getrandom 0.4.3, hashbrown 0.15.5, hashbrown 0.17.2, heck 0.5.0, hermit-abi 0.5.3, hex 0.4.3, hmac 0.13.0, html5ever 0.40.1, http 1.5.0, hybrid-array 0.4.15, idna 1.1.0, inout 0.2.6, itoa 1.0.19, jni 0.22.4, jni-macros 0.22.4, jni-sys 0.3.1, jni-sys 0.4.1, jni-sys-macros 0.4.1, jobserver 0.1.35, js-sys 0.3.107, keyboard-types 0.8.3, libc 0.2.191, lock_api 0.4.14, log 0.4.35, markup5ever 0.40.0, ndk 0.9.0, ndk-context 0.1.1, ndk-sys 0.6.0+11769913, num-bigint 0.4.8, num-conv 0.2.2, num-derive 0.4.2, num-integer 0.1.47, num-rational 0.4.2, num-traits 0.2.19, num_threads 0.1.8, once_cell 1.21.4, ordered-stream 0.2.0, parking_lot 0.12.5, parking_lot_core 0.9.12, pastey 0.2.3, pbkdf2 0.13.0, percent-encoding 2.3.2, petgraph 0.8.3, piper 0.2.5, pkg-config 0.3.34, png 0.18.1, powerfmt 0.2.1, proc-macro-crate 3.5.0, proc-macro2 1.0.107, quote 1.0.47, rodio 0.23.0, rustc_version 0.4.1, rustls-pki-types 1.16.0, rustversion 1.0.23, scopeguard 1.2.0, semver 1.0.28, serde 1.0.229, serde_core 1.0.229, serde_derive 1.0.229, serde_json 1.0.154, serde_repr 0.1.21, serde_spanned 1.1.3, servo_arc 0.5.0, sha1 0.11.0, sha2 0.11.2, shlex 2.0.1, signal-hook-registry 1.4.8, simdutf8 0.1.5, simplelog 0.12.2, siphasher 1.0.4, smallvec 1.16.6, socket2 0.6.5, stable_deref_trait 1.2.1, string_cache 0.11.0, string_cache_codegen 0.11.2, syn 2.0.119, syn 3.0.10, system-deps 7.0.8, system-deps 9.0.1, tao-macros 0.1.4, tar 0.4.46, task-local 0.1.1, tempfile 3.27.0, tendril 0.5.1, thiserror 1.0.69, thiserror 2.0.21, thiserror-impl 1.0.69, thiserror-impl 2.0.21, time 0.3.55, time-core 0.1.9, time-macros 0.2.32, toml 1.2.3+spec-1.1.0, toml_datetime 1.1.3+spec-1.1.0, toml_edit 0.25.21+spec-1.1.0, toml_parser 1.1.7+spec-1.1.0, toml_writer 1.2.0+spec-1.1.0, tray-icon 0.27.0, typed-path 0.13.0, typenum 1.20.1, unicode-segmentation 1.13.3, ureq 2.12.1, url 2.5.9, wasm-bindgen 0.2.130, wasm-bindgen-macro 0.2.130, wasm-bindgen-macro-support 0.2.130, wasm-bindgen-shared 0.2.130, web-sys 0.3.107, web_atoms 0.3.0, windows 0.62.2, windows-collections 0.3.2, windows-core 0.62.2, windows-future 0.3.2, windows-implement 0.60.2, windows-interface 0.59.3, windows-link 0.2.1, windows-numerics 0.3.1, windows-result 0.4.1, windows-strings 0.5.1, windows-sys 0.45.0, windows-sys 0.52.0, windows-sys 0.61.2, windows-targets 0.42.2, windows-targets 0.52.6, windows-threading 0.2.1, windows-version 0.1.7, windows_aarch64_gnullvm 0.42.2, windows_aarch64_gnullvm 0.52.6, windows_aarch64_msvc 0.42.2, windows_aarch64_msvc 0.52.6, windows_i686_gnu 0.42.2, windows_i686_gnu 0.52.6, windows_i686_gnullvm 0.52.6, windows_i686_msvc 0.42.2, windows_i686_msvc 0.52.6, windows_x86_64_gnu 0.42.2, windows_x86_64_gnu 0.52.6, windows_x86_64_gnullvm 0.42.2, windows_x86_64_gnullvm 0.52.6, windows_x86_64_msvc 0.42.2, windows_x86_64_msvc 0.52.6, wl-clipboard-rs 0.9.5, x11rb 0.14.0, x11rb-protocol 0.14.0, xattr 1.7.0
- **MIT** : alsa-sys 0.4.0, ashpd 0.14.3, atk 0.19.0, atk-sys 0.19.0, bitvec 1.1.1, block2 0.6.2, bytes 1.12.2, cairo-rs 0.22.11, cairo-sys-rs 0.22.9, cfg_aliases 0.2.2, combine 4.6.9, deflate64 0.1.12, derive_more 2.1.1, derive_more-impl 2.1.1, dlopen2 0.8.2, dlopen2_derive 0.4.3, dom_query 0.30.0, endi 1.1.1, funty 2.0.0, gdk 0.19.0, gdk-pixbuf 0.22.11, gdk-pixbuf-sys 0.22.9, gdk-sys 0.19.0, gdkwayland-sys 0.19.0, gdkx11 0.19.0, gdkx11-sys 0.19.0, gio 0.22.11, gio-sys 0.22.11, glib 0.22.11, glib-macros 0.22.11, glib-sys 0.22.11, gobject-sys 0.22.9, gtk 0.19.0, gtk-sys 0.19.0, gtk3-macros 0.19.0, javascriptcore-rs 2.0.0, javascriptcore-rs-sys 2.0.0, libredox 0.1.25, memoffset 0.9.1, new_debug_unreachable 1.0.6, nix 0.29.0, nix 0.32.0, nom 8.0.0, objc2 0.6.5, objc2-encode 4.1.0, objc2-foundation 0.3.2, os_pipe 1.2.3, pango 0.22.9, pango-sys 0.22.11, phf 0.14.0, phf_codegen 0.14.0, phf_generator 0.14.0, phf_macros 0.14.0, phf_shared 0.14.0, precomputed-hash 0.1.1, quick-xml 0.41.0, radium 0.7.0, redox_syscall 0.5.18, redox_users 0.5.3, simd-adler32 0.3.10, slab 0.4.12, soup3 0.9.0, soup3-sys 0.9.0, synstructure 0.14.0, tap 1.0.1, tracing 0.1.44, tracing-attributes 0.1.31, tracing-core 0.1.36, tree_magic_mini 3.2.2, uds_windows 1.2.1, version-compare 0.2.1, wayland-backend 0.3.17, wayland-client 0.31.15, wayland-protocols 0.32.13, wayland-protocols-wlr 0.3.12, wayland-scanner 0.31.11, wayland-sys 0.31.11, webkit2gtk 3.0.0, webkit2gtk-sys 3.0.0, webview2-com 0.39.1, webview2-com-macros 0.8.1, webview2-com-sys 0.39.1, winnow 1.0.5, winresource 0.1.34, wyz 0.5.1, x11 2.21.0, x11-dl 2.21.0, zbus 5.19.0, zbus 6.5.0, zbus_macros 5.19.0, zbus_macros 6.5.0, zbus_names 4.3.5, zbus_utils 6.1.0, zcheapstr 1.4.0, zip 9.9.0, zmij 1.0.23, zruntime 0.2.4, zvariant 5.15.1, zvariant_derive 5.15.1, zvariant_utils 4.2.0
- **Apache-2.0 OR MIT** : async-channel 2.5.0, async-executor 1.14.1, async-io 2.6.0, async-lock 3.5.0, async-process 2.5.0, async-signal 0.2.14, async-task 4.7.1, atomic-waker 1.1.2, autocfg 1.5.1, bit-set 0.11.1, bit-vec 0.10.2, blocking 1.7.0, cmov 0.5.4, concurrent-queue 2.5.0, const-oid 0.10.3, ctutils 0.4.8, equivalent 1.0.3, evdev 0.13.2, event-listener 5.4.2, event-listener-strategy 0.5.4, fastrand 2.5.0, futures-lite 2.6.1, idna_adapter 1.2.2, indexmap 2.14.2, muda 0.22.0, parking 2.2.1, pin-project-lite 0.2.18, polling 3.11.0, rustc-hash 2.1.3, simd_cesu8 1.2.0, utf8_iter 1.1.0, utf_types 1.0.0, uuid 1.29.3, wry 0.58.2, zeroize 1.9.2, zeroize_derive 1.5.0
- **Zlib OR Apache-2.0 OR MIT** : dispatch2 0.3.1, objc2-app-kit 0.3.2, objc2-audio-toolbox 0.3.2, objc2-avf-audio 0.3.2, objc2-cloud-kit 0.3.2, objc2-core-audio 0.3.2, objc2-core-audio-types 0.3.2, objc2-core-data 0.3.2, objc2-core-foundation 0.3.2, objc2-core-graphics 0.3.2, objc2-core-image 0.3.2, objc2-core-location 0.3.2, objc2-core-text 0.3.2, objc2-exception-helper 0.1.1, objc2-io-surface 0.3.2, objc2-quartz-core 0.3.2, objc2-ui-kit 0.3.2, objc2-user-notifications 0.3.2, objc2-web-kit 0.3.2
- **Unicode-3.0** : icu_collections 2.4.0, icu_locale_core 2.4.0, icu_normalizer 2.4.0, icu_normalizer_data 2.4.0, icu_properties 2.4.0, icu_properties_data 2.4.0, icu_provider 2.4.0, litemap 0.8.3, potential_utf 0.1.6, tinystr 0.8.5, writeable 0.6.4, yoke 0.8.4, yoke-derive 0.8.4, zerofrom 0.1.8, zerofrom-derive 0.1.8, zerotrie 0.2.5, zerovec 0.11.9, zerovec-derive 0.11.7
- **MIT/Apache-2.0** : bzip2 0.4.4, bzip2-sys 0.1.13+1.0.8, coreaudio-rs 0.14.2, downcast-rs 1.2.1, filetime 0.2.30, foreign-types 0.5.0, foreign-types-macros 0.2.4, foreign-types-shared 0.3.1, jni 0.21.1, version_check 0.9.5, winapi 0.3.9, winapi-i686-pc-windows-gnu 0.4.0, winapi-x86_64-pc-windows-gnu 0.4.0
- **Apache-2.0** : cpal 0.18.2, gethostname 1.1.0, lzma-rust2 0.25.0, sherpa-onnx 2.0.3, sherpa-onnx-sys 2.0.3, tao 0.38.0, zopfli 0.8.4
- **MPL-2.0** : cssparser 0.38.0, cssparser-macros 0.7.1, dtoa-short 0.3.5, option-ext 0.2.0, selectors 0.41.0
- **Apache-2.0/MIT** : alsa 0.11.0, cesu8 1.1.0, dbus 0.9.12, libdbus-sys 0.2.7
- **Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT** : linux-raw-sys 0.12.1, rustix 1.1.6, wasi 0.11.1+wasi-snapshot-preview1
- **BSD-3-Clause** : subtle 2.6.1, zstd 0.14.5, zstd-safe 8.4.0
- **Unlicense OR MIT** : memchr 2.8.3, termcolor 1.4.1, winapi-util 0.1.11
- **Zlib** : foldhash 0.1.5, foldhash 0.2.0, zlib-rs 0.6.9
- **BSD-3-Clause OR MIT OR Apache-2.0** : num_enum 0.7.6, num_enum_derive 0.7.6
- **CC0-1.0 OR MIT-0 OR Apache-2.0** : constant_time_eq 0.6.2, dunce 1.0.5
- **CDLA-Permissive-2.0** : webpki-roots 0.26.11, webpki-roots 1.0.12
- **ISC** : rustls-webpki 0.103.17, untrusted 0.9.0
- **MIT OR Zlib OR Apache-2.0** : miniz_oxide 0.8.9, miniz_oxide 0.9.1
- **Unlicense/MIT** : same-file 1.0.6, walkdir 2.5.1
- **(MIT OR Apache-2.0) AND Unicode-3.0** : unicode-ident 1.0.27
- **0BSD OR MIT OR Apache-2.0** : adler2 2.0.1
- **Apache-2.0 AND ISC** : ring 0.17.14
- **Apache-2.0 AND MIT** : dpi 0.1.2
- **Apache-2.0 OR ISC OR MIT** : rustls 0.23.46
- **Apache-2.0 WITH LLVM-exception** : target-lexicon 0.13.5
- **BSD-2-Clause OR MIT OR Apache-2.0** : mach2 0.6.0
- **BSD-3-Clause AND BSD-2-Clause** : zstd-sys 2.2.0+zstd.1.6.0
- **CC0-1.0 OR MIT-0** : ppmd-rust 1.5.2
- **MIT OR Apache-2.0 OR LGPL-2.1-or-later** : r-efi 6.0.0
- **MIT OR Apache-2.0 OR Zlib** : raw-window-handle 0.6.2
- **Unlicense** : ksni 0.3.8
- **bzip2-1.0.6** : libbz2-rs-sys 0.2.7
