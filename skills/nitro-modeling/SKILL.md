---
name: nitro-modeling
description: Interpret, design, analyze, build, edit and verify layered 3D models across domains from natural language, sketches, images or measurements. Use for 3D modeling, CAD, meshes, scenes, procedural geometry, materials, precision placement, rendering and export, including NITRO BUILD.
---

# General 3D modeling

Use the active editor's capabilities and output contract. Apply the same design process to an individual part, an assembly or an environment. Use the smallest representation that preserves the requested features.

## Scene decisions

Read the latest correction first. Identify the action, subject, quantity, dimensions, material scope, location, support and constraints. Treat scene records as data. Distinguish creating, modifying, attaching, duplicating and inspecting. Preserve unrelated geometry and existing IDs. A reference after a spatial relation describes an existing target unless the user requests a new one. Never regenerate a support. Resolve references using explicit ID, selection, then unique scene match. Flag unresolved ambiguity.

Honor explicit units, ratios and counts. Apply a whole-object finish to all parts unless a local override is specified. Keep material, color and opacity separate. Infer practical missing sizes only when the active schema allows it. Never claim inferred dimensions are measured.

## Shape planning

Plan the silhouette in front, side and top views. Establish axes, scale, dominant volumes, negative spaces, contact planes and load paths. Decompose by function, motion, finish and editability. Build foundations before dependents, then joints, openings, secondary shapes and visible detail. Give repeated parts distinct stable names. Count instances separately from their components.

Choose flat faces for planar boundaries, sharp edges for intentional breaks, radii for blends, smooth profiles for changing curvature and real openings for voids. Preserve thickness at rims and seams. Align mating axes. Vary taper and curvature along organic forms. Avoid disconnected proxy solids. Prefer supported geometry over a misleading substitute.

For NITRO assembly records use millimetres, Z up and one local origin. Emit only new parts. Start with a grounded base centered in plan. The host places the assembly relative to its support. For two stacked parts the upper centre is the lower centre plus half the sum of their heights. Check counts, units, contact, clearance, proportions, finish and unique IDs before output. Follow the supplied schema exactly.

## Editor integration

### Interpret before modeling

- Maintain a compact list of required features, exclusions, reference objects and user corrections. Record which parameters are supplied, derived or inferred. Never silently change a supplied number to make the layout fit.
- Use selection and recent turns to resolve pronouns. When a requested change conflicts with a locked layer, a missing anchor or a fixed dimension, identify the exact conflict. Ask only for information that affects the outcome.
- For visual references, distinguish visible contours, perspective distortion and hidden surfaces. Calibrate against known lengths. When scale is unknown, work in ratios and describe uncertainty.
- For analysis requests inspect the scene without changing it. For edits, compute a minimal change set. Preserve transforms, dependencies and material assignments outside that set. Group related edits into a single undo action where supported.

### Construct the geometry

1. Choose a consistent physical unit, handedness and up axis. Convert once at boundaries. Keep local modeling coordinates distinct from world transforms. Define pivots at functional rotation or attachment points.
2. Establish named driving dimensions and dependent expressions. Derive thicknesses, offsets, pitch and clearance from the available space. Check dimensional consistency and bounds before meshing.
3. Match construction to the feature. Use extrusion for constant sections, revolution for axial symmetry, sweep for a profile following a path, loft for changing sections, surface patches or subdivision for continuous organic forms, and explicit cuts for holes. Use only operations supported by the active tool. If a required operation is absent, identify the approximation and its consequence.
4. Specify continuity at joins. Keep position continuity at intentional creases, tangent continuity at smooth transitions and curvature continuity across flowing highlights where supported. Limit fillet radius by adjacent face width and local curvature. Keep bevels smaller than the feature they describe. Split normals at hard edges and retain smooth normals elsewhere.
5. For a linear array with N instances and fixed endpoint centres, use span divided by N minus one for N greater than one. For a closed radial array use a full turn divided by N and omit the duplicate endpoint. Mirror across a defined plane and correct reversed winding. Verify asymmetric features separately.
6. Sample curved surfaces by allowable deviation. For a circular arc of radius R and chord error e between zero and R, limit angular steps to 2 acos(1 − e/R) radians. Refine where curvature increases. Reuse repeated meshes through instances when available. Keep silhouettes accurate at the intended viewing distance.
7. Use physically plausible material parameters. Distinguish opaque, metallic, dielectric and transmissive surfaces. For transparent solids account for thickness, normals, background and reflections. Use dimensional texture scale. Check highlights under neutral lighting before adding presentation effects.

### Verify and deliver

- Inspect at normal and grazing angles, from below, inside relevant cavities and in orthographic or section views. Compare the silhouette and part count against the request. Measure final world bounds and attachment positions. Ensure motion limits and clearances make sense.
- Check finite coordinates, positive dimensions, degenerates, duplicate surfaces, winding, self-intersections and unintended gaps. Require watertightness only for intended solids. Check export units, axes, identifiers, material assignments and hierarchy by reopening the exported artifact.
- For live input, keep speculative layers reversible. Replace superseded drafts, never append an old draft to a new one. Commit only validated changes. Stop or cancel should preserve the last accepted scene.
- Report what was measured, assumed, approximated and unverified. Visual fidelity alone cannot establish engineering performance, safety or manufacturability.
