# Desktop Defender

Gra w Rust działająca jako przezroczysta nakładka na pulpit Windows. Z trwałych portali wychodzą wirusy atakujące prawdziwe ikony pulpitu, a gracz walczy z nimi kliknięciami myszy.

## Ważne: działanie na plikach pulpitu

Gra zmienia stan prawdziwych plików i folderów znajdujących się na pulpicie:

- w trybie **Normal** element zniszczony przez wirusy otrzymuje atrybut ukryty i pozostaje ukryty po wyłączeniu gry;
- w trybie **Hard** zniszczony element trafia do Kosza Windows;
- plik tekstowy zawierający w nazwie `tower` oraz folder zaczynający się od `wall` trafiają do Kosza po przemianie w obiekt obronny;
- elementy z Kosza można przywrócić ręcznie, a ukryte odkryć we właściwościach pliku lub Eksploratorze.

Do testów najlepiej używać przygotowanych, nieistotnych plików. Gra ogranicza operacje do elementów wykrytych w katalogu pulpitu i nie usuwa ich trwale z pominięciem Kosza.

## Sterowanie

- lewy przycisk myszy — pojedynczy atak;
- kliknięcie zatrutego obiektu — usuwa część infekcji bez naprawiania uszkodzeń;
- kliknięcie portalu — uszkadza portal (jego zamknięcie wymaga 8 kliknięć);
- `R` — restart rozgrywki;
- `Esc` — otwiera potwierdzenie wyjścia z zadaniem mnożenia; poprawny wynik należy zatwierdzić Enterem.

## Obrona

- Każdy plik `.txt`, którego nazwa zawiera `tower`, zmienia się w automatycznie strzelającą wieżę.
- Każdy folder, którego nazwa zaczyna się od `wall`, zmienia się w wytrzymały mur.
- Wirusy maszerują najpierw do murów, następnie wież, ale atakują również pliki napotkane po drodze.
- Zielone wirusy mogą zatruwać pliki, wieże i mury.

## Przeciwnicy i przebieg gry

- portale pozostają otwarte do ręcznego zniszczenia i wypuszczają wirusa co 2 sekundy;
- nowy portal natychmiast wypuszcza pierwszego przeciwnika;
- boss pojawia się co 5 fal;
- po pokonaniu pierwszego bossa odblokowuje się bardzo rzadki wirus flashbang;
- zniszczenie flashbanga powoduje sekundowy biały błysk ekranu;
- pokonanie drugiego bossa kończy grę i tworzy na pulpicie ikonę zwycięstwa.

## Budowanie projektu

Gotowy plik znajduje się w katalogu głównym jako `Desktop Defender.exe`.

Do kompilacji wymagany jest Rust:

```powershell
cargo build --release
```

Plik wynikowy Cargo znajduje się w `target\release\desktop_defender.exe`. Projekt korzysta z Windows API i jest przeznaczony dla Windows 11.
