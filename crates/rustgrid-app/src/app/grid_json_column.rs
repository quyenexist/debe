//! JSON display for single table columns, reached from the column header menu.
//!
//! Two independent presentations share this module:
//!
//! * 以 JSON 显示 colours a column's cells as JSON inside the table. The choice belongs to the
//!   grid's field layout, so a table remembers it.
//! * 查看整列 JSON replaces the table body with every value of the column on the current page, one
//!   after another, drawn by the whole-page JSON view (`grid_document_view.rs`). Nothing is
//!   fetched: the values are the rows the grid already holds.

use std::ops::Range;

use super::grid_document_view::{JsonSyntaxStyles, json_line_highlights};
use super::*;

/// How much of a cell is scanned for colours. A cell shows one clipped line, so nothing past this
/// is ever on screen, and a multi-megabyte value must not be scanned on every frame.
const CELL_JSON_SCAN_LIMIT: usize = 2048;

/// The column whose values fill the grid body as one JSON stream.
pub(super) struct JsonColumnView {
    /// The column's index in the engine's own column order, checked against `name` so a reload
    /// that returns other columns never shows the wrong one.
    source: usize,
    pub name: String,
    /// The page the stream was built from; a reload installs a new one.
    rows: Option<Arc<Vec<Vec<CellValue>>>>,
    /// The first line of each row's value, for the row numbers in the gutter.
    pub row_lines: Arc<Vec<usize>>,
}

/// The highlights of one cell of a column displayed as JSON. Values that are not JSON objects or
/// arrays (plain text in a mixed column, scalars) keep the ordinary cell text.
pub(super) fn json_cell_highlights(
    display: &str,
    styles: &JsonSyntaxStyles,
) -> Vec<(Range<usize>, HighlightStyle)> {
    if !display.trim_start().starts_with(['{', '[']) {
        return Vec::new();
    }
    let mut end = display.len().min(CELL_JSON_SCAN_LIMIT);
    while !display.is_char_boundary(end) {
        end -= 1;
    }
    json_line_highlights(&display[..end], styles)
}

/// Re-indent (`pretty`) or minify JSON text without re-encoding its tokens: going through
/// `serde_json::Value` would round long integers and decimals and merge duplicate keys, and a
/// viewer has to show what is stored. `None` when `text` is not valid JSON.
fn reformat_json(text: &str, pretty: bool) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(text).ok()?;
    fn new_line(out: &mut String, depth: usize) {
        out.push('\n');
        out.extend(std::iter::repeat_n("  ", depth));
    }
    let mut out = String::with_capacity(text.len());
    let mut depth = 0usize;
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '"' => {
                out.push('"');
                while let Some(inner) = chars.next() {
                    out.push(inner);
                    match inner {
                        '\\' => out.extend(chars.next()),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            ' ' | '\t' | '\r' | '\n' => {}
            '{' | '[' => {
                out.push(character);
                while chars.next_if(|next| next.is_ascii_whitespace()).is_some() {}
                if let Some(close) = chars.next_if(|next| matches!(next, '}' | ']')) {
                    out.push(close);
                } else {
                    depth += 1;
                    if pretty {
                        new_line(&mut out, depth);
                    }
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                if pretty {
                    new_line(&mut out, depth);
                }
                out.push(character);
            }
            ',' => {
                out.push(',');
                if pretty {
                    new_line(&mut out, depth);
                }
            }
            ':' => out.push_str(if pretty { ": " } else { ":" }),
            _ => out.push(character),
        }
    }
    Some(out)
}

/// Join a column's values (`None` = SQL NULL) into one stream and record the line each value
/// starts on. Text that is not JSON is kept as stored.
fn column_stream(values: &[Option<String>], pretty: bool) -> (String, Vec<usize>) {
    let mut text = String::new();
    let mut row_lines = Vec::with_capacity(values.len());
    let mut line = 0usize;
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            let separator = if pretty { "\n\n" } else { "\n" };
            text.push_str(separator);
            line += separator.len();
        }
        row_lines.push(line);
        let value = match value {
            None => "(Null)".to_string(),
            Some(value) => reformat_json(value, pretty).unwrap_or_else(|| value.clone()),
        };
        line += value.matches('\n').count();
        text.push_str(&value);
    }
    (text, row_lines)
}

