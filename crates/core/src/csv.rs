//! Tables as files that every spreadsheet reads.

/// One cell of a table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    /// Words, some of which people typed.
    Text(String),
    /// A number that we wrote, such as `-12.50`.
    Number(String),
}

/// Spreadsheets run a cell that begins with one of these.
const RUNS: [char; 6] = ['=', '+', '-', '@', '\t', '\r'];

fn write(cell: &Cell, out: &mut String) {
    let text = match cell {
        Cell::Number(number) => return out.push_str(number),
        Cell::Text(text) => text,
    };
    let tame = if text.starts_with(RUNS) { "'" } else { "" };
    if text.contains(['"', ',', ';', '\r', '\n']) {
        out.push('"');
        out.push_str(tame);
        out.push_str(&text.replace('"', "\"\""));
        out.push('"');
    } else {
        out.push_str(tame);
        out.push_str(text);
    }
}

/// With the mark that says how its letters are kept.
pub fn file(rows: &[Vec<Cell>]) -> String {
    let mut out = String::from("\u{feff}");
    for row in rows {
        for (at, cell) in row.iter().enumerate() {
            if at > 0 {
                out.push(',');
            }
            write(cell, &mut out);
        }
        out.push_str("\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_cell_runs_or_breaks_out() {
        let rows = [
            vec![
                Cell::Text("=1+1".to_owned()),
                Cell::Number("-12.50".to_owned()),
            ],
            vec![
                Cell::Text("Mats, \"soft\"".to_owned()),
                Cell::Text("-a,b".to_owned()),
            ],
        ];
        let wanted = "\u{feff}'=1+1,-12.50\r\n\"Mats, \"\"soft\"\"\",\"'-a,b\"\r\n";
        assert_eq!(file(&rows), wanted);
    }
}
