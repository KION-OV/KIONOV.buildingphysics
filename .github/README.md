# KIONOV.buildingphysics

How much heat escapes around a window if you change the way it sits in the wall? Use KIONOV.buildingphysics to compare two versions of the same building. Keep the original as variant A, change one detail in variant B and trace the difference in heat loss, moisture and energy demand.

[Download for Windows or Linux](https://kionov.com/en/buildingphysics/) · [Releases and checksums](https://github.com/KION-OV/KIONOV.buildingphysics/releases) · [Deutsch](../Buildingphysics-Rust/README.md) · [Italiano](../Buildingphysics-Rust/Leggimi.md)

![A selected window and the two design variants in the sample building](../Buildingphysics-Rust/Einblick/01-Gebaeude.png)

## Try a comparison

Calculations run locally. The desktop interface is available in German and Italian. Open the included `Bauteile.kionovbp` study to explore the examples.

| Question | Where to start |
| --- | --- |
| How does a different wall build-up affect moisture? | [Materials and layers](../Bibliothek/Bibliothek.md) · [Glaser diagram](../Buildingphysics-Rust/Glaserdiagramm.md) |
| What changes at the window reveal or balcony edge? | [Thermal bridges](../Buildingphysics-Rust/Anschluesse.md) · [Moisture at junctions](../Buildingphysics-Rust/Anschlussfeuchte.md) |
| How do heat and moisture move through the assembly? | [Hygrothermal solver](../Buildingphysics-Rust/Hygro3D.md) · [Convergence checks](../Buildingphysics-Rust/Konvergenz.md) |
| Which assumptions drive the annual energy results? | [Methods and limitations](../Buildingphysics-Rust/Verfahren.md) · [Validation data](../Buildingphysics-Rust/Validierung/README.md) |

## Work with a PLAN model

[Compare the source model and the analysis model in 3D](../Buildingphysics-Rust/Ansicht3D.md). Check how rooms, openings and envelope surfaces correspond before changing a design variant. Save the study as a `.kionovbp` file to keep the alternatives together.

For the [KlimaHaus workflow](../Buildingphysics-Rust/KlimaHaus.md), add `--klimahaus --kh-residential-example` to either launch command below. A full comparison with ProCasaClima 1.3.7 requires your own licensed workbook. The official export requires Windows and Excel. PDF and DXF export are also available on Linux. The examples are for technical review. The KlimaHaus Agency makes certification decisions.

## Build from source

Install Git, [stable Rust with Cargo](https://rustup.rs/) and a C compiler for SQLite. Clone the whole repository so the application can find the shared component library.

```sh
git clone https://github.com/KION-OV/KIONOV.buildingphysics.git
cd KIONOV.buildingphysics/Buildingphysics-Rust
```

**Windows** with a native toolchain such as MinGW-w64

```powershell
cargo run --release --locked --bin kionov-buildingphysics -- Beispiel/Bauteile.kionovbp --de
```

**Linux** with an active X11 or XWayland session

```sh
cargo run --manifest-path Linux/Portable/Cargo.toml --release --locked -- Beispiel/Bauteile.kionovbp --de
```

Replace `--de` with `--it` for Italian. The first build downloads the locked dependencies and builds the embedded solver.

## Contribute

When you [report a calculation issue](https://github.com/KION-OV/KIONOV.buildingphysics/issues), include the version, a small synthetic example, the expected result and the result you obtained. Keep client projects and licensed workbooks private.

[Full project guide in German](../README.md) · [Contributing](../CONTRIBUTING.md) · [Architecture](../Buildingphysics-Rust/Architektur.md) · [Changelog](../CHANGELOG.md) · [Security](../SECURITY.md)

## License

The application, solver and calculation engine use [AGPL-3.0-only](../LICENSE). The shared component library uses [Apache-2.0](../Bibliothek/LICENSE). See [third-party notices](../THIRD_PARTY_NOTICES.md) for software, data, fonts and icons.
