# solidkit: the geometry engine of the CAD tool

Status 2026-12-29: stage 1, and of stage 2 rounding, bevel, hollowing and pulling beside a rounding, are built and tested. The numbers are in "What works", the weak points in "Not good yet".
License AGPL-3.0-or-later. Rust 2024.

## The idea
A solid is **always a closed, oriented, manifold triangle mesh in double precision, in which every triangle knows the exact surface it belongs to**.
- The mesh is what the slicer needs, and it is right by construction: every operation returns a valid solid or a clear error, never an open or inconsistent mesh.
- The surface is what the person needs: a hole stays "a cylinder of 5 mm from step 3" through all later operations. It can be picked, named, measured, resized, and drawn as finely as wanted, because finer triangles are made from the exact surface.
- A downloaded mesh is the same kind of thing. There is no border between "solid" and "mesh": what is recognized gets a surface, the rest is "free form", and all operations work on both.

Alternatives and why not: see "Alternatives".

## Rules that hold everywhere
- Millimeters, `f64`. Coordinates up to 100,000 mm.
- A `Solid` is a value. It never changes; an operation returns a new one. A copy costs nothing (shared) and can be used from several threads.
- Triangles are counter-clockwise seen from outside. Corner lists are closed by index: every edge has exactly two triangles, in opposite directions, and the triangles around a corner form one fan. Two bodies that touch in an edge or a corner have their own corners there.
- One tolerance: **`tol` = 2^-22 of the largest coordinate, about 0.000024 mm for a part of 100 mm.** Faces, edges and corners closer than that count as touching. No edge and no triangle height made by an operation is smaller. That is also why the mesh survives rounding to `f32`. A solid opened from a file with rounded numbers carries a larger `tol` of its own (0.0001 mm for 100 mm); an operation works with the larger one of its inputs.
- Same input, same result to the last bit, with any number of threads (tested with 1, 2, 7, 16) and in WebAssembly (tested against Linux). ARM uses the same arithmetic but was not run yet.
- No panics on any input (and the crate is built so that a panic can be caught, `panic = "unwind"`). No `unsafe`, except in the C interface.
- Everything that can take long takes a `Job`: cancel, progress, limits for time, triangles and memory. Sizes are checked before memory is reserved.

## Names that survive changes
`FaceName { step, role, piece }`
- `step`: the number of the design step, given by the caller. 0 = none.
- `role`: the part of the step that made the face, fixed per operation (table below).
- `piece`: 0 as long as the face is in one piece. If an operation splits a face, the pieces are numbered by the position of their centers: smaller x first, then y, then z (differences below 0.001 mm count as equal). Never by triangle order.
- If two faces lie on the same surface and grow together (box on box, flush), they become one face. It keeps the name of the first operand and lists the others in `also`, so both names still find it.
- An edge is named by its two faces and a piece number (same rule), a corner by its faces.
- `solid.find_face(&FaceName, near)`: exact name first; if that piece is gone, the piece with the same step and role whose center is closest to `near`.
- `changes(&[before...], &after)`: which names are new, unchanged, changed, split, merged, gone.

| Made by | Roles |
|---|---|
| box | 0 bottom (-z), 1 top (+z), 2 front (-y), 3 right (+x), 4 back (+y), 5 left (-x) |
| cylinder, cone | 0 bottom, 1 top, 2 side |
| ball, ring (torus) | 0 |
| tube | 0 bottom, 1 top, 2 outside, 3 inside |
| wedge | as box; 6 = the slope |
| extrude | 0 start, 1 end, side of outline segment = its `id` (default 2 + running number over all loops) |
| revolve | 0 start, 1 end (only for less than a full turn), side as extrude |
| hole | 0 wall, 1 floor or tip, 2 countersink or counterbore wall, 3 counterbore floor |
| cut by a plane | 0 the new face |
| opened file | number of the recognized face, largest first |
| rounding, bevel | along an edge: `edit::role_along(face, face)`; the ball in a corner has a role made of its three faces. They depend only on the faces next to them, so a rounding keeps its name when other edges are added or taken away |
| hollow | inside of a wall: `edit::role_inside(outside)`; the rim of an opening that runs into a rounding: made of both faces. The open face itself keeps its name (it becomes the ring around the opening) |

## Rust interface
Names are the ones in the code; `cargo doc --open` has the details. The tests in `tests/` are examples for everything.

