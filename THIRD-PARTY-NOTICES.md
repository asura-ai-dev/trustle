# Third-party notices

Trustle 0.1.1 uses the packages listed below. The tables show the license
expressions declared by each package. `OR` indicates a choice of licenses,
`AND` indicates that both apply, and `WITH` attaches an exception.
The links lead to the corresponding package versions and their upstream notices.

## Code in the web UI

The CLI embeds the web UI. The static site uses the same diagram code.
Dagre lays out diagrams using Graphlib. Vite adds a module preload polyfill
to the browser bundle.

| Package | Version | License | Upstream notice |
| --- | --- | --- | --- |
| `@dagrejs/dagre` | 1.1.5 | MIT | [Copyright and license](https://cdn.jsdelivr.net/npm/@dagrejs/dagre@1.1.5/LICENSE) |
| `@dagrejs/graphlib` | 2.2.4 | MIT | [Copyright and license](https://cdn.jsdelivr.net/npm/@dagrejs/graphlib@2.2.4/LICENSE) |
| `vite` | 7.3.8 | MIT | [Copyright and license](https://cdn.jsdelivr.net/npm/vite@7.3.8/LICENSE.md) |

### MIT terms for the web UI components above

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.

## Rust dependencies

This list covers all external crates in `cargo metadata --format-version 1`
for [Cargo.lock](Cargo.lock), including transitive, build and target-specific
dependencies. The set compiled into each binary varies by target. Legacy
Cargo license alternatives separated by a slash are shown as `OR`.

| Crate source | Version | License |
| --- | --- | --- |
| [adler2](https://docs.rs/crate/adler2/2.0.1/source/) | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| [aho-corasick](https://docs.rs/crate/aho-corasick/1.1.3/source/) | 1.1.3 | Unlicense OR MIT |
| [android_system_properties](https://docs.rs/crate/android_system_properties/0.1.7/source/) | 0.1.7 | MIT OR Apache-2.0 |
| [anstream](https://docs.rs/crate/anstream/1.0.1/source/) | 1.0.1 | MIT OR Apache-2.0 |
| [anstyle](https://docs.rs/crate/anstyle/1.0.15/source/) | 1.0.15 | MIT OR Apache-2.0 |
| [anstyle-parse](https://docs.rs/crate/anstyle-parse/1.0.1/source/) | 1.0.1 | MIT OR Apache-2.0 |
| [anstyle-query](https://docs.rs/crate/anstyle-query/1.1.6/source/) | 1.1.6 | MIT OR Apache-2.0 |
| [anstyle-wincon](https://docs.rs/crate/anstyle-wincon/3.0.12/source/) | 3.0.12 | MIT OR Apache-2.0 |
| [atomic-waker](https://docs.rs/crate/atomic-waker/1.1.2/source/) | 1.1.2 | Apache-2.0 OR MIT |
| [autocfg](https://docs.rs/crate/autocfg/1.5.2/source/) | 1.5.2 | Apache-2.0 OR MIT |
| [axum](https://docs.rs/crate/axum/0.8.9/source/) | 0.8.9 | MIT |
| [axum-core](https://docs.rs/crate/axum-core/0.5.6/source/) | 0.5.6 | MIT |
| [base64](https://docs.rs/crate/base64/0.22.1/source/) | 0.22.1 | MIT OR Apache-2.0 |
| [bitflags](https://docs.rs/crate/bitflags/2.13.2/source/) | 2.13.2 | MIT OR Apache-2.0 |
| [block-buffer](https://docs.rs/crate/block-buffer/0.10.4/source/) | 0.10.4 | MIT OR Apache-2.0 |
| [bstr](https://docs.rs/crate/bstr/1.10.0/source/) | 1.10.0 | MIT OR Apache-2.0 |
| [bumpalo](https://docs.rs/crate/bumpalo/3.20.4/source/) | 3.20.4 | MIT OR Apache-2.0 |
| [bytes](https://docs.rs/crate/bytes/1.12.2/source/) | 1.12.2 | MIT |
| [cc](https://docs.rs/crate/cc/1.12.0/source/) | 1.12.0 | MIT OR Apache-2.0 |
| [cfg-if](https://docs.rs/crate/cfg-if/1.0.5/source/) | 1.0.5 | MIT OR Apache-2.0 |
| [chrono](https://docs.rs/crate/chrono/0.4.45/source/) | 0.4.45 | MIT OR Apache-2.0 |
| [clap](https://docs.rs/crate/clap/4.6.10/source/) | 4.6.10 | MIT OR Apache-2.0 |
| [clap_builder](https://docs.rs/crate/clap_builder/4.6.10/source/) | 4.6.10 | MIT OR Apache-2.0 |
| [clap_derive](https://docs.rs/crate/clap_derive/4.6.9/source/) | 4.6.9 | MIT OR Apache-2.0 |
| [clap_lex](https://docs.rs/crate/clap_lex/1.1.2/source/) | 1.1.2 | MIT OR Apache-2.0 |
| [colorchoice](https://docs.rs/crate/colorchoice/1.0.6/source/) | 1.0.6 | MIT OR Apache-2.0 |
| [core-foundation-sys](https://docs.rs/crate/core-foundation-sys/0.8.7/source/) | 0.8.7 | MIT OR Apache-2.0 |
| [cpufeatures](https://docs.rs/crate/cpufeatures/0.2.17/source/) | 0.2.17 | MIT OR Apache-2.0 |
| [crc32fast](https://docs.rs/crate/crc32fast/1.5.6/source/) | 1.5.6 | MIT OR Apache-2.0 |
| [crossbeam-deque](https://docs.rs/crate/crossbeam-deque/0.8.5/source/) | 0.8.5 | MIT OR Apache-2.0 |
| [crossbeam-epoch](https://docs.rs/crate/crossbeam-epoch/0.9.21/source/) | 0.9.21 | MIT OR Apache-2.0 |
| [crossbeam-utils](https://docs.rs/crate/crossbeam-utils/0.8.20/source/) | 0.8.20 | MIT OR Apache-2.0 |
| [crypto-common](https://docs.rs/crate/crypto-common/0.1.7/source/) | 0.1.7 | MIT OR Apache-2.0 |
| [digest](https://docs.rs/crate/digest/0.10.7/source/) | 0.10.7 | MIT OR Apache-2.0 |
| [dyn-clone](https://docs.rs/crate/dyn-clone/1.0.20/source/) | 1.0.20 | MIT OR Apache-2.0 |
| [equivalent](https://docs.rs/crate/equivalent/1.0.3/source/) | 1.0.3 | Apache-2.0 OR MIT |
| [errno](https://docs.rs/crate/errno/0.3.15/source/) | 0.3.15 | MIT OR Apache-2.0 |
| [fastrand](https://docs.rs/crate/fastrand/2.5.0/source/) | 2.5.0 | Apache-2.0 OR MIT |
| [find-msvc-tools](https://docs.rs/crate/find-msvc-tools/0.1.16/source/) | 0.1.16 | MIT OR Apache-2.0 |
| [flate2](https://docs.rs/crate/flate2/1.1.11/source/) | 1.1.11 | MIT OR Apache-2.0 |
| [foldhash](https://docs.rs/crate/foldhash/0.2.0/source/) | 0.2.0 | Zlib |
| [form_urlencoded](https://docs.rs/crate/form_urlencoded/1.2.3/source/) | 1.2.3 | MIT OR Apache-2.0 |
| [futures-core](https://docs.rs/crate/futures-core/0.3.34/source/) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-sink](https://docs.rs/crate/futures-sink/0.3.34/source/) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-task](https://docs.rs/crate/futures-task/0.3.34/source/) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-util](https://docs.rs/crate/futures-util/0.3.34/source/) | 0.3.34 | MIT OR Apache-2.0 |
| [generic-array](https://docs.rs/crate/generic-array/0.14.7/source/) | 0.14.7 | MIT |
| [getrandom](https://docs.rs/crate/getrandom/0.4.4/source/) | 0.4.4 | MIT OR Apache-2.0 |
| [globset](https://docs.rs/crate/globset/0.4.15/source/) | 0.4.15 | Unlicense OR MIT |
| [hashbrown](https://docs.rs/crate/hashbrown/0.17.2/source/) | 0.17.2 | MIT OR Apache-2.0 |
| [heck](https://docs.rs/crate/heck/0.5.0/source/) | 0.5.0 | MIT OR Apache-2.0 |
| [http](https://docs.rs/crate/http/1.6.0/source/) | 1.6.0 | MIT OR Apache-2.0 |
| [http-body](https://docs.rs/crate/http-body/1.1.0/source/) | 1.1.0 | MIT |
| [http-body-util](https://docs.rs/crate/http-body-util/0.1.5/source/) | 0.1.5 | MIT |
| [httparse](https://docs.rs/crate/httparse/1.10.1/source/) | 1.10.1 | MIT OR Apache-2.0 |
| [httpdate](https://docs.rs/crate/httpdate/1.0.4/source/) | 1.0.4 | MIT OR Apache-2.0 |
| [hyper](https://docs.rs/crate/hyper/1.13.1/source/) | 1.13.1 | MIT |
| [hyper-util](https://docs.rs/crate/hyper-util/0.1.22/source/) | 0.1.22 | MIT |
| [iana-time-zone](https://docs.rs/crate/iana-time-zone/0.1.65/source/) | 0.1.65 | MIT OR Apache-2.0 |
| [iana-time-zone-haiku](https://docs.rs/crate/iana-time-zone-haiku/0.1.2/source/) | 0.1.2 | MIT OR Apache-2.0 |
| [ignore](https://docs.rs/crate/ignore/0.4.23/source/) | 0.4.23 | Unlicense OR MIT |
| [indexmap](https://docs.rs/crate/indexmap/2.15.0/source/) | 2.15.0 | Apache-2.0 OR MIT |
| [is_terminal_polyfill](https://docs.rs/crate/is_terminal_polyfill/1.70.2/source/) | 1.70.2 | MIT OR Apache-2.0 |
| [itoa](https://docs.rs/crate/itoa/1.0.19/source/) | 1.0.19 | MIT OR Apache-2.0 |
| [js-sys](https://docs.rs/crate/js-sys/0.3.107/source/) | 0.3.107 | MIT OR Apache-2.0 |
| [libc](https://docs.rs/crate/libc/0.2.192/source/) | 0.2.192 | MIT OR Apache-2.0 |
| [linux-raw-sys](https://docs.rs/crate/linux-raw-sys/0.12.1/source/) | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| [log](https://docs.rs/crate/log/0.4.35/source/) | 0.4.35 | MIT OR Apache-2.0 |
| [matchit](https://docs.rs/crate/matchit/0.8.4/source/) | 0.8.4 | MIT AND BSD-3-Clause |
| [memchr](https://docs.rs/crate/memchr/2.8.4/source/) | 2.8.4 | Unlicense OR MIT |
| [mime](https://docs.rs/crate/mime/0.3.18/source/) | 0.3.18 | MIT OR Apache-2.0 |
| [miniz_oxide](https://docs.rs/crate/miniz_oxide/0.9.1/source/) | 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| [mio](https://docs.rs/crate/mio/1.2.6/source/) | 1.2.6 | MIT |
| [num-traits](https://docs.rs/crate/num-traits/0.2.19/source/) | 0.2.19 | MIT OR Apache-2.0 |
| [once_cell](https://docs.rs/crate/once_cell/1.21.4/source/) | 1.21.4 | MIT OR Apache-2.0 |
| [once_cell_polyfill](https://docs.rs/crate/once_cell_polyfill/1.70.2/source/) | 1.70.2 | MIT OR Apache-2.0 |
| [percent-encoding](https://docs.rs/crate/percent-encoding/2.3.2/source/) | 2.3.2 | MIT OR Apache-2.0 |
| [pin-project-lite](https://docs.rs/crate/pin-project-lite/0.2.19/source/) | 0.2.19 | Apache-2.0 OR MIT |
| [proc-macro2](https://docs.rs/crate/proc-macro2/1.0.107/source/) | 1.0.107 | MIT OR Apache-2.0 |
| [quote](https://docs.rs/crate/quote/1.0.47/source/) | 1.0.47 | MIT OR Apache-2.0 |
| [r-efi](https://docs.rs/crate/r-efi/7.2.0/source/) | 7.2.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| [ref-cast](https://docs.rs/crate/ref-cast/1.0.27/source/) | 1.0.27 | MIT OR Apache-2.0 |
| [ref-cast-impl](https://docs.rs/crate/ref-cast-impl/1.0.27/source/) | 1.0.27 | MIT OR Apache-2.0 |
| [regex-automata](https://docs.rs/crate/regex-automata/0.4.8/source/) | 0.4.8 | MIT OR Apache-2.0 |
| [regex-syntax](https://docs.rs/crate/regex-syntax/0.8.5/source/) | 0.8.5 | MIT OR Apache-2.0 |
| [rustix](https://docs.rs/crate/rustix/1.1.6/source/) | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| [rustversion](https://docs.rs/crate/rustversion/1.0.23/source/) | 1.0.23 | MIT OR Apache-2.0 |
| [ryu](https://docs.rs/crate/ryu/1.0.23/source/) | 1.0.23 | Apache-2.0 OR BSL-1.0 |
| [same-file](https://docs.rs/crate/same-file/1.0.6/source/) | 1.0.6 | Unlicense OR MIT |
| [schemars](https://docs.rs/crate/schemars/1.2.3/source/) | 1.2.3 | MIT |
| [schemars_derive](https://docs.rs/crate/schemars_derive/1.2.3/source/) | 1.2.3 | MIT |
| [serde](https://docs.rs/crate/serde/1.0.230/source/) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_core](https://docs.rs/crate/serde_core/1.0.230/source/) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_derive](https://docs.rs/crate/serde_derive/1.0.230/source/) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_derive_internals](https://docs.rs/crate/serde_derive_internals/0.30.0/source/) | 0.30.0 | MIT OR Apache-2.0 |
| [serde_json](https://docs.rs/crate/serde_json/1.0.157/source/) | 1.0.157 | MIT OR Apache-2.0 |
| [serde_path_to_error](https://docs.rs/crate/serde_path_to_error/0.1.20/source/) | 0.1.20 | MIT OR Apache-2.0 |
| [serde_urlencoded](https://docs.rs/crate/serde_urlencoded/0.7.1/source/) | 0.7.1 | MIT OR Apache-2.0 |
| [sha2](https://docs.rs/crate/sha2/0.10.9/source/) | 0.10.9 | MIT OR Apache-2.0 |
| [shlex](https://docs.rs/crate/shlex/2.0.1/source/) | 2.0.1 | MIT OR Apache-2.0 |
| [simd-adler32](https://docs.rs/crate/simd-adler32/0.3.10/source/) | 0.3.10 | MIT |
| [slab](https://docs.rs/crate/slab/0.4.12/source/) | 0.4.12 | MIT |
| [smallvec](https://docs.rs/crate/smallvec/1.16.7/source/) | 1.16.7 | MIT OR Apache-2.0 |
| [socket2](https://docs.rs/crate/socket2/0.6.7/source/) | 0.6.7 | MIT OR Apache-2.0 |
| [strsim](https://docs.rs/crate/strsim/0.11.1/source/) | 0.11.1 | MIT |
| [syn](https://docs.rs/crate/syn/2.0.119/source/) | 2.0.119 | MIT OR Apache-2.0 |
| [syn](https://docs.rs/crate/syn/3.0.10/source/) | 3.0.10 | MIT OR Apache-2.0 |
| [sync_wrapper](https://docs.rs/crate/sync_wrapper/1.0.3/source/) | 1.0.3 | Apache-2.0 |
| [tempfile](https://docs.rs/crate/tempfile/3.27.0/source/) | 3.27.0 | MIT OR Apache-2.0 |
| [tokio](https://docs.rs/crate/tokio/1.54.2/source/) | 1.54.2 | MIT |
| [tokio-macros](https://docs.rs/crate/tokio-macros/2.7.2/source/) | 2.7.2 | MIT |
| [tokio-stream](https://docs.rs/crate/tokio-stream/0.1.19/source/) | 0.1.19 | MIT |
| [tokio-util](https://docs.rs/crate/tokio-util/0.7.20/source/) | 0.7.20 | MIT |
| [tower](https://docs.rs/crate/tower/0.5.3/source/) | 0.5.3 | MIT |
| [tower-layer](https://docs.rs/crate/tower-layer/0.3.3/source/) | 0.3.3 | MIT |
| [tower-service](https://docs.rs/crate/tower-service/0.3.3/source/) | 0.3.3 | MIT |
| [tracing](https://docs.rs/crate/tracing/0.1.45/source/) | 0.1.45 | MIT |
| [tracing-core](https://docs.rs/crate/tracing-core/0.1.37/source/) | 0.1.37 | MIT |
| [typenum](https://docs.rs/crate/typenum/1.20.1/source/) | 1.20.1 | MIT OR Apache-2.0 |
| [unicode-ident](https://docs.rs/crate/unicode-ident/1.0.27/source/) | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| [utf8parse](https://docs.rs/crate/utf8parse/0.2.2/source/) | 0.2.2 | Apache-2.0 OR MIT |
| [version_check](https://docs.rs/crate/version_check/0.9.5/source/) | 0.9.5 | MIT OR Apache-2.0 |
| [wait-timeout](https://docs.rs/crate/wait-timeout/0.2.1/source/) | 0.2.1 | MIT OR Apache-2.0 |
| [walkdir](https://docs.rs/crate/walkdir/2.5.0/source/) | 2.5.0 | Unlicense OR MIT |
| [wasi](https://docs.rs/crate/wasi/0.11.1+wasi-snapshot-preview1/source/) | 0.11.1+wasi-snapshot-preview1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| [wasm-bindgen](https://docs.rs/crate/wasm-bindgen/0.2.130/source/) | 0.2.130 | MIT OR Apache-2.0 |
| [wasm-bindgen-macro](https://docs.rs/crate/wasm-bindgen-macro/0.2.130/source/) | 0.2.130 | MIT OR Apache-2.0 |
| [wasm-bindgen-macro-support](https://docs.rs/crate/wasm-bindgen-macro-support/0.2.130/source/) | 0.2.130 | MIT OR Apache-2.0 |
| [wasm-bindgen-shared](https://docs.rs/crate/wasm-bindgen-shared/0.2.130/source/) | 0.2.130 | MIT OR Apache-2.0 |
| [winapi-util](https://docs.rs/crate/winapi-util/0.1.11/source/) | 0.1.11 | Unlicense OR MIT |
| [windows-core](https://docs.rs/crate/windows-core/0.62.2/source/) | 0.62.2 | MIT OR Apache-2.0 |
| [windows-implement](https://docs.rs/crate/windows-implement/0.60.2/source/) | 0.60.2 | MIT OR Apache-2.0 |
| [windows-interface](https://docs.rs/crate/windows-interface/0.59.3/source/) | 0.59.3 | MIT OR Apache-2.0 |
| [windows-link](https://docs.rs/crate/windows-link/0.101.0/source/) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-link](https://docs.rs/crate/windows-link/0.2.1/source/) | 0.2.1 | MIT OR Apache-2.0 |
| [windows-result](https://docs.rs/crate/windows-result/0.4.1/source/) | 0.4.1 | MIT OR Apache-2.0 |
| [windows-strings](https://docs.rs/crate/windows-strings/0.5.1/source/) | 0.5.1 | MIT OR Apache-2.0 |
| [windows-sys](https://docs.rs/crate/windows-sys/0.101.0/source/) | 0.101.0 | MIT OR Apache-2.0 |
| [windows-sys](https://docs.rs/crate/windows-sys/0.52.0/source/) | 0.52.0 | MIT OR Apache-2.0 |
| [windows-sys](https://docs.rs/crate/windows-sys/0.61.2/source/) | 0.61.2 | MIT OR Apache-2.0 |
| [windows-targets](https://docs.rs/crate/windows-targets/0.52.6/source/) | 0.52.6 | MIT OR Apache-2.0 |
| [windows_aarch64_gnullvm](https://docs.rs/crate/windows_aarch64_gnullvm/0.52.6/source/) | 0.52.6 | MIT OR Apache-2.0 |
| [windows_aarch64_msvc](https://docs.rs/crate/windows_aarch64_msvc/0.52.6/source/) | 0.52.6 | MIT OR Apache-2.0 |
| [windows_i686_gnu](https://docs.rs/crate/windows_i686_gnu/0.52.6/source/) | 0.52.6 | MIT OR Apache-2.0 |
| [windows_i686_gnullvm](https://docs.rs/crate/windows_i686_gnullvm/0.52.6/source/) | 0.52.6 | MIT OR Apache-2.0 |
| [windows_i686_msvc](https://docs.rs/crate/windows_i686_msvc/0.52.6/source/) | 0.52.6 | MIT OR Apache-2.0 |
| [windows_x86_64_gnu](https://docs.rs/crate/windows_x86_64_gnu/0.52.6/source/) | 0.52.6 | MIT OR Apache-2.0 |
| [windows_x86_64_gnullvm](https://docs.rs/crate/windows_x86_64_gnullvm/0.52.6/source/) | 0.52.6 | MIT OR Apache-2.0 |
| [windows_x86_64_msvc](https://docs.rs/crate/windows_x86_64_msvc/0.52.6/source/) | 0.52.6 | MIT OR Apache-2.0 |
| [zlib-rs](https://docs.rs/crate/zlib-rs/0.6.10/source/) | 0.6.10 | Zlib |
| [zmij](https://docs.rs/crate/zmij/1.0.23/source/) | 1.0.23 | MIT |

## Additional web build dependencies

The remaining entries in [web/package-lock.json](web/package-lock.json)
include development tools and optional platform-specific packages.
Vite is listed with the web UI above.

| npm package | Version | License |
| --- | --- | --- |
| [@esbuild/aix-ppc64](https://www.npmjs.com/package/@esbuild/aix-ppc64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/android-arm](https://www.npmjs.com/package/@esbuild/android-arm/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/android-arm64](https://www.npmjs.com/package/@esbuild/android-arm64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/android-x64](https://www.npmjs.com/package/@esbuild/android-x64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/darwin-arm64](https://www.npmjs.com/package/@esbuild/darwin-arm64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/darwin-x64](https://www.npmjs.com/package/@esbuild/darwin-x64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/freebsd-arm64](https://www.npmjs.com/package/@esbuild/freebsd-arm64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/freebsd-x64](https://www.npmjs.com/package/@esbuild/freebsd-x64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/linux-arm](https://www.npmjs.com/package/@esbuild/linux-arm/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/linux-arm64](https://www.npmjs.com/package/@esbuild/linux-arm64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/linux-ia32](https://www.npmjs.com/package/@esbuild/linux-ia32/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/linux-loong64](https://www.npmjs.com/package/@esbuild/linux-loong64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/linux-mips64el](https://www.npmjs.com/package/@esbuild/linux-mips64el/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/linux-ppc64](https://www.npmjs.com/package/@esbuild/linux-ppc64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/linux-riscv64](https://www.npmjs.com/package/@esbuild/linux-riscv64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/linux-s390x](https://www.npmjs.com/package/@esbuild/linux-s390x/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/linux-x64](https://www.npmjs.com/package/@esbuild/linux-x64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/netbsd-arm64](https://www.npmjs.com/package/@esbuild/netbsd-arm64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/netbsd-x64](https://www.npmjs.com/package/@esbuild/netbsd-x64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/openbsd-arm64](https://www.npmjs.com/package/@esbuild/openbsd-arm64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/openbsd-x64](https://www.npmjs.com/package/@esbuild/openbsd-x64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/openharmony-arm64](https://www.npmjs.com/package/@esbuild/openharmony-arm64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/sunos-x64](https://www.npmjs.com/package/@esbuild/sunos-x64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/win32-arm64](https://www.npmjs.com/package/@esbuild/win32-arm64/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/win32-ia32](https://www.npmjs.com/package/@esbuild/win32-ia32/v/0.28.2) | 0.28.2 | MIT |
| [@esbuild/win32-x64](https://www.npmjs.com/package/@esbuild/win32-x64/v/0.28.2) | 0.28.2 | MIT |
| [@napi-rs/lzma-linux-x64-gnu](https://www.npmjs.com/package/@napi-rs/lzma-linux-x64-gnu/v/1.5.1) | 1.5.1 | MIT |
| [@rollup/rollup-android-arm-eabi](https://www.npmjs.com/package/@rollup/rollup-android-arm-eabi/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-android-arm64](https://www.npmjs.com/package/@rollup/rollup-android-arm64/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-darwin-arm64](https://www.npmjs.com/package/@rollup/rollup-darwin-arm64/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-darwin-x64](https://www.npmjs.com/package/@rollup/rollup-darwin-x64/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-freebsd-arm64](https://www.npmjs.com/package/@rollup/rollup-freebsd-arm64/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-freebsd-x64](https://www.npmjs.com/package/@rollup/rollup-freebsd-x64/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-linux-arm-gnueabihf](https://www.npmjs.com/package/@rollup/rollup-linux-arm-gnueabihf/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-linux-arm-musleabihf](https://www.npmjs.com/package/@rollup/rollup-linux-arm-musleabihf/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-linux-arm64-gnu](https://www.npmjs.com/package/@rollup/rollup-linux-arm64-gnu/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-linux-arm64-musl](https://www.npmjs.com/package/@rollup/rollup-linux-arm64-musl/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-linux-loong64-gnu](https://www.npmjs.com/package/@rollup/rollup-linux-loong64-gnu/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-linux-loong64-musl](https://www.npmjs.com/package/@rollup/rollup-linux-loong64-musl/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-linux-ppc64-gnu](https://www.npmjs.com/package/@rollup/rollup-linux-ppc64-gnu/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-linux-ppc64-musl](https://www.npmjs.com/package/@rollup/rollup-linux-ppc64-musl/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-linux-riscv64-gnu](https://www.npmjs.com/package/@rollup/rollup-linux-riscv64-gnu/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-linux-riscv64-musl](https://www.npmjs.com/package/@rollup/rollup-linux-riscv64-musl/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-linux-s390x-gnu](https://www.npmjs.com/package/@rollup/rollup-linux-s390x-gnu/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-linux-x64-gnu](https://www.npmjs.com/package/@rollup/rollup-linux-x64-gnu/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-linux-x64-musl](https://www.npmjs.com/package/@rollup/rollup-linux-x64-musl/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-openbsd-x64](https://www.npmjs.com/package/@rollup/rollup-openbsd-x64/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-openharmony-arm64](https://www.npmjs.com/package/@rollup/rollup-openharmony-arm64/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-win32-arm64-msvc](https://www.npmjs.com/package/@rollup/rollup-win32-arm64-msvc/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-win32-ia32-msvc](https://www.npmjs.com/package/@rollup/rollup-win32-ia32-msvc/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-win32-x64-gnu](https://www.npmjs.com/package/@rollup/rollup-win32-x64-gnu/v/4.65.1) | 4.65.1 | MIT |
| [@rollup/rollup-win32-x64-msvc](https://www.npmjs.com/package/@rollup/rollup-win32-x64-msvc/v/4.65.1) | 4.65.1 | MIT |
| [@types/estree](https://www.npmjs.com/package/@types/estree/v/1.0.9) | 1.0.9 | MIT |
| [esbuild](https://www.npmjs.com/package/esbuild/v/0.28.2) | 0.28.2 | MIT |
| [fdir](https://www.npmjs.com/package/fdir/v/6.5.0) | 6.5.0 | MIT |
| [fsevents](https://www.npmjs.com/package/fsevents/v/2.3.3) | 2.3.3 | MIT |
| [nanoid](https://www.npmjs.com/package/nanoid/v/3.3.20) | 3.3.20 | MIT |
| [picocolors](https://www.npmjs.com/package/picocolors/v/1.1.1) | 1.1.1 | ISC |
| [picomatch](https://www.npmjs.com/package/picomatch/v/4.0.7) | 4.0.7 | MIT |
| [postcss](https://www.npmjs.com/package/postcss/v/8.5.32) | 8.5.32 | MIT |
| [rollup](https://www.npmjs.com/package/rollup/v/4.65.1) | 4.65.1 | MIT |
| [source-map-js](https://www.npmjs.com/package/source-map-js/v/1.2.2) | 1.2.2 | BSD-3-Clause |
| [tinyglobby](https://www.npmjs.com/package/tinyglobby/v/0.2.17) | 0.2.17 | MIT |
| [typescript](https://www.npmjs.com/package/typescript/v/5.9.3) | 5.9.3 | Apache-2.0 |
