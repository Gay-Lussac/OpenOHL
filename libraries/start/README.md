# Libraries to start with

Profiles, steels, bolts and foundation parts of common sizes, so that a new
project does not begin empty. Built, in active development (not approved
yet). They come from free data, each entry with where it is from; they are
not a maker's or a standard's table. **Compare every size and strength you
use with your supplier's before a real design.** Strengths are minimum or
characteristic values: no design code's factor is in them.

Nothing here is used by itself: a library counts once it is brought beside a
structure (OHL-Structure, *New structure* or the *Libraries* panel) or an entry
is taken into the library of parts (OHL-Foundations). The files in
`../sections` and `../bolts` are others: invented examples.

| Folder | Files |
|---|---|
| `sections` | European steels; equal angles; unequal angles; channels UPE, UAP; round tubes |
| `bolts` | metric bolts M12 to M30 |
| `foundation-parts` | European concretes; European reinforcing steels; bars and casings of micropiles; metric anchor bolts |

## Where the values come from

| Source | What of it is here | Licence | Text |
|---|---|---|---|
| Blueprints, <https://github.com/Blueprints-org/blueprints>, at `ee03e45eaaa6` (2026-12-14), Copyright © 2025 Blueprints | dimensions of angles and round tubes; stiffness and density of steel; strengths and areas of bolts; concretes; reinforcing steels | MIT | [Blueprints-MIT.txt](licences/Blueprints-MIT.txt) |
| BOLTS, <https://github.com/boltsparts/BOLTS_archive>, at `05a2acd1f777` (2022-11-02), © 2016 Bernd Hahnebach (angles, channels), © 2013 Johannes Reinhardt (bolts, nuts) | dimensions of equal angles, channels, bolt heads and nuts | LGPL-2.1-or-later | [LGPL-2.1.txt](licences/LGPL-2.1.txt) |
| FHWA-SA-97-070, *Micropile Design and Construction Guidelines*, US Federal Highway Administration, June 2000 | bars and casings of micropiles | none needed: a report of the United States government, no rights reserved in it | |

The values were put into OpenOHL's formats on 2026-12-25, and the section values
of the angles worked out; these files are the source form, to be changed and
passed on under the same terms. Both licences go together with OpenOHL's own,
AGPL-3.0-or-later: the MIT licence asks that its notice stays with the copies
(it is here and in the packages' `THIRD-PARTY-NOTICES.txt`); LGPL 2.1 "or
later" may be taken as LGPL 3, which is GPL 3 with permissions added, and GPL 3
and AGPL 3 allow a work of both (section 13 of each). What comes from BOLTS stays
under the LGPL. This is how the terms were read, not legal advice.