```rust
struct Vec2 { x, y }   struct Vec3 { x, y, z }   struct Box3 { min, max }   // vec2(..), vec3(..)
struct Frame { origin, x, y, z }                       // right-handed, unit length
Transform::moved(by)  scaled(by)  turned(center, axis, degrees)  mirrored(point, normal)  .then(&next)  .inverse()

struct Job                                             // new(), with_limits(Limits), cancel(), progress(); a clone is the same job
struct Limits  { triangles, bytes, time: Option<Duration> }
struct Progress { stage: Stage, part: f32 }            // Stage: Reading, Repairing, LookingForRoundFaces, LookingForFlatFaces, Combining, ...

struct Error   { kind, place, detail }                 // detail is for the log, not for the user
enum ErrorKind { Canceled, TimeUp, TooLarge, BadInput, DoesNotFit, NotPossible, Internal }
struct Place   { faces, edges, point: Option<Vec3>, number: Option<f64> }   // number: e.g. the largest taper that fits
```

### Making
All stand on z = 0 around the z axis, box and wedge with a corner in the origin. Move them with `solid.transformed(&t)`.
```rust
struct Detail { height, angle }                        // Detail::FINE 0.005/10  NORMAL 0.01/12  DRAG 0.05/20 (mm / degrees)
make::cuboid(size, step)   wedge(size, top_x, step)   cylinder(r, h, detail, step)   cone(r_bottom, r_top, h, detail, step)
make::tube(r_outer, r_inner, h, detail, step)   ball(r, detail, step)   ring(r_ring, r_tube, detail, step)
make::hole(&Hole { radius, depth, tip_angle, countersink: Option<(radius, angle)>, counterbore: Option<(radius, depth)> }, above, detail, step, &job)

Path2::new(start).line(to).id(7).arc(to, bulge)        // also polygon, rectangle, circle; .to(p, SegmentKind::Quad { c } | Cubic { c1, c2 })
struct Region { paths, rule: FillRule::EvenOdd | NonZero }   // loops in any order and direction; they may cross and overlap (letters)
make::extrude(&region, &Extrude { height, taper, twist }, detail, step, &job)       // too much taper: DoesNotFit with the largest that fits
make::revolve(&region, angle, detail, step, &job)      // around the y axis of the region, which becomes z
```

### Combining
```rust
combine::join(&a, &b, &job)   cut   common   -> Outcome { solid, effect: Changed | Nothing | Empty }
combine::join_all(&[..], &job)   cut_all(&a, &[..], &job)
combine::split(&a, &b, &job)   split_by_plane(&a, point, normal, step, &job)        // two Outcomes: without / shared; above / below
solid.pieces()                                         // separate bodies with their cavities, largest first
```
Dragging needs nothing special: a solid keeps its search tree, so the same part with a moving cutter is quick from the second time on.

### Changing
```rust
edit::pull(&solid, face, distance, step, &job)         // + out, - in. Walls follow, slopes are extended, roundings beside it come along; else joined or cut
edit::blend(&solid, &edges, &Blend::Round { radius } | Bevel { distance } | BevelUneven { face, distance, other }, detail, step, &job)
edit::smooth_chain(&solid, &edges) -> Vec<EdgeId>      // what blend really changes: these edges and all that go on without a kink
edit::hollow(&solid, &open_faces, thickness, step, &job)   // no open face: a closed cavity
edit::resize_round(&solid, face, radius, detail, &job) // hole or pin, all around
edit::feature(&solid, face) -> Vec<FaceId>             // all faces that belong to the hole, pin or pocket of this face
edit::remove(&solid, &faces, &job)                     // closes the gap; also slots, notches, bevels across edges between flat faces
edit::move_faces(&solid, &faces, &transform, &job)     // holes and pins on flat faces; holes stay open, pins stay on; outside, inside or in the air: DoesNotFit
edit::features(&solid) -> Vec<Feature { kind, faces, axis, radius, wide_radius, depth }>   // ThroughHole, BlindHole, Pin, Pocket, Raised
edit::flatten_bottom(&solid, height, step, &job)
```
- **Roundings and bevels**: straight edges between flat faces; circular edges between flat faces, cylinders and cones around the same axis; whole chains of both. Three rounded edges of flat faces meet in a ball, two in a mitre. Where outer and inner edges meet, the odd one is done first by itself, and the others run around it. So if two of three edges are chosen there, the third can come along: show `smooth_chain`, and look at the result.
- **Too large**: `DoesNotFit` with the place, and `Place::number` is the largest size that fits. It was tried, not estimated, and is a round number if there is one near.
- **Hollow**: walls are as thick as wanted, measured square to each face, and as mitre between two inner walls. What is thinner than two walls stays solid, a pin as well. A rounding smaller than the wall gives a sharp corner inside.
- What does not work is `NotPossible` with a reason and a place; nothing is returned that is only nearly right.