impl GridView {
    /// Whether the field at display position `column` is displayed as JSON.
    pub(super) fn is_json_column(&self, column: usize) -> bool {
        self.state
            .columns
            .get(column)
            .is_some_and(|column| self.state.field_layout.json.contains(&column.name))
    }

    /// 以 JSON 显示 / 取消 JSON 显示. Like `hide_column`, the menu listener that calls this already
    /// runs inside `AppView::update`, so the caller persists the layout.
    pub(super) fn toggle_json_column(&mut self, column: usize, cx: &mut Context<'_, Self>) {
        let Some(name) = self
            .state
            .columns
            .get(column)
            .map(|column| column.name.clone())
        else {
            return;
        };
        let json = &mut self.state.field_layout.json;
        if !json.remove(&name) {
            json.insert(name);
        }
        cx.notify();
    }

    /// 查看整列 JSON: show the column's values on this page as one JSON stream in place of the
    /// table. Must not be called from inside an `AppView::update` (it closes the row form).
    pub(super) fn open_json_column(
        &mut self,
        column: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if column >= self.state.visible_columns || !self.leave_table_for_json(cx) {
            return;
        }
        self.json_column = Some(JsonColumnView {
            source: self.state.source_col(column),
            name: self.state.columns[column].name.clone(),
            rows: None,
            row_lines: Arc::default(),
        });
        self.document_view_error = None;
        self.sync_json_column();
        window.focus(&self.document_view_focus, cx);
        cx.notify();
    }

