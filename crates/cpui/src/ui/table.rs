//! Tables with an optional header and a virtualized body, declared cell by cell.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt::Display;
use std::ops::RangeInclusive;

use cpui_render::{Color, Rect};

use super::list::{RowHeight, Rows};
use super::scroll::{ScrollSetup, Scrollbar};
use super::{Element, IconName, KINDS, Kind, Response, Text, Ui};
use crate::context::{TableCell, across, scroll_px};
use crate::element::Content;
use crate::id::Id;
use crate::input::{CursorIcon, Key, KeySet};
use crate::style::{Align, Length, Sizing, Style};

/// A table column's sort direction.
///
/// # Examples
///
/// ```
/// use cpui::{Sort, SortDirection};
///
/// let sort = Sort::ascending(0);
/// assert_eq!(sort.direction, SortDirection::Ascending);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SortDirection {
    /// A to Z, oldest to newest.
    Ascending,
    /// Z to A, newest to oldest.
    Descending,
}

/// A table's sort column and direction, bound with [`Table::sort`].
///
/// The application sorts the rows; the table does not.
///
/// # Examples
///
/// ```
/// use cpui::Sort;
///
/// let mut files = vec![("b.txt", 20), ("a.txt", 10)];
/// let sort = Sort::descending(1);
/// files.sort_by(|a, b| sort.order(a.1.cmp(&b.1)));
/// assert_eq!(files[0].0, "b.txt");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sort {
    /// The sorted column's index.
    pub column: usize,
    /// Ascending or descending.
    pub direction: SortDirection,
}

impl Sort {
    /// Sorts column `column`, smallest first.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::{Sort, SortDirection};
    /// assert_eq!(Sort::ascending(2).column, 2);
    /// ```
    pub const fn ascending(column: usize) -> Sort {
        Sort {
            column,
            direction: SortDirection::Ascending,
        }
    }

    /// Sorts column `column`, largest first.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::{Sort, SortDirection};
    /// assert_eq!(Sort::descending(0).direction, SortDirection::Descending);
    /// ```
    pub const fn descending(column: usize) -> Sort {
        Sort {
            column,
            direction: SortDirection::Descending,
        }
    }

    /// Reverses `ordering`, the ascending comparison of two rows, when the direction is descending.
    ///
    /// # Examples
    ///
    /// ```
    /// use cpui::Sort;
    ///
    /// let mut sizes = vec![3, 1, 2];
    /// let sort = Sort::descending(0);
    /// sizes.sort_by(|a, b| sort.order(a.cmp(b)));
    /// assert_eq!(sizes, [3, 2, 1]);
    /// ```
    pub fn order(self, ordering: Ordering) -> Ordering {
        match self.direction {
            SortDirection::Ascending => ordering,
            SortDirection::Descending => ordering.reverse(),
        }
    }

    /// Returns the sort after a click on a header: ascending, then descending, then none.
    fn toggled(current: Option<Sort>, column: usize) -> Option<Sort> {
        match current {
            Some(Sort {
                column: c,
                direction: SortDirection::Ascending,
            }) if c == column => Some(Sort::descending(column)),
            Some(Sort {
                column: c,
                direction: SortDirection::Descending,
            }) if c == column => None,
            _ => Some(Sort::ascending(column)),
        }
    }
}

/// A table column: title, width and alignment.
///
/// # Examples
///
/// ```
/// # use cpui::{Align, TableColumn};
/// let columns = [
///     TableColumn::new("Name").w_fill(),
///     TableColumn::new("Size").w(80).align(Align::End),
/// ];
/// # cpui::doctest::show(move |ui| {
/// # ui.table(&columns, 0).show(|_, _| {});
/// # });
/// ```
#[derive(Debug, Clone, Copy)]
pub struct TableColumn<'c> {
    title: &'c str,
    width: Sizing,
    align: Align,
    sortable: bool,
    resizable: bool,
}

impl<'c> TableColumn<'c> {
    /// Creates a column headed `title`.
    ///
    /// Columns without a set width share the remaining width.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// let columns = [TableColumn::new("Name"), TableColumn::new("Modified")];
    /// # cpui::doctest::show(move |ui| {
    /// # ui.table(&columns, 0).show(|_, _| {});
    /// # });
    /// ```
    pub fn new(title: &'c str) -> TableColumn<'c> {
        TableColumn {
            title,
            width: Sizing::FILL,
            align: Align::Start,
            sortable: false,
            resizable: false,
        }
    }

    /// The width; a plain length is a fixed width.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// let columns = [TableColumn::new("Name").w_fill(), TableColumn::new("Size").w(80)];
    /// # cpui::doctest::show(move |ui| {
    /// # ui.table(&columns, 0).show(|_, _| {});
    /// # });
    /// ```
    pub fn w(mut self, width: impl Into<Sizing>) -> TableColumn<'c> {
        self.width = width.into();
        self
    }

    /// Takes the remaining width, at least 40 logical pixels.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// // The two columns share the table's width.
    /// let columns = [
    ///     TableColumn::new("Old name").w_fill(),
    ///     TableColumn::new("New name").w_fill(),
    /// ];
    /// # cpui::doctest::show(move |ui| {
    /// # ui.table(&columns, 0).show(|_, _| {});
    /// # });
    /// ```
    pub fn w_fill(self) -> TableColumn<'c> {
        self.w(Sizing::FILL)
    }

    /// The horizontal alignment of the content: start (default), center or end.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::{Align, TableColumn};
    /// let columns = [TableColumn::new("Amount").w(120).align(Align::End)];
    /// # cpui::doctest::show(move |ui| {
    /// # ui.table(&columns, 1).show(|row, _| {
    /// #     row.text("1,024.00");
    /// # });
    /// # });
    /// ```
    pub fn align(mut self, align: Align) -> TableColumn<'c> {
        self.align = align;
        self
    }

    /// Lets the user sort by this column.
    ///
    /// With [`Table::sort`] bound, clicking the header, or Space or Enter while it is focused,
    /// cycles ascending, descending and unsorted. A header arrow shows the direction.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::{Sort, TableColumn};
    /// # let mut sort = None::<Sort>;
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name").sortable(), TableColumn::new("Notes")];
    /// ui.table(&columns, 0).sort(&mut sort).show(|_, _| {});
    /// # });
    /// ```
    pub fn sortable(mut self) -> TableColumn<'c> {
        self.sortable = true;
        self
    }

    /// Lets the user resize the column by dragging its header's right edge.
    ///
    /// A double click there restores the declared width. Bind [`Table::column_widths`] to keep
    /// widths after the table is no longer shown.
    ///
    /// The edge is also a Tab stop after the header, a splitter to assistive technology: Left
    /// and Right narrow and widen the column, and Enter restores the declared width.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// let columns = [TableColumn::new("Name").w(200).resizable(), TableColumn::new("Size")];
    /// ```
    pub fn resizable(mut self) -> Self {
        self.resizable = true;
        self
    }

    /// `width` is the user's dragged width, negative if never dragged.
    fn cell(&self, width: f32) -> Style {
        let sizing = if self.resizable && width >= 0.0 {
            Sizing::Fixed(width)
        } else {
            self.width
        };
        let style = Style::row().w(sizing);
        let style = match sizing {
            Sizing::Grow(_) => style.min_w(MIN_COLUMN),
            _ => style,
        };
        match self.align {
            Align::Center => style.justify_center(),
            Align::End => style.justify_end(),
            _ => style,
        }
    }
}

/// A table's interaction result for one frame.
///
/// # Examples
///
/// ```
/// # use cpui::TableColumn;
/// # let files = ["report.txt", "photo.png"];
/// # let mut selected = None;
/// # cpui::doctest::show(move |ui| {
/// let columns = [TableColumn::new("Name").w_fill()];
/// let table = ui.table(&columns, files.len()).selected(&mut selected).show(|row, i| {
///     row.text(files[i]);
/// });
/// if let Some(i) = table.activated() {
///     // Open files[i].
/// }
/// ui.context_menu(&table.response()).children(|ui| {
///     ui.menu_item("Delete").danger();
/// });
/// # });
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TableResponse {
    response: Response,
    activated: Option<usize>,
    hovered: Option<usize>,
    sort_changed: bool,
}

impl TableResponse {
    /// Returns the response of the whole table.
    ///
    /// Covers clicks of every kind on rows or empty space; [`changed`](Response::changed) means a
    /// new selection. Pass it to [`Ui::context_menu`] for a context menu.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// let table = ui.table(&columns, 3).show(|row, i| {
    ///     row.text(i);
    /// });
    /// if table.response().changed() {
    ///     // The selection changed.
    /// }
    /// # });
    /// ```
    pub fn response(&self) -> Response {
        self.response
    }