Not begun: offset, sweep, loft, threads, patterns, sketch solver.

### Opening
```rust
open::file_bytes(&bytes, &options, &job) -> Opened { solid, report }                // STL (both kinds), OBJ, 3MF; seen from the content
open::triangles(&[[f32; 3]], &[[u32; 3]], &options, &job) -> Opened                 // anything is allowed
open::with_surfaces(&corners, &triangles, &face_of_triangle, &[Patch], &job)        // known surfaces, e.g. from OpenCASCADE
struct OpenOptions { repair, unit: Unit, tolerance: Option<f64>, find_faces, step }
struct Report { unit, unit_reason, repairs: Vec<(Repair, usize)>, open_before, largest_hole, pieces, share: [f32; 8], largest_distance, mean_distance, tolerance, kept_as_mesh: Option<Reason>, unresolved: Vec<Box3>, doubt: Option<Vec3> }
```
- **Repair**: same corners joined, zero and double triangles, wrong directions, gaps up to 1/1000 of the part, corners in the middle of sides, holes, shells inside out, shells that overlap or cut themselves. A place is solid if the surface winds around it at least once. See "How files are repaired".
- **`report.unresolved`**: boxes around places where the surface still runs through itself or lies on itself, because no better answer was found. The solid is closed there too, but crossed by about its tolerance. Show them; an empty list means the solid was searched for such places and has none.
- **Units**: from the file (3MF); else below 0.5 mm it is meters, below 2.5 mm inches, and the report says so.
- **Recognition**: corners move by at most 3 times `report.tolerance`, which follows from how exactly the file was written (0.0001 mm at 100 mm for 32 bit numbers; 1.3 times the step for rounded files, also if they were moved as a whole afterwards). Round needs 10 or more facets per full turn. If less than a third of the surface is recognized, or the result would not be sound, the repaired mesh is kept, with the reason.
- **Sculpted parts** stay in one piece. A curved hull can be covered with small rings, cylinders and planes that all fit within the tolerance; their borders give them away, slight kinks and zigzag lines instead of edges or clean transitions. Where 32 or more such pieces hang together, they become one free form again, with what they surround. Large flat faces, holes and pins stay, also in a figure of which less than a third is recognized. Outlines pulled straight up (letters, vases) keep their narrow flat strips, because those can be pulled and made hollow. The flat top and bottom of a vase stay as well, so that it can be opened there.
- What encloses nothing is `NotPossible`: keep the file as a mesh.

### Asking
```rust
solid.positions()  triangles()  patches()  patch_of_triangle()  bounds()  tolerance()  volume()  area()  center_of_mass()  mass()
solid.faces() -> &[Face { name, also, surface, hollow, area, center, patch, loops }]        // hollow: a hole
solid.edges() -> &[Edge { faces, piece, curve: Line | Circle { center, axis, radius } | Other, length, inner, smooth, closed, corners, center }]
solid.face_of_triangle()   find_face(name, near)   find_edge(face, face, piece, near)   changes(&[&before], &after)
solid.pick(Ray { from, dir, spread }) -> Pick { face, edge, corner }       // spread: finger radius / distance, in radians
solid.picture(&Draw { detail: Option<Detail>, crease }, &job) -> Picture { positions, normals, triangles, face_of_triangle, lines, strips }
solid.refined(detail, &job)                            // finer mesh from the exact surfaces, no history needed
solid.section(origin, normal) -> Vec<SectionLoop { points, faces }>
solid.distance_to(&other)   deviation_from(&other, &job)   distance_from_surface(p)   wall_thickness(p, normal)   thinnest(limit, &job)   contains(p)
solid.check(&job) -> Check                             // crossing triangles, triangles on each other, flat ones, misplaced shells
solid.slicer_mesh() -> SlicerMesh { positions, triangles, bad }            // 32 bit numbers, still closed; bad is normally 0
solid.to_bytes()   Solid::from_bytes(&bytes, &job)
```

