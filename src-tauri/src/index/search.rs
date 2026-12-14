//! Full-text search with tantivy. The index lives in the app-data folder and is
//! only a cache: it can be thrown away and rebuilt from the notebooks any time.

use std::fs;
use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;
use tantivy::collector::TopDocs;
use tantivy::query::{AllQuery, BooleanQuery, BoostQuery, FuzzyTermQuery, Occur, Query, TermQuery};
use tantivy::schema::{
    Field, IndexRecordOption, Schema, TantivyDocument, Value, STORED, STRING, TEXT,
};
use tantivy::snippet::SnippetGenerator;
use tantivy::{doc, Index, IndexReader, IndexWriter, ReloadPolicy, Term};

use super::notes::NoteInfo;
use crate::error::{AppError, AppResult};

/// Bump when the schema changes; an old index is then wiped and rebuilt.
const SCHEMA_VERSION: &str = "tansu-search-v1";

#[derive(Clone, Copy)]
struct Fields {
    path: Field,
    title: Field,
    workspace: Field,
    tag: Field,
    headings: Field,
    body: Field,
    code: Field,
    assets: Field,
}

pub struct SearchIndex {
    reader: IndexReader,
    writer: Mutex<IndexWriter>,
    f: Fields,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub path: String,
    pub title: String,
    pub workspace: String,
    /// HTML with matches in `<b>`; text is already escaped by tantivy.
    pub snippet: String,
    pub score: f32,
}

fn tan(e: tantivy::TantivyError) -> AppError {
    AppError::Other(format!("search index: {e}"))
}

impl SearchIndex {
    pub fn open(dir: &Path) -> AppResult<Self> {
        let mut sb = Schema::builder();
        let f = Fields {
            path: sb.add_text_field("path", STRING | STORED),
            title: sb.add_text_field("title", TEXT | STORED),
            workspace: sb.add_text_field("workspace", STRING | STORED),
            tag: sb.add_text_field("tag", STRING | STORED),
            headings: sb.add_text_field("headings", TEXT),
            body: sb.add_text_field("body", TEXT | STORED),
            code: sb.add_text_field("code", TEXT | STORED),
            assets: sb.add_text_field("assets", TEXT),
        };
        let schema = sb.build();

        // Wrong version or broken files: start over (it's only a cache).
        let marker = dir.join("VERSION");
        if fs::read_to_string(&marker).ok().as_deref() != Some(SCHEMA_VERSION) {
            let _ = fs::remove_dir_all(dir);
        }
        fs::create_dir_all(dir)?;
        let index = match Index::open_in_dir(dir) {
            Ok(i) => i,
            Err(_) => {
                let _ = fs::remove_dir_all(dir);
                fs::create_dir_all(dir)?;
                Index::create_in_dir(dir, schema).map_err(tan)?
            }
        };
        fs::write(&marker, SCHEMA_VERSION)?;

        let writer = index.writer(30_000_000).map_err(tan)?;
        let reader = index
            .reader_builder()
            .reload_policy(ReloadPolicy::Manual)
            .try_into()
            .map_err(tan)?;
        Ok(Self {
            reader,
            writer: Mutex::new(writer),
            f,
        })
    }

    fn add(&self, w: &IndexWriter, n: &NoteInfo) -> AppResult<()> {
        let f = self.f;
        let mut d = doc!(
            f.path => n.path.clone(),
            f.title => format!("{} {}", n.title, n.name),
            f.workspace => n.workspace.clone(),
            f.headings => n.headings.iter().map(|h| h.text.as_str()).collect::<Vec<_>>().join("\n"),
            f.body => n.text.clone(),
            f.code => n.code.clone(),
            f.assets => n.assets.join(" ").replace(['.', '-', '_'], " "),
        );
        for t in &n.tags {
            d.add_text(f.tag, t.to_lowercase());
        }
        w.add_document(d).map_err(tan)?;
        Ok(())
    }

