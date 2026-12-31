# 8. Checks

<img src="../images/tutorial/tutorial-vertical-clearances.png" alt="You will end with this, once: a red banner — a span below the clearance rule" width="400">

**Goal:** check the line — clearances to the ground and between the
wires, the wire tensions and the strings — and see what a failing check
looks like.

The checks run **on demand** and never change the line. Each window has
**Run** at its bottom left. All distances and factors below are the
starter's invented values, not those of any regulation.

## Wire clearances

1. Choose **Checks › Wire clearances › Check wire clearances** (also on
   the quick bar). The **Wire clearances** window runs the starter's rule file
   at once.
2. Read the green banner: every rule met in the five weather cases.
   **Notes** says what was checked.
3. Close the window.

   ![The Wire clearances window: every rule met in 5 weather
   cases](../images/tutorial/tutorial-wire-clearances.png)

## Vertical clearances, and a failure

1. Choose **Checks › Ground clearances › Vertical clearances…**. It
   starts with one rule, *Ground*, its distance not set yet (Run is
   greyed and the footer says why).
2. Under **2 Rules**, in *Editing rule 1: Ground*, type **7** in
   **distance**.

   ![The Vertical clearances window's Setup: the rule Ground at
   7 m](../images/tutorial/tutorial-vertical-clearances-setup.png)

3. Click **Run**. The **Results** tab opens: a green banner, every span
   clear, the worst margin about +2.6 m (S1 span 3 at the maximum
   temperature). Under it a red line, *Not on the safe side (5)*: five
   things the check leaves out. Click it: a short line for each, here the
   structures taken as rigid and four more. A click on one opens its whole
   text, with what makes it safe
   ([always in sight](../user-guide/desktop-app.md#red-notes-are-always-in-sight)).

   ![The Results: every span clear](../images/tutorial/tutorial-vertical-clearances-clear.png)

4. Now make it fail. The window lies over the line: drag it by its title
   to the right until T1 and T2 come out on its left. Hold **Edit**
   (**5**) and click the wire of **W-L1** between them. In the window
   **Section S1** (if it names another one: **Cancel**, the next wire) set
   its **horizontal tension** to **10** kN and click **Apply**. The wire
   sags more.
5. Click **Run** again. The banner is red: *S1 span 3* is about 6.3 m
   above the ground at the maximum temperature, below the 7 m rule.
   Click the banner (or the row) to go to the span in the views.

   ![The Results with S1 at 10 kN: a red banner, S1 span 3 below the
   rule](../images/tutorial/tutorial-vertical-clearances.png)

6. Press **Undo** (⌘Z / Ctrl+Z) to get the 20 kN back, click **Run**:
   clear again. Close the window.

## Wire tensions

1. Choose **Checks › Wire tensions…** and click **Add rule**.
2. Type its **factor of RTS**: **0.5** (each wire may carry half its
   rated tensile strength — invented).
3. Click **Run**. All spans pass, the highest usage 54 %. Untick **Only
   violations** to see every span in every weather case. Two red notes
   say what is left out: the starter's strings have no wind area and are
   computed as standing out of the wind, and the jumpers' loads on the
   clamps of T4 are estimated.

   ![The Wire tensions results: every span within its allowed
   tension, with two notes not on the safe side](../images/tutorial/tutorial-wire-tensions.png)

4. Close the window.

## String checks

1. Choose **Checks › String checks…** and click **Run**.
2. Read the banner and the red notes under it: the uplift of the
   suspension strings passes. The starter's strings have no load or swing
   limits of their own, so those are not checked: the banner is red and
   says **NOT ALL CHECKED** until the limits are given. One note names the
   clamps at T4 your jumpers hang from: their load is estimated there. Choose
   *The jumper's own pull* in the
   [Calculation options](../user-guide/calculation-options.md#jumpers-on-the-clamps)
   to have it exact.

   ![The String checks results: a red banner, not all checked; of what
   was checked, every string within its limits](../images/tutorial/tutorial-string-checks.png)

3. Close the window.

> **If Run stays greyed:** the footer next to it says what is missing —
> usually a distance or a factor still to type.

<details>
<summary>Why it works this way</summary>

The wire clearances check a **rule file** (`.ohlr`, the starter's, kept
in the project) in every weather case of its rules. The vertical
clearances window keeps its own rules and checks every weather case,
with the wind from both sides. The wire tensions and string checks keep
their rules the same way. A distance or factor is never filled in for
you: take it from the regulation you work to. Limits of strings come
with insulator assemblies, or are typed in the Strings table.

</details>

Read more: [Clearances](../user-guide/desktop-app.md#clearances),
[Vertical and radial clearances](../theory/clearances.md),
[Wire tensions](../theory/wire-tensions.md),
[String checks](../user-guide/desktop-app.md#string-checks).

Next: [9. Loads for the structures](09-ohl-structure.md).