## C interface
`ffi/include/solidkit.h` with everything above, small and plain. `./build.sh linux | arm64-v8a | x86_64 | wasm` makes `libsolidkit_c.a` and `.so` (or `.wasm`), `./build.sh smoke` tests it from C++. `ffi/src/lib.rs` is the only file with `unsafe`; the crate itself forbids it. A panic becomes `SK_INTERNAL`.

## How joining and cutting works
1. **Grown by a hair.** One of the two solids is grown (join) or shrunk (cut, common) by 1/16 `tol` along its corner normals, only near the other one. Faces that touch, equal solids and shared edges then clearly overlap or clearly do not, also after turning, when rounding has moved every corner a little.
2. **Exact crossings.** On that copy all questions "which side" are answered exactly (`exact.rs`); what is left of ties is decided like an endlessly small movement. The crossing lines always close (`combine/meet.rs`).
3. **Outlines instead of triangles.** Kept triangles are copied. Around the crossing, flat groups of triangles become regions: lists of directed sides whose partners lie in the neighbor. The new corners are computed from the original, not from the grown copy. Everything closer than `tol` is drawn together, opposite sides cancel, flat neighbors on the same surface unite. Partners stay partners whatever happens, so the result is closed for any input (`combine/weave.rs`).
4. Only then the regions are cut into triangles, and the result is proven closed, oriented and manifold.

Learned from: J. M. Smith (PhD thesis, Cambridge 2009) and Manifold by E. Lalish (Apache-2.0): growing one solid; H. Edelsbrunner, E. Mücke 1990: endlessly small steps; J. Shewchuk 1997: exact signs; S. W. Sloan 1993, C. Lawson: triangulation; Q. Zhou et al. 2016: mesh arrangements (for repair). More names stand in the files where their ideas are used. No code was copied.

## How files are repaired
1. Corners, gaps, holes and directions, until every side has a partner (`open/repair.rs`). A surface that is sound now is done; that is most files.
2. **Shell by shell** (`open/shells.rs`). The surface is taken apart into closed pieces. Those that are sound become solids at once, those that run through themselves go through step 3, and all of them are joined with the exact operation above. A cavity goes with the smallest shell around it, and each copy of a doubled shell gets its own.
3. **Cutting a surface at its own crossings** (`open/arrange.rs`). All crossing lines are collected, each triangle is cut along its lines in its own plane, and a ray per piece says whether it is outside of everything. New crossings of lines are fed back until every triangle is content, at most 60 rounds. If a piece thinner than the tolerance got the wrong answer, a few lines stay open: the thinnest pieces around them change their mind, and what is still open gets a lid. Large pieces keep their answer, and the volume is compared with what the rays said. If a lid is wider than the tolerance, the volume is off, or the result still runs through itself, other tolerances are tried, then the pieces go back to what the file had. The best answer is taken, and what is wrong with it is in `report.unresolved`.
4. Flakes thinner than 8 `tol` go away.

What stopped 3DBenchy (its file has 225,154 triangles, some with all three corners in one line, and shells that cross right there): such a triangle has no direction, so in the view along its "normal" all corners looked like the same place, and corners 1 mm apart were joined. Now it is seen from the side. Crossing lines of needles also ran on far beyond the needle, and nearly parallel lines met far away; both are computed inside of the triangle now. The tests use meshes made for this purpose with the same faults, no piece of the file itself.

## Second look
Every result is checked by somebody who does not know how it was made (`verify.rs`): rays along the axes count anew where there is material, in the solids that went in and in the one that came out. A fault that covers a piece is found by the shadow it throws, even where its share of the volume is small. Triangles are cut exactly, so a ray along an edge counts right; a ray that runs along a wall is asked again a little beside it.

| After | What is asked | If not |
|---|---|---|
| Join, cut, common, split | 6 rays through the box both have in common, 2 through any of their triangles, one through each shell of the result (up to 32); volume between the bounds of the operation | the next attempt; after four `NotPossible`, "this did not come out right", with the place |
| Round, bevel, pull, resize, move, remove | the volume went the right way (only outer edges rounded: less); no shell inside out | `NotPossible`, "this did not come out right", with the place |
| Hollow | the same; under up to 64 closed places there is wall at half the thickness, and none at four times the thickness | the same |
| Opening a file | 96 rays through the whole, 96 through any triangles, against the closed surface of the file; again after faces were recognized | `report.doubt` with a place; if recognition is at fault, the mesh stays |

Two wrong volumes of an earlier version (0.3 and 0.8 % of the part, one in 60,000 messy files) are both found by it. It is a sample, not a proof: what is smaller than a hundredth of the part in two directions can slip through.