    /// Returns the row double-clicked, or activated with Enter while the table is focused.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// let table = ui.table(&columns, 3).show(|row, i| {
    ///     row.text(i);
    /// });
    /// if let Some(i) = table.activated() {
    ///     // Open row i.
    /// }
    /// # });
    /// ```
    pub fn activated(&self) -> Option<usize> {
        self.activated
    }

    /// Returns whether the user changed the selection this frame.
    ///
    /// Changes the application makes to the bound value do not count.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # let mut selected = None;
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// let table = ui.table(&columns, 3).selected(&mut selected).show(|row, i| {
    ///     row.text(i);
    /// });
    /// if table.changed() {
    ///     // Show the details of the selected row.
    /// }
    /// # });
    /// ```
    pub fn changed(&self) -> bool {
        self.response.changed
    }

    /// Returns the row under the mouse pointer. A touch does not hover.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// let table = ui.table(&columns, 3).show(|row, i| {
    ///     row.text(i);
    /// });
    /// if let Some(i) = table.hovered() {
    ///     ui.text(format_args!("Pointing at row {i}"));
    /// }
    /// # });
    /// ```
    pub fn hovered(&self) -> Option<usize> {
        self.hovered
    }

    /// Returns whether the user changed the sort this frame.
    ///
    /// The bound [`Sort`] already holds the new value. Sort the rows again when this is true.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::{Sort, TableColumn};
    /// # let mut names = vec!["Gamma", "Alpha", "Beta"];
    /// # let mut sort = None::<Sort>;
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name").sortable()];
    /// let table = ui.table(&columns, names.len()).sort(&mut sort).show(|row, i| {
    ///     row.text(names[i]);
    /// });
    /// if table.sort_changed()
    ///     && let Some(sort) = sort
    /// {
    ///     names.sort_by(|a, b| sort.order(a.cmp(b)));
    /// }
    /// # });
    /// ```
    pub fn sort_changed(&self) -> bool {
        self.sort_changed
    }
}

/// A table being declared, created by [`Ui::table`].
///
/// Defaults: the container's width, as tall as the rows up to 240, rows of the theme's row height.
///
/// # Examples
///
/// ```
/// # use cpui::TableColumn;
/// # let mut selected = None;
/// # cpui::doctest::show(move |ui| {
/// let columns = [TableColumn::new("No.").w(80), TableColumn::new("Content")];
/// let table = ui.table(&columns, 1000).row_height(24).h(200).selected(&mut selected);
/// table.show(|row, i| {
///     row.text(i + 1);
///     row.text(format_args!("Row {}", i + 1));
/// });
/// # });
/// ```
#[must_use = "a table is placed by `show`"]
pub struct Table<'u, 'a> {
    ui: &'u mut Ui<'a>,
    columns: &'u [TableColumn<'u>],
    rows: usize,
    row_height: f32,
    /// Whether the header row is shown.
    header: bool,
    /// The background of the header row, if not the theme's.
    header_bg: Option<Color>,
    /// The color of the column titles, if not the theme's.
    header_text_color: Option<Color>,
    /// The color of the lines between and below the header cells, if any.
    header_divider: Option<Color>,
    /// The gap between columns, in logical pixels.
    column_gap: f32,
    /// The color of every second row, if any.
    stripe: Option<Color>,
    /// The background of a selected row, if not the theme's.
    selected_bg: Option<Color>,
    /// The color of the text in a selected row, if not the theme's.
    selected_text_color: Option<Color>,
    /// Logical-pixel scroll adjustment applied before this frame's rows are laid out.
    scroll_by: f32,
    /// `None` fits the rows, up to [`MAX_HEIGHT`].
    height: Option<Sizing>,
    selected: Option<&'u mut Option<usize>>,
    selection: Option<&'u mut BTreeSet<usize>>,
    cell_selection: Option<&'u mut BTreeSet<(usize, usize)>>,
    sort: Option<&'u mut Option<Sort>>,
    column_widths: Option<&'u mut Vec<f32>>,
    setup: ScrollSetup,
}

/// Tallest table that fits its rows, in logical pixels at a text scale of 1; a longer one scrolls.
const MAX_HEIGHT: f32 = 240.0;

impl<'a> Ui<'a> {
    /// Returns the visible cell of `table` under `point`, as of the last layout.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name"), TableColumn::new("Size")];
    /// let table = ui.table(&columns, 2).show(|row, i| {
    ///     row.text(format_args!("Row {i}"));
    ///     row.text("1 KB");
    /// });
    /// if let Some((row, column)) = ui.pointer().and_then(|at| ui.table_cell_at(&table, at)) {
    ///     ui.text(format_args!("Cell {row}, {column}"));
    /// }
    /// # });
    /// ```
    pub fn table_cell_at(
        &self,
        table: &TableResponse,
        point: (f32, f32),
    ) -> Option<(usize, usize)> {
        let (cells, _) = self.ctx.table_cells.get(&table.response.id())?;
        cells
            .iter()
            .find(|cell| {
                self.ctx.full_rect_of(cell.node).is_some_and(|node| {
                    let rect = Rect::new(node.x, cell.row_rect.y, node.w, cell.row_rect.h);
                    rect.contains(point.0, point.1)
                })
            })
            .map(|cell| (cell.row, cell.column))
    }

    /// Returns the rectangle of a visible cell of `table`, as of the last layout.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name"), TableColumn::new("Size")];
    /// let table = ui.table(&columns, 2).show(|row, i| {
    ///     row.text(format_args!("Row {i}"));
    ///     row.text("1 KB");
    /// });
    /// if let Some(rect) = ui.table_cell_rect(&table, 0, 1) {
    ///     ui.text(format_args!("{:.0}×{:.0}", rect.w, rect.h));
    /// }
    /// # });
    /// ```
    pub fn table_cell_rect(
        &self,
        table: &TableResponse,
        row: usize,
        column: usize,
    ) -> Option<Rect> {
        let (cells, _) = self.ctx.table_cells.get(&table.response.id())?;
        let cell = cells.iter().find(|cell| cell.row == row && cell.column == column)?;
        let node = self.ctx.full_rect_of(cell.node)?;
        Some(Rect::new(node.x, cell.row_rect.y, node.w, cell.row_rect.h))
    }

    /// A table with the columns `columns` and `rows` rows.
    ///
    /// It fills the width it is given. Columns wider than that scroll across, the header with the
    /// rows; Left and Right scroll them while the table has the keyboard. In a scroll area that
    /// itself scrolls across, the table is as wide as its columns and the area scrolls.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # cpui::doctest::show(move |ui| {
    /// let files = [("report.txt", "12 KB"), ("photo.png", "2.4 MB")];
    /// let columns = [TableColumn::new("Name"), TableColumn::new("Size").w(80)];
    /// ui.table(&columns, files.len()).show(|row, i| {
    ///     let (name, size) = files[i];
    ///     row.text(name);
    ///     row.text(size).muted();
    /// });
    /// # });
    /// ```
    pub fn table<'u>(&'u mut self, columns: &'u [TableColumn<'u>], rows: usize) -> Table<'u, 'a> {
        let row_height = self.ctx.theme.row_height;
        Table {
            ui: self,
            columns,
            rows,
            row_height,
            header: true,
            header_bg: None,
            header_text_color: None,
            header_divider: None,
            column_gap: COLUMN_GAP,
            stripe: None,
            selected_bg: None,
            selected_text_color: None,
            scroll_by: 0.0,
            height: None,
            selected: None,
            selection: None,
            cell_selection: None,
            sort: None,
            column_widths: None,
            setup: ScrollSetup::default(),
        }
    }
}

impl<'u, 'a> Table<'u, 'a> {
    /// The row height in logical pixels. Rows hold text, so the height grows with the window's
    /// text size as the theme's heights do.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # let names = ["Alpha", "Beta", "Gamma"];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// ui.table(&columns, names.len()).row_height(24).show(|row, i| {
    ///     row.text(names[i]).text_sm();
    /// });
    /// # });
    /// ```
    pub fn row_height(mut self, row_height: impl Length) -> Self {
        self.row_height = self.ui.ctx.theme.taller(row_height.px().max(1.0));
        self
    }

