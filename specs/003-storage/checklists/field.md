# Field Checklist: Storage

**Purpose**: what only a real medium confirms. The code does each of these, and the tests show it on a
simulated medium that loses power; a real card pulled from its power has the last word. This list is
not a gate: `/speckit-implement` leaves it out of its count of open boxes.
**Feature**: [spec.md](../spec.md)

## Power loss

- [ ] CHK001 FR-006 — On a Raspberry Pi with an SD card, a program stores numbered batches in a loop through the on-disk storage, printing each number once `store` returned; the power is pulled at random, twenty times; after each, the file opens, every printed batch is there, and no batch is half there