`specks.rs` runs after every change of a face or an edge: faces smaller than 64 `tol` and triangles without height are drawn into one corner, as long as no corner leaves its surfaces by it. Cuts, joins and common parts lose the triangles without height that are new; those that a file brought along stay. The two parts of a `split` keep them, because both must fit together exactly.

## Walls of any form
Figures and other parts with faces of free form are made hollow by distances (`edit/field.rs`). Space is filled with equal tetrahedra; where the closed faces are farther away than the wall is thick, there is air. The border between air and wall is looked for on each side of a tetrahedron and joined by triangles inside of each: closed and free of crossings for any part. Then most triangles are taken out again (`edit/coarser.rs`).

- **Never thinner than wanted**, at any point, not only at the corners of the mesh: the square of the distance to a surface, less the square of the place, only curves downward, so three corners at sqrt(t² + a²/3) keep the whole triangle at t (a: longest side). Taking triangles out only adds to the wall: two corners become one that lies on the air side of all triangles around them. That proof needs a surface that does not run through itself. So this is checked each time half of the triangles are gone; where it does, the last steps are taken back and that place stays as it is.
- **How much thicker**: 4 to 8 % in the middle, 10 to 16 % where the walls are thin for the size of the part (1.2 mm on 180 mm and more), because a finer lattice would take too long there. In inner edges up to half as much again.
- Triangles added, in the first version and now: Benchy with 1.2 mm walls 41,000 and 6,000; with 0.8 mm 111,000 and 21,000; a figure of 130 mm with 0.8 mm 318,000 and 58,000. Fewer would be possible (4,000 on Benchy), but then the walls get thicker again.
- Small dents of the outside, such as engraved letters, show on the inside about half as deep. To hide them completely a ball would have to be rolled over the inside, which took four to five times as long in an estimate.
- Gaps narrower than 1.2 cells or 0.8 of the wall thickness stay solid, and cavities smaller than half a cube of the wall thickness, beside a large one up to eight such cubes. If there is no room at all, the answer comes at once, with a thickness that fits. So it is with a part that is hollow with this wall already; an opening that would only be scratched (less than 0.3 of the wall deep on average) counts as no room as well.
- Open faces work as before; a drain hole is an ordinary cut afterwards.
- It can be stopped at any time, large round faces included: at 52 moments on five large parts it went on for at most 0.1 s after that, on a very busy laptop (load 50 to 65). `job.progress()` runs from 0 to 1 in stage `Making`, then `Checking`. With an open face the cut (`Combining`) comes in between.
- The new faces have the step that was given, the role `role_inside` of the largest closed face of free form, and the surface `Free`.

## The mesh for the slicer
`slicer_mesh()` rounds to 32 bit numbers, which are 0.000015 mm apart at 200 mm. Triangles that lose their area or turn over by that go: by drawing two corners together, by swapping a diagonal, and where a place is too crowded for either, by moving a corner by a few of these steps. `bad` counts what is left: triangles without area, or turned over although they are thicker than such a step. It was 0 in all 337 model files, in 3DBenchy at 0.5 to 5 times its size at three places, and in 6,000 messy meshes at 0 and at 175 mm (30 of those had one before).

## Alternatives
| Idea | Tried | Result |
|---|---|---|
| Exact B-rep, as in OpenCASCADE | 1,500 random pairs of simple exact shapes (shared faces, equal sizes, crooked turns), 3 operations each, against OpenCASCADE 8.0.1 | It is wrong in 9 pairs: in 7 its own volumes contradict each other, in 2 it misses an overlap that can be seen from the numbers. Ours keeps all volume rules. 8.7 ms per operation there, 1.1 ms here with about 0.002 mm fine triangles. And a downloaded mesh does not fit in |
| Distance field on a grid | a turned square, corners after linear interpolation | corners are cut off by up to the cell size (0.044 mm at 0.05 mm cells). A plate of 100 x 100 x 20 mm has 1.6 billion such cells. Sizes are never exact |
| Triangles, ties by endlessly small steps along the corner normals, as in Manifold | 60,000 operations, same volumes everywhere | very good when faces touch exactly; faces turned by a crooked angle do not match to the last bit any more, which steps that small cannot repair. Hence the real, small distance in step 1 |
| **Triangles that know their surfaces** | this crate | chosen |