    /// Shows the header row when `show` is true. The default is shown.
    ///
    /// A hidden header has no titles, resize handles or sort buttons, and the table leaves out
    /// its height.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # let rows = [("a", "b"), ("c", "d")];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name"), TableColumn::new("Value")];
    /// ui.table(&columns, rows.len()).header(false).show(|row, i| {
    ///     let (name, value) = rows[i];
    ///     row.text(name);
    ///     row.text(value);
    /// });
    /// # });
    /// ```
    pub fn header(mut self, show: bool) -> Self {
        self.header = show;
        self
    }

    /// Sets the background of the header row, by default the table's background.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::{Color, TableColumn};
    /// # let rows = [("a", "b"), ("c", "d")];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name"), TableColumn::new("Value")];
    /// ui.table(&columns, rows.len())
    ///     .header_bg(Color::hex(0x7a0010))
    ///     .show(|row, i| {
    ///         let (name, value) = rows[i];
    ///         row.text(name);
    ///         row.text(value);
    ///     });
    /// # });
    /// ```
    pub fn header_bg(mut self, color: Color) -> Self {
        self.header_bg = Some(color);
        self
    }

    /// Sets the color of the column titles and sort arrows, by default the theme's muted
    /// foreground color.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::{Color, TableColumn};
    /// # let rows = [("a", "b"), ("c", "d")];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name"), TableColumn::new("Value")];
    /// ui.table(&columns, rows.len())
    ///     .header_text_color(Color::hex(0xffe0a0))
    ///     .show(|row, i| {
    ///         let (name, value) = rows[i];
    ///         row.text(name);
    ///         row.text(value);
    ///     });
    /// # });
    /// ```
    pub fn header_text_color(mut self, color: Color) -> Self {
        self.header_text_color = Some(color);
        self
    }

    /// Sets the color of the lines between header cells and below the header.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::{Color, TableColumn};
    /// # let rows = [("a", "b"), ("c", "d")];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name"), TableColumn::new("Value")];
    /// ui.table(&columns, rows.len())
    ///     .header_divider(Color::hex(0xd4a94e))
    ///     .show(|row, i| {
    ///         let (name, value) = rows[i];
    ///         row.text(name);
    ///         row.text(value);
    ///     });
    /// # });
    /// ```
    pub fn header_divider(mut self, color: Color) -> Self {
        self.header_divider = Some(color);
        self
    }

    /// Sets the gap between columns, in logical pixels. The default is 12.
    ///
    /// The table keeps its 12-pixel inset before the first and after the last column.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("A").w(80), TableColumn::new("B").w(80)];
    /// ui.table(&columns, 2).column_gap(0.0).show(|row, i| {
    ///     row.text(format_args!("{i}a"));
    ///     row.text(format_args!("{i}b"));
    /// });
    /// # });
    /// ```
    pub fn column_gap(mut self, gap: f32) -> Self {
        self.column_gap = gap.max(0.0);
        self
    }

    /// Paints every second row with `color` behind its cells.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::{Color, TableColumn};
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// let stripe = ui.theme().muted.alpha(0.35);
    /// ui.table(&columns, 3).stripe(stripe).show(|row, i| {
    ///     row.text(format_args!("Row {i}"));
    /// });
    /// # });
    /// ```
    pub fn stripe(mut self, color: Color) -> Self {
        self.stripe = Some(color);
        self
    }

    /// Sets the background of the selected row, by default a faint tint of the accent color.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::{Color, TableColumn};
    /// # let mut selected = Some(1);
    /// # let names = ["Alpha", "Beta", "Gamma"];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// ui.table(&columns, names.len())
    ///     .selected(&mut selected)
    ///     .selected_bg(Color::hex(0xb3102a))
    ///     .show(|row, i| {
    ///         row.text(names[i]);
    ///     });
    /// # });
    /// ```
    pub fn selected_bg(mut self, color: Color) -> Self {
        self.selected_bg = Some(color);
        self
    }

    /// Sets the color of the text in a selected row, by default the theme's foreground color.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::{Color, TableColumn};
    /// # let mut selected = Some(1);
    /// # let names = ["Alpha", "Beta", "Gamma"];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// ui.table(&columns, names.len())
    ///     .selected(&mut selected)
    ///     .selected_bg(Color::hex(0xb3102a))
    ///     .selected_text_color(Color::hex(0xfff8f2))
    ///     .show(|row, i| {
    ///         row.text(names[i]);
    ///     });
    /// # });
    /// ```
    pub fn selected_text_color(mut self, color: Color) -> Self {
        self.selected_text_color = Some(color);
        self
    }

    /// Shifts the table's vertical scroll position by `delta` logical pixels before this
    /// frame's rows are laid out, clamped to the table's scroll range.
    ///
    /// This lets an application keep an anchor row at the same screen position when rows are
    /// inserted or removed above it, without waiting for another frame.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # let names = ["Alpha", "Beta", "Gamma"];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// ui.table(&columns, names.len())
    ///     .scroll_by(12.0)
    ///     .show(|row, i| {
    ///         row.text(names[i]);
    ///     });
    /// # });
    /// ```
    pub fn scroll_by(mut self, delta: f32) -> Self {
        self.scroll_by = delta;
        self
    }

    /// The height including the header; a plain length is a fixed height. By default the table is
    /// as tall as its rows, up to 240 logical pixels, and scrolls beyond that.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # let names = ["Alpha", "Beta", "Gamma"];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// ui.table(&columns, names.len()).h(160).show(|row, i| {
    ///     row.text(names[i]);
    /// });
    /// # });
    /// ```
    pub fn h(mut self, height: impl Into<Sizing>) -> Self {
        self.height = Some(height.into());
        self
    }

    /// Takes the remaining height.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # let names = ["Alpha", "Beta", "Gamma"];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// ui.column().w_fill().h(300).children(|ui| {
    ///     ui.table(&columns, names.len()).h_fill().show(|row, i| {
    ///         row.text(names[i]);
    ///     });
    /// });
    /// # });
    /// ```
    pub fn h_fill(self) -> Self {
        self.h(Sizing::FILL)
    }

    /// Sets when the table's scrollbar shows: by default while the pointer is over it and while
    /// it scrolls.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::Scrollbar;
    /// # let columns = [cpui::TableColumn::new("Name")];
    /// # cpui::doctest::show(move |ui| {
    /// ui.table(&columns, 500).scrollbar(Scrollbar::Auto).show(|row, index| {
    ///     row.text(format_args!("Row {}", index + 1));
    /// });
    /// # });
    /// ```
    pub fn scrollbar(mut self, show: Scrollbar) -> Self {
        self.setup.show = show;
        self
    }

    /// Keeps a strip of the table for its scrollbar, so that the bar covers no row, and showing
    /// or hiding it moves nothing: for rows with buttons at their far edge.
    ///
    /// # Examples
    ///
    /// ```
    /// # let columns = [cpui::TableColumn::new("Name")];
    /// # cpui::doctest::show(move |ui| {
    /// ui.table(&columns, 500).scrollbar_gutter().show(|row, index| {
    ///     row.text(format_args!("Row {}", index + 1));
    /// });
    /// # });
    /// ```
    pub fn scrollbar_gutter(mut self) -> Self {
        self.setup.gutter = true;
        self
    }

    /// Brings the table to rest with a row's start at its start: once the user stops
    /// scrolling it, it glides to the nearest, as a carousel or a paged list does. Scrolling from
    /// code leaves it where it puts it.
    ///
    /// # Examples
    ///
    /// ```
    /// # let columns = [cpui::TableColumn::new("Name")];
    /// # cpui::doctest::show(move |ui| {
    /// ui.table(&columns, 500).snap_start().show(|row, index| {
    ///     row.text(format_args!("Row {}", index + 1));
    /// });
    /// # });
    /// ```
    pub fn snap_start(mut self) -> Self {
        self.setup.snap = Some(Align::Start);
        self
    }

    /// Brings the table to rest with a row's center at its center: once the user stops
    /// scrolling it, it glides to the nearest, as a carousel or a paged list does. Scrolling from
    /// code leaves it where it puts it.
    ///
    /// # Examples
    ///
    /// ```
    /// # let columns = [cpui::TableColumn::new("Name")];
    /// # cpui::doctest::show(move |ui| {
    /// ui.table(&columns, 500).snap_center().show(|row, index| {
    ///     row.text(format_args!("Row {}", index + 1));
    /// });
    /// # });
    /// ```
    pub fn snap_center(mut self) -> Self {
        self.setup.snap = Some(Align::Center);
        self
    }