    /// Replace the whole index with these notes.
    pub fn rebuild<'a>(&self, notes: impl Iterator<Item = &'a NoteInfo>) -> AppResult<()> {
        let mut w = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        w.delete_all_documents().map_err(tan)?;
        for n in notes {
            self.add(&w, n)?;
        }
        w.commit().map_err(tan)?;
        self.reader.reload().map_err(tan)
    }

    /// Re-index one notebook (`note` = None removes it).
    pub fn update(&self, path: &str, note: Option<&NoteInfo>) -> AppResult<()> {
        let mut w = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        w.delete_term(Term::from_field_text(self.f.path, path));
        if let Some(n) = note {
            self.add(&w, n)?;
        }
        w.commit().map_err(tan)?;
        self.reader.reload().map_err(tan)
    }

    pub fn search(&self, query: &str, tag: Option<&str>, limit: usize) -> AppResult<Vec<Hit>> {
        let f = self.f;
        // Same splitting as tantivy's default tokenizer: alphanumeric runs, lowercased.
        let words: Vec<String> = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect();

        let mut must: Vec<(Occur, Box<dyn Query>)> = Vec::new();
        for (i, w) in words.iter().enumerate() {
            let last = i + 1 == words.len();
            let fields = [
                (f.title, 3.0),
                (f.headings, 2.0),
                (f.body, 1.0),
                (f.code, 0.8),
                (f.assets, 0.6),
            ];
            let mut any: Vec<(Occur, Box<dyn Query>)> = Vec::new();
            for (field, boost) in fields {
                let term = Term::from_field_text(field, w);
                // The word still being typed matches as a prefix ("metast" → "metastability").
                let q: Box<dyn Query> = if last {
                    Box::new(FuzzyTermQuery::new_prefix(term.clone(), 0, true))
                } else {
                    Box::new(TermQuery::new(term.clone(), IndexRecordOption::WithFreqs))
                };
                any.push((Occur::Should, Box::new(BoostQuery::new(q, boost))));
                if last {
                    // Exact hits also feed the snippet highlighter.
                    let exact = TermQuery::new(term, IndexRecordOption::WithFreqs);
                    any.push((
                        Occur::Should,
                        Box::new(BoostQuery::new(Box::new(exact), boost)),
                    ));
                }
            }
            must.push((Occur::Must, Box::new(BooleanQuery::new(any))));
        }
        if let Some(t) = tag {
            let term = Term::from_field_text(f.tag, &t.to_lowercase());
            must.push((
                Occur::Must,
                Box::new(TermQuery::new(term, IndexRecordOption::Basic)),
            ));
        }
        let query: Box<dyn Query> = if must.is_empty() {
            Box::new(AllQuery)
        } else {
            Box::new(BooleanQuery::new(must))
        };

        let searcher = self.reader.searcher();
        let top = searcher
            .search(&query, &TopDocs::with_limit(limit).order_by_score())
            .map_err(tan)?;
        let mut body_snips = SnippetGenerator::create(&searcher, &*query, f.body).map_err(tan)?;
        body_snips.set_max_num_chars(160);
        let mut code_snips = SnippetGenerator::create(&searcher, &*query, f.code).map_err(tan)?;
        code_snips.set_max_num_chars(120);

        let mut hits = Vec::new();
        for (score, addr) in top {
            let d: TantivyDocument = searcher.doc(addr).map_err(tan)?;
            let text = |field: Field| {
                d.get_first(field)
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string()
            };
            let mut snippet = body_snips.snippet_from_doc(&d).to_html();
            if snippet.trim().is_empty() {
                snippet = code_snips.snippet_from_doc(&d).to_html();
            }
            if snippet.trim().is_empty() {
                snippet = escape(&text(f.body).chars().take(140).collect::<String>());
            }
            let path = text(f.path);
            let title_field = text(f.title);
            let name = super::notes::name_of(&path);
            let title = title_field
                .strip_suffix(&format!(" {name}"))
                .unwrap_or(&title_field)
                .to_string();
            hits.push(Hit {
                path,
                title,
                workspace: text(f.workspace),
                snippet,
                score,
            });
        }
        Ok(hits)
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_support::scratch_dir;
    use crate::index::notes::read_note;

    #[test]
    fn indexes_and_searches_the_sample_vault() {
        let root = crate::settings::sample_vault_path();
        let notes: Vec<_> = [
            "MSc/DSP/Lecture 05.tansu",
            "Internship/Week 03 Report.tansu",
            "Personal/Verilog/Counter Testbench.tansu",
            "Personal/Reading list.md",
        ]
        .iter()
        .filter_map(|p| read_note(&root, p))
        .collect();
        assert_eq!(notes.len(), 4);

        let dir = scratch_dir("search");
        let idx = SearchIndex::open(&dir).unwrap();
        idx.rebuild(notes.iter()).unwrap();

        // Prefix match on the word being typed.
        let hits = idx.search("metast", None, 10).unwrap();
        assert_eq!(hits[0].path, "Personal/Verilog/Counter Testbench.tansu");

        // Words in code cells are found too.
        let hits = idx.search("always_ff", None, 10).unwrap();
        assert!(hits.iter().any(|h| h.path.contains("Counter")));

        // Title matches rank first, and the snippet highlights the match.
        let hits = idx.search("region of convergence", None, 10).unwrap();
        assert_eq!(hits[0].path, "MSc/DSP/Lecture 05.tansu");
        assert!(hits[0].snippet.contains("<b>"));

        // Tag filter.
        let hits = idx.search("", Some("verification"), 10).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, "Internship/Week 03 Report.tansu");

        // Update and remove.
        idx.update("Internship/Week 03 Report.tansu", None).unwrap();
        assert!(idx.search("", Some("verification"), 10).unwrap().is_empty());

        drop(idx);
        let _ = fs::remove_dir_all(&dir);
    }
}
