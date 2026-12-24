//! Taking files dragged over a window from another program.

use std::path::PathBuf;

use super::{Response, Ui};
use crate::context::Context;
use crate::id::Id;
use crate::input::FileDrop;

/// A target that takes files dropped onto a widget from another program.
///
/// # Examples
///
/// ```
/// # cpui::doctest::show(move |ui| {
/// let zone = ui.button("Drop a file here").outline().response();
/// let mut target = ui.file_drop_target(&zone);
/// if target.hovered() {
///     ui.text("Release to take the file");
/// }
/// if let Some(drop) = target.drop() {
///     ui.text(format_args!("{} files", drop.paths.len()));
/// }
/// # });
/// ```
pub struct FileDropTarget<'u> {
    ctx: &'u mut Context,
    id: Id,
    enabled: bool,
    hovered: bool,
    at: Option<(f32, f32)>,
}

impl Ui<'_> {
    /// Makes the widget of `response` take files dropped onto it from another program.
    ///
    /// The part shown counts, not what a popup covers or a scroll area clips. A target that takes
    /// a drop claims it, so targets declared later, such as one around this one, do not see it.
    /// Targets in a disabled scope ignore drops.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// let zone = ui.button("Drop a file here").outline().response();
    /// let mut target = ui.file_drop_target(&zone);
    /// if target.hovered() {
    ///     ui.text("Release to take the file");
    /// }
    /// if let Some(drop) = target.drop() {
    ///     ui.text(format_args!("{} files", drop.paths.len()));
    /// }
    /// # });
    /// ```
    pub fn file_drop_target(&mut self, response: &Response) -> FileDropTarget<'_> {
        let enabled = !self.disabled;
        let id = response.id;
        let at = self.ctx.input.file_hover_at;
        let hovered = enabled
            && at.is_some_and(|point| {
                self.ctx
                    .pointer_in_widget(id, point.0, point.1)
                    .is_some_and(|(visible, _)| visible.contains(point.0, point.1))
            });
        if hovered {
            self.ctx.file_hover_claimed = true;
        }
        FileDropTarget {
            ctx: self.ctx,
            id,
            enabled,
            hovered,
            at: hovered.then_some(at).flatten(),
        }
    }

    /// Returns the file drops not taken by a [`FileDropTarget`] this pass.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// if let Some(drop) = ui.unclaimed_file_drops().first() {
    ///     ui.text(format_args!("{} files anywhere", drop.paths.len()));
    /// }
    /// # });
    /// ```
    pub fn unclaimed_file_drops(&self) -> &[FileDrop] {
        &self.ctx.input.file_drops
    }

    /// Returns whether files are being dragged over the window where no [`FileDropTarget`] has
    /// taken the hover this pass.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// if ui.unclaimed_file_hover() {
    ///     ui.text("Release to use the files");
    /// }
    /// # });
    /// ```
    pub fn unclaimed_file_hover(&self) -> bool {
        self.ctx.input.file_hover && !self.ctx.file_hover_claimed
    }

    /// Adds a file drop reported by another path, such as a window's own drop handling, as if a
    /// drop landed this frame.
    ///
    /// Call it before declaring the drop targets, in the first pass. The event is visible to
    /// [`FileDropTarget`] and [`unclaimed_file_drops`](Self::unclaimed_file_drops) this frame, as
    /// a platform drop is.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.push_file_drops(vec!["/tmp/a.txt".into()], Some((10.0, 10.0)));
    /// let zone = ui.button("Drop a file here").outline().response();
    /// if let Some(drop) = ui.file_drop_target(&zone).drop() {
    ///     ui.text(format_args!("{} files", drop.paths.len()));
    /// }
    /// # });
    /// ```
    pub fn push_file_drops(&mut self, paths: Vec<PathBuf>, at: Option<(f32, f32)>) {
        if paths.is_empty() {
            return;
        }
        self.ctx.input.dropped.extend(paths.iter().cloned());
        self.ctx.input.file_drops.push(FileDrop { paths, at });
        if let Some(at) = at {
            self.ctx.input.pointer = Some(at);
        }
        self.request_repaint();
    }
}

impl FileDropTarget<'_> {
    /// Whether files are being dragged over the target, such as to highlight it.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// let zone = ui.button("Drop a file here").outline().response();
    /// if ui.file_drop_target(&zone).hovered() {
    ///     ui.text("Release to take the file");
    /// }
    /// # });
    /// ```
    pub fn hovered(&self) -> bool {
        self.hovered
    }

    /// Where files are being dragged over the target, in window logical pixels, while it is
    /// hovered.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// let zone = ui.button("Drop a file here").outline().response();
    /// if let Some((x, _y)) = ui.file_drop_target(&zone).pointer() {
    ///     ui.text(format_args!("{x:.0}"));
    /// }
    /// # });
    /// ```
    pub fn pointer(&self) -> Option<(f32, f32)> {
        self.hovered.then_some(self.at).flatten()
    }

    /// Takes a file drop that landed on the target this frame, if any.
    ///
    /// Once taken, targets declared later do not get the same drop. A drop with no reported point
    /// on a platform that has none is matched at the pointer.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// let zone = ui.button("Drop a file here").outline().response();
    /// if let Some(drop) = ui.file_drop_target(&zone).drop() {
    ///     ui.text(format_args!("{} files", drop.paths.len()));
    /// }
    /// # });
    /// ```
    pub fn drop(&mut self) -> Option<FileDrop> {
        if !self.enabled {
            return None;
        }
        let ctx = &*self.ctx;
        let index = ctx.input.file_drops.iter().position(|drop| {
            let Some(point) = drop.at.or(ctx.input.pointer) else {
                return false;
            };
            ctx.pointer_in_widget(self.id, point.0, point.1)
                .is_some_and(|(visible, _)| visible.contains(point.0, point.1))
        })?;
        let drop = self.ctx.input.file_drops.remove(index);
        self.hovered = false;
        self.at = None;
        Some(drop)
    }

    /// Takes a drop that holds exactly one file and returns its path.
    ///
    /// Returns `None` for a drop of several files, which is still taken.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// let zone = ui.button("Drop a file here").outline().response();
    /// if let Some(path) = ui.file_drop_target(&zone).drop_path() {
    ///     ui.text(path.display());
    /// }
    /// # });
    /// ```
    pub fn drop_path(&mut self) -> Option<PathBuf> {
        let mut drop = self.drop()?;
        if drop.paths.len() == 1 {
            drop.paths.pop()
        } else {
            None
        }
    }
}
