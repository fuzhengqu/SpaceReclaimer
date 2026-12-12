# Manifest, elevation, and single-exe packaging (Rust/GPUI rewrite)

**Scope.** This records one confirmed blocker for the Rust/GPUI rewrite and the decision
taken for the MVP versus full development. Everything below was established by reading the
pinned GPUI source in the local cargo cache, not from memory.

**Pinned dependency.** GPUI is taken from git, not crates.io (the crates.io `gpui 0.3.0`
ships no Windows backend). Pinned rev:

```
git = "https://github.com/zed-industries/gpui"
rev = "66c3bc717f3930b216031296cecaadd5b5f78767"
```

Local checkout: `D:\SoftwareCache\Rust\.cargo\git\checkouts\gpui-1c75a3804e14d2ca\66c3bc7\`

---

## 1. The requirement we cannot meet via Cargo features

The finished product must ship a manifest declaring **`requireAdministrator`** (a cleaner
needs elevation for system/temp paths) plus **`perMonitorV2`** DPI awareness. The C#
`src/App/app.manifest` already carries exactly this.

GPUI ships **its own** `RT_MANIFEST`, embedded by its build script when the
`windows-manifest` feature is on:

- File: `crates/gpui/resources/windows/gpui.manifest.xml`
- Contents: `requestedExecutionLevel level="asInvoker"` + `PerMonitorV2` + `SegmentHeap` +
  Common-Controls v6.
- Implementation: `crates/gpui/build.rs` calls `embed_resource()` when `windows-manifest`
  is enabled.

Two `RT_MANIFEST` resources with **different `requestedExecutionLevel`** (`asInvoker` vs
`requireAdministrator`) will collide at link time and/or produce the wrong runtime
elevation behavior. So GPUI's manifest must be kept out of our binary.

### 1.1 Why `default-features = false` is not enough *(Grade A — read from source)*

The obvious move is `gpui = { default-features = false, features = ["font-kit"] }`.
**It does not work.** Cargo features are additive, and two separate crates re-enable the
feature on the Windows target:

1. `crates/gpui_platform_windows/Cargo.toml`, line 19:
   ```toml
   default = ["gpui/default", "d3d11"]
   ```
   `gpui_platform` depends on `gpui_platform_windows` with default features on, so
   `gpui/default` — and therefore `windows-manifest` — is always activated on Windows.

2. `crates/gpui_platform/Cargo.toml`, lines 87–89:
   ```toml
   [target.'cfg(target_os = "windows")'.dependencies]
   gpui_platform_windows.workspace = true
   gpui = { workspace = true, features = ["windows-manifest"] }
   ```
   Even with `gpui_platform_windows`' defaults off, this line re-adds it explicitly.

Because feature unification is global, **any** crate on the dependency graph that enables
`gpui/windows-manifest` turns it on for everyone. Both of the above do so, and we cannot
remove them without editing those crates. *(Grade A)*

### 1.2 Consequence for the entry point

`gpui` does **not** re-export `application()`; the entry point lives in the `gpui_platform`
crate, whose crate name is `gpui_platform`:

```rust
gpui_platform::application().run(|cx: &mut gpui::App| { /* ... */ });
```

`gpui::Application::new()` requires a concrete `Platform` argument, which is exactly the
type `gpui_platform` exists to construct. So adding `gpui_platform` as a direct dependency is
**mandatory**, and it is that very dependency which drags in `windows-manifest`. There is no
configuration of our own manifest that avoids this. *(Grade A)*

---

## 2. Decision

| Phase | Manifest behavior | Rationale |
|---|---|---|
| **MVP (pure UI, touches no disk)** | Use GPUI's own manifest (`asInvoker`, `PerMonitorV2`). Do **not** add our `requireAdministrator` manifest yet. | The MVP reads no disk, touches no registry, deletes nothing. It needs no elevation. Shipping with GPUI's manifest is correct for a no-privilege UI prototype and avoids the collision entirely. |
| **Full development** | Patch GPUI to stop embedding its manifest, then embed our own merged `requireAdministrator` + `PerMonitorV2` manifest. | This is the only way to control `RT_MANIFEST` while keeping GPUI's Windows backend. |

### 2.1 The full-development patch (planned, not yet applied)

Two equivalent routes; (b) is preferred because it is a smaller diff to track upstream:

- **(a) Drop the embed and own the manifest.** In a local fork (or `[patch]`), remove
  `windows-manifest` from `gpui_platform_windows`' default and from
  `gpui_platform`'s Windows `gpui` dependency; then add our own `build.rs` using
  `embed-resource` to embed `src/App/app.manifest`.
- **(b) Keep GPUI's DPI/Heap/Common-Controls settings, add elevation.** Replace the
  contents of the embedded `gpui.manifest.xml` with our merged manifest that keeps
  `PerMonitorV2`, `SegmentHeap`, Common-Controls v6 **and** sets
  `requestedExecutionLevel level="requireAdministrator"`. One file, no Cargo changes,
  but requires a fork of the GPUI checkout.

Either way the change is **2 manifests / 2 Cargo.toml lines** and is isolated from all UI
code. It is deferred until the engine (which actually needs elevation) lands.

### 2.2 Interaction with the single-exe green-build requirement

- Manifest embedding is static; it adds ~1 KB, no external files. Compatible with the
  single-exe green build.
- A `requireAdministrator` manifest means the OS shows a UAC prompt at launch. That is the
  intended behavior for a system cleaner and matches the existing C# product.
- Packaging is unaffected by the change above: the deliverable remains one `cargo build
  --release` exe with no runtime dependencies beyond the OS.

---

## 3. What is deferrable and what is not

- **Not deferrable, must hold from the start:** the `requireAdministrator` requirement is a
  hard product constraint; the patch in §2.1 must land before the first engine build ships.
- **Deferrable to MVP+1:** everything in §2.1 — the MVP does not need elevation.
- **Do not** attempt to satisfy elevation by relaunching with a `runas` verb from an
  `asInvoker` exe: that produces a second process and a confused window model, and is not
  the behavior the product promises.

---

## 4. Open item to verify when the patch is applied

- Confirm the merged manifest is accepted by the linker with no duplicate-resource warning
  (`LNK` / `mt.exe`). *(To be checked once the patch exists — not yet observed.)*
- Confirm elevation still happens with `PerMonitorV2` DPI scaling intact under the RDP /
  software-rendered configuration already tracked in `docs/mvp-ui-spec.md` §7, item 1.

---

## 5. Build-environment note: proxy, revocation, and the `cargo fetch` stall

This section records two *separate* problems that were initially mistaken for one. Only the
second one explains the `cargo fetch` hang; the first is real but incidental.

### 5.1 Incidental: schannel certificate-revocation check through the proxy

**Symptom.** A direct TLS probe against the network fails before any HTTP is exchanged:

```
curl.exe -sS -o NUL --max-time 25 https://github.com/zed-industries/gpui
# curl: (35) schannel: next InitializeSecurityContext failed:
#   CRYPT_E_NO_REVOCATION_CHECK (0x80092012)
```

**Cause.** Windows `schannel` performs a certificate-revocation check. Through this
corporate proxy (`http://proxy.xfusion.com:8080`) the CRL/OCSP endpoint is unreachable, so
the TLS handshake never completes. Cargo's own HTTP client (`libcurl` + `schannel`) and
**git's** transport are two separate stacks and each must be told to skip the check.

