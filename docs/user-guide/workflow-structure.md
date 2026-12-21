# A structure from geometry to joints

The work on one structure in OHL-Structure, from its stick figure to its
joints laid out, step by step. Each step names the window or panel and
links its section of the reference, where every control is explained;
this page says only the order and what each step needs. The levels are
those of [Structure detail levels](../development/structure-detail.md):
**1** the points where the strings hang, **2** a body of sticks (the
outline), **3** the full design (every member with its cross-section,
the supports), **4** the joints detailed. The words are those of the
[Glossary](glossary.md). Built, in active development (not approved yet);
every result must be checked by a qualified engineer.

New to it? Two tutorials do the work on an invented structure, with the
reasons: [a lattice pylon](../tutorial/structure-lattice.md) and [a
pole](../tutorial/structure-pole.md) from nothing.

## 1. The file

1. **Start OHL-Structure** ([Starting it](structure-app.md#starting-it)):
   File › [New structure](structure-app.md#new-structure) — empty (level
   1) or from a template — or File › Open. A structure placed on a line
   comes from OHL-Design: **Open in OHL-Structure…** in its properties
   ([Started for a placed structure](structure-app.md#started-for-a-placed-structure)),
   with the line's forces and links.
2. **What is still missing** for the next level: View › [To do](structure-app.md#to-do).

## 2. Geometry (level 1)

1. **Attachment points and strings**: Geometry › Points & strings
   ([Attachment points](structure-geometry.md#attachment-points),
   [Strings](structure-geometry.md#strings)).
2. **Wire points and sets** (the set numbers the line strings to):
   Geometry › Wire points & sets ([Wire points](structure-geometry.md#wire-points),
   [Sets](structure-geometry.md#sets)).
3. **Its name and fields**: Geometry › [Structure fields](structure-geometry.md#structure-fields).

## 3. Body (level 2: the outline)

1. **Joints and members**: Body › [Joints](structure-body.md#joints),
   [Members](structure-body.md#members) — typed, or drawn with the
   [3D view's tools](structure-tools.md).
2. **Or generated**: Body › [Generators](structure-body.md#generators)
   (legs and panels, crossarms, the peak, a face copied, symmetry).
3. **A pole** instead of a lattice: Body › [Pole](structure-body.md#pole);
   **extensions** under the body: Body › [Extensions](structure-body.md#extensions).
4. **The attachment points on the body**: the Link tool
   ([Attachment points, joints and the Link tool](structure-geometry.md#attachment-points-joints-and-the-link-tool)).

![The Generators panel with the legs-and-panels form open: the widths at the feet and at the waist, the panels with their bracing, and the preview of what it builds](../images/structure-app/structure-generators.png)

## 4. Design (level 3)

1. **Supports**: Design › [Supports](structure-design.md#supports).
2. **Cross-sections and materials**: Design ›
   [Cross-sections & materials](structure-design.md#cross-sections--materials),
   and the members' sections in [Member cross-sections](structure-design.md#member-cross-sections)
   and [Groups](structure-design.md#groups); a pole's: [Pole design](structure-design.md#pole-design).
3. **Or proposed**: Design › [Create the members from the outline](outline-members.md#create-the-members-from-the-outline)
   gives every stick of the outline a section that passes the check.

## 5. Loads and results

1. **Load cases**: Loads › [Load case editor](structure-loads.md#load-case-editor),
   the line's cases ([Take the line's load cases](structure-loads.md#take-the-lines-load-cases))
   or a design code's ([Load cases from a design code](structure-loads.md#load-cases-from-a-design-code));
   the loads at each point: [Load table](structure-loads.md#load-table),
   [Line loads](structure-loads.md#line-loads).
2. **The analysis**: Results › [FE results](structure-results.md#fe-results)
   — forces, deflections and each member's usage.
3. **Lighter or stronger members**: Design ›
   [Choose the members](member-sizing.md#choose-the-members) — the
   lightest section per group that passes, proposed; Apply is one undo
   step. Run the results again after.

## 6. Joints (level 4)

1. **Before the layout**: Design › [Orient angles](joint-layout.md#orient-angles)
   (how each angle member is turned), [Bolt grade](bolt-grade.md#bolt-grade),
   [Detailing practice](detailing-practice.md#detailing-practice) (the
   shop's rules).
2. **The layout**: Design › [Lay out joints](joint-layout.md#lay-out-joints)
   — bolts, plates and laps at every joint it can lay out.
3. **The joints left**: Design › [Review the joints left](joint-review.md#review-the-joints-left),
   each with its reason; one joint at a time in [Joint details](structure-joints.md#joint-details)
   ([Solve the clashes](joint-layout.md#solve-the-clashes),
   [Apply this joint's detail to similar joints](joint-layout.md#apply-this-joints-detail-to-similar-joints)),
   drawn in [the Detail view](structure-joints.md#the-detail-view) and
   corrected with [its tools](structure-tools.md#the-detail-views-tools).
4. **A member's ends together**: [Member details](structure-joints.md#member-details),
   [Continuous members](structure-design.md#continuous-members).

![Joint details on joint N2 of an invented angle tower: the joint chosen with its completeness, its group, how the members are checked, the drawings and the connections table with a row per member end](../images/structure-app/structure-joint-details.png)

## 7. Quantities, files and back to the line

1. **Weight and quantities**: Design › [Weight & quantities](structure-design.md#weight--quantities).
2. **Files for others**: File › Export (IFC, SAF, CSV;
   [Export options](structure-app.md#export-options)).
3. **Save** ([Undo, saving, closing](structure-app.md#undo-saving-closing));
   the line's load cases kept with the structure:
   [Store in the structure file](structure-loads.md#store-in-the-structure-file).
   Once saved, OHL-Design reads the type again and every structure of
   the type follows ([The line's links](structure-app.md#the-lines-links-from-ohl-design)).
