# Wire colours from a plugin

*Built, in active development (not approved yet).* **Project › Sections ›
Wire colours from a plugin…** in OHL-Design (2026-10-27): a plugin in use
that suggests wire colours — a utility's colour table by owner, voltage,
frequency and phase, for example — gives a colour for each **circuit
and phase**; one that suggests system styles gives each **electrical
system** its colour, per phase the **line code** that tells the phases
apart when wires are drawn by system, and its **phase angles**. They
are shown first; nothing changes until **Apply**, and then only what is
ticked, as one command (Edit › Undo takes it back). The plugins'
interface: [Wire colour presets](../development/plugins.md#wire-colour-presets)
and [System styles](../development/plugins.md#system-styles).

![The Wire colours from a plugin window with the test plugin wire-colours: its Wire colours from a plugin: user guide button, the grey sentence on what a plugin suggests, plugin wire-colours with Ask the plugin; Wires (sections) with circuit, phase, system, sections and colour: Branch L1 earthed with an orange swatch #ff8000, Example 1 L1 and L2 on the 220 kV example system with none (no colour suggested); no Electrical systems table and no ticks for systems or angles, as this plugin suggests none; the tick the wires' colours, for sections without a colour; 1 section change colour, 0 systems change; Apply](../images/settings/wire-colours-1.png)

*The test plugin's suggestions for the example line (invented colours). It suggests no systems: their table and their two ticks show only for a plugin that does.*

![Three phases of one system drawn by system: the first solid, the second dash-dot, the third dash-dot-dot, in the system's colour; an earth wire grey](../images/settings/wire-line-codes.svg)

*Drawn by system (View › Display options › Wire colours), the line code
tells the phases apart.*

| Control | Unit | Default | Allowed | What it does — what changes |
|---|---|---|---|---|
| **Wire colours from a plugin: user guide ↗** | | | | Opens this page. |
| **plugin** | a plugin | the first in use offering wire colours or system styles | the plugins in use with the extension point `wire-colours` or `system-styles` (File › Plugins › Plugin manager) | The plugin asked. Another plugin: its answer is asked again. None in use: the window says so (in red) and shows nothing else. |
| **Ask the plugin** | | | | Sends the line's circuits and phases (with their systems, voltages and frequencies) and its electrical systems to the plugin; a spinner and *asking…* while it answers. Nothing changes in the line. |
| **Wires (sections)** — circuit, phase, system, sections, colour | | | | One row per circuit and phase: its system (*earthed* for earth wires), how many sections it has, and the colour suggested (a swatch and its code; *none* where the plugin gives none). |
| **Electrical systems** — system, kV, colour, phases: line code, angle | | | | One row per system: its voltage, the colour suggested, and per phase its line code (`·` none) and angle in degrees. Shown when the plugin suggests a system style or angle. |
| **the wires' colours, for** | tick | ticked | | Applies the colours to the sections' colour column (Sections table). Shown when the plugin suggests colours. Display only: no result changes. |
| **sections without a colour** / **every section** | choice | sections without a colour | | Only the sections with no colour of their own, or every section (overwriting the colours given). |
| **the systems' colours and line codes** | tick | ticked | | Applies the systems' colours and line codes (Systems table). Shown when the plugin suggests them. Display only. |
| **the phase angles** | tick | **off** | | Applies the phases' angles to the systems. **They feed the electrical calculations** (magnetic and electric fields, line parameters, the conductor surface gradient): off unless asked, so a plugin's table never changes a result without a tick. Shown when the plugin suggests angles. |
| *n sections change colour, m systems change* | | | | What Apply will change, as ticked. |
| **Apply** | | | | One command of the line: every change ticked (Edit › Undo takes it back as one). Greyed when nothing would change or the project is read-only (said in red). The window then says what was done, or why not. |

**Where the colours show.** The wires are drawn by **conductor paths**
(each section's colour, else its phase's) or by **systems, phases by
line code** (each system's colour; its first phase solid, the second
·–·–, the third ·––·––, then again; earth wires grey): View › Display
options › Wire colours ([OHL-Design › menus](desktop-app.md#menus-quick-bar-and-pages)).

**Good to know.** The colours and line codes change nothing computed.
The phase angles do: check them against the line's phasing before
ticking (the theory of the fields takes each phase's angle as given,
[Magnetic field](../theory/magnetic-field.md)). The test plugin
`plugins/tests/wire-colours` shows the interface with invented colours.
