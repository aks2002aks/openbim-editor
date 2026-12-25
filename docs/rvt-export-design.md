# Writing `.rvt` files from this editor: what a Revit file is, and a design for an exporter in Rust

Status: **design and findings only.** No exporter is built. Nothing here has been opened in Revit, because there is no Revit on the machine this was written on. Read "What stops a writer today" before planning any work on it.

## What a Revit file is, as measured

Measured on `Revit_IFC5_Einhoven.rvt` (Revit 2023), a project that holds one wall, one curtain wall of 24 panels and two windows. The file is 913 KB.

It is a Microsoft compound file (the same container as old `.doc` files) holding 19 streams:

| Stream | Stored | Unpacked | What it holds |
|---|---|---|---|
| `BasicFileInfo` | 2 KB | not packed | release, build, file path, GUID |
| `ProjectInformation`, `TransmissionData`, `Contents`, `RevitPreview4.0` | under 2 KB each | not packed or small | project details, links, a preview picture |
| `Formats/Latest` | 170 KB | 463 KB | the schema: every class Revit saves and its fields, for this release |
| `Global/Latest` | 65 KB | 885 KB | document-wide records |
| `Global/ElemTable` | 11 KB | 73 KB | the table of every element and where its record is |
| `Global/ContentDocuments`, `Global/History`, `Global/PartitionTable`, `Global/DocumentIncrementTable` | small | up to 135 KB | families held in the project, save history, the list of partitions |
| `Partitions/0` | 464 KB | 3.0 MB | system content: types, views, categories, styles |
| `Partitions/1` to `Partitions/6` | 0.3 to 100 KB | up to 584 KB | the model's own elements, by workset |

So a project with one wall is about **5 MB of database** once unpacked, nearly all of it Revit's own system content.

How the bytes are framed:

- Most streams are gzip. `Global/*` streams start with an 8-byte prefix, then one gzip member. A `Partitions/n` stream starts with a 44-byte table and then holds several gzip members (3 in `Partitions/2`, 33 in `Partitions/0`).
- Every stream longer than 64,896 stored bytes is cut into **pages**: 64,896 bytes of data, then a **353-byte block** that is not part of the data. The last page ends with a shorter block of the same kind.
- An element's record is a run of fields laid out by the class's entry in `Formats/Latest`. The layout differs from one Revit release to the next.

How one element is stored: the sample's wall is 3.0 m high. That height, as an 8-byte number, appears **66 times** in `Partitions/2`. The wall is not one record with a height field. It is its location line, its type reference, its bounding box, and Revit's cached geometry: every face, edge and vertex of the solid, its join data, and the cut for each window that refers to it.

## What stops a writer today

1. **The 353-byte page blocks cannot be computed.** They are one zero byte followed by 352 bytes that look random. They are not MD5, SHA-1, SHA-256, CRC-32 or Adler-32 of the page or of any even split of it (tested on three streams). The open Revit reader, rvt-rs, skips them when reading, says in its source that it cannot compute them, and its writer refuses to write any stream longer than one page for that reason. Whether Revit checks them on opening is not known.
2. **`Partitions/n` framing is not written by any open tool.** rvt-rs writes two framings (gzip from byte 0, and an 8-byte prefix then gzip). A partition has a 44-byte table and several members, which would have to be worked out and rebuilt.
3. **There are no record encoders.** rvt-rs decodes some classes on some releases, with a confidence figure for each element. Nothing encodes a record. To add a wall, a writer must produce the wall's record, its cached geometry in Revit's own form, an entry in `Global/ElemTable`, and correct references to its level, type, phase and workset.
4. **Nothing can be checked without Revit.** The only test that matters is whether Revit opens the file and shows the model. The rvt-rs authors hold back all field-level writing until a written file can be shown to open (their ADR-002). The open reader reading a file back proves only that the reader is satisfied.

Because of 1 to 3, this project cannot today produce a `.rvt` that holds a model made in this editor. Because of 4, it could not tell if it had.

## A design, if this is to be attempted

A new crate, `core/bim-rvt`, in Rust, kept out of the browser build until it works. It would not write a file from nothing: the 5 MB of system content cannot be invented. It would start from a **template** `.rvt` saved by Revit (an empty project of the target release) and add to it.

Stages, each needing the one before:

| Stage | What is built | How it is checked |
|---|---|---|
| 0. Container | Read a template, write it back stream for stream in our own code | Byte comparison of every stream; then **Revit opens it** |
| 1. Page blocks | Either work out the 353-byte block, or find that Revit accepts a file without correct ones | **Revit opens** a template whose large streams were re-written |
| 2. Partition framing | Rebuild a `Partitions/n` stream from its unpacked members | Reader reads it back; **Revit opens it** |
| 3. Edit in place | Change numbers in an existing element (move a wall) in every place they occur | **Revit opens it** and shows the wall moved, with no "needs repair" warning |
| 4. Add an element | Encode a wall record, its geometry cache and its element-table entry | **Revit opens it** and the wall can be selected and edited |
| 5. More classes | Levels, floors, doors, windows, roofs, each for one release | As stage 4, class by class |

Every stage ends in "Revit opens it". Without a machine with Revit to run that check, no stage can be finished, and stage 1 may not be solvable at all.

Honest size of this: stages 0 to 2 are weeks of reverse-engineering with an uncertain end. Stages 3 to 5 are, in effect, re-implementing how Revit saves its geometry, per class and per release. No open project has done it.

## Experiment: a changed file that the open reader reads back

Using the open viewer (rvt-rs) as the check in place of Revit, one experiment was run on the Einhoven sample:

- `Partitions/2` (the stream holding the wall) was unpacked member by member, the wall's height was changed from 3.0 m to 4.0 m in all 66 places it occurs, each member was packed again, and the file was written with rvt-rs's own `rvt-write` tool, the stream given verbatim.
- The open reader opens the written file and reports the wall 4.0 m high (13.123 ft against 9.838 ft before). So an edited `.rvt` can be written that the open reader accepts.
- A side effect showed how fragile this is: in the written file the reader reports the curtain wall as a plain wall. The blunt number replacement, or size fields in the stream that were left stale, changed how another element is read.

What this does and does not show:

- It shows the path "unpack, edit, pack, write" works **for the open reader**. That reader finds gzip members by scanning for their marker, ignores the page blocks and the size fields, and takes a wall's body largely from its bounding box. It is far more forgiving than Revit.
- It says nothing about Revit. A file can pass the open reader and still be refused by Revit, or opened as corrupt.
- Adding elements (rather than changing one) still needs the record layout for the release. On this Revit 2023 file each gzip member of the partition begins with an element id and the 2024 record marker described in rvt-rs is absent, so the 2023 layout would have to be worked out first.

A file built this way to pass the open viewer would be readable by that viewer and by this editor, and by nothing else that is known. That is no more than this editor's own `.bim.json` already gives.

## Tested against Autodesk's own engine

Autodesk Viewer (viewer.autodesk.com) converts an uploaded `.rvt` with Autodesk's own Revit engine, so it is a true check. Five files were uploaded, all made from the Einhoven sample:

| File | What was done to it | Autodesk's verdict |
|---|---|---|
| The sample, untouched | nothing | **opens**; shows the curtain wall and the wall with two windows |
| Same streams, container rewritten | written again by rvt-rs's writer; every stream's bytes unchanged, 8,140 bytes of the container differ | **opens** |
| One stream re-packed | `Partitions/2` unpacked and packed again with identical content | **"The file is corrupt"** |
| One stream re-packed, sizes corrected | as above, with the stored-size fields before and after each gzip member updated | **"The file is corrupt"** |
| Wall raised to 4 m | content changed in 66 places, re-packed | **"The file is corrupt"** |

What this settles:

- **The container is not the obstacle.** A compound file laid out differently from Revit's own is accepted.
- **Revit checks each stream's stored bytes.** The same content packed again, even with its size fields corrected, is refused. Something in the stream covers the packed bytes. The stream ends with a 269-byte block (a short table, then about 200 bytes that look random), of the same kind as the 353-byte page blocks. It is not MD5, SHA-1, SHA-2, SHA-3, BLAKE2, CRC-32 or Adler-32 of the stream, its members or its unpacked content.
- So **no stream of an `.rvt` can be changed and still be accepted by Revit** until that block can be computed. This is stage 1 of the design below, and it is now known to be required, not optional.

The open reader accepted all five files, which shows how much more forgiving it is than Revit.

## Routes that work now

- **Export IFC, open in Revit.** Works today from this editor with no account. Revit opens the IFC and saves a `.rvt`.
- **A script run inside Revit** (a pyRevit or Dynamo script, or a small add-in) that reads this editor's `.bim.json` and creates native walls, floors, levels, doors and windows through Revit's own programming interface, then saves a `.rvt`. Revit writes the file, so it is always valid. It needs a machine with Revit; it needs no Autodesk cloud account. It has not been written.
- **Autodesk's cloud Revit engine** (APS Design Automation) runs the same kind of script without a local Revit, and needs an Autodesk account.
