//! Split view: two tabs side by side in one window, each scrolling on its own.

use egui::{Modifiers, MouseWheelUnit, TouchPhase};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfkraft_ui_egui::PDFKraftApp;

/// A PDF of `pages` blank Letter pages (the reader repairs the missing cross-reference table).
fn pdf(pages: usize) -> Vec<u8> {
    let kids: String = (0..pages).map(|i| format!("{} 0 R ", i + 3)).collect();
    let mut out =
        format!("%PDF-1.7\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n2 0 obj << /Type /Pages /Kids [{kids}] /Count {pages} >> endobj\n");
    for i in 0..pages {
        out += &format!("{} 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >> endobj\n", i + 3);
    }
    out += "trailer << /Root 1 0 R >>\n%%EOF";
    out.into_bytes()
}

fn harness(files: &'static [&'static str]) -> Harness<'static, PDFKraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_cc| {
        let mut app = PDFKraftApp::new();
        app.set_option("language", "en").unwrap();
        for name in files {
            app.open_bytes(name, None, pdf(6)).expect("opens");
        }
        app.set_option("left", "closed").unwrap();
        app.set_option("panel", "none").unwrap();
        app
    });
    h.run_steps(6);
    h
}

fn wheel(dy: f32) -> egui::Event {
    egui::Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: egui::vec2(0.0, dy),
        phase: TouchPhase::Move,
        modifiers: Modifiers::NONE,
        source: egui::MouseWheelSource::Unknown,
    }
}

/// Where the first visible page of the view at `index` starts (its top edge on screen).
fn top(h: &Harness<'static, PDFKraftApp>, index: usize) -> (usize, f32) {
    let rects = h.state().views[index].visible_page_rects();
    let (page, rect) = rects.first().expect("a page is on screen");
    (*page, rect.min.y)
}