    /// Brings the table to rest with a row's end at its end: once the user stops
    /// scrolling it, it glides to the nearest, as a carousel or a paged list does. Scrolling from
    /// code leaves it where it puts it.
    ///
    /// # Examples
    ///
    /// ```
    /// # let columns = [cpui::TableColumn::new("Name")];
    /// # cpui::doctest::show(move |ui| {
    /// ui.table(&columns, 500).snap_end().show(|row, index| {
    ///     row.text(format_args!("Row {}", index + 1));
    /// });
    /// # });
    /// ```
    pub fn snap_end(mut self) -> Self {
        self.setup.snap = Some(Align::End);
        self
    }

    /// Binds the selected row, which is highlighted. Without it the table keeps the row itself.
    ///
    /// A click or secondary click on a row, or the arrow keys while focused, change it. It is an
    /// index: when rows past it are removed, it is cleared, and the table reports a change. When
    /// rows before it are removed or the rows are reordered, update it to follow the record.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # let mut picked = None;
    /// # let names = ["Alpha", "Beta", "Gamma"];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// ui.table(&columns, names.len()).selected(&mut picked).show(|row, i| {
    ///     row.text(names[i]);
    /// });
    /// # });
    /// ```
    pub fn selected(mut self, row: &'u mut Option<usize>) -> Self {
        self.selected = Some(row);
        self
    }

    /// Allows selecting several rows, bound to `rows`.
    ///
    /// Click selects a row, Command-click (Control outside macOS) toggles it and Shift-click
    /// selects from the last non-Shift one. Focused arrows move, or with Shift extend, the
    /// selection; Command + A selects all. [`selected`](Table::selected) is the last chosen.
    /// Rows past the end are taken out of it, as for `selected`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::collections::BTreeSet;
    /// # use cpui::TableColumn;
    /// # let mut picked = BTreeSet::new();
    /// # let names = ["Alpha", "Beta", "Gamma"];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// ui.table(&columns, names.len()).selection(&mut picked).show(|row, i| {
    ///     row.text(names[i]);
    /// });
    /// ui.text(format_args!("{} selected", picked.len()));
    /// # });
    /// ```
    pub fn selection(mut self, rows: &'u mut BTreeSet<usize>) -> Self {
        self.selection = Some(rows);
        self
    }

    /// Selects cells, one by clicking, a rectangle by dragging or Shift + clicking, and toggles one
    /// with Command + clicking. A secondary click inside the selection keeps it.
    ///
    /// Cells past the end of the rows or columns are taken out of it. [`TableResponse::changed`]
    /// is true when the selection changed.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::collections::BTreeSet;
    /// # use cpui::TableColumn;
    /// # let mut picked = BTreeSet::new();
    /// # let rows = [["Alpha", "1"], ["Beta", "2"]];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name"), TableColumn::new("Size")];
    /// let table = ui.table(&columns, rows.len()).cell_selection(&mut picked).show(|row, i| {
    ///     row.text(rows[i][0]);
    ///     row.text(rows[i][1]);
    /// });
    /// if table.changed() {
    ///     // Copy the selected cells.
    /// }
    /// # });
    /// ```
    pub fn cell_selection(mut self, cells: &'u mut BTreeSet<(usize, usize)>) -> Self {
        self.cell_selection = Some(cells);
        self
    }

    /// Binds the widths of [resizable](TableColumn::resizable) columns, to keep them.
    ///
    /// One logical-pixel width per column; negative means declared. An empty vector is filled.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # let mut widths = Vec::new();
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name").w(200).resizable(), TableColumn::new("Size")];
    /// ui.table(&columns, 3).column_widths(&mut widths).show(|row, i| {
    ///     row.text(format_args!("File {i}"));
    ///     row.text("1 KB");
    /// });
    /// // Save `widths` with the application's settings.
    /// # });
    /// ```
    pub fn column_widths(mut self, widths: &'u mut Vec<f32>) -> Self {
        self.column_widths = Some(widths);
        self
    }

    /// Binds the sort; `None` means unsorted.
    ///
    /// [Sortable](TableColumn::sortable) headers become buttons that change it. The table does not
    /// reorder rows: declare them sorted when [`TableResponse::sort_changed`] is true.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::{Sort, TableColumn};
    /// # let mut sizes = vec![30_u64, 10, 20];
    /// # let mut sort = Some(Sort::ascending(0));
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Size").sortable()];
    /// let table = ui.table(&columns, sizes.len()).sort(&mut sort).show(|row, i| {
    ///     row.text(sizes[i]);
    /// });
    /// if table.sort_changed() {
    ///     match sort {
    ///         Some(sort) => sizes.sort_by(|a, b| sort.order(a.cmp(b))),
    ///         None => {} // Back to the original order.
    ///     }
    /// }
    /// # });
    /// ```
    pub fn sort(mut self, sort: &'u mut Option<Sort>) -> Self {
        self.sort = Some(sort);
        self
    }