## Answers
1. *Does a circle stay exact?* Yes. The surface is exact, the triangles are its picture. `solid.refined(Detail)` gives a finer mesh of a finished solid without replaying steps.
2. *Which tolerance decides that two faces are the same?* `tol` above, one number, `solid.tolerance()`.
3. *Which roundings, in which order?* Built: straight edges between planes, circular edges of holes and bosses, chains of tangent edges, corners where three rounded edges meet. See "Changing" for the borders.
4. *Can a panic be caught?* Yes, `panic = "unwind"`. It should never be needed.

## What works
Laptop: i7-13620H, shared with other heavy jobs (load 20 to 35) during all measurements, so times are upper limits. Referees: Manifold 4.0.0, OpenCASCADE 8.0.1, built for tests only.

| Part | How it was tested |
|---|---|
| Join, cut, common | 6 million random pairs with 10 operations each and 105,000 chains of up to 40 operations, made to hurt (shared faces, equal and nearly equal solids, touching edges, crooked turns): all volume rules hold, order does not matter, every result proven closed, oriented, manifold. No failure |
| Walls without thickness | new on 29 Dec: 4 million of these pairs also searched for triangles that lie on each other and for flakes. At first 1 pair in 2,700 had some; now the operation notices them and tries again another way. Left on 29 Dec: 18 in the last 20 million operations. Since 30 Dec the operation notices all of them and tries one way more; left: 1 in 4 million, all of them films about as thin as the tolerance, between nearly equal solids |
| Against Manifold | 240,000 operations: same volume in all; 0.2 % fewer triangles here |
| Against OpenCASCADE | 7,500 pairs of exact shapes, 22,500 operations: 43 pairs differ; in 38 of them OpenCASCADE contradicts its own volumes; in those of the other 5 that were looked at by hand or by counting random points, ours was right |
| Same bits | 1, 2, 7, 16 threads; WebAssembly against Linux |
| Extrude, revolve, holes | 8,000 random outlines with crossings, curves and doubled lines: inside is inside (checked by points), volumes against formulas |
| Faces, names, picking, sections, distances, pictures, refining, slicer mesh | against brute force and known numbers, straight and crooked; 60,000 damaged saves |
| Pull, resize, move, remove | known parts, straight and crooked; 600 random pulls |
| Hands: any face of random parts pulled, moved, resized, removed by 0.000000001 to 100,000 mm | 14 million, 5 million of them after the last change of stage 1, and 160,000 later on, many of them on parts with roundings, without a panic or an unsound result; what does not work is refused with a reason and a place |
| Rounding, bevel | known volumes straight and crooked: one edge, all edges, chains, inner corners, blocks and pins on plates, up to a ball; 1.2 million random tries on random parts while it was built, the last 250,000 with the final version and a fifth of the parts opened from a mesh again: no unsound result, nothing changed away from the edges |
| Hollow | known volumes: open and closed, rounder and less round than the wall, drill tips, posts, corners with four faces; about 200,000 random tries while it was built, every bad one looked at and mended; the last 50,000 with the final version, none bad: sound, walls as thick as wanted, random points inside empty and in the walls full |
| Hollow by distances | 1,200 random parts with some or all faces declared free, up to all but one of them open, with the final lattice: 600 points on each new face set, none nearer to a closed face than the wall is thick, all sound. A figure of 130 mm and a Benchy, half to five times as large, at 0 and at 175 mm, walls of 1.2, 2 and 3 mm: 58 sound results of 60 (in the other two there is no room), nothing bad for the slicer. The figure (204,000 triangles) takes 1.6 to 2.5 s with walls of 2 mm, 3.8 to 6.5 s with 1.2 mm, 7 to 10 s with 0.8 mm, a Benchy with 1.2 mm 1.4 to 2 s, on 4 threads of the busy laptop (load 15 to 39); the whole program needed 80 to 275 MB. Never measured on ARM. Vases of 24,000 to 300,000 triangles with an open top: 27 hollow, all clean |
| Pull beside a rounding | the same solid as rounding the pulled part, there and back again |
| The same on 60 real files from the slicer's own data | 236 roundings, 59 hollow parts, 59 pulls: nothing unsound, nothing over 5 s (hollowing a test tower of 5,000 triangles with text takes 2 to 5 s) |
| Rounding, bevel, hollow against OpenCASCADE | 2,000 random parts, how much volume goes or comes. Rounding: 554 the same, 3 different, 4 only here, 17 only there. Bevel: 537, 2, 7, 10. Hollow with one open face: 444, 6, 145, 11. The rest neither can do. Different roundings and bevels: outer and inner edges meet, and here the rounding goes on around the corner. Different hollow parts: in 5 of 6 random points show that the walls here are right and those there too thick; the sixth was not decided |
| Opening | 3,000 damaged meshes, 1,500 sets of overlapping shells against `join_all`, spirals that cut themselves, 1,000,000 damaged files without a crash |
| Messy meshes: closed, but with triangles without height, slivers, noise, rounded to a grid, shells that cross, touch or lie nearly on each other | while it was built about 400,000, every bad one looked at and mended. With the final version 60,000: volumes right in all, sound in all but 58, and those say where in `report.unresolved` |
| All 337 model files of the slicer (STL, 3MF, OBJ, AMF; up to 226,000 triangles) and 3DBenchy | all open; then a hole, a box and a flat cut in each: volumes agree, no crossing, no contact, no shell inside out |
| Recognition | 9 kinds of parts in 3 finenesses, straight, crooked and rounded to 0.001 mm: all 81 with every face right, radius within 0.001 mm; 600 random parts: 96 % of 10,000 faces with right kind, size and place, none got worse |
| Sculptures | a self-made boat (hull, deck, chimney with a hole, box) and a lumpy figure with a flat base and a hole: 12 and 4 faces, the right ones; of the 337 files 270 have the same number of faces as before, the others were compared by numbers and the largest changes by pictures: pieces of roundings and coarse cones became one free form, no hole, pin or large flat face was lost there |
| Cancel and limits | canceled at every possible check of a split and of opening a file |

