# Tampere · Materialdaten für Rechentests

Antti Mikkonen und Juha Vinha, Tampere University, Building Physics Research Group, 2025. [Datensatz 1.0.0](https://doi.org/10.5281/zenodo.17778563) · [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

Die Daten wurden im Materiallabor von Hygro3D für Solver 64 umgerechnet. KIONOV übernimmt zehn mittlere Kennlinien, kennzeichnet jede Quelle mit Produktcode und Prüfsumme und stellt sie in einem gemeinsamen Katalog bereit. Die SHA-256-Werte beziehen sich auf die einzelnen Eingabedateien des Materiallabors. Speicherfunktionen sind fest. Porosität und Wärmekapazität können Schätzwerte sein. Bei Mineralwolle ist der Flüssigtransport im Datensatz null. Für projektbezogene Nachweise müssen die Produkte, Dicken und Kennwerte geprüft werden.

Die Wandkombinationen aus Ziegel und 60 mm Testschicht dienen nur dem Importtest. Für den Ziegel gilt die [OpenHAM-Lizenz](../../Solver64/fixtures/OpenHAM-LICENSE.txt).

Dati di laboratorio convertiti da Hygro3D, con curve medie fisse. La porosità e il calore specifico possono essere stimati. Il trasporto liquido delle lane minerali è impostato a zero. Le pareti di prova con 60 mm di materiale sono sintetiche. Verificare i prodotti e gli spessori effettivi.

| ID | Produkt | Hersteller | SHA-256 |
| --- | --- | --- | --- |
| A2 | Runkoleijona 25 mm | Suomen Kuitulevy Oy | aadbdb5c59bd514b4d8156f3a1e59ba5a274dbb31bf0e88e990da4759960cfab |
| A3 | Isover RKL, 30 mm | Saint-Gobain Isover Oy | 3cdc0161d8e72a61c8690035762284349971f90a398abd8516404bcd82365f5a |
| A4 | Isover RKL-EJ, 25 mm | Saint-Gobain Isover Oy | 09ee319d7a63ca66e0333c1362914ba1cc2abc5d3c53dd2c904eaf90508ce3d8 |
| A5 | Runkolevy TSL, 30 mm | Paroc Oy | 243d28dfe2ac00f5b98442b577ddb7a5b466df4b6b997010ceca980b5de58c90 |
| A6 | Isorunkolevy IRL, 30 mm | Paroc Oy | dc81ea2cd8020b9ceacd95472f821196ea45d872109f2282ff4649c008f04a0d |
| D2 | Isolevy IL, 50 mm | Paroc Oy | eb1ba50453fd34c2c154452b8f47266953ab7312507e2674713531e62acaa609 |
| D3 | Vital, 50 mm | Aislo Oy | 1d0c855687e42f66da0a7cb0eb1a55249faaa1fb36b259395a4e76555b7358ef |
| D5 | Flaxlin T3 , 50 mm | Flaxlin Oy | 335a667e4d94646786adeba1a7fdba79700d11061f98e974c82c4f6f023dec6b |
| D6 | Sawdust, 50 mm (180 kg/m3) | Koskisen Oy | 0ee50cf93687e5369cc2b18b0276db462fd56ba24d35e0724b53d89fdf471679 |
| D7 | Wood shavings, 50 mm (140 kg/m3) | Koskisen Oy | f48339f114446c38d65920499c883f6fcf19e9a7f55333c0b7cafd35b70509b8 |

## Alpha 12

Pfade.json enthält für dieselben zehn Produkte je zwei weitere feste Kurven aus dem Materiallabor für Aufnahme und Abgabe. ADS und DES sind getrennte Rechenvarianten. Der Solver wechselt im Lauf nicht automatisch zwischen ihnen. Die 20 Katalogaufbauten sind Testkombinationen. BP12-A3 modelliert eine durchgehende 150-mm-Schicht mit den Daten der 30-mm-Probe A3. Fugen, Befestigungen und die Eignung für diese Dicke sind ungeprüft.

Per ciascuno dei dieci prodotti, ADS e DES sono due curve fisse di adsorbimento e desorbimento. Non è prevista la commutazione durante il calcolo. I 20 assemblaggi sono esempi. BP12-A3 usa i dati del campione A3 da 30 mm per uno strato continuo da 150 mm senza verifica dei giunti, dei fissaggi o dello spessore.
