// RFC 4180 CSV (quotes, doubled quotes, newlines inside quotes). Also accepts
// tab- or semicolon-separated text, picking the delimiter from the first line.

export interface Table {
  header: string[];
  rows: string[][];
}

export function parseCsv(text: string, maxRows = 20000): Table {
  const first = text.split(/\r?\n/, 1)[0] ?? "";
  const counts = [",", "\t", ";"].map((d) => [d, first.split(d).length] as const);
  const delim = counts.sort((a, b) => b[1] - a[1])[0][0];

  const rows: string[][] = [];
  let row: string[] = [];
  let field = "";
  let quoted = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quoted) {
      if (c === '"' && text[i + 1] === '"') {
        field += '"';
        i++;
      } else if (c === '"') quoted = false;
      else field += c;
    } else if (c === '"' && field === "") quoted = true;
    else if (c === delim) {
      row.push(field);
      field = "";
    } else if (c === "\n" || c === "\r") {
      if (c === "\r" && text[i + 1] === "\n") i++;
      row.push(field);
      field = "";
      if (row.length > 1 || row[0].trim() !== "") rows.push(row);
      row = [];
      if (rows.length > maxRows) break;
    } else field += c;
  }
  if (field !== "" || row.length) {
    row.push(field);
    if (row.length > 1 || row[0].trim() !== "") rows.push(row);
  }
  const [header = [], ...body] = rows;
  return { header: header.map((h) => h.trim()), rows: body };
}

/** A column is numeric if every non-empty cell parses as a number. */
export function numericColumns(t: Table): boolean[] {
  return t.header.map((_, c) => {
    let seen = false;
    for (const r of t.rows) {
      const v = (r[c] ?? "").trim();
      if (!v) continue;
      if (!Number.isFinite(Number(v))) return false;
      seen = true;
    }
    return seen;
  });
}