| Speed (16 threads unless noted) | here | Manifold |
|---|---|---|
| Join two balls of 500,000 triangles, first time with building the search trees | 86 ms | 420 ms, and 230 ms to load both |
| The same again | 37 ms | |
| A hole dragged through a plate of 51,000 triangles | 4 ms (5 ms on one thread) | 30 ms |
| Small solids, average | 0.21 ms | 0.19 ms |
| Two nearly equal balls of 21,000 triangles that cross everywhere | 230 ms | 192 ms |
| Memory for the 500,000 + 500,000 join, whole program | 234 MB | not measured |
| Pick in 88,000 triangles, one thread | 0.02 ms | |
| Faces and edges of the same, one thread | 3 ms | |
| Round one edge / all 12 edges of a block, 2 threads, busy laptop | 0.3 to 0.5 / 2.5 to 6 ms | |
| Hollow a block / one with all edges round / the same, open on top | 0.2 / 5 to 22 / 15 to 33 ms | |
| Pull a face beside roundings | 0.2 to 0.3 ms | |
| Radius too large, with the largest one that fits | 30 to 120 ms | |
| Round one edge or one rim of a plate with 196 holes, 51,000 triangles, faces of the result included | 30 ms | |
| Round all 196 rims and 4 edges at once / hollow that plate | 1.2 / 0.6 s | |
| Pull / resize / remove, 31 faces and 5,300 triangles | 2 / 7 / 13 ms | |
| Pull / resize / remove, 202 faces and 41,600 triangles | 21 / 29 / 93 ms | |
| Open 300,000 triangles: repair only / with recognition | 0.4 s / 1.2 s | |
| Drill through them, first time / again | 79 / 43 ms | |
| Open 3DBenchy, 4 threads: repair only / with recognition | 0.9 / 3.2 to 4.3 s | |
| The same on 2 threads, with recognition | 5.8 s | |
| Memory for opening it, whole program | 94 MB | |
| Hole / box / flat cut in it, 4 threads | 0.13 / 0.25 / 0.35 s | |