    /// Places the table.
    ///
    /// `row` declares visible cells in column order with [`TableRow::text`] and [`TableRow::cell`].
    ///
    /// A click or secondary click selects a row; double click or Enter activates it. Arrows, Page
    /// Up, Page Down, Home and End move the selection; with no row selected, Down, Page Down and
    /// Home go to the first row, and Up, Page Up and End to the last, as in a list box. Any
    /// selection change scrolls into view.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::{IconName, TableColumn};
    /// # let names = ["Alpha", "Beta", "Gamma"];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name"), TableColumn::new("").w(40)];
    /// let table = ui.table(&columns, names.len()).show(|row, i| {
    ///     row.text(names[i]);
    ///     row.cell(|ui| {
    ///         ui.icon(IconName::Star);
    ///     });
    ///     row.tooltip(format_args!("Item {}", i + 1));
    /// });
    /// if let Some(i) = table.activated() {
    ///     // Double-click or Enter opens names[i].
    /// }
    /// # });
    /// ```
    pub fn show(self, mut row: impl FnMut(&mut TableRow<'_, 'a>, usize)) -> TableResponse {
        let Table {
            ui,
            columns,
            rows,
            row_height,
            header: show_header,
            header_bg,
            header_text_color,
            header_divider,
            column_gap,
            stripe,
            selected_bg,
            selected_text_color,
            scroll_by,
            height,
            selected: bound,
            mut selection,
            mut cell_selection,
            sort,
            mut column_widths,
            setup,
        } = self;
        let theme = ui.ctx.theme;
        let table = ui.next_id(Kind::Table);
        let columns_len = columns.len();
        let mut selected = match bound.as_deref() {
            Some(&row) => row,
            None => ui.local((table, "selected"), || None::<usize>),
        };
        // A row past the end is gone; should rows come back, that index is another record.
        let dropped = selected.is_some_and(|row| row >= rows);
        if dropped {
            selected = None;
        }
        let keys = [
            Key::Up,
            Key::Down,
            Key::PageUp,
            Key::PageDown,
            Key::Home,
            Key::End,
            Key::Enter,
        ];
        let mut keys = KeySet::of(&keys);
        if selection.is_some() || cell_selection.is_some() {
            keys = keys.union(KeySet::of(&[Key::SelectAll]));
        }
        // Columns wider than the table scroll across, which Left and Right then do.
        let across = across(table);
        let wide = ui.ctx.scroll.get(&across).is_some_and(|state| state.overflows());
        if wide {
            keys = keys.union(KeySet::of(&[Key::Left, Key::Right]));
        }
        let (focused, ring) = ui.take_focus(table, keys);
        if focused && wide {
            let step: f32 = (ui.ctx.input.widget_keys().iter())
                .map(|key| match key {
                    Key::Left => -ACROSS_STEP,
                    Key::Right => ACROSS_STEP,
                    _ => 0.0,
                })
                .sum();
            if step != 0.0
                && let Some(state) = ui.ctx.scroll.get_mut(&across)
            {
                let end = (state.extent - state.viewport).max(0.0);
                state.offset = (state.offset + step).clamp(0.0, end);
                ui.ctx.stop_scrolling(across);
            }
        }
        let mut response = ui.respond(table);
        let before = selected;
        // The rows' positions are kept under the table's own id, so that its response reads and
        // sets them.
        let viewport = ui.ctx.scroll.get(&table).map(|state| state.viewport);
        let page = viewport.map_or(1, |h| ((h / row_height).floor() as usize).max(1));
        let (moved, mut activated, select_all) = match focused && rows > 0 {
            true => navigate(ui.ctx.input.widget_keys(), before, rows, page),
            false => (None, None, false),
        };
        // Shift selects from the anchor, the row last selected without Shift, to the target.
        let (shift, command) = (ui.ctx.input.shift, ui.ctx.input.command);
        let mut anchor = ui.local((table, "anchor"), || None::<usize>).filter(|&row| row < rows);
        let mut selection_changed = false;
        if let Some(set) = selection.as_deref_mut() {
            // Rows that are gone are at the end: found without a walk of every selected row.
            if set.last().is_some_and(|&last| last >= rows) {
                set.split_off(&rows);
                selection_changed = true;
            }
            if let Some(row) = moved {
                let from = if shift { anchor.unwrap_or(row) } else { row };
                selection_changed |= select_range(set, from.min(row)..=from.max(row));
                if !shift {
                    anchor = Some(row);
                }
            }
            if select_all && rows > 0 {
                selection_changed |= select_range(set, 0..=rows - 1);
            }
        }
        let mut cell_selection_changed = false;
        if let Some(set) = cell_selection.as_deref_mut() {
            let before_cells = set.len();
            set.retain(|&(row, column)| row < rows && column < columns_len);
            if set.len() != before_cells {
                cell_selection_changed = true;
            }
            if select_all && rows > 0 && columns_len > 0 {
                cell_selection_changed |=
                    select_cell_rect(set, (0, 0), (rows - 1, columns_len - 1));
            }
        }
        let highlighted = moved.or(before);
        let seen = ui.local((table, "seen"), || None::<usize>);
        // Reveal a bound selection when the table first shows it. External selection changes
        // later (for example a live list reordering around the chosen row) must not yank the
        // user's scroll position back; keyboard moves still reveal through `moved`.
        let reveal = moved.or(highlighted.filter(|_| seen.is_none()));
        // Header, separator, rows, the frame's own edges, and room for a bar across that keeps
        // its own, or that has no rows to lie over.
        let across_bar = ScrollSetup {
            gutter: setup.gutter || rows == 0,
            ..setup
        };
        let bar = across_bar.make_room(Style::default(), false, wide).padding.bottom;
        let header_rows = usize::from(show_header);
        let fitted =
            (rows + header_rows) as f32 * row_height + if show_header { 3.0 } else { 2.0 } + bar;
        let tallest = ui.ctx.theme.taller_rows(MAX_HEIGHT);
        let height = height.unwrap_or(Sizing::Fixed(fitted.min(tallest)));
        let disabled = ui.disabled;
        let frame = Style::column()
            .w_fill()
            .h(height)
            .p(1)
            .border(1, theme.border)
            .rounded(theme.radius)
            .focus_ring(&theme, ring)
            .dimmed(&theme, disabled);
        let node = ui.open(frame, Content::Box);
        ui.ctx.widgets.push((table, node));
        let row_style = Style::row().w_fill().px(COLUMN_PADDING).gap(column_gap);
        let (mut clicked, mut secondary, mut hovered) = (None, None, None);
        let mut sorted = None;
        // Taken out here and put back at the end to avoid allocating.
        let mut widths = match column_widths.as_deref_mut() {
            Some(bound) => std::mem::take(bound),
            None => ui.local_mut((table, "widths"), Vec::<f32>::new, std::mem::take),
        };
        if widths.len() != columns.len() && columns.iter().any(|c| c.resizable) {
            widths.resize(columns.len(), -1.0);
        }
        let mut recorded_cells =
            ui.ctx.table_cells.remove(&table).map_or_else(Vec::new, |(cells, _)| cells);
        let pointer_cell = ui.ctx.input.pointer.and_then(|at| {
            recorded_cells.iter().find_map(|cell| {
                let node = ui.ctx.full_rect_of(cell.node)?;
                let rect = Rect::new(node.x, cell.row_rect.y, node.w, cell.row_rect.h);
                (rect.contains(at.0, at.1) && cell.row < rows && cell.column < columns_len)
                    .then_some((cell.row, cell.column))
            })
        });
        recorded_cells.clear();
        let mut cell_anchor = ui
            .local((table, "cell_anchor"), || None::<(usize, usize)>)
            .filter(|&(row, column)| row < rows && column < columns_len);
        let has_cell_selection = cell_selection.is_some();
        let mut pressed_cell = None;
        let mut secondary_cell = None;
        ui.nested(table, |ui| {
            if scroll_by != 0.0
                && let Some(state) = ui.ctx.scroll.get_mut(&table)
                && state.viewport > 0.0
            {
                let max = (rows as f32 * row_height - state.viewport).max(0.0);
                let to = (state.offset + scroll_by).clamp(0.0, max);
                if to != state.offset {
                    state.offset = to;
                    ui.ctx.stop_scrolling(table);
                }
            }
            if let Some(row) = reveal.filter(|&row| row < rows)
                && let Some(state) = ui.ctx.scroll.get_mut(&table)
            {
                let top = row as f32 * row_height;
                let offset = super::list::reveal(state.offset, state.viewport, top, row_height);
                // A fling or wheel glide would carry it off.
                if offset != state.offset {
                    state.offset = offset;
                    ui.ctx.stop_scrolling(table);
                }
            }
            if show_header {
                let current = sort.as_deref().copied();
                let content = content_width(columns, &widths, column_gap);
                // The header scrolls across with the rows. A column, so that clipping it does not
                // keep its content from sizing a table.
                let offset = ui.scroll_state(across, ui.has_corner(table)).offset;
                let band = Style {
                    clip: true,
                    ..setup.make_room(Style::column().w_fill().h(row_height), true, false)
                };
                let band = ui.open(band, Content::Box);
                let scale = ui.effective_scale();
                ui.ctx.tree.nodes[band as usize].scroll = (scroll_px(offset, scale), 0);
                ui.pan(band);
                ui.ctx.followers.push((table, band));
                let header_style = row_style.h(row_height).min_w(content);
                sorted = ui.table_header(
                    table,
                    columns,
                    current,
                    &mut widths,
                    header_style,
                    header_bg,
                    header_text_color,
                    header_divider,
                    column_gap,
                );
                ui.ctx.tree.close();
                if let Some(color) = header_divider {
                    ui.container(Style::row().w_fill().h(1.0).bg(color));
                } else {
                    ui.separator();
                }
            }
            if !disabled {
                ui.focus_order(table, node);
            }
            // Hover animation slots are screen row slots, expressed relative to the row under
            // the pointer. Its slot is then the pointer's screen slot, independent of fractional
            // scroll offsets, and the origin stays fixed while that row remains under the pointer.
            let hover_geometry = ui.ctx.scroll.get(&table).and_then(|state| {
                let pointer = ui.ctx.input.pointer?;
                let (mut row, origin) =
                    hover_slot_geometry(state.clip, state.offset, pointer, rows, row_height);
                // Pointer geometry alone cannot tell that an open menu or another overlay is on
                // top of the table. Only hover when the table owns the pointer's topmost layer.
                if disabled
                    || ui.inert
                    || ui.ctx.input.touch
                    || ui.ctx.pointer_in_widget(table, pointer.0, pointer.1).is_none()
                {
                    row = None;
                }
                Some((row, origin))
            });
            let (hover_row, hover_origin) = ui.local_mut(
                (table, "hover_slot_origin"),
                || hover_geometry.unwrap_or((None, 0)),
                |kept| {
                    if let Some(geometry) = hover_geometry {
                        *kept = geometry;
                    } else {
                        kept.0 = None;
                    }
                    *kept
                },
            );
            let list = Style::column().fill();
            let shown = Rows {
                count: rows,
                height: RowHeight::Fixed(row_height),
                key: None,
                stick_to_end: false,
                sideways: Some((table, content_width(columns, &widths, column_gap))),
            };
            ui.virtual_list(shown, list, setup, false, |ui, index| {
                let id = ui.next_id(Kind::Row);
                let mut hit = ui.respond(id);
                // Hover is positional: the row slot under the pointer stays highlighted even
                // when rows are inserted, removed or scrolled underneath it.
                hit.hovered = hover_row == Some(index);
                if has_cell_selection
                    && let Some(cell) = pointer_cell
                    && cell.0 == index
                {
                    if hit.press_started {
                        pressed_cell = Some(cell);
                    }
                    if hit.secondary_clicked {
                        secondary_cell = Some(cell);
                    }
                }
                if hit.clicked {
                    clicked = Some(index);
                }
                if hit.double_clicked() {
                    activated = Some(index);
                }
                if hit.secondary_clicked {
                    secondary = Some(index);
                }
                if hit.hovered {
                    hovered = Some(index);
                }
                response.hovered |= hit.hovered;
                response.pressed |= hit.pressed;
                response.merge_clicks(&hit);
                response.secondary_clicked |= hit.secondary_clicked;
                response.middle_clicked |= hit.middle_clicked;
                if !disabled && ui.ctx.input.pressed && ui.ctx.hot == Some(id) {
                    (ui.ctx.focus, ui.ctx.focus_claimed) = (Some(table), true);
                    ui.ctx.focus_visible = false;
                }
                let slot = index as i64 - hover_origin;
                let hover = (ui.ctx).animate(
                    table.with(("row_hover_slot", slot)),
                    0,
                    if hit.hovered { 1.0 } else { 0.0 },
                );
                let on = match selection.as_deref() {
                    Some(set) => set.contains(&index),
                    None if has_cell_selection => false,
                    None => highlighted == Some(index),
                };
                let background = if on {
                    selected_bg.unwrap_or_else(|| theme.accent.alpha(0.14))
                } else if hover > 0.0 {
                    theme.muted.alpha(hover)
                } else if index % 2 == 1
                    && let Some(color) = stripe
                {
                    color
                } else {
                    theme.muted.alpha(0.0)
                };
                let node = ui.open(row_style.h_fill().bg(background), Content::Box);
                ui.ctx.widgets.push((id, node));
                ui.nested(id, |ui| {
                    let mut cells = TableRow {
                        ui,
                        columns,
                        widths: &widths,
                        row: index,
                        column: 0,
                        open: None,
                        hit,
                        recorded: &mut recorded_cells,
                        selected_cells: cell_selection.as_deref(),
                        selected_row: on,
                        selected_text_color,
                        saved_color: None,
                    };
                    row(&mut cells, index);
                    cells.finish();
                });
                ui.ctx.tree.close();
                let access = ui.describe(id, node, accesskit::Role::Row);
                access.selected = Some(on);
            });
        });
        ui.ctx.tree.close();
        ui.ctx.table_cells.insert(table, (recorded_cells, ui.ctx.frames));
        match column_widths {
            Some(bound) => *bound = widths,
            None => ui.local_mut((table, "widths"), Vec::<f32>::new, |kept| *kept = widths),
        }
        ui.describe(table, node, accesskit::Role::Table);
        let chosen = clicked.or(secondary).or(moved);
        if let Some(row) = chosen {
            selected = Some(row);
        }
        match bound {
            Some(bound) => *bound = selected,
            None => ui.local_mut((table, "selected"), || None::<usize>, |s| *s = selected),
        }
        if let Some(set) = selection {
            let clicks = (clicked, secondary, command, shift);
            selection_changed |= select_clicked(set, clicks, &mut anchor);
        }
        ui.local_mut((table, "anchor"), || None::<usize>, |a| *a = anchor);
        if let Some(set) = cell_selection {
            match (secondary_cell, pressed_cell) {
                (Some(cell), _) => {
                    if !set.contains(&cell) {
                        set.clear();
                        set.insert(cell);
                        cell_selection_changed = true;
                    }
                }
                (None, Some(cell)) => {
                    if command {
                        if !set.remove(&cell) {
                            set.insert(cell);
                        }
                        cell_anchor = None;
                        cell_selection_changed = true;
                    } else if shift {
                        if let Some(start) = cell_anchor.or_else(|| set.iter().next().copied()) {
                            cell_selection_changed |= select_cell_rect(set, start, cell);
                        }
                    } else {
                        cell_anchor = Some(cell);
                        if set.len() != 1 || !set.contains(&cell) {
                            set.clear();
                            set.insert(cell);
                            cell_selection_changed = true;
                        }
                    }
                }
                (None, None) => {}
            }
            if ui.ctx.input.down {
                if let (Some(start), Some(cell)) = (cell_anchor, pointer_cell) {
                    cell_selection_changed |= select_cell_rect(set, start, cell);
                }
            } else if let Some(start) = cell_anchor {
                if let Some(cell) = pointer_cell {
                    cell_selection_changed |= select_cell_rect(set, start, cell);
                }
                cell_anchor = None;
            }
            if !ui.ctx.input.down && !ui.ctx.input.pressed {
                cell_anchor = None;
            }
        }
        ui.local_mut(
            (table, "cell_anchor"),
            || None::<(usize, usize)>,
            |a| *a = cell_anchor,
        );
        // Recorded once the scroll area exists, so a first-frame selection scrolls in next frame.
        if viewport.is_some() {
            ui.local_mut((table, "seen"), || None::<usize>, |seen| *seen = selected);
        }
        response.changed = (chosen.is_some() && chosen != before)
            || dropped
            || selection_changed
            || cell_selection_changed;
        let mut sort_changed = false;
        if let (Some(column), Some(sort)) = (sorted, sort) {
            *sort = Sort::toggled(*sort, column);
            sort_changed = true;
        }
        TableResponse {
            response,
            activated,
            hovered,
            sort_changed,
        }
    }
}

