//! The SQLite database that exams and classes are saved in. The file format is the one the Electron version wrote.
//!
//! Saving replaces everything in one transaction: the page always holds the full list, the data is small, and
//! "all of it or none of it" is easy to reason about. Order (of classes, exams, works and terms) is kept by a
//! position column.
//!
//! Security: values only ever reach SQL as bound parameters. What the page sends is parsed into the types below
//! (anything of the wrong kind is refused, unknown fields are dropped), and the file is readable by the user alone.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use rusqlite::types::{ToSql, ToSqlOutput, Value, ValueRef};
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

const SCHEMA: &str = "
  CREATE TABLE IF NOT EXISTS courses (
    position INTEGER PRIMARY KEY,
    name     TEXT NOT NULL UNIQUE
  );
  CREATE TABLE IF NOT EXISTS exams (
    id     INTEGER PRIMARY KEY,   -- also the exam's place in the list
    name   TEXT NOT NULL,
    course TEXT,                  -- class name; NULL = not in a class
    filter TEXT,                  -- random-art filter as JSON; NULL = none
    stats  TEXT NOT NULL          -- scores as JSON, e.g. {\"works\":{\"correct\":3,\"total\":4}}
  );
  CREATE TABLE IF NOT EXISTS works (
    exam_id     INTEGER NOT NULL REFERENCES exams(id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    work_id     NOT NULL,         -- no type on purpose: Met ids stay numbers, imported ids stay text
    title       TEXT NOT NULL,
    artist      TEXT NOT NULL,
    nationality TEXT,             -- NULL = not looked up yet; '' = looked up, unknown
    movement    TEXT,             -- same
    date        TEXT NOT NULL,
    image       TEXT NOT NULL,    -- an https: address or a data: image
    source      TEXT,             -- the web page it came from
    PRIMARY KEY (exam_id, position)
  );
  CREATE TABLE IF NOT EXISTS terms (
    exam_id    INTEGER NOT NULL REFERENCES exams(id) ON DELETE CASCADE,
    position   INTEGER NOT NULL,
    term       TEXT NOT NULL,
    definition TEXT NOT NULL,
    source     TEXT,
    PRIMARY KEY (exam_id, position)
  );
  CREATE TABLE IF NOT EXISTS readings (
    exam_id    INTEGER NOT NULL REFERENCES exams(id) ON DELETE CASCADE,
    position   INTEGER NOT NULL,
    reading_id TEXT NOT NULL,
    title      TEXT NOT NULL,
    author     TEXT NOT NULL,
    excerpt    TEXT NOT NULL,
    source     TEXT NOT NULL,     -- an https: address, or '' for none
    PRIMARY KEY (exam_id, position)
  );
";

/// PRAGMA user_version: 0 in a new file, 1 once something has been saved.
const SAVED_VERSION: i64 = 1;

// ---- What is saved (the same shapes as src/shared/data.d.ts) ----

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(untagged)]
pub enum WorkId {
    Number(i64),
    Text(String),
}

impl ToSql for WorkId {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(match self {
            WorkId::Number(number) => ToSqlOutput::Owned(Value::Integer(*number)),
            WorkId::Text(text) => ToSqlOutput::Borrowed(ValueRef::Text(text.as_bytes())),
        })
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Work {
    pub id: WorkId,
    pub title: String,
    pub artist: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nationality: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub movement: Option<String>,
    pub date: String,
    pub image: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Term {
    pub term: String,
    pub definition: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Reading {
    pub id: String,
    pub title: String,
    pub author: String,
    pub excerpt: String,
    pub source: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Filter {
    pub dept_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dept_name: Option<String>,
    pub from: String,
    pub to: String,
    pub q: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Score {
    pub correct: u64,
    pub total: u64,
}

/// Only the known kinds of score are kept.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Stats {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub works: Option<Score>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terms: Option<Score>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub readings: Option<Score>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pool: Option<Score>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Exam {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub course: Option<String>,
    pub works: Vec<Work>,
    pub terms: Vec<Term>,
    pub readings: Vec<Reading>,
    pub filter: Option<Filter>,
    pub stats: Stats,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct StudyData {
    pub courses: Vec<String>,
    pub exams: Vec<Exam>,
}

// ---- Rows to app data ----

/// Numbers written by the Electron version are stored as REAL (436535.0): give them back as whole numbers.
fn work_id(row: &Row) -> rusqlite::Result<WorkId> {
    Ok(match row.get_ref("work_id")? {
        ValueRef::Integer(number) => WorkId::Number(number),
        ValueRef::Real(number) if number.fract() == 0.0 => WorkId::Number(number as i64),
        _ => WorkId::Text(row.get("work_id")?),
    })
}

fn to_work(row: &Row) -> rusqlite::Result<Work> {
    Ok(Work {
        id: work_id(row)?,
        title: row.get("title")?,
        artist: row.get("artist")?,
        nationality: row.get("nationality")?,
        movement: row.get("movement")?,
        date: row.get("date")?,
        image: row.get("image")?,
        source: row.get("source")?,
    })
}

fn to_term(row: &Row) -> rusqlite::Result<Term> {
    Ok(Term { term: row.get("term")?, definition: row.get("definition")?, source: row.get("source")? })
}

fn to_reading(row: &Row) -> rusqlite::Result<Reading> {
    Ok(Reading {
        id: row.get("reading_id")?,
        title: row.get("title")?,
        author: row.get("author")?,
        excerpt: row.get("excerpt")?,
        source: row.get("source")?,
    })
}

fn rows<T>(
    connection: &Connection,
    sql: &str,
    values: impl rusqlite::Params,
    convert: impl FnMut(&Row) -> rusqlite::Result<T>,
) -> Result<Vec<T>, String> {
    let mut statement = connection.prepare(sql).map_err(message)?;
    let found = statement.query_map(values, convert).map_err(message)?;
    found.collect::<rusqlite::Result<Vec<T>>>().map_err(message)
}

fn message(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub struct Database {
    connection: Connection,
}

impl Database {
    /// Opens (creating if needed) the database in `file`.
    pub fn open(file: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let connection = Connection::open(file)?;
        if file != Path::new(":memory:") {
            std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600))?;
        }
        connection.execute_batch("PRAGMA foreign_keys = ON")?;
        connection.execute_batch(SCHEMA)?;
        Ok(Self { connection })
    }

    /// Everything saved, or None if nothing has ever been saved (a new database).
    pub fn load(&self) -> Result<Option<StudyData>, String> {
        let version: i64 = self
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(message)?;
        if version != SAVED_VERSION {
            return Ok(None);
        }

        let found = rows(&self.connection, "SELECT * FROM exams ORDER BY id", [], |row| {
            Ok((
                row.get::<_, i64>("id")?,
                row.get::<_, String>("name")?,
                row.get::<_, Option<String>>("course")?,
                row.get::<_, Option<String>>("filter")?,
                row.get::<_, String>("stats")?,
            ))
        })?;
        let mut exams = Vec::with_capacity(found.len());
        for (id, name, course, filter, stats) in found {
            exams.push(Exam {
                name,
                course,
                works: rows(&self.connection, "SELECT * FROM works WHERE exam_id = ? ORDER BY position", [id], to_work)?,
                terms: rows(&self.connection, "SELECT * FROM terms WHERE exam_id = ? ORDER BY position", [id], to_term)?,
                readings: rows(&self.connection, "SELECT * FROM readings WHERE exam_id = ? ORDER BY position", [id], to_reading)?,
                filter: filter.map(|json| serde_json::from_str(&json)).transpose().map_err(message)?,
                stats: serde_json::from_str(&stats).map_err(message)?,
            });
        }
        let courses = rows(&self.connection, "SELECT name FROM courses ORDER BY position", [], |row| row.get(0))?;
        Ok(Some(StudyData { courses, exams }))
    }

    /// Replaces everything saved with `data`. On an error nothing changes.
    pub fn save(&mut self, data: &StudyData) -> Result<(), String> {
        // Dropping the transaction without committing rolls it back.
        let transaction = self.connection.transaction().map_err(message)?;
        transaction
            .execute_batch("DELETE FROM readings; DELETE FROM terms; DELETE FROM works; DELETE FROM exams; DELETE FROM courses;")
            .map_err(message)?;
        for (position, name) in data.courses.iter().enumerate() {
            transaction
                .execute("INSERT INTO courses (position, name) VALUES (?, ?)", params![position as i64, name])
                .map_err(message)?;
        }
        for (index, exam) in data.exams.iter().enumerate() {
            let exam_id = index as i64;
            let filter = exam.filter.as_ref().map(serde_json::to_string).transpose().map_err(message)?;
            let stats = serde_json::to_string(&exam.stats).map_err(message)?;
            transaction
                .execute(
                    "INSERT INTO exams (id, name, course, filter, stats) VALUES (?, ?, ?, ?, ?)",
                    params![exam_id, exam.name, exam.course, filter, stats],
                )
                .map_err(message)?;
            for (position, work) in exam.works.iter().enumerate() {
                transaction
                    .execute(
                        "INSERT INTO works (exam_id, position, work_id, title, artist, nationality, movement, date, image, source)
                         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                        params![exam_id, position as i64, work.id, work.title, work.artist, work.nationality, work.movement, work.date, work.image, work.source],
                    )
                    .map_err(message)?;
            }
            for (position, term) in exam.terms.iter().enumerate() {
                transaction
                    .execute(
                        "INSERT INTO terms (exam_id, position, term, definition, source) VALUES (?, ?, ?, ?, ?)",
                        params![exam_id, position as i64, term.term, term.definition, term.source],
                    )
                    .map_err(message)?;
            }
            for (position, reading) in exam.readings.iter().enumerate() {
                transaction
                    .execute(
                        "INSERT INTO readings (exam_id, position, reading_id, title, author, excerpt, source) VALUES (?, ?, ?, ?, ?, ?, ?)",
                        params![exam_id, position as i64, reading.id, reading.title, reading.author, reading.excerpt, reading.source],
                    )
                    .map_err(message)?;
            }
        }
        transaction
            .execute_batch(&format!("PRAGMA user_version = {SAVED_VERSION}")) // a constant, not user input
            .map_err(message)?;
        transaction.commit().map_err(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value as Json};

    fn sample() -> Json {
        json!({
            "courses": ["Art History 101", "Art History 400"],
            "exams": [
                {
                    "name": "Midterm", "course": "Art History 101",
                    "works": [
                        { "id": 436535, "title": "Wheat Field", "artist": "Vincent van Gogh", "nationality": "Dutch", "movement": "Post-Impressionism", "date": "1889", "image": "https://images/vg.jpg", "source": "https://met/436535" },
                        { "id": "md-Manet|Olympia", "title": "Olympia", "artist": "Édouard Manet", "nationality": "", "date": "1863", "image": "" }
                    ],
                    "terms": [{ "term": "Sublime", "definition": "awe mixed with terror", "source": "https://x" }, { "term": "Impasto", "definition": "" }],
                    "readings": [{ "id": "gutenberg-84", "title": "Frankenstein", "author": "Mary Shelley", "excerpt": "You will rejoice", "source": "" }],
                    "filter": null,
                    "stats": { "works": { "correct": 3, "total": 4 } }
                },
                { "name": "Pool", "works": [], "terms": [], "readings": [], "filter": { "deptId": "11", "deptName": "European Paintings", "from": "1800", "to": "1900", "q": "landscape" }, "stats": {} }
            ]
        })
    }

    fn memory() -> Database {
        Database::open(Path::new(":memory:")).unwrap()
    }

    fn data(value: Json) -> StudyData {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn new_database_is_never_saved_which_differs_from_saved_and_empty() {
        let mut database = memory();
        assert_eq!(database.load().unwrap(), None);
        database.save(&data(json!({ "courses": [], "exams": [] }))).unwrap();
        assert_eq!(database.load().unwrap(), Some(data(json!({ "courses": [], "exams": [] }))));
    }

    #[test]
    fn gives_back_exactly_what_was_saved() {
        let mut database = memory();
        database.save(&data(sample())).unwrap();
        // Order, number and text ids, and unset versus empty values all survive.
        assert_eq!(serde_json::to_value(database.load().unwrap()).unwrap(), sample());
    }

    #[test]
    fn replaces_everything_on_each_save() {
        let mut database = memory();
        database.save(&data(sample())).unwrap();
        let next = data(json!({ "courses": ["Art History 200"], "exams": [] }));
        database.save(&next).unwrap();
        assert_eq!(database.load().unwrap(), Some(next));
    }

    #[test]
    fn keeps_what_was_saved_before_when_a_save_fails_part_way() {
        let mut database = memory();
        database.save(&data(sample())).unwrap();
        let mut broken = data(sample());
        broken.courses = vec!["Twice".into(), "Twice".into()]; // class names must be unique
        assert!(database.save(&broken).is_err());
        assert_eq!(database.load().unwrap(), Some(data(sample())));
    }

    #[test]
    fn refuses_values_of_the_wrong_kind_and_drops_unknown_scores() {
        let exam = |changes: Json| {
            let mut exam = json!({ "name": "Exam", "works": [], "terms": [], "readings": [], "filter": null, "stats": {} });
            exam.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
            serde_json::from_value::<Exam>(exam)
        };
        assert!(exam(json!({ "name": 42 })).is_err());
        assert!(exam(json!({ "stats": { "works": { "correct": "1", "total": 2 } } })).is_err());
        assert!(exam(json!({ "stats": { "works": { "correct": -1, "total": 2 } } })).is_err());
        assert!(exam(json!({ "works": [{ "id": {}, "title": "T", "artist": "A", "date": "", "image": "" }] })).is_err());
        let kept = exam(json!({ "stats": { "madeUp": { "correct": 9, "total": 9 } } })).unwrap();
        assert_eq!(kept.stats, Stats::default());
    }

    #[test]
    fn stores_sql_looking_text_as_plain_text() {
        let mut database = memory();
        let hostile = data(json!({ "courses": ["Robert'); DROP TABLE exams;--"], "exams": [] }));
        database.save(&hostile).unwrap();
        assert_eq!(database.load().unwrap(), Some(hostile));
    }

    #[test]
    fn reads_number_ids_the_electron_version_stored_as_real() {
        let mut database = memory();
        database.save(&data(sample())).unwrap();
        database.connection.execute("UPDATE works SET work_id = 436535.0 WHERE position = 0", []).unwrap();
        assert_eq!(database.load().unwrap().unwrap().exams[0].works[0].id, WorkId::Number(436535));
    }

    #[test]
    fn keeps_data_in_a_user_only_file_between_launches() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("study.sqlite");
        Database::open(&file).unwrap().save(&data(sample())).unwrap();
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(Database::open(&file).unwrap().load().unwrap(), Some(data(sample())));
    }
}
