# How a ship of Cloud Pirates is assembled

Status: **verified** on the clients listed below (the reader walks the records of the resource
database from a vessel to its sounds and every count, name and slot position it prints is read
from the data; the numbers of the table are its output). Reader: `adv_core::vessel` on top of
`adv_core::dbgraph`, command `adv vessel`. The database itself is [bin-db.md](bin-db.md); the
sound project is [fev-045.md](fev-045.md); the effects are [particles.md](particles.md).

A ship is not one model. The database holds a tree of records; the models, clips, textures, effects
and sound projects are separate resources the tree names.

```
VesselResource
└─ DefaultEquipment
   └─ VesselItem (one per equipment slot)
      └─ VesselComponent (several per item)
         ├─ actions (attach a static object, cannon fire, visual states, sound, …)
         │  ├─ VesselAttachStaticObjectAction ── StaticObject ── geometry template, slots
         │  ├─ VesselCannonFireAction ── effect at a mount point, sounds, shake
         │  ├─ VesselComponentVisualStatesAction ── GeometryPreset per state
         │  └─ SoundAction ── FMOD event (project, event)
         └─ objects from +44 when the array at +28 is empty
```

## The records

Offsets are from the start of the record (32-bit database, `Bits32`; a pointer is a fix entry,
see [bin-db.md](bin-db.md)).

| Record | Offset | Content | Status |
|---|---|---|---|
| `VesselResource` | +96 (1.1.5.32, 1.1.7.7; the record is 280 bytes there) | `DefaultEquipment`; the reader finds it by its type, not by the offset. +72 is the `VesselAssistant` and +80 a block; +20 is the array of the death handler, the device manager, the engine and the health component | verified on the four clients |
| `VesselItem` | +256 | the class name of the item | verified |
| `VesselComponent` | +28 | the array of actions (`u32` pointers, 4 bytes each) | verified |
| `VesselComponent` | +44 | the same actions as a list of objects; used when the array is empty | verified |
| `VesselAttachStaticObjectAction` | +56 | `StaticObject` | verified |
| `VesselAttachStaticObjectAction` | +44 | the name of the slot of the parent model the part attaches to | verified |
| `VesselCannonFireAction` | — | the effect (a `ParticleAnimation` resource), its mount point (`CannonMuzzle`), the sound events, the shake | verified (fields read, their offsets are in `adv_core::vessel`) |
| `VesselComponentVisualStatesAction` | — | visual states (`Color_01`, …), each naming a `GeometryPreset` | verified |
| `SoundAction` | — | the FMOD event (`Cannons/Cannon_Common/Small`, …) and its project | verified |
| `StaticObject` | +28 | the geometry template (the `Geometry` resource of the part) | verified |
| `StaticObject` | +108 | the slots (mount points) of the model | verified |
| slot entry (44 bytes) | +0, +12, +24 | name, position (`3 × f32`), rotation (quaternion `x y z w`) | verified |
| `GeometryPreset` entry (48 bytes) | +0, +12, +36 | diffuse texture, material parameters, the element it paints | verified |
| `FMODProject` | +36 | the `.bev` file | verified |
| `FMODProject` | +20 | the array of bank names (`Solo/SFX/ASS.bsb`) | verified |

The names in the database are full resource paths with the type in brackets
(`Solo/Vessels/Small/Board_small/Board_small_00/Board_small_00.(Geometry).xdb`); the file of a
resource is the path with `.xdb` replaced by `.bin`, inside the client's archives.

The type of an object is the fix on its head: tag 2 for a named root, tag 3 for an embedded
object. In some databases of a client the two tags are stored four higher, as 6 and 7, with the
same counts (`BaseLoceng.pak` of 1.2.3.0: 37 078 and 462 694; `BaseLocrus.pak` of 1.1.7.7: 42 827
and 451 754 — the counts of tags 2 and 3 of the other language's database); the reader takes both.

## What a vessel comes to

| Client | Vessels | `Ship6` (heavy, tier 1, Hadagan) |
|---|---|---|
| 1.1.4.11 | 132 | 10 items, 12 components, 75 mount points, 13 sound lines, 21 state lines: the hull of `Board_grand_04`, `Nose_grand_04`, `SailsDeck_grand_04`; a cannon that can fire attaches its effect at `CannonMuzzle` with its sounds and the shake; the visual states name their presets by the same name (`Color_01` → `Color_01`) |
| 1.1.5.32 | 137 | 10 items, 8 components, 50 mount points, 11 sound lines, 8 state lines: the hull of `Battleship_T1_Body` and `Battleship_T1_Sails` |
| 1.1.7.7 | 152 | as 1.1.5.32 |
| 1.2.3.0 | 129 | as 1.1.4.11 |

Every vessel of the four clients reads without an error (`adv vessel` run on each one):

| Client | Vessels | Components | Mount points | Sound lines | Vessels without components |
|---|---|---|---|---|---|
| 1.1.4.11 | 132 | 1 342 | 7 805 | 999 | 2 |
| 1.1.5.32 | 137 | 589 | 2 080 | 689 | 46 |
| 1.1.7.7 | 152 | 697 | 2 474 | 811 | 46 |
| 1.2.3.0 | 129 | 1 300 | 7 232 | 801 | 9 |

The vessels without components are of two kinds. Those whose `DefaultEquipment` is
`CommonMechanics/Empty/EmptyDefEquip` are empty by design. In 1.1.5.32 and 1.1.7.7, 36 vessels
(the PVE mission ships `PVE_*`, the test ships of `_Heavy`, `_Medium`, `_Small`) carry a
`DefaultEquipment` without items: its only pointer is the embedded `LobbyCurrencyPrice` (the
currency and the special statistics of the shop offer), and their root holds no `VesselItem`
pointer either (its objects are the death handler, the device manager, the engine and the health
component); the same-named record of 1.1.4.11 lists 7 to 18 items. So these vessels have no parts
in the database of these two clients.

`adv vessel <client-folder>` lists the vessels; `adv vessel <client-folder> <name>` prints one:
the items with their classes, the parts with the slot of the parent they attach to, the clips and
mount points of every geometry, the paint jobs with the textures per element, the effects and the
sounds (`--json` gives the same as data).

## Open questions

- Whether the 36 vessels without items in 1.1.5.32 and 1.1.7.7 get their parts somewhere else than
  the database (a script, a preset); the database names none.
- A part names its slot; which visual state the part itself is shown in when the hull changes its
  state is not read from a record.
- The sound definitions of an event are matched by name (see [fev-045.md](fev-045.md)); the
  link from the event record to its definitions is not decoded.