/// Follows the keys of a focused table from the row `before`: returns the row moved to, the
/// row Enter activates, and whether everything is to be selected. `page` is the rows a page
/// key steps over.
fn navigate(
    keys: &[Key],
    before: Option<usize>,
    rows: usize,
    page: usize,
) -> (Option<usize>, Option<usize>, bool) {
    let (mut moved, mut activated, mut select_all) = (None, None, false);
    for &key in keys {
        let current = moved.or(before);
        moved = Some(match key {
            Key::Down => current.map_or(0, |row| (row + 1).min(rows - 1)),
            Key::Up => current.map_or(rows - 1, |row| row.saturating_sub(1)),
            Key::PageDown => current.map_or(0, |row| (row + page).min(rows - 1)),
            Key::PageUp => current.map_or(rows - 1, |row| row.saturating_sub(page)),
            Key::Home => 0,
            Key::End => rows - 1,
            Key::Enter => {
                activated = current;
                continue;
            }
            Key::SelectAll => {
                select_all = true;
                continue;
            }
            _ => continue,
        });
    }
    (moved, activated, select_all)
}

/// Updates a multiple selection for this frame's click: the row clicked, the row clicked with
/// the secondary button, and whether Command and Shift were held. `anchor` is the row a Shift
/// click selects from. Returns whether the selection changed.
fn select_clicked(
    set: &mut BTreeSet<usize>,
    (clicked, secondary, command, shift): (Option<usize>, Option<usize>, bool, bool),
    anchor: &mut Option<usize>,
) -> bool {
    if let Some(row) = clicked {
        if command {
            if !set.remove(&row) {
                set.insert(row);
            }
            *anchor = Some(row);
            return true;
        }
        if shift {
            let from = anchor.unwrap_or(row);
            return select_range(set, from.min(row)..=from.max(row));
        }
        *anchor = Some(row);
        return select_range(set, row..=row);
    }
    // A secondary click inside the selection keeps it for a context menu.
    if let Some(row) = secondary.filter(|row| !set.contains(row)) {
        *anchor = Some(row);
        return select_range(set, row..=row);
    }
    false
}

/// Makes `set` exactly `range` and returns whether it changed. Does not allocate if unchanged.
fn select_range(set: &mut BTreeSet<usize>, range: RangeInclusive<usize>) -> bool {
    let (first, last) = (*range.start(), *range.end());
    // Distinct rows from `first` to `last`, as many as the range holds, are all of it.
    let same =
        set.first() == Some(&first) && set.last() == Some(&last) && set.len() == last - first + 1;
    if !same {
        set.clear();
        set.extend(range);
    }
    !same
}

/// Makes `set` exactly the cells from `a` to `b`, a rectangle. Returns whether it changed.
fn select_cell_rect(
    set: &mut BTreeSet<(usize, usize)>,
    a: (usize, usize),
    b: (usize, usize),
) -> bool {
    let (r0, r1) = (a.0.min(b.0), a.0.max(b.0));
    let (c0, c1) = (a.1.min(b.1), a.1.max(b.1));
    let len = (r1 - r0 + 1) * (c1 - c0 + 1);
    let same = set.len() == len && set.first() == Some(&(r0, c0)) && set.last() == Some(&(r1, c1));
    if !same {
        set.clear();
        for row in r0..=r1 {
            for column in c0..=c1 {
                set.insert((row, column));
            }
        }
    }
    !same
}

/// Between columns by default.
const COLUMN_GAP: f32 = 12.0;
/// Before the first column and after the last.
const COLUMN_PADDING: f32 = 12.0;
const RESIZE_HANDLE: f32 = 7.0;
/// The narrowest a column is dragged, and one that fills gets.
const MIN_COLUMN: f32 = 40.0;
/// How far Left and Right scroll a table across.
const ACROSS_STEP: f32 = 40.0;

