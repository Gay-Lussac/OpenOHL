# 12. Drawings and exports

<img src="../images/tutorial/tutorial-sheet.png" alt="You will end with this: a sheet of the line, the plan above the profile" width="400">

**Goal:** draw the line on paper, make the list a survey crew works from, and
give the line to somebody who does not have OHL-Design.

You need the line of chapters 1 to 5. Nothing here changes it.

## The line on paper

A **profile sheet** shows the line from the side, with the ground and the
wires, and above it from the top. A long line takes several sheets.

1. Choose **Plans & sheets › Profile sheets…**. The settings are ready for a
   first drawing: A3 paper, 1 cm for 20 m along the line (*1:2000*), a PDF.

   ![The Profile sheets window as it opens: A3, horizontal 1:2000, vertical
   1:200, PDF ticked](../images/tutorial/tutorial-profile-sheets.png)

2. Near the bottom of the window tick **Preview sheet**. A second window
   opens on its left and shows the first sheet as it will be drawn.
3. In the preview click **▶**, for sheet 2 of 2. The wires leave the drawing
   at the top, and an orange line says so: *Structure tops cut at the top of
   the profile*.

   ![The Sheet preview: sheet 2, the wires cut at the top of the
   profile](../images/tutorial/tutorial-sheet-preview.png)

4. Heights are drawn ten times larger than lengths here, too large for this
   hill. Under the orange line click **Use 1:500**, the first usual scale at
   which everything fits. In the **Profile sheets** window the row **Scale**
   now says *vertical 1: 500*; you can type any other scale there.
5. The preview draws the sheet again. The structures stand whole, and the
   orange line is gone.

   ![The same sheet at 1:500: the structures and all the wires fit
   in](../images/tutorial/tutorial-sheet-preview-500.png)

6. Close the preview (its **×**).
7. At the bottom of the **Profile sheets** window click **Choose…** and
   choose a folder for the file, for example a new one, *Drawings*, beside
   your project.

   ![The Profile sheets window with the folder chosen and the vertical scale
   at 1:500](../images/tutorial/tutorial-profile-sheets-export.png)

8. Click **Export**, at the bottom. A small window says *1 file written to*
   your folder. Click **Close**, and close the **Profile sheets** window.

   ![The export's result: one file
   written](../images/tutorial/tutorial-drawings-done.png)

9. Open the folder. **alignment_1.pdf** has two pages, one for each sheet:
   T1 to T4 and T4 to T6.

## The list for the survey crew

Before anything is built, somebody goes out and marks where each structure
stands. The **staking table** says where.

1. Choose **Project › Structures › Staking table…**. There is one row for
   each structure: its *Station* (how far along the line), its coordinates,
   the height of the ground, and the angle the line turns there. Only T4 has
   one: 26.57° to the left.

   ![The Staking table: a row for each of the six structures with its
   station, spans and
   coordinates](../images/tutorial/tutorial-staking-table.png)

2. Click **Export CSV…** and choose where to save it. A CSV file opens in any
   spreadsheet program.
3. Click **Sheets (HTML)…** and save it too. It opens in a web browser, with
   a page to print for each structure.
4. Close the window.

## The line for other programs

1. Choose **File › Export › The line…**.
2. Under **format** choose **xlsx**, an Excel workbook: the structures, the
   sections, and every span with its sag and tension in every weather case.

   ![The Export window: the format xlsx
   chosen](../images/tutorial/tutorial-export-line.png)

3. Click **Export to…** and choose where to save it. The window closes, and
   the status bar at the bottom says what was written.

## What you should see

Four files: the PDF, the CSV, the page for the browser and the workbook. Open
the workbook: its sheet *Structures* has the same six structures as your line.

> **If Export says "choose an output folder":** click **Choose…** first
> (step 7).

> **If you change the line afterwards:** the files stay as they were. Export
> again; the settings of the window are kept with the project.

<details>
<summary>Why it works this way</summary>

A sheet always ends at a structure, never in the middle of a span, so each
span can be measured on one sheet. The next sheet begins at the same
structure.

The dashed red line above the ground is the clearance the ground rule asks
for ([chapter 8](08-checks.md)): a wire below it hangs too low. A wire above
it is not proof that all is well, because the wires are drawn in one weather
case only, *everyday*, and hang lower when they are hot. The check of chapter
8 decides. Under **Weather cases per circuit** you choose another case to
draw.

The other formats of **The line…** are for maps and for other design
programs. Those for Google Earth (*kml*, *kmz*) need a project that knows
where on Earth it is. This one counts its metres from a point of its own
([chapter 1](01-new-project.md)), so they are refused, with the reason.

</details>

Read more: [Profile sheets](../user-guide/profile-sheets.md),
[Drawings and profile exports](../user-guide/drawings.md),
[Staking table](../user-guide/staking-table.md),
[Import and export](../user-guide/import-export.md).

Next: [13. Working together](13-together.md).
