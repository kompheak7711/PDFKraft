//! Split view: two open documents side by side in one window. Each half is a page view of its
//! own, so the two scroll, zoom and lay out independently (Compare's side by side links them; this
//! does not). A press in a half brings its tab to the front, so the tools, panels and keys follow
//! the half last touched. The divider drags to resize and a double click evens it out again.

use egui::{Align, Layout, Rect, Sense, Stroke, pos2, vec2};
use pdfkraft_engine::DocId;

use crate::PDFKraftApp;
use crate::theme::Tokens;

/// The two documents shown together. They stay paired while both are open; another tab coming to
/// the front shows on its own, and the pair returns when either of its tabs does.
pub struct SplitState {
    pub left: DocId,
    pub right: DocId,
    /// The left half's share of the width, kept within [`MIN_RATIO`]..=[`MAX_RATIO`].
    pub ratio: f32,
}

/// Neither half gets narrower than a fifth of the width.
pub const MIN_RATIO: f32 = 0.2;
pub const MAX_RATIO: f32 = 0.8;
/// The divider between the halves, wide enough to grab.
const GAP: f32 = 6.0;
const CAPTION_H: f32 = 24.0;

/// The halves of the split as view indexes (left, right), when the document at `index` is one of
/// them and both are still open.
pub(crate) fn halves(app: &PDFKraftApp, index: usize) -> Option<(usize, usize)> {
    let s = app.split.as_ref()?;
    let id = app.views.get(index)?.id;
    if id != s.left && id != s.right {
        return None;
    }
    let left = app.views.iter().position(|v| v.id == s.left)?;
    let right = app.views.iter().position(|v| v.id == s.right)?;
    (left != right).then_some((left, right))
}

/// The view shown beside the one at `index` in the split, if it is part of it.
pub(crate) fn other_half(app: &PDFKraftApp, index: usize) -> Option<usize> {
    halves(app, index).map(|(left, right)| if left == index { right } else { left })
}

impl PDFKraftApp {
    /// Ends a split one of whose documents has closed.
    pub(crate) fn prune_split(&mut self) {
        if let Some(s) = &self.split {
            let open = |id| self.views.iter().any(|v| v.id == id);
            if s.left == s.right || !open(s.left) || !open(s.right) {
                self.split = None;
            }
        }
    }

    /// View ▸ Split view: shows the active document beside the tab after it (the one before it,
    /// for the last tab), or ends the split when one is on. With a single document open there is
    /// nothing to put beside it, and a notice says so.
    pub fn toggle_split(&mut self) {
        if self.split.take().is_some() {
            return;
        }
        let Some((index, id)) = self.active_ids() else { return };
        let partner = self.views.get(index.saturating_add(1)).or_else(|| index.checked_sub(1).and_then(|i| self.views.get(i))).map(|v| v.id);
        match partner {
            Some(other) if other != id => self.split = Some(SplitState { left: id, right: other, ratio: 0.5 }),
            _ => self.notify_tr("Open a second file to use split view."),
        }
    }

    /// A tab's "Open in Split View": shows that document on the right of the active one. For the
    /// active tab itself, or with no document in front, it becomes the left half of a new split.
    pub fn split_with(&mut self, id: DocId) {
        let Some(index) = self.views.iter().position(|v| v.id == id) else { return };
        match self.active_ids() {
            Some((_, active)) if active != id => self.split = Some(SplitState { left: active, right: id, ratio: 0.5 }),
            _ => {
                self.active = Some(index);
                self.split = None;
                self.toggle_split();
            }
        }
    }

    /// Whether the document `id` is one half of the split.
    pub fn in_split(&self, id: DocId) -> bool {
        self.split.as_ref().is_some_and(|s| s.left == id || s.right == id)
    }
}

/// The left half's width for a document area `width` wide: the ratio of what the divider leaves,
/// never less than a point.
fn left_width(width: f32, ratio: f32) -> f32 {
    let usable = (width - GAP).max(2.0);
    let ratio = if ratio.is_finite() { ratio.clamp(MIN_RATIO, MAX_RATIO) } else { 0.5 };
    (usable * ratio).round().clamp(1.0, usable - 1.0)
}