/// The least width the columns are laid out in: a column of a set width has that, any other the
/// minimum, with the space around them.
fn content_width(columns: &[TableColumn<'_>], widths: &[f32], gap: f32) -> f32 {
    if columns.is_empty() {
        return COLUMN_PADDING;
    }
    let each = columns.iter().enumerate().map(|(i, column)| {
        match column.cell(widths.get(i).copied().unwrap_or(-1.0)).width {
            Sizing::Fixed(width) => width,
            _ => MIN_COLUMN,
        }
    });
    each.sum::<f32>() + gap * (columns.len() - 1) as f32 + COLUMN_PADDING * 2.0
}

/// The row under the pointer and the origin that maps each row index to its hover animation
/// slot. Slots are screen row slots relative to the pointer's row: the hovered row's slot is the
/// pointer's screen slot even when the scroll offset leaves a partial row at the top, and row
/// `i` keeps its slot while the pointer stays on the same row.
fn hover_slot_geometry(
    clip: Rect,
    offset: f32,
    pointer: (f32, f32),
    rows: usize,
    row_height: f32,
) -> (Option<usize>, i64) {
    let (px, py) = pointer;
    let local_y = py - clip.y;
    let screen_slot = (local_y / row_height).floor() as i64;
    let content_row = ((local_y + offset) / row_height).floor() as i64;
    let inside = px >= clip.x && px <= clip.right() && py >= clip.y && py <= clip.bottom();
    let row =
        (inside && content_row >= 0 && content_row < rows as i64).then_some(content_row as usize);
    (row, content_row - screen_slot)
}

impl Ui<'_> {
    /// Declares the header row in `style`: a title or a sort button per column, and a handle
    /// after each resizable one, which writes the dragged width to `widths`. `sort` is the
    /// current sort of a sortable table. Returns the column whose sort button was pressed.
    #[allow(clippy::too_many_arguments)]
    fn table_header(
        &mut self,
        table: Id,
        columns: &[TableColumn<'_>],
        sort: Option<Option<Sort>>,
        widths: &mut [f32],
        style: Style,
        background: Option<Color>,
        foreground: Option<Color>,
        divider: Option<Color>,
        gap: f32,
    ) -> Option<usize> {
        let mut sorted = None;
        let room = self.ctx.local_rect_of(table).map(|r| r.w);
        let style = background.map_or(style, |color| style.bg(color));
        self.open(style, Content::Box);
        for (i, column) in columns.iter().enumerate() {
            let cell = column.cell(widths.get(i).copied().unwrap_or(-1.0));
            let outer = table.with(("column", i));
            let inner = if column.resizable {
                let wrap = Style::row().w(cell.width).min_w(cell.min_width).h_fill();
                let node = self.open(wrap, Content::Box);
                self.ctx.widgets.push((outer, node));
                cell.w(Sizing::FILL)
            } else {
                cell
            };
            if let Some(current) = sort.filter(|_| column.sortable) {
                let direction = current.filter(|s| s.column == i).map(|s| s.direction);
                let line = (i + 1 < columns.len()).then_some(divider).flatten();
                if self.sort_header(column, inner, direction, foreground, line) {
                    sorted = Some(i);
                }
            } else {
                let line = (i + 1 < columns.len()).then_some(divider).flatten();
                let color = foreground.unwrap_or(self.ctx.theme.muted_foreground);
                self.container(inner).children(|ui| {
                    let text = ui.widget_text(column.title).text_sm().font_bold();
                    text.text_color(color).truncate();
                    if let Some(color) = line {
                        ui.container(
                            Style::row()
                                .absolute()
                                .right(0.0)
                                .top(4.0)
                                .bottom(4.0)
                                .w(1.0)
                                .bg(color),
                        );
                    }
                });
            }
            if column.resizable {
                let edge = self.ctx.local_rect_of(outer);
                let handle = table.with(("resize", i));
                if let Some(width) = self.resize_handle(handle, column.title, edge, room, gap) {
                    widths[i] = width;
                }
                self.ctx.tree.close();
            }
        }
        self.ctx.tree.close();
        sorted
    }

    /// Places the resize handle of the column titled `title`; `edge` is last frame's column and
    /// `room` the table's width. Returns the width while dragged or moved with the keyboard,
    /// negative on double click or Enter.
    fn resize_handle(
        &mut self,
        id: Id,
        title: &str,
        edge: Option<Rect>,
        room: Option<f32>,
        gap: f32,
    ) -> Option<f32> {
        let t = self.ctx.theme;
        let response = self.respond(id);
        let keys = KeySet::of(&[Key::Left, Key::Right, Key::Enter]);
        let (focused, ring) = self.take_focus(id, keys);
        let active = response.hovered || response.pressed || ring > 0.0;
        let glow = self.ctx.animate(id, 0, if active { 1.0 } else { 0.0 });
        // In the middle of the gap after the column, so that it takes nothing from the title.
        let past = ((gap + RESIZE_HANDLE) / 2.0).ceil();
        let bar = Style::row().w(RESIZE_HANDLE).px(3).py(4);
        let bar = bar.absolute().top(0).bottom(0).right(-past);
        let node = self.open(bar, Content::Box);
        self.interactive(id, node);
        if !self.disabled {
            self.ctx.grabbers.push(id);
            if response.hovered || response.pressed {
                self.ctx.cursor = CursorIcon::ResizeHorizontal;
            }
        }
        let line = Style::default().fill().rounded(t.radius_sm);
        let line = line.bg(t.border.mix(t.accent, glow)).focus_ring(&t, ring);
        self.open(line, Content::Box);
        self.ctx.tree.close();
        self.ctx.tree.close();
        // A step may take the edge out of view: it is shown again once the column is laid out so.
        if self.local_mut((id, "stepped"), || false, std::mem::take) {
            self.ctx.reveal = Some(id);
        }
        // Steps from the width shown, which is unknown until the column has been laid out.
        let mut stepped = None;
        if let Some(mut width) = edge.map(|r| r.w).filter(|_| focused) {
            for &key in self.ctx.input.widget_keys() {
                width = match key {
                    Key::Left => (width - super::resizable::STEP).max(MIN_COLUMN),
                    Key::Right => width + super::resizable::STEP,
                    Key::Enter => {
                        stepped = Some(-1.0);
                        break;
                    }
                    _ => continue,
                };
                stepped = Some(width);
            }
        }
        let shown = stepped.filter(|&w| w >= 0.0).or(edge.map(|r| r.w));
        let label = self.push_text(title);
        let disabled = self.disabled;
        let access = self.describe(id, node, accesskit::Role::Splitter);
        (access.label, access.disabled) = (label, disabled);
        access.numeric = shown.map(|w| {
            let most = room.unwrap_or(w).max(w);
            let step = Some(f64::from(super::resizable::STEP));
            (f64::from(w), f64::from(MIN_COLUMN), f64::from(most), step)
        });
        if response.double_clicked() {
            return Some(-1.0);
        }
        if stepped.is_some() {
            self.local_mut((id, "stepped"), || false, |kept| *kept = true);
            return stepped;
        }
        let ((x, _), shown) = (self.ctx.local_pointer_for(id)?, edge?.w);
        // The column widens by as far as the pointer moves from where it grabbed, wherever the
        // column's left edge goes meanwhile.
        if self.ctx.input.pressed && self.ctx.hot == Some(id) {
            self.local_mut((id, "grab"), || (x, shown), |kept| *kept = (x, shown));
        }
        if !response.pressed {
            return None;
        }
        let (from, start) = self.local((id, "grab"), || (x, shown));
        let width = start + x - from;
        // A press alone records nothing, so that a column that fills keeps filling.
        ((width - shown).abs() >= 0.5).then(|| width.max(MIN_COLUMN))
    }

    /// Places a sortable header button and returns whether it was pressed.
    fn sort_header(
        &mut self,
        column: &TableColumn<'_>,
        cell: Style,
        direction: Option<SortDirection>,
        foreground: Option<Color>,
        divider: Option<Color>,
    ) -> bool {
        let t = self.ctx.theme;
        let id = self.next_id(Kind::Button);
        let response = self.respond(id);
        let (focused, ring) = self.take_focus(id, KeySet::ACTIVATE);
        let pressed = response.clicked || self.activated(focused);
        let hover = (self.ctx).animate(id, 0, if response.hovered { 1.0 } else { 0.0 });
        let mut style = cell.gap(4).rounded(t.radius_sm);
        style = style.focus_ring(&t, ring);
        let node = self.open(style, Content::Box);
        self.interactive(id, node);
        let active = foreground.unwrap_or(t.foreground);
        let idle = foreground.unwrap_or(t.muted_foreground);
        let (icon, arrow) = match direction {
            Some(SortDirection::Descending) => (IconName::ArrowDown, active),
            Some(SortDirection::Ascending) => (IconName::ArrowUp, active),
            None => (IconName::ArrowUp, idle.alpha(0.6 * hover)),
        };
        let color = if direction.is_some() { active } else { idle };
        let size = t.font_size_sm;
        // End-aligned columns put the arrow first so the title stays aligned with the numbers.
        let arrow_first = matches!(column.align, Align::End);
        self.nested(id, |ui| {
            if arrow_first {
                ui.icon_leaf(icon, size, arrow);
            }
            ui.widget_text(column.title).text_sm().font_bold().text_color(color).truncate();
            if !arrow_first {
                ui.icon_leaf(icon, size, arrow);
            }
            if let Some(color) = divider {
                ui.container(
                    Style::row().absolute().right(0.0).top(4.0).bottom(4.0).w(1.0).bg(color),
                )
                .children(|_| {});
            }
        });
        self.ctx.tree.close();
        let (label, disabled) = (self.push_text(column.title), self.disabled);
        let access = self.describe(id, node, accesskit::Role::ColumnHeader);
        (access.label, access.disabled) = (label, disabled);
        access.sort = direction.map(|d| match d {
            SortDirection::Ascending => accesskit::SortDirection::Ascending,
            SortDirection::Descending => accesskit::SortDirection::Descending,
        });
        pressed
    }
}

/// One row's cells, declared in column order inside [`Table::show`].
///
/// # Examples
///
/// ```
/// # use cpui::{Align, TableColumn};
/// # let items = [("Coffee", 3.5), ("Tea", 2.0)];
/// # cpui::doctest::show(move |ui| {
/// let columns = [TableColumn::new("Item"), TableColumn::new("Price").w(80).align(Align::End)];
/// ui.table(&columns, items.len()).show(|row, i| {
///     let (name, price) = items[i];
///     row.text(name);
///     row.text(format_args!("{price:.2}")).mono();
/// });
/// # });
/// ```
pub struct TableRow<'r, 'a> {
    ui: &'r mut Ui<'a>,
    columns: &'r [TableColumn<'r>],
    /// Negative means never dragged. May be empty without resizable columns.
    widths: &'r [f32],
    row: usize,
    column: usize,
    open: Option<(Id, [u32; KINDS])>,
    hit: Response,
    recorded: &'r mut Vec<TableCell>,
    selected_cells: Option<&'r BTreeSet<(usize, usize)>>,
    selected_row: bool,
    selected_text_color: Option<Color>,
    saved_color: Option<Option<Color>>,
}

