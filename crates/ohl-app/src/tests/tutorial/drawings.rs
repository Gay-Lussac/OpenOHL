// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Chapter 12 of the tutorial (drawings and exports): the profile sheets
//! looked at and written as a PDF, the staking table and its printed
//! sheets, the line as an Excel workbook. Goes on with the project of the
//! chapters before.

use super::*;

/// Where the reader's project is, for the pictures.
const READERS: &str = "/Users/tester/Documents/My first line";

/// The button `label` of the window titled `title`.
fn click_in(h: &mut Harness<'_, App>, title: &str, label: &str) {
    let window = egui::accesskit::Role::Window;
    let w = h.get_by_role_and_label(window, title).rect();
    h.query_all_by_label(label)
        .find(|n| w.contains_rect(n.rect()))
        .unwrap_or_else(|| panic!("no {label} in \"{title}\""))
        .click();
    h.run();
}

/// The chapter, on the open project whose files are in `dir`.
pub(super) fn chapter(h: &mut Harness<'_, App>, dir: &std::path::Path) {
    let out = dir.join("Drawings");
    std::fs::create_dir_all(&out).unwrap();
    // Plans & sheets › Profile sheets…: A3, 1:2000, a PDF, as it opens.
    click(h, "Plans & sheets");
    click(h, "Profile sheets…");
    {
        let r = h.state_mut().ready().unwrap();
        let w = r.drawings.window.as_ref().unwrap();
        assert_eq!((w.page.as_str(), w.hscale, w.vscale), ("A3", 2000.0, 200.0));
        assert_eq!(w.formats, [ohl_drawing::export::Format::Pdf]);
    }
    shot_of(h, "profile-sheets", "Profile sheets");
    // Preview sheet: the first, then the second (▶).
    h.get_by_label("Preview sheet").scroll_to_me();
    h.run();
    click(h, "Preview sheet");
    let drawn = |a: &mut App| {
        let d = &a.ready().unwrap().drawings;
        !d.sheet_drawing() && d.sheet_previewed().is_some()
    };
    wait(h, "the first sheet", drawn);
    h.get_by_label("Sheet 1 of 2");
    // It opened beside the settings, not over them.
    let settings = crate::export_form::place(&h.ctx, "Profile sheets").unwrap();
    let preview = crate::tests::tool_shots::window_rect(h, "Sheet preview").unwrap();
    assert!(
        preview.width() > 440.0 && !preview.intersects(settings),
        "{preview:?} {settings:?}"
    );
    click_in(h, "Sheet preview", "▶");
    wait(h, "the second sheet", drawn);
    h.get_by_label("Sheet 2 of 2");
    let warnings = |h: &mut Harness<'_, App>| {
        let d = &h.state_mut().ready().unwrap().drawings;
        d.sheet_previewed().unwrap().unwrap().1
    };
    let said = warnings(h);
    assert!(
        said.len() == 1 && said[0].starts_with("structure tops cut"),
        "{said:?}"
    );
    shot_of(h, "sheet-preview", "Sheet preview");
    // Use 1:500: the sheet drawn again, nothing cut, the button gone.
    click_in(h, "Sheet preview", "Use 1:500");
    {
        let r = h.state_mut().ready().unwrap();
        assert_eq!(r.drawings.window.as_ref().unwrap().vscale, 500.0);
    }
    h.step();
    wait(h, "the sheet drawn again", drawn);
    assert_eq!(warnings(h), Vec::<String>::new());
    assert!(h.query_by_label_contains("Use 1:").is_none());
    shot_of(h, "sheet-preview-500", "Sheet preview");
    click_in(h, "Sheet preview", "Close window");
    {
        let r = h.state_mut().ready().unwrap();
        assert!(r.drawings.window.as_ref().unwrap().sheet_preview.is_none());
    }
    // Choose… is a native dialog: the folder set, for the picture as the
    // reader sees it. Export.
    let folder = |h: &mut Harness<'_, App>, to: std::path::PathBuf| {
        let r = h.state_mut().ready().unwrap();
        r.drawings.window.as_mut().unwrap().out = Some(to);
        h.run();
    };
    folder(h, std::path::Path::new(READERS).join("Drawings"));
    shot_of(h, "profile-sheets-export", "Profile sheets");
    folder(h, out.clone());
    click_in(h, "Profile sheets", "Export");
    wait(h, "the drawings", |a| {
        (a.ready().unwrap().drawings.job.as_ref()).is_some_and(|j| j.done.is_some())
    });
    let said = {
        let r = h.state_mut().ready().unwrap();
        r.drawings
            .job
            .as_ref()
            .unwrap()
            .done
            .clone()
            .unwrap()
            .unwrap()
    };
    assert!(
        said.contains("1 file written to") && !said.contains('⚠'),
        "{said}"
    );
    let pdf = std::fs::read(out.join("alignment_1.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    // (For the picture: the reader's folder.)
    {
        let r = h.state_mut().ready().unwrap();
        let theirs = format!("{READERS}/Drawings");
        let shown = said.replace(&out.display().to_string(), &theirs);
        r.drawings.job.as_mut().unwrap().done = Some(Ok(shown));
    }
    shot_of(h, "drawings-done", "Exporting drawings");
    // The first sheet as a picture (the PDF's own page).
    if let Some(to) = rendering() {
        let r = h.state_mut().ready().unwrap();
        let mut w = r.drawings.window.clone().unwrap();
        w.formats = vec![ohl_drawing::export::Format::Png];
        w.dpi = 90.0;
        w.out = Some(dir.join("Pictures"));
        let input = crate::drawings::Input::new(&r.model, 0, &w).unwrap();
        crate::drawings::run(&input, &|_, _| {}).unwrap();
        assert!(IMAGES.contains(&"sheet"));
        std::fs::copy(
            dir.join("Pictures/alignment_1-sheet-01.png"),
            std::path::PathBuf::from(to).join("tutorial-sheet.png"),
        )
        .unwrap();
    }
    click(h, "Close");
    h.state_mut().ready().unwrap().drawings.window = None;
    h.run();

    // Project › Structures › Staking table…
    crate::tests::line_menu(h, "Structures");
    click(h, "Staking table…");
    wait(h, "the staking table", |a| {
        let s = &a.ready().unwrap().staking;
        !s.running() && s.result.is_some()
    });
    shot_of(h, "staking-table", "Staking table");
    h.get_by_label("Export CSV…");
    h.get_by_label("Sheets (HTML)…");
    {
        // Sheets (HTML)… asks for the file (a native dialog): written here.
        let r = h.state_mut().ready().unwrap();
        let Some(Ok(s)) = &r.staking.result else {
            panic!("no staking table");
        };
        assert_eq!(s.table.rows.len(), POINTS.len());
        let ids: Vec<String> = (s.table.rows.iter()).map(|s| s.structure.clone()).collect();
        let file = dir.join("staking-sheets.html");
        let said = crate::staking::sheets_to(s, &ids, &file);
        assert!(said.contains("6 sheet(s)"), "{said}");
        r.staking.open = false;
    }
    h.run();

    // File › Export › The line…: the workbook.
    click(h, "File");
    h.get_by_label_contains("Export").hover();
    h.run();
    click(h, "The line…");
    wait(h, "the formats", |a| a.plugins.formats.is_some());
    h.state_mut().plugins.window.as_mut().unwrap().format = "xlsx".into();
    h.run();
    h.get_by_label("Export to…");
    shot_of(h, "export-line", "Export");
    // Export to… is a native dialog: the file given. Written, the window
    // closes and the status bar says where.
    let export = |h: &mut Harness<'_, App>, format: &str, file: &std::path::Path| {
        {
            let w = h.state_mut().plugins.window.as_mut().unwrap();
            w.format = format.into();
            w.waiting = Some(file.to_owned());
        }
        h.step();
        wait(h, format, |a| {
            let w = a.plugins.window.as_ref();
            w.is_none_or(|w| w.waiting.is_none() && !w.busy)
        });
    };
    let book = dir.join("My first line.xlsx");
    export(h, "xlsx", &book);
    assert!(h.state().plugins.window.is_none());
    assert!(std::fs::read(&book).unwrap().starts_with(b"PK"));
    let (said, wrong) = h.state_mut().ready().unwrap().status.clone().unwrap();
    assert!(
        said.starts_with("exported ") && said.contains("My first line.xlsx") && !wrong,
        "{said}"
    );
    // Google Earth needs to know where on Earth the line is: refused, in
    // the window.
    click(h, "File");
    h.get_by_label_contains("Export").hover();
    h.run();
    click(h, "The line…");
    export(h, "kmz", &dir.join("My first line.kmz"));
    let why = h.state_mut().plugins.window.take().unwrap().error.unwrap();
    assert!(why.contains("KML needs a real coordinate system"), "{why}");
    h.run();
}