## Not good yet
- **ARM was built but never run**; speed on a tablet is unknown.
- Slower than Manifold for very small solids (by a tenth) and where two surfaces cross everywhere (by a fifth), with slightly more triangles there.
- Recognition takes seconds on models with many small round letters (78,000 triangles: 5 s on this busy laptop). It does not know outlines of free curves pulled upward: such walls become many narrow flat faces. Low-poly figures and text give many faces.
- 3DBenchy opens with about 110 flat and 630 round faces. The hull is one free form; deck, box, cabin walls, chimney and the ground of the letters are faces. Most of the round ones are the tiny roundings of the letters and windows, which are really there. The top edge of the hull is still divided, and the curved roof is two pieces. `find_faces: false` opens it in 1 s as one free form.
- In about 1 of 1,000 meshes made to hurt a place stays in `report.unresolved`: mostly three shells nearly on each other, rounded to a coarse grid.
- `remove` closes a gap across an edge only between flat faces. `move_faces` needs flat faces around the feature. `resize_round` needs a wall that ends in flat circles, or a small change.
- **Rounding and bevel** do not do yet: straight edges beside a cylinder (the upright edges of a D-shaped pin, of a slot whose round ends meet the sides at an angle), edges between two cylinders or on free curves, edges beside a ring or a ball (a second rounding right on the first), an inner corner between a straight and a curved edge, corners with four and more kinked edges of both kinds.
- **Hollow** with exact insides does not do yet: faces of free form, some corners in which four and more faces meet, some places where a round wall cuts another one at a small angle. There the lattice takes over (see "Walls of any form"), unless the walls are as thin as foil for the size of the part: the walls are right, but their inside is one free form, a few percent thicker, with small bevels in its inner edges, and it cannot be edited face by face. No islands are taken out: what hangs inside of a cavity (around an older cavity) stays.
- The inside of a hole's wall is a wider circle with the same number of facets, so it is a bit coarser than the hole. `refined` helps.
- Pulling a face beside a rounding makes a step if the rounding cannot keep its size, as at the round end of a slot.
- Reducing the number of triangles, smoothing, and the exact outline of a face in plane coordinates are missing.
- `thinnest` looks from the middle of each triangle, so on large triangles it can miss a thin place.

## Working on this crate
**Map**
| File | What |
|---|---|
| `geom.rs` `curve.rs` `surface.rs` | points, transforms; plane curves; exact surfaces (closest point, normal, transform, `same`) |
| `exact.rs` | signs of determinants, never wrong |
| `body.rs` | `Solid` (shared, public) around `Body` (crate-internal); `Raw` = parts of a mesh before the proof; `Body::checked` = the only door |
| `par.rs` `job.rs` `error.rs` | work on many cores with the same result for any number of threads; cancel, progress, limits; errors |
| `bvh.rs` | tree of boxes over the triangles: near a box, closest point, pairs of leaves of two trees |
| `cdt.rs` | outlines to triangles: constrained Delaunay, windings, list of flaws instead of a wrong answer |
| `combine/meet.rs` | exact crossings of two solids |
| `combine/weave.rs` | from the crossings to a new closed mesh |
| `make/` | basic shapes; outlines, extrude, revolve, hole cutters |
| `topology.rs` `ask/` | faces, edges, names; picking, pictures, sections, distances, check, refining, slicer mesh, bytes |
| `verify.rs` `specks.rs` | the second look at every result; faces and triangles too small to see |
| `edit/` `mend.rs` | direct changes of finished solids (`blend.rs` rounding and bevel, `hollow.rs`, `field.rs` and `coarser.rs` for walls of any form, `beside.rs` pulling beside a rounding, `remake.rs` new outlines for old faces); small changes to a mesh that keep it closed |
| `open/` | readers, repair, skin of crossing surfaces (`arrange.rs`), fitting and finding of faces |
| `ffi/` | C interface, header, smoke tests |
| `lab/` | stress tests, measurements, referees. Not part of the product |

**Words.** A mesh has *corners*, *sides* (side `h = 3 * triangle + i` runs from corner i to i + 1; `twin[h]` is the same side of the neighbor) and triangles. A *patch* is a surface with its origin; a triangle names its patch. A *face* is one connected piece of a patch, an *edge* a chain of sides between two faces.

**Rules**
- No `unsafe` (`forbid`), no panics on any input: no `unwrap` or index that input can break; `debug_assert!` for what must hold. Errors are values with a kind and a place.
- Every new solid goes through `Solid::from_raw`, which proves it.
- Decisions about sides with `exact`, never by comparing rounded cross products with zero. Lengths are compared with `tol`.
- The same bits everywhere: `libm` instead of `f64::sin` and friends (`sqrt` is fine), no `mul_add`, no results that depend on thread timing or on the order of a `HashMap`.
- Memory for sizes that come from input: `job.room` first. Loops that can take long: `job.check()?` about every millisecond.
- Comments say why, in plain words. Published methods are credited where they are used. Nothing is copied from other programs.
- Tests next to the code for the parts, `tests/` for the whole, and nasty random input by the thousand (`rng.rs`), with a seed in the message.
- Never `OnceLock::get_or_init` with work on many cores inside: a waiting thread can pick up a job that waits for the same value and lock up. `body::once` computes outside of the lock.
- `cargo fmt` before a commit.