**Mitigation (kept, because it genuinely helps git/`curl`):**

1. Cargo's HTTP client — in `%CARGO_HOME%\config.toml`:
   ```toml
   [http]
   check-revoke = false
   ```
2. Git's transport — global git config:
   ```
   git config --global http.schannelCheckRevoke false
   ```

Because `git-fetch-with-cli = true` is set, cargo shells out to `git` for git dependencies,
so (2) is the one that matters for a git dependency such as GPUI. Keep both.

### 5.2 Root cause of the `cargo fetch` hang: a pinned release channel, not the network

**Symptom.** `cargo fetch` (and every `cargo`/`rustc` invocation in the project) stalled
indefinitely, emitting `downloading 6 components…` with no progress. This was **not** a
network-stack problem — the network worked (git/`curl` with 5.1 applied went through fine).

**Cause.** `rust-toolchain.toml` pinned an explicit release channel plus component/target
lists:

```toml
# WRONG — remove this shape
[toolchain]
channel = "1.100.1"
components = [ ... ]
targets = [ ... ]
profile = "minimal"
```

rustup treats a pinned *release* channel with components/targets as a channel that must be
re-synchronised online on **every** invocation — it re-downloads and re-verifies those
components each time. That toolchain had previously been interrupted mid-install
(`rustc.exe` was missing / "partially installed"), so each cargo run tried to repair it by
fetching 6 components, which stalled at the proxy.

**Fix.** Pin the *named* channel `stable` and drop the component/target/profile lists:

```toml
[toolchain]
channel = "stable"
```

On this machine `stable` and `1.100.1` are the **same build** (commit `20ddd0171`,
2025-11-25), so there is no functional loss. After the change, `rustc --version` inside the
project returns in ~0.2 s. *(Grade A — observed directly this session.)*

**Rule going forward.** Do **not** run `rustup update` or `rustup toolchain install 1.100.1`
— either would re-enter the online channel sync. `stable` is resolved to a locally
installed, complete toolchain and stays offline.