impl<'a> TableRow<'_, 'a> {
    /// Declares the next cell with `text` on one line, shortened when it does not fit.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name"), TableColumn::new("Size").w(80)];
    /// ui.table(&columns, 1).show(|row, _| {
    ///     row.text("report.txt");
    ///     row.text("12 KB").muted();
    /// });
    /// # });
    /// ```
    pub fn text(&mut self, text: impl Display) -> Element<'_, 'a, Text> {
        self.next_cell();
        self.ui.text(text)
    }

    /// Declares the next cell with content from `f` and returns its result.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::{IconName, TableColumn};
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// ui.table(&columns, 1).show(|row, _| {
    ///     row.cell(|ui| {
    ///         ui.row().gap(8).children(|ui| {
    ///             ui.icon(IconName::Folder);
    ///             ui.text("Documents");
    ///         });
    ///     });
    /// });
    /// # });
    /// ```
    pub fn cell<R>(&mut self, f: impl FnOnce(&mut Ui<'a>) -> R) -> R {
        self.next_cell();
        let result = f(self.ui);
        self.close_cell();
        result
    }

    /// The row's response, for what is built on a whole row, such as [`Ui::drag_out`]: its clicks,
    /// hover and presses go to the table as they do without asking for it, and the table keeps
    /// its selection and keys.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::{DragOut, TableColumn};
    /// # let paths = ["/tmp/a.txt", "/tmp/b.txt"];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// ui.table(&columns, paths.len()).show(|row, i| {
    ///     let response = row.response();
    ///     row.cell(|ui| {
    ///         ui.text(paths[i]).truncate();
    ///         ui.drag_out(&response, || DragOut::files([paths[i]]));
    ///     });
    /// });
    /// # });
    /// ```
    pub fn response(&self) -> Response {
        self.hit
    }

    /// Shows `text`, formatted only on hover, in a tooltip over this row.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::TableColumn;
    /// # let paths = ["/tmp/a.txt", "/tmp/b.txt"];
    /// # cpui::doctest::show(move |ui| {
    /// let columns = [TableColumn::new("Name")];
    /// ui.table(&columns, paths.len()).show(|row, i| {
    ///     row.text(paths[i]).truncate();
    ///     row.tooltip(paths[i]);
    /// });
    /// # });
    /// ```
    pub fn tooltip(&mut self, text: impl Display) {
        if self.hit.hovered {
            self.ui.tooltip(&self.hit, text);
        }
    }

    fn next_cell(&mut self) {
        self.close_cell();
        debug_assert!(
            self.column < self.columns.len(),
            "a table row has more cells than columns"
        );
        let Some(column) = self.columns.get(self.column) else {
            return;
        };
        let width = self.widths.get(self.column).copied().unwrap_or(-1.0);
        let column_index = self.column;
        self.column += 1;
        let selected = self
            .selected_cells
            .is_some_and(|cells| cells.contains(&(self.row, column_index)));
        let ui = &mut *self.ui;
        let id = ui.next_id(Kind::Container);
        let mut style = column.cell(width);
        if selected {
            let theme = ui.ctx.theme;
            style = style.bg(theme.accent);
            self.saved_color = Some(ui.text_color);
            ui.text_color = Some(theme.accent_foreground);
        } else if self.selected_row
            && let Some(color) = self.selected_text_color
        {
            self.saved_color = Some(ui.text_color);
            ui.text_color = Some(color);
        }
        let node = ui.open(style, Content::Box);
        ui.widget(id, node, true);
        self.recorded.push(TableCell {
            row: self.row,
            column: column_index,
            node: id,
            row_rect: self.hit.rect(),
        });
        self.open = Some((ui.parent, ui.counts));
        (ui.parent, ui.counts) = (id, [0; KINDS]);
    }

    fn close_cell(&mut self) {
        if let Some(prev) = self.saved_color.take() {
            self.ui.text_color = prev;
        }
        if let Some((parent, counts)) = self.open.take() {
            let ui = &mut *self.ui;
            ui.ctx.tree.close();
            (ui.parent, ui.counts) = (parent, counts);
        }
    }

    fn finish(mut self) {
        self.close_cell();
        debug_assert_eq!(
            self.column,
            self.columns.len(),
            "a table row has fewer cells than columns"
        );
        while self.column < self.columns.len() {
            self.next_cell();
            self.close_cell();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_slots_follow_rows_across_fractional_scroll_and_compensation() {
        let clip = Rect::new(0.0, 100.0, 200.0, 200.0);
        let pointer = (10.0, 130.0);
        let row_height = 20.0;

        let (row, origin) = hover_slot_geometry(clip, 23.0, pointer, 20, row_height);
        assert_eq!(row, Some(2));
        assert_eq!(2 - origin, 1, "the hovered row sits in pointer slot 1");

        // Scrolling partway through the same row changes neither its hover slot nor the row.
        let (scrolled_row, scrolled_origin) =
            hover_slot_geometry(clip, 29.0, pointer, 20, row_height);
        assert_eq!(scrolled_row, Some(2));
        assert_eq!(scrolled_origin, origin);

        // Inserting a row above while shifting the offset by one row keeps existing slots.
        let (inserted_row, inserted_origin) =
            hover_slot_geometry(clip, 23.0 + row_height, pointer, 21, row_height);
        assert_eq!(inserted_row, Some(3));
        assert_eq!(3 - inserted_origin, 2 - origin);
    }

    #[test]
    fn hover_is_empty_outside_the_rows_or_below_them() {
        let clip = Rect::new(0.0, 100.0, 200.0, 100.0);
        assert_eq!(
            hover_slot_geometry(clip, 0.0, (-1.0, 120.0), 10, 20.0).0,
            None
        );
        assert_eq!(
            hover_slot_geometry(clip, 0.0, (10.0, 95.0), 10, 20.0).0,
            None
        );
        assert_eq!(
            hover_slot_geometry(clip, 0.0, (10.0, 190.0), 4, 20.0).0,
            None
        );
    }
}
