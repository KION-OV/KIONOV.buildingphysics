# Lizenzen und Datenquellen

## KIONOV

Copyright © 2026 KIONOV. Für den eigenen Code, die eigene Dokumentation und die eigenen synthetischen Beispiele dieses Projekts gilt die [GNU Affero General Public License, Version 3](LICENSE) (`AGPL-3.0-only`). Das schließt die Desktop-App, Solver 64, das Rechenblatt und die Werkzeuge zum Erstellen der Programme ein.

Die mitgelieferte [3D-Ansicht](Buildingphysics-Rust/module/ansicht3d) steht ebenfalls unter [AGPL-3.0-only](Buildingphysics-Rust/module/ansicht3d/LICENSE). Die ausgelieferten Programme enthalten denselben vollständigen Lizenztext unter `LICENSE`.

Die gemeinsame Bibliothek unter [Bibliothek](Bibliothek) einschließlich des eigenen Beispielkatalogs steht unter der [Apache License 2.0](Bibliothek/LICENSE). Sie kann unabhängig von der Desktop-App verwendet werden.

Für fremde Bestandteile, auch für in Beispiele übernommene Daten, gelten die nachstehenden Bedingungen. Die enthaltenen Lizenztexte sind maßgeblich. Das Programm wird ohne Gewähr im Umfang der anwendbaren Lizenzen bereitgestellt.

## Software und Inhalte Dritter

Die folgenden Bestandteile behalten ihre jeweiligen Bedingungen. Die Links führen zu den Quellen und zu den vollständigen Lizenztexten. Produkt- und Organisationsnamen dienen zur eindeutigen Bezeichnung. Die Nennung bedeutet keine Freigabe oder Empfehlung durch die genannten Stellen.

### Eingebettete Material- und Referenzdaten

