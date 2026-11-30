<p align="center">
  <img src="docs/logo.gif" alt="GTA Model Viewer" width="800">
</p>

# GTA Model Viewer

Fast native viewer and FiveM optimiser for GTA V resources. Runs on macOS, Linux and Windows.

![GTA Model Viewer](docs/screenshot.jpg)

Opens `.ydr` (drawables), `.yft` (fragments, vehicle wheels included), `.ydd` (drawable dictionaries) and `.ytd` (texture dictionaries).
Supports legacy and FiveM resources (RSC7). GTA V Enhanced (gen9) files are refused with a clear message.

## Download

Grab the installer for your platform from [Releases](https://github.com/rpatty-dev/gta-model-viewer/releases/latest):

| Platform | File |
|----------|------|
| macOS (Apple silicon + Intel) | `gta-model-viewer-<version>-macos.dmg` |
| Windows 10/11 x64 | `gta-model-viewer-<version>-windows-x64.msi` (or the portable `.zip`) |
| Debian / Ubuntu | `gta-model-viewer_<version>_amd64.deb` |
| Other Linux x64 | `gta-model-viewer-<version>-linux-x86_64.tar.gz`, then run `./install.sh` |

The builds are not code-signed. On macOS, right-click the app and choose Open the first time. On Windows, SmartScreen may warn: choose More info > Run anyway.

## Features

- In-game look: the pixel shader is a port of CodeWalker's BasicPS, which is derived from R*'s shader disassembly. It covers diffuse with a DiffuseSampler2 layer (liveries), normal maps with a reconstructed z, spec maps (xy squared . specMapIntMask x specularIntensityMult, gloss = spec.a x specularFalloffMult), specularFresnel, vertex-colour ambient occlusion, emissive shaders and rage render buckets (opaque, cutout, decal, alpha).
- Vehicle paint layers come from each material's `matDiffuseColor` (Primary, Secondary, Pearlescent, Wheel, Interior trim, Dashboard), coloured from the GTA carcols palette (159 colours, with Metallic, Matte, Metal and Chrome finishes). Livery and sign textures blend over the paint by alpha.
- Shared texture library: right-click a `.ytd` such as `vehshare.ytd` and choose "Use as shared textures". It then loads on every start, so tyres, glass and generic vehicle textures resolve for every car. A model's own textures still win when names clash.
- All LODs (High, Med, Low, VLow), plus turntable, wireframe, grid, contact shadow and a damped orbit camera.
- Texture browser with zoom, pan and format details (DXT1/3/5, ATI1/2, BC7, A8R8G8B8, A1R5G5B5, A8, L8).
- Parsing and texture decoding run off the UI thread, and textures decode in parallel.

## Optimise for FiveM

**Optimise** writes smaller copies of every open file to a folder you choose. The originals are never overwritten.

- Textures larger than the limit you pick (512, 1024 or 2048) drop their largest mip levels. Nothing is re-encoded, so the mips you keep are the author's originals.
- Livery and sign textures can stay at full resolution. This option is on by default.
- Geometry is never changed. Graphics memory is repacked with CodeWalker's page layout, and system memory stays byte-identical apart from the size fields and pointers.
- The optimiser refuses any file that holds a graphics reference it does not recognise.
- Every output is parsed again before it is written. Geometry must match the original bit for bit, and every texture must decode at the expected size.

## Keyboard

| Key | Action |
|-----|--------|
| `F` | Reset view |
| `T` / `Space` | Turntable |
| `W` | Wireframe |
| `G` | Grid |
| `1`-`4` | LOD |

Mouse: drag to orbit. Right-drag, middle-drag or Shift-drag to pan. Scroll or pinch to zoom. Double-click to reset.

## Build from source

```sh
cargo build --release
./target/release/gta-model-viewer [files...]
./target/release/gta-model-viewer --info file.yft   # print what the parser sees
./bundle-macos.sh --dmg                             # macOS app bundle + disk image
```

Linux needs `libxkbcommon-dev libgl1-mesa-dev libwayland-dev`.

Release artifacts:

- macOS: `TARGET=universal ./bundle-macos.sh --dmg`
- Linux and Windows from macOS or Linux: `packaging/cross-build.sh`. It needs zig, cargo-zigbuild, cargo-deb, mingw-w64 and msitools.

Pushing a `v*` tag makes CI build all of them.

## Credits

Binary layouts follow [CodeWalker](https://github.com/dexyfex/CodeWalker). Shader parameter semantics follow [Sollumz](https://github.com/Sollumz/Sollumz). Paint names and indices come from the [FiveM docs](https://docs.fivem.net/docs/game-references/vehicle-references/vehicle-colors/). The RGB values were sampled from in-game swatches, so they are close approximations.

Not affiliated with Rockstar Games or Take-Two Interactive. No game assets are included.

MIT licensed. Built by [Percy](https://percyweb.space).
