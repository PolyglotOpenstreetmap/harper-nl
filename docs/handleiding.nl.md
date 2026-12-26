# Harper met Nederlands: installeren en gebruiken

Harper controleert spelling en grammatica volledig op uw eigen computer en stuurt uw tekst nergens naartoe. Officieel
kent Harper alleen Engels. Deze module voegt Nederlands toe. De woorden komen van
[Stichting OpenTaal](https://www.opentaal.org), de Nederlandse regels staan in dit project.

Dit is een onofficiële, vroege versie. OpenTaal en Harper hebben haar niet gekeurd.

## Wat controleert de module?

- **Spelling**, met de woordenlijst van OpenTaal. Samenstellingen die niet in de lijst staan
  (*kinderopvangtoeslagaffaire*) worden herkend als ze volgens de regels van OpenTaal zijn gebouwd.
- **Werkwoordsvormen**: *ik wordt*, *hij word*, *wordt jij*, *is gebeurt*.
- **Grammatica**: *groter als*, *hetzelfde dan*, *de huisje*, *hun hebben*.
- **Vaste uitdrukkingen**: *ten alle tijden*, *te aanzien van*, *van te voren*, *te plaatse*, *dure kosten* en andere.
- **Spaties en hoofdletters**: dubbele woorden, spaties bij leestekens en eenheden, een kleine letter aan het begin van
  een zin.

Elke regel is apart uit te zetten.

De module vindt lang niet alle fouten. Ze is voorzichtig: ze meldt liever niets dan iets wat goed is.

## Wat hebt u nodig?

1. `harper-nl.wasm`, van de pagina Releases van dit project.
2. Een Harper die taalmodules kan laden. De gewone Harper kan dat nog niet. Programma's die het wel kunnen
   (`harper-ls` voor editors en `harper-cli` voor de opdrachtregel, voor Linux en Windows) staan bij de
   [releases van harper-sk](https://github.com/sk-spell/harper-sk/releases), onder een naam die met `tools-v` begint.
   Ze bevatten zelf geen Slowaaks en werken met elke taalmodule. U kunt ze ook zelf bouwen uit
   [Dronakurl/harper](https://github.com/Dronakurl/harper/tree/feature/language-plugins).

Kant-en-klare uitbreidingen voor Firefox, Thunderbird en Chrome met Nederlands zijn er nog niet.

## Installeren

Pak `harper-cli` en `harper-ls` uit in een map die in uw PATH staat, en installeer de module:

    harper-cli plugin install harper-nl.wasm
    harper-cli plugin list

De tweede opdracht noemt `nl Nederlands`. Een bestand controleren:

    harper-cli lint --language nl tekst.txt

## Editors

Elke editor die met een taalserver kan werken, kan `harper-ls` gebruiken. `harper-ls` herkent de taal van een document
van tien woorden of meer. Kortere teksten controleert het in de taal van `fallbackLanguage`, en dat is Engels tenzij u
`nl` instelt:

    { "harper-ls": { "language": "auto", "fallbackLanguage": "nl" } }

Voor Kate hoort dat onder Instellingen, Kate instellen, LSP-client, Serverinstellingen van gebruiker, bij `"settings"`
van de server `harper-ls` (opdracht `["harper-ls", "--stdio"]`).

## Verwijderen

    harper-cli plugin remove nl

## Fouten en wensen

- Een woord ontbreekt of is fout gespeld in de lijst: meld het bij
  [OpenTaal](https://github.com/OpenTaal/opentaal-wordlist/issues), want daar wordt de lijst bijgehouden.
- Een goede zin wordt afgekeurd, een regel ontbreekt of iets werkt niet: meld het bij dit project. Zet de hele zin erbij.