- [OpenHAM](https://github.com/ghorwin/OpenHAM/tree/fd0c49cd5512c82b906ee93c4faa44025e7858c7) · [GNU GPL Version 3](Buildingphysics-Rust/Solver64/fixtures/OpenHAM-LICENSE.txt). Die drei Materialdateien in [Solver64/materials](Buildingphysics-Rust/Solver64/materials) stammen aus [steady_state/materials](https://github.com/ghorwin/OpenHAM/tree/fd0c49cd5512c82b906ee93c4faa44025e7858c7/data/examples/steady_state/materials). Die beiden `MoistField_*.out` in [Solver64/fixtures](Buildingphysics-Rust/Solver64/fixtures) stammen aus den [Referenzergebnissen zu EN 15026](https://github.com/ghorwin/OpenHAM/tree/fd0c49cd5512c82b906ee93c4faa44025e7858c7/data/validation/EN15026/reference_results). Bei einheitlichen Zeilenenden stimmen alle fünf Dateien mit diesem Quellstand überein. [Materialdaten.json](Buildingphysics-Rust/fixtures/Materialdaten.json) und Materialeinträge in Beispielen enthalten umgerechnete Kennwerte.
- Antti Mikkonen und Juha Vinha, Tampere University, 2025 · [Datensatz zu Holzrahmenwänden und Materialien](https://doi.org/10.5281/zenodo.17778563) · [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Auszüge, umgerechnete Kennlinien und Annahmen für zehn Produkte sind im [Materialkatalog](Buildingphysics-Rust/fixtures/Tampere/README.md) dokumentiert.
- Dang, Janssen und Roels, KU Leuven · [Versuchsdaten zur hygrothermischen Modellprüfung](https://doi.org/10.5281/zenodo.10998834) · [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Für die vier Aufbauten in `wa*-ku-leuven.json` wurden Eingaben ausgewählt und in das Solverformat übertragen. Schätzwerte und Anpassungen sind im Modell dokumentiert.
- Das [Wetterbeispiel Bozen](Buildingphysics-Rust/fixtures/Bozen-24h.csv) enthält einen für den Import aufbereiteten Ausschnitt des 5. Dezember 2020 aus einer lokalen ERA5-Reanalyse. Grundlage sind [ERA5-Stundendaten des Copernicus Climate Change Service, ECMWF](https://doi.org/10.24381/cds.adbb2d47) · [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Die EU und das ECMWF tragen keine Verantwortung für die Nutzung der Daten. Die vollständigen Wetterarchive sind nicht enthalten.
- [Produkte.json](Buildingphysics-Rust/fixtures/Produkte.json) nennt einzelne technische Beispielwerte mit Verweisen auf die jeweiligen Produktunterlagen. Rechte an Herstellerunterlagen und Bezeichnungen verbleiben bei den jeweiligen Inhabern.

### Akustische Referenzen im Quellcode

Die [Validierungsdaten](Buildingphysics-Rust/Validierung/README.md) im Quellbaum enthalten die CSV-Auszüge für die Tests. Die fünf ursprünglichen Arbeitsmappen kannst du bei Zenodo beziehen. Sie sind von der öffentlichen Ausgabe ausgenommen.

- David Caballol, María Ángeles Navacerrada, Daniel de la Prida, Alexander Díaz-Chyla und Antonio Pedrero, 2026 · [Fenster-Schalldämmung im Labor](https://doi.org/10.5281/zenodo.18846230) · [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Aus zwei Arbeitsmappen abgeleitete CSV-Werte.
- Martin Zerwas und Selin Kayku, 2026 · [Raumakustische Messungen in der Nikolauskapelle des Aachener Doms](https://doi.org/10.5281/zenodo.23312556) · [CC BY 4.0 und Quellenhinweis](Buildingphysics-Rust/Validierung/Zenodo-23312556/LICENSE.txt). Auswahl unveränderter Messdateien und extrahierte Vergleichswerte.

### Oberfläche und Schriften

| Bestandteil | Herkunft und Lizenz |
| --- | --- |
| Inter | The Inter Project Authors · [SIL Open Font License 1.1](Buildingphysics-Rust/assets/Inter-Lizenz.txt) |
| Montserrat | The Montserrat.Git Project Authors · [SIL Open Font License 1.1](Buildingphysics-Rust/assets/Montserrat-Lizenz.txt) |
| Lucide und die enthaltenen Feather-Symbole | Lucide Icons and Contributors und Cole Bemis · [ISC und MIT](Buildingphysics-Rust/assets/Lucide-Lizenz.txt) |
| Standardschriften von egui | Hack, Ubuntu, Noto Emoji und emoji-icon-font · [Dateien und Lizenztexte der eingebundenen Version](https://github.com/emilk/egui/tree/1669e52a7ccfc3489c1b0999b9ed48894a0b3887/crates/epaint_default_fonts/fonts) |

### Rust und Abhängigkeiten

Cargo hält die ausgewählten Versionen in den Lockfiles der [Windows-App](Buildingphysics-Rust/Cargo.lock), des [portablen Linux-Programms](Buildingphysics-Rust/Linux/Portable/Cargo.lock), des [Linux-Desktops](Buildingphysics-Rust/Linux/Cargo.lock) und des [Solvers](Buildingphysics-Rust/Solver64/Cargo.lock) fest. Die öffentlichen Programmpakete enthalten `Licenses/Cargo.txt` mit Paketnamen, Versionen, Lizenzhinweisen und Prüfsummen sowie `Licenses/Rust.html` für die Rust-Standardbibliothek. Die eingebettete SQLite-Implementierung stammt aus [SQLite](https://www.sqlite.org/copyright.html).

Einzelne Pakete verweisen auf eine Lizenz im übergeordneten Projekt. Für diese Fälle enthält der [Release-Ordner](Buildingphysics-Rust/release/third-party) die passenden Texte aus folgenden Quellständen.

| Komponenten | Original |
| --- | --- |
| alloc-stdlib 0.2.4 | [Lizenztext](https://github.com/dropbox/rust-alloc-no-stdlib/blob/ae42d22078b98549e987d2f03d12df7b984fde47/LICENSE) |
| clipboard-win 5.5.0 | [Lizenztext](https://github.com/DoumanAsh/clipboard-win/blob/a71229f8eab05000491982a0e6b4b3e66b3e0c6c/LICENSE) |
| codespan-reporting 0.11.1 | [Lizenztext](https://github.com/brendanzab/codespan/blob/fd389a13f5bb6d625b71e2e4694b26e127f393f9/LICENSE) |
| egui, egui-wgpu und zugehörige Crates 0.31.1 | [Lizenztext](https://github.com/emilk/egui/blob/1669e52a7ccfc3489c1b0999b9ed48894a0b3887/LICENSE-MIT) |
| gpu-alloc 0.6.2 und gpu-alloc-types 0.3.1 | [Hinweis](https://github.com/zakarumych/gpu-alloc/blob/61020bdcb4eb04fca6bbf748aeb9570e859236e0/COPYING) · [MIT](https://github.com/zakarumych/gpu-alloc/blob/61020bdcb4eb04fca6bbf748aeb9570e859236e0/license/MIT) · [Types](https://github.com/zakarumych/gpu-alloc/blob/7ddd1fe576fcfc503347eb97e476a47581479f22/license/MIT) |
| gpu-descriptor 0.3.2 und gpu-descriptor-types 0.2.0 | [Hinweis](https://github.com/zakarumych/gpu-descriptor/blob/bb28b4e55b742e0ea3e7a0968e7ee6287ba0e06a/COPYING) · [MIT](https://github.com/zakarumych/gpu-descriptor/blob/bb28b4e55b742e0ea3e7a0968e7ee6287ba0e06a/license/MIT) · [Types](https://github.com/zakarumych/gpu-descriptor/blob/9f2fb9546591322e7b77ee1e79385e01effd85e4/license/MIT) |
| hexf-parse 0.2.1 | [Lizenzangabe](https://github.com/lifthrasiir/hexf/blob/4225763d744183d720f575ae96d04161b4d08ea0/parse/Cargo.toml) · [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode.en) |
| naga 24.0.0 | [Lizenztext](https://github.com/gfx-rs/wgpu/blob/dc1e50e08cd4a5c8d6c3e8a180e93535d40bec4a/LICENSE.MIT) |
| spirv 0.3.0+sdk-1.3.268.0 | [Lizenztext](https://github.com/gfx-rs/rspirv/blob/e91a5debc10c395b36db7721dfff6326d697a1e2/LICENSE) |
| i_key_sort 0.12.0 | [Lizenztext](https://github.com/iShape-Rust/iKeySort/blob/688424e09b7758d04e62e350160d164c7384f54b/LICENSE) |
| i_overlay 9.3.0 | [Lizenztext](https://github.com/iShape-Rust/iOverlay/blob/5fc87dfa69706b65dadb3779c2a78cedd1ce762b/LICENSE-MIT) |
| profiling 1.0.18 | [Lizenztext](https://github.com/aclysma/profiling/blob/8271551172eb6fa4cba47369aedd93790c623df9/LICENSE-MIT) |
| gl_generator 0.14.0 und khronos_api 3.1.0 | [Lizenztext](https://github.com/brendanzab/gl-rs/blob/ea503e8d5fb6d73c6030e6191ce738cd3bf3433e/LICENSE) |

Für khronos_api 3.1.0 liegt derselbe [Apache-2.0-Lizenztext im zugehörigen Quellstand](https://github.com/brendanzab/gl-rs/blob/f150967b1c44ae888e6676f93f639ebc82771bdc/LICENSE) vor. Die GNU-Importbibliotheken von `winapi-x86_64-pc-windows-gnu` verwenden den Lizenzhinweis des gemeinsamen Projekts [winapi-rs](https://github.com/retep998/winapi-rs/tree/796a8e6c2971dc2ff1bcff166e6671284f9b5b6b).

### ProCasaClima und KIONOV.plan

KIONOV.buildingphysics ist eine unabhängige Entwicklung. ProCasaClima, die Arbeitsvorlage, die Datenbank der KlimaHaus-Agentur, die Excel-Makros und Microsoft Excel sind separate Produkte. Für die Verwendung gelten die [Bedingungen der KlimaHaus-Agentur](https://www.agenziacasaclima.it/it/certificazione-edifici/procasaclima-termini-di-licenza-1607.html) und die jeweiligen Produktlizenzen. Die öffentliche Ausgabe liefert eigene Rechenwege, Schnittstellen und synthetische Eingaben. KIONOV.plan, PlanReader und PlanWriter sind separate Programme. Die [Quellen des optionalen Adapters](Buildingphysics-Rust/Linux/PlanReader) benötigen für einen eigenen Build die entsprechenden KIONOV.plan-Quellen.