    /// Back to the table, with its selection and scroll position as they were.
    pub(super) fn close_json_column(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.json_column.is_none() {
            return;
        }
        self.drop_json_column();
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn drop_json_column(&mut self) {
        self.json_column = None;
        // The stream's buffers belonged to the column; a document store has to load its own again.
        self.document_view_docs = Vec::new();
        self.document_view_page = None;
        self.document_view_requested = None;
        self.rebuild_document_view_text();
    }

    /// Keep the stream on the rows the grid holds: rebuilt after a reload or page change, closed
    /// when the column is gone. Cheap when nothing changed, so it runs every frame.
    pub(super) fn sync_json_column(&mut self) {
        let Some(view) = &self.json_column else {
            return;
        };
        self.document_view_page = Some(self.load_epoch);
        self.document_view_requested = Some(self.load_epoch);
        if view
            .rows
            .as_ref()
            .is_some_and(|rows| Arc::ptr_eq(rows, &self.state.rows))
        {
            return;
        }
        let columns = &self.state.all_columns;
        let source = if columns
            .get(view.source)
            .is_some_and(|column| column.name == view.name)
        {
            Some(view.source)
        } else {
            columns.iter().position(|column| column.name == view.name)
        };
        let Some(source) = source else {
            self.drop_json_column();
            return;
        };
        let rows = self.state.rows.clone();
        if let Some(view) = &mut self.json_column {
            view.source = source;
            view.rows = Some(rows);
        }
        self.rebuild_document_view_text();
    }

    /// The column stream's text, or `None` while no column is shown this way.
    pub(super) fn json_column_text(&mut self, pretty: bool) -> Option<String> {
        let view = self.json_column.as_mut()?;
        let values: Vec<Option<String>> = view
            .rows
            .iter()
            .flat_map(|rows| rows.iter())
            .map(|row| match row.get(view.source) {
                None | Some(CellValue::Null) => None,
                Some(cell) => Some(cell.as_edit_string()),
            })
            .collect();
        let (text, row_lines) = column_stream(&values, pretty);
        view.row_lines = Arc::new(row_lines);
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reformatting_keeps_every_token_as_stored() {
        let text = r#"{"id":12345678901234567890123,"p":1.10,"a":[],"o":{ },"k":1,"k":[1,"x, {y}: \" z"]}"#;
        let pretty = reformat_json(text, true).unwrap();
        assert_eq!(
            pretty,
            "{\n  \"id\": 12345678901234567890123,\n  \"p\": 1.10,\n  \"a\": [],\n  \"o\": {},\n  \"k\": 1,\n  \"k\": [\n    1,\n    \"x, {y}: \\\" z\"\n  ]\n}"
        );
        assert_eq!(
            reformat_json(&pretty, false).unwrap(),
            text.replace("{ }", "{}")
        );
        assert_eq!(reformat_json("{broken", true), None);
    }

    #[test]
    fn the_stream_records_where_each_row_starts() {
        let values = vec![
            Some("{\"a\":1}".to_string()),
            None,
            Some("two\nlines".to_string()),
            Some("[]".to_string()),
        ];
        let (text, starts) = column_stream(&values, true);
        let lines: Vec<&str> = text.split('\n').collect();
        assert_eq!(starts, vec![0, 4, 6, 9]);
        assert_eq!(lines[4], "(Null)");
        assert_eq!(lines[6], "two");
        assert_eq!(lines[9], "[]");
        let (text, starts) = column_stream(&values, false);
        assert_eq!(text, "{\"a\":1}\n(Null)\ntwo\nlines\n[]");
        assert_eq!(starts, vec![0, 1, 2, 4]);
    }

    #[test]
    fn only_objects_and_arrays_are_coloured_and_long_cells_are_cut_on_a_character() {
        let styles = JsonSyntaxStyles {
            string: Some(HighlightStyle {
                color: Some(rgb(1).into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert!(json_cell_highlights("order 42 \"x\"", &styles).is_empty());
        assert_eq!(json_cell_highlights(" [\"x\"]", &styles)[0].0, 2..5);
        let long = format!("[\"{}\"]", "ệ".repeat(CELL_JSON_SCAN_LIMIT));
        let highlights = json_cell_highlights(&long, &styles);
        assert!(long.is_char_boundary(highlights[0].0.end));
    }

    fn page(payloads: &[&str]) -> Arc<Vec<Vec<CellValue>>> {
        Arc::new(
            payloads
                .iter()
                .enumerate()
                .map(|(index, payload)| {
                    vec![
                        CellValue::Int(index as i64),
                        CellValue::Text(payload.to_string()),
                    ]
                })
                .collect(),
        )
    }

    #[gpui_kit::test]
    fn a_column_stream_follows_the_page_and_closes_back_to_the_table(
        cx: &mut gpui::TestAppContext,
    ) {
        use gpui::{VisualTestContext, size};
        use rustgrid_core::Driver as _;
        let db_path = std::env::temp_dir().join(format!(
            "rustgrid-jsoncolumn-{}-{}.db",
            std::process::id(),
            crate::form::now_nanos()
        ));
        let _ = std::fs::remove_file(&db_path);
        std::fs::File::create(&db_path).expect("create test database file");
        let config_path = std::env::temp_dir().join(format!(
            "rustgrid-jsoncolumn-config-{}-{}",
            std::process::id(),
            crate::form::now_nanos()
        ));
        let config = ConnectionConfig {
            driver: DriverId::new("sqlite"),
            host: String::new(),
            port: 0,
            username: String::new(),
            password: None,
            database: Some(db_path.to_string_lossy().into_owned()),
            options: Default::default(),
            settings: Default::default(),
        };
        let tokio = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");
        let connection: Arc<dyn Connection> = Arc::from(
            tokio
                .block_on(async {
                    rustgrid_sqlite::SqliteDriver::new()
                        .connect(&config)
                        .await
                        .map_err(|error| error.to_string())
                })
                .expect("connect sqlite"),
        );
        let config_store = Arc::new(ConfigStore::with_root(&config_path));
        let app = cx.update(|cx| {
            gpui_kit::init(cx);
            cx.new(|cx| {
                AppView::new(
                    Arc::new(DriverRegistry::new()),
                    config_store,
                    Arc::new(Runtime::new()),
                    cx,
                )
            })
        });
        app.update(cx, |app, _| app.editor_font_size = 13);
        let columns: Vec<ColumnInfo> = ["id", "payload"]
            .into_iter()
            .map(|name| ColumnInfo {
                name: name.to_string(),
                data_type: "text".to_string(),
                nullable: true,
                primary_key: name == "id",
                auto_increment: false,
                generated: false,
                comment: String::new(),
            })
            .collect();
        let state = GridState {
            id: 1,
            connection,
            dialect: DriverDialect::Sqlite,
            connection_name: "test".to_string(),
            connection_id: "test".to_string(),
            database: "main".to_string(),
            table: "events".to_string(),
            is_view: false,
            key_status: None,
            documents: false,
            document_json: None,
            document_key: None,
            document_loading: false,
            document_error: None,
            document_edits: BTreeMap::new(),
            page_index: 0,
            page_size: 1000,
            loading: false,
            error: None,
            columns: columns.clone(),
            all_columns: columns,
            field_layout: GridFieldLayout::default(),
            column_order: vec![0, 1],
            visible_columns: 2,
            frozen_columns: Vec::new(),
            rows: page(&["{\"a\":[1,2]}", "{\"b\":2}"]),
            column_widths: vec![100.0, 300.0],
            manual_column_widths: false,
            total_rows: Some(1000),
            selection: None,
            edits: BTreeMap::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            sql: None,
            show_toolbar: true,
            show_footer: true,
            editable: true,
            sort_rules: Vec::new(),
            sort_open: false,
            sort_draft: Vec::new(),
            filters: Vec::new(),
            filter_open: false,
            filter_draft: Vec::new(),
            elapsed: None,
            limit: None,
        };
        let grid = cx.update(|cx| {
            let grid = cx.new(|cx| {
                GridView::new(
                    state,
                    app.downgrade(),
                    Arc::new(Runtime::new()),
                    Theme::light(),
                    Rc::new(RefCell::new(GridClipboard {
                        block: None,
                        text: None,
                    })),
                    cx,
                )
            });
            app.update(cx, |app, _| {
                app.grids.push(grid.clone());
                app.active_grid = Some(0);
            });
            grid
        });
        let (handle, _) =
            crate::app::open_test_window(cx, size(px(1000.0), px(700.0)), grid.clone());
        let mut cx = VisualTestContext::from_window(handle, cx);
        let draw = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                let _ = window.draw(cx);
            });
        };
        draw(&mut cx);
        cx.update(|window, cx| {
            grid.update(cx, |grid, cx| {
                grid.toggle_json_column(1, cx);
                assert_eq!(grid.field_layout_snapshot().json, vec!["payload"]);
                grid.open_json_column(1, window, cx);
            });
        });
        draw(&mut cx);
        grid.update(&mut cx, |grid, cx| {
            assert!(grid.document_view_active());
            assert_eq!(
                grid.document_view_text.as_str(),
                "{\n  \"a\": [\n    1,\n    2\n  ]\n}\n\n{\n  \"b\": 2\n}"
            );
            // A reload installs another page; the open stream has to follow it.
            grid.state.rows = page(&["[]"]);
            grid.load_epoch += 1;
            cx.notify();
        });
        draw(&mut cx);
        grid.update(&mut cx, |grid, cx| {
            assert_eq!(grid.document_view_text.as_str(), "[]");
            // The column disappeared from the result: fall back to the table.
            grid.state.all_columns[1].name = "renamed".to_string();
            grid.state.rows = page(&["1"]);
            cx.notify();
        });
        draw(&mut cx);
        cx.update(|window, cx| {
            grid.update(cx, |grid, cx| {
                assert!(!grid.document_view_active());
                // Unsaved edits keep the table on screen.
                grid.state.edits.insert((0, 1), Some("{}".to_string()));
                grid.open_json_column(1, window, cx);
                assert!(!grid.document_view_active());
                grid.state.edits.clear();
                grid.open_json_column(0, window, cx);
                assert!(grid.document_view_active());
                grid.close_json_column(window, cx);
                assert!(!grid.document_view_active());
            });
        });
        draw(&mut cx);
    }
}
