# RFC 0678. Ships do not sail over land

Status: accepted
Date: 2026-12-28
Design sections: 5.3; geo SPEC (Data)
Release: 1.0, P8 (#222)
Research: none of its own; measured below

## Summary

ADR 0007 joins neighbouring cells of open water, about 110 km apart, and tags the cells near a chokepoint so that a shock can close it. Where land is narrower than that, two cells on either side of it are neighbours, and ships sail over it. They do so at Panama and at the Kra isthmus of Thailand. Measured on the graph of the CI pack, which has the sea grid of the full one:

| Passage | Way measured | Before, km | As it closes |
|---|---|---|---|
| Suez, Turkish Straits, Gibraltar, Danish Straits, Hormuz, Bab-el-Mandeb | | | works |
| Panama Canal | Colombia's two coasts | 948, over land, no canal fee | nothing changes |
| Strait of Malacca | Andaman Sea to the South China Sea | 1,821, over Thailand | nothing changes |
| Singapore Strait | Penang to the South China Sea | 1,816, over Thailand | nothing changes |
| Strait of Dover | Channel to the North Sea | 665 | nothing changes: no edge has its tag |

From Aden to Hong Kong the graph has 8,154 km. The way through the Strait of Malacca is about 8,970. Every ship between Europe or the Gulf and East Asia takes that shortcut.

## Decisions

### D1. What keeps ships off land, and what closes a passage?

Options:

- A. Lines in `chokepoints.toml`. A sea edge that crosses an isthmus (Central America from Nicaragua to Colombia, the Malay Peninsula) is dropped. A sea edge that crosses the gate of a strait, a line from shore to shore, carries its tag, in place of every edge within a radius. The Strait of Malacca, which the grid does not see once Thailand is land again, gets a link, as Gibraltar has.
- B. Drop every edge that crosses land for more than some length. It needs a length for every coast: too short and it cuts the Danish Straits, too long and Panama stays.
- C. A finer grid. Resolution 4 has seven times the cells, and the Kra isthmus is 44 km wide, about as far as its cells are apart.

Recommendation: A. A gate also gives a strait one tagged edge on every way through it. Within a radius there were none at Dover and Singapore, and up to four in a row elsewhere.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1218

## Results

On the sea edges of the CI pack with the lines of D1:

| Passage | Open, km | Closed, km |
|---|---|---|
| Suez Canal | 1,517 | 23,083 |
| Panama Canal | 1,024 | 20,263 |
| Turkish Straits | 929 | no way |
| Strait of Gibraltar | 787 | 23,942 |
| Danish Straits | 973 | no way |
| Strait of Dover | 665 | 2,044 |
| Strait of Hormuz | 1,063 | no way |
| Bab-el-Mandeb | 1,475 | 23,242 |
| Strait of Malacca | 2,015 | 3,783 |
| Singapore Strait | 1,355 | 3,916 |

Four edges go, and no part of the sea is cut off from the rest. Aden to Hong Kong is 8,969 km.

## Migration

The change is in the pack, so it comes with the next build of each: the full one of 2000 (#1529) and the CI pack. Trade costs between Europe and Asia rise with the distance, and the calibration follows. Until then the packs keep their old edges, and no result moves.
