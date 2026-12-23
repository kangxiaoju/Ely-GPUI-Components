use std::rc::Rc;

use gpui::{div, AnyElement, App, ElementId, SharedString, Window};

use super::{table::DataTable, Column, FilterRule, Row, SortKey};
use crate::theme::Density;

impl DataTable {
    /// Keep both scroll axes alive while the table is unmounted.
    pub fn track_scroll(mut self, rows: &gpui::UniformListScrollHandle, columns: &gpui::ScrollHandle) -> Self {
        self.scroll_handles = Some((rows.clone(), columns.clone()));
        self
    }

    /// A table under `id` with `columns` and no rows yet.
    pub fn new(id: impl Into<ElementId>, columns: impl IntoIterator<Item = Column>) -> Self {
        Self {
            scroll_handles: None,
            id: id.into(),
            base: div(),
            columns: columns.into_iter().collect(),
            rows: Rc::default(),
            query: SharedString::default(),
            filters: Vec::new(),
            any: false,
            sorts: Vec::new(),
            hidden: Vec::new(),
            page_size: None,
            virtualized: false,
            selected: None,
            selection_checkboxes: true,
            on_select: None,
            detail: None,
            group_by: None,
            on_edit: None,
            on_edit_begin: None,
            density: Density::Standard,
            on_cell_press: None,
            reveal_row: None,
        }
    }

    /// The rows, owned or shared; a shared list is not copied.
    pub fn rows(mut self, rows: impl Into<Rc<Vec<Row>>>) -> Self {
        self.rows = rows.into();
        self
    }

    /// Keeps the rows holding this text in any cell.
    pub fn query(mut self, query: impl Into<SharedString>) -> Self {
        self.query = query.into();
        self
    }

    /// Rules from a `FilterBuilder`: rows pass them all, or any when `any`.
    pub fn filters(mut self, rules: impl IntoIterator<Item = FilterRule>, any: bool) -> Self {
        self.filters = rules.into_iter().collect();
        self.any = any;
        self
    }

    /// Sort keys from the owner, such as a `SortBuilder`'s; header presses change them until the owner sends new ones.
    pub fn sorts(mut self, keys: impl IntoIterator<Item = SortKey>) -> Self {
        self.sorts = keys
            .into_iter()
            .map(|key| (key.column, key.rising))
            .collect();
        self
    }

    /// Columns left out, such as a toolbar's menu hides.
    pub fn hidden(mut self, keys: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.hidden = keys.into_iter().map(Into::into).collect();
        self
    }

    /// Splits the rows into pages of `size`.
    pub fn paged(mut self, size: usize) -> Self {
        assert!(size > 0, "a page holds at least a row");
        self.page_size = Some(size);
        self
    }

    /// Draws only the rows in view, for long tables. Give it a height.
    pub fn virtualized(mut self) -> Self {
        self.virtualized = true;
        self
    }

    /// Enables row selection; `keys` are the rows selected.
    pub fn selected(mut self, keys: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.selected = Some(keys.into_iter().map(Into::into).collect());
        self
    }

    /// Shows or hides the selection checkbox column without disabling row selection.
    pub fn selection_checkboxes(mut self, visible: bool) -> Self {
        self.selection_checkboxes = visible;
        self
    }

    /// Runs with the keys of the rows selected after each change.
    pub fn on_select(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// A disclosure on each row opens what `detail` draws for it, under the row.
    pub fn detail(
        mut self,
        detail: impl Fn(&SharedString, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.detail = Some(Rc::new(detail));
        self
    }

    /// Gathers rows under their value in column `key`; each group folds.
    pub fn group_by(mut self, key: impl Into<SharedString>) -> Self {
        self.group_by = Some(key.into());
        self
    }

    /// Gets a row's key, a column's key and the new text, after a double press on an editable cell.
    pub fn on_edit(
        mut self,
        handler: impl Fn(&SharedString, &SharedString, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_edit = Some(Rc::new(handler));
        self
    }

    /// Runs when a cell is pressed, without starting an inline edit.
    pub fn on_cell_press(
        mut self,
        handler: impl Fn(&SharedString, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_cell_press = Some(Rc::new(handler));
        self
    }

    /// Reveals a row key in the virtual list, respecting sorting and grouping.
    pub fn reveal_row(mut self, key: Option<String>) -> Self {
        self.reveal_row = key.map(Into::into);
        self
    }

    /// Gets a row's key and a column's key as a double press opens that cell's field.
    pub fn on_edit_begin(
        mut self,
        handler: impl Fn(&SharedString, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_edit_begin = Some(Rc::new(handler));
        self
    }

    /// How much room each row takes.
    pub fn density(mut self, density: Density) -> Self {
        self.density = density;
        self
    }
}
