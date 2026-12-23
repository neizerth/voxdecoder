//! Fixed-width, aligned table rendering — e.g. a job queue with ID / status / age columns.

/// Render `headers` + `rows` as an aligned, `|`-delimited table with a `-` separator row.
///
/// Column widths are the max of the header and every cell in that column; shorter cells are
/// right-padded with spaces. Rows shorter than `headers` get blank cells for the missing
/// columns rather than panicking or misaligning the rest of the table.
///
/// Returns the rendered text (no trailing newline on the last line) — printing is the
/// caller's job, so this stays a pure, easily unit-tested function.
pub fn render_table(headers: &[&str], rows: &[Vec<String>]) -> String {
    let col_count = headers.len();
    let mut widths: Vec<usize> = headers.iter().map(|h| h.chars().count()).collect();
    for row in rows {
        for (i, width) in widths.iter_mut().enumerate() {
            let cell_len = row.get(i).map(|c| c.chars().count()).unwrap_or(0);
            *width = (*width).max(cell_len);
        }
    }

    let mut lines = Vec::with_capacity(rows.len() + 2);
    lines.push(render_row(
        headers.iter().map(std::string::ToString::to_string),
        &widths,
    ));
    lines.push(
        widths
            .iter()
            .map(|w| "-".repeat(*w))
            .collect::<Vec<_>>()
            .join("-+-"),
    );
    for row in rows {
        let cells = (0..col_count).map(|i| row.get(i).cloned().unwrap_or_default());
        lines.push(render_row(cells, &widths));
    }
    lines.join("\n")
}

fn render_row(cells: impl Iterator<Item = String>, widths: &[usize]) -> String {
    cells
        .zip(widths.iter())
        .map(|(cell, width)| format!("{cell:<width$}"))
        .collect::<Vec<_>>()
        .join(" | ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aligns_columns_to_widest_cell() {
        let rows = vec![
            vec!["job-1".to_string(), "running".to_string()],
            vec!["job-abc-longer".to_string(), "queued".to_string()],
        ];
        let table = render_table(&["ID", "STATUS"], &rows);
        let lines: Vec<&str> = table.lines().collect();
        assert_eq!(lines.len(), 4);
        // Header and separator widths must match the longest ID cell ("job-abc-longer" = 14).
        assert_eq!(lines[0], "ID             | STATUS ");
        assert_eq!(lines[1], "---------------+--------");
        assert_eq!(lines[2], "job-1          | running");
        assert_eq!(lines[3], "job-abc-longer | queued ");
    }

    #[test]
    fn empty_rows_still_renders_header() {
        let table = render_table(&["ID", "STATUS"], &[]);
        let lines: Vec<&str> = table.lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "ID | STATUS");
    }

    #[test]
    fn short_row_gets_blank_missing_cells() {
        let rows = vec![vec!["job-1".to_string()]];
        let table = render_table(&["ID", "STATUS", "AGE"], &rows);
        let lines: Vec<&str> = table.lines().collect();
        // Third column exists (blank) rather than panicking or shifting alignment.
        assert_eq!(lines[2], "job-1 |        |    ");
    }

    #[test]
    fn single_column_has_no_separators() {
        let rows = vec![vec!["a".to_string()], vec!["bb".to_string()]];
        let table = render_table(&["H"], &rows);
        assert_eq!(table, "H \n--\na \nbb");
    }
}
