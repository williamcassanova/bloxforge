<p align="center"><img src="docs/images/banner.svg" alt="BLOXFORGE" width="100%"></p>

<p align="center">
  <a href="https://github.com/williamcassanova/bloxforge/actions"><img alt="CI" src="https://github.com/williamcassanova/bloxforge/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/williamcassanova/bloxforge/releases"><img alt="Release" src="https://img.shields.io/github/v/release/williamcassanova/bloxforge"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-blue.svg"></a>
  <img alt="Platform" src="https://img.shields.io/badge/platform-Termux%20ARM64-orange">
</p>

**Create Roblox places, generate textured 3D assets, render previews and test gameplay from the command line — on an Android phone.** Built with Rust for developers and coding agents.

[Website](https://williamcassanova.github.io/bloxforge/) · [Download](https://github.com/williamcassanova/bloxforge/releases/latest) · [Quick start](#quick-start) · [Agent guide](sdk/AGENTS.md) · [Contribute](CONTRIBUTING.md)

BLOXFORGE is an independent offline SDK, not Roblox Studio or a complete Roblox game engine.

## Real render previews

<p align="center"><img src="docs/images/landscape.png" alt="CPU-rendered landscape with buildings and terrain" width="95%"></p>
<table><tr><td><img src="docs/images/cottage.png" alt="Procedurally generated cottage"></td><td><img src="docs/images/shop.png" alt="Procedurally generated shop"></td></tr><tr><td>Native Rust cottage generator</td><td>Native Rust shop generator</td></tr></table>

These are actual BLOXFORGE CPU-rendered previews from Termux, not Roblox screenshots or concept art. The landscape includes existing test assets; the cottage and shop are procedural GLB outputs.

## Install (ARM64 Termux)

Download the prebuilt archive from [v1.0.0 releases](https://github.com/williamcassanova/bloxforge/releases/tag/v1.0.0), or review and run the installer:

```sh
curl -fLO https://raw.githubusercontent.com/williamcassanova/bloxforge/main/scripts/install.sh
sh install.sh
export PATH="$HOME/.local/bin:$PATH"
bloxforge --version
```

The installer checks the archive checksum and refuses to overwrite an existing installation. Luau testing still requires separately configured Lune and Ubuntu proot (see below).

## Capabilities

| Module | What works |
| --- | --- |
| Place I/O | Native RBXLX/RBXL reading and writing through rbx-dom |
| Scene authoring | Hierarchy, properties, models, scripts, transactional batch edits |
| Assets | 13 procedural GLB generators, UVs and embedded PNG textures |
| Rendering | CPU rasterizer, GGX shading, texture maps, shadows, tone mapping |
| World | Heightfield preview and runtime Luau terrain generation |
| Characters | Basic R6-style rigs, idle/walk keyframes, pose preview |
| Physics | Moving AABB versus static AABB simulation |
| UI | Basic HUD authoring and SVG preview |
| Testing | Luau syntax checks, trusted standalone tests, limited Roblox API mock |
| Releases | Local immutable snapshots, checksums, restore and dry-run publish plans |
| AI SDK | Project workflow, AGENTS.md, JSON command schema |

## Build on Android (Termux)

Install current Termux from a trusted distribution. In Termux:

```sh
pkg install git rust clang binutils proot-distro
git clone https://github.com/williamcassanova/bloxforge.git
cd bloxforge
cargo build --locked
```

If the LLVM linker crashes, the following build was tested on ARM64 Termux:

```sh
CARGO_BUILD_JOBS=2 cargo rustc --locked -- -C link-arg=-fuse-ld=bfd
mkdir -p "$HOME/.local/bin"
cp target/debug/bloxforge "$HOME/.local/bin/"
export PATH="$HOME/.local/bin:$PATH"
bloxforge --version
```

The native core, GLB generator and preview renderer do not need Blender or Lune. Luau validation, project builds with syntax checks and runtime testing require Ubuntu proot and a compatible Linux Lune executable.

```sh
proot-distro install ubuntu
mkdir -p "$HOME/bloxforge/tools"
# Obtain the compatible Linux ARM64 executable from the official Lune releases:
# https://github.com/lune-org/lune/releases
# Save the extracted executable as ~/bloxforge/tools/lune.
chmod +x "$HOME/bloxforge/tools/lune"
# Alternatively configure an existing binary:
export BLOXFORGE_LUNE="$HOME/bloxforge/tools/lune"
```

The current Luau integration uses Termux's proot-distro Ubuntu environment and expects the executable to be named lune. Other environments have not been validated.

## Quick start

```sh
bloxforge project new demo --name Demo
bloxforge -p demo/place.rbxlx tree
bloxforge -p demo/place.rbxlx add-part Workspace Platform --pos=0,3,0 --size=8,1,8
bloxforge asset generate cottage demo/assets/cottage.glb --seed 42
bloxforge mesh render demo/assets/cottage.glb --output demo/previews/cottage.png --aa 2
bloxforge project build demo
bloxforge schema
bloxforge agent-guide
```

The generated cottage is a local GLB, not an uploaded Roblox asset. To use a real mesh in a place, upload it through supported Roblox tooling and bind an authorized model asset ID with the scene commands.

## Testing

```sh
bloxforge runtime-test examples/runtime-test.luau
bloxforge project new farm
bloxforge -p farm/place.rbxlx script ReplicatedStorage Economy examples/economy.luau --class ModuleScript
bloxforge -p farm/place.rbxlx script ServerScriptService FarmServer examples/farm-server.luau
cp examples/farm-test.luau farm/tests/main.luau
bloxforge project check farm
bloxforge project build farm
```

Execute trusted Luau only: the mock is not a security sandbox. It does not implement Roblox's full API, networking, physics, rendering or persistent DataStore. A passing local test does not guarantee Roblox compatibility.

## For coding agents

Read [sdk/AGENTS.md](sdk/AGENTS.md), run `bloxforge --help` and inspect `bloxforge schema`. Use isolated project directories, inspect assets and rendered previews, and validate before building. Do not use invented asset IDs or automatically publish a user's work.

## Limitations

- Preview is orthographic CPU rendering; place previews use geometry proxies and exclude runtime terrain and dynamically loaded models.
- GLB support is limited to static meshes with baked transforms, opaque materials and embedded PNG maps.
- Physics, UI, rigs and animation are foundational approximations.
- No direct cloud publishing or asset upload; release plans are dry-run descriptions.
- Roblox Studio or Roblox itself is necessary for authoritative playtesting.
- Tested on ARM64 Termux; Linux CI checks the Rust build and offline asset pipeline only.

## License

MIT. See [LICENSE](LICENSE). Third-party dependencies retain their own licenses.

BLOXFORGE is an independent project and is not affiliated with or endorsed by Roblox Corporation.