/// The two halves, each with a caption naming its file (the focused one marked), and the divider.
pub(crate) fn split_area(app: &mut PDFKraftApp, left: usize, right: usize, ui: &mut egui::Ui) {
    let t = Tokens::get(ui.ctx());
    let rect = ui.available_rect_before_wrap();
    let ratio = app.split.as_ref().map_or(0.5, |s| s.ratio);
    let left_w = left_width(rect.width(), ratio);
    let left_rect = Rect::from_min_size(rect.min, vec2(left_w, rect.height()));
    let divider = Rect::from_min_size(pos2(rect.min.x + left_w, rect.min.y), vec2(GAP, rect.height()));
    let right_rect = Rect::from_min_max(pos2(divider.max.x, rect.min.y), rect.max);
    // A press in a half brings its tab to the front before either half is drawn, so this frame's
    // tools already act on it. A press on a menu, dialog or other layer above the pages is not one.
    let pressed = ui.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None });
    if let Some(p) = pressed
        && ui.ctx().layer_id_at(p).is_none_or(|layer| layer.order == egui::Order::Background)
    {
        if left_rect.contains(p) {
            app.active = Some(left);
        } else if right_rect.contains(p) {
            app.active = Some(right);
        }
    }
    let (Some(left_view), Some(right_view)) = (app.views.get(left), app.views.get(right)) else { return };
    let ids = [left_view.id, right_view.id];
    let names = ids.map(|id| app.session.get(id).map(|d| d.name.clone()).unwrap_or_default());
    // Drawing a half can close its own tab, which shifts or removes the indexes: each half is
    // found again by id, and the frame stops when one is gone.
    let find = |app: &PDFKraftApp, id| app.views.iter().position(|v| v.id == id);
    let mut close = false;
    for (k, r) in [left_rect, right_rect].into_iter().enumerate() {
        let (Some(left_index), Some(right_index)) = (find(app, ids[0]), find(app, ids[1])) else { return };
        let index = if k == 0 { left_index } else { right_index };
        let focused = app.active == Some(index);
        let caption = Rect::from_min_size(r.min, vec2(r.width(), CAPTION_H.min(r.height())));
        ui.painter().rect_filled(caption, 0.0, t.panel);
        if focused {
            ui.painter().hline(caption.x_range(), caption.max.y - 1.0, Stroke::new(2.0, t.accent));
        }
        // The close button sits at the end of the right caption; the name keeps clear of it.
        let name_end = if k == 1 { caption.max.x - 30.0 } else { caption.max.x - 6.0 };
        let name_clip = Rect::from_min_max(caption.min, pos2(name_end.max(caption.min.x), caption.max.y));
        ui.painter().with_clip_rect(name_clip).text(
            pos2(caption.min.x + 10.0, caption.center().y),
            egui::Align2::LEFT_CENTER,
            names.get(k).map_or("", String::as_str),
            egui::FontId::proportional(12.0),
            if focused { t.text } else { t.text_muted },
        );
        if k == 1 {
            let mut bar =
                ui.new_child(egui::UiBuilder::new().max_rect(caption).layout(Layout::right_to_left(Align::Center)).id_salt("split-caption"));
            bar.add_space(4.0);
            close |= crate::icons::button(&mut bar, "x", 20.0, false, tl!("Close split view")).clicked();
        }
        let body = Rect::from_min_max(pos2(r.min.x, caption.max.y), r.max);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).id_salt(("split-half", k)));
        child.set_clip_rect(body);
        crate::canvas::document_area(app, index, &mut child);
    }
    // The divider, after the halves so it is the one hit between them.
    ui.painter().rect_filled(divider, 0.0, t.panel);
    ui.painter().vline(divider.center().x, divider.y_range(), Stroke::new(1.0, t.border));
    let response = ui.interact(divider, ui.scope_id().with("split-divider"), Sense::click_and_drag());
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if let Some(s) = app.split.as_mut() {
        if response.double_clicked() {
            s.ratio = 0.5;
        } else if response.dragged()
            && let Some(p) = response.interact_pointer_pos()
        {
            let usable = (rect.width() - GAP).max(2.0);
            let ratio = (p.x - rect.min.x - GAP / 2.0) / usable;
            if ratio.is_finite() {
                s.ratio = ratio.clamp(MIN_RATIO, MAX_RATIO);
            }
        }
    }
    if close {
        app.split = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_left_half_keeps_within_the_area_whatever_the_ratio() {
        for width in [0.0, 1.0, 7.0, 300.0, 1400.0] {
            for ratio in [f32::NAN, f32::INFINITY, -3.0, 0.0, 0.2, 0.5, 0.8, 1.0, 9.0] {
                let w = left_width(width, ratio);
                assert!(w.is_finite() && w >= 1.0, "{width} {ratio}: {w}");
                assert!(w <= (width - GAP).max(2.0) - 1.0 + f32::EPSILON, "{width} {ratio}: {w}");
            }
        }
        // An even split leaves the two halves a point apart at most.
        let w = left_width(1406.0, 0.5);
        assert!((w - 700.0).abs() <= 1.0, "{w}");
        // The limits hold: a fifth and four fifths of what the divider leaves.
        assert!((left_width(1006.0, 0.0) - 200.0).abs() <= 1.0);
        assert!((left_width(1006.0, 1.0) - 800.0).abs() <= 1.0);
    }
}