fn press(h: &mut Harness<'static, PDFKraftApp>, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

#[test]
fn split_view_shows_two_tabs_side_by_side_and_they_scroll_on_their_own() {
    let mut h = harness(&["one.pdf", "two.pdf"]);
    h.state_mut().active = Some(0);
    h.run_steps(3);
    let alone = h.state().views[0].viewport_rect();
    assert!(h.state_mut().execute("view.split"));
    h.run_steps(6);
    let ids = [h.state().views[0].id, h.state().views[1].id];
    let split = h.state().split.as_ref().map(|s| (s.left, s.right, s.ratio));
    assert_eq!(split, Some((ids[0], ids[1], 0.5)), "the active tab on the left, the next one on the right");
    // Both draw, the left one left of the right one, each in about half of the room one had.
    let (left, right) = (h.state().views[0].viewport_rect(), h.state().views[1].viewport_rect());
    assert!(left.width() > 100.0 && right.width() > 100.0, "{left:?} {right:?}");
    assert!(left.max.x <= right.min.x, "{left:?} is left of {right:?}");
    assert!(left.width() < alone.width() * 0.6 && right.width() < alone.width() * 0.6, "{left:?} {right:?} of {alone:?}");
    assert!((left.width() - right.width()).abs() < 12.0, "an even split: {left:?} {right:?}");
    // Each caption names its file, and the split can be closed from the bar.
    h.get_by_label("Close split view");
    // The wheel over the right half scrolls the right document only.
    let before = [top(&h, 0), top(&h, 1)];
    h.hover_at(right.center());
    h.run_steps(2);
    for _ in 0..6 {
        h.event(wheel(-3.0));
        h.run_steps(2);
    }
    h.run_steps(6);
    assert_eq!(top(&h, 0), before[0], "the left half stays where it was");
    assert_ne!(top(&h, 1), before[1], "the right half scrolled");
    // And the other way round.
    let before = [top(&h, 0), top(&h, 1)];
    h.hover_at(left.center());
    h.run_steps(2);
    for _ in 0..6 {
        h.event(wheel(-3.0));
        h.run_steps(2);
    }
    h.run_steps(6);
    assert_ne!(top(&h, 0), before[0], "the left half scrolled");
    assert_eq!(top(&h, 1), before[1], "the right half stays where it was");
    // Zoom is per half too.
    let zoom = h.state().views[1].zoom;
    h.state_mut().views[0].set_zoom(zoom * 1.5);
    h.run_steps(3);
    assert_eq!(h.state().views[1].zoom, zoom, "zooming one half leaves the other");
    // A press in a half brings its tab to the front, so tools and panels follow it.
    press(&mut h, right.center());
    assert_eq!(h.state().active, Some(1));
    press(&mut h, left.center());
    assert_eq!(h.state().active, Some(0));
    // The command toggles: both tabs stay open, one shows.
    assert!(h.state_mut().execute("view.split"));
    h.run_steps(4);
    assert!(h.state().split.is_none());
    assert_eq!(h.state().views.len(), 2);
    let back = h.state().views[0].viewport_rect();
    assert!((back.width() - alone.width()).abs() < 2.0, "{back:?} against {alone:?}");
}

#[test]
fn the_close_button_and_a_closed_tab_end_the_split() {
    let mut h = harness(&["one.pdf", "two.pdf"]);
    h.state_mut().active = Some(0);
    assert!(h.state_mut().execute("view.split"));
    h.run_steps(4);
    assert!(h.state().split.is_some());
    h.get_by_label("Close split view").click();
    h.run_steps(3);
    assert!(h.state().split.is_none(), "the bar's button closes the split");
    assert_eq!(h.state().views.len(), 2, "and no tab");
    // Closing one of the two tabs ends the split and leaves the other showing on its own.
    assert!(h.state_mut().execute("view.split"));
    h.run_steps(4);
    assert!(h.state().split.is_some());
    h.state_mut().close_tab(1);
    h.run_steps(4);
    assert!(h.state().split.is_none());
    assert_eq!(h.state().views.len(), 1);
    assert!(h.state().views[0].viewport_rect().width() > 900.0);
}

#[test]
fn one_file_cannot_split_and_a_third_tab_shows_alone() {
    // One document: nothing to put beside it.
    let mut h = harness(&["only.pdf"]);
    assert!(h.state_mut().execute("view.split"));
    h.run_steps(3);
    assert!(h.state().split.is_none());
    h.get_by_label_contains("Open a second file");
    // Three documents: a tab's "Open in Split View" pairs it with the active one.
    let mut h = harness(&["one.pdf", "two.pdf", "three.pdf"]);
    h.state_mut().active = Some(0);
    h.run_steps(3);
    let ids: Vec<_> = h.state().views.iter().map(|v| v.id).collect();
    h.state_mut().split_with(ids[2]);
    h.run_steps(4);
    assert_eq!(h.state().split.as_ref().map(|s| (s.left, s.right)), Some((ids[0], ids[2])));
    assert!(h.state().in_split(ids[0]) && h.state().in_split(ids[2]) && !h.state().in_split(ids[1]));
    assert_eq!(h.state().active, Some(0), "the active tab stays in front, on the left");
    let half = h.state().views[0].viewport_rect().width();
    // The tab outside the pair shows on its own; the pair comes back with either of its tabs.
    h.state_mut().active = Some(1);
    h.run_steps(4);
    assert!(h.state().views[1].viewport_rect().width() > half * 1.6, "the third tab has the whole area");
    assert!(h.state().split.is_some(), "the pair is kept");
    h.state_mut().active = Some(2);
    h.run_steps(4);
    assert!((h.state().views[2].viewport_rect().width() - half).abs() < 12.0, "the pair shows again");
    // On the active tab itself, it splits with its neighbour.
    h.state_mut().split = None;
    h.state_mut().active = Some(2);
    h.state_mut().split_with(ids[2]);
    assert_eq!(h.state().split.as_ref().map(|s| (s.left, s.right)), Some((ids[2], ids[1])), "the last tab takes the one before it");
}
