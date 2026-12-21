//! SQLite storage: clipboard history and recents (emoji / characters).
use crate::i18n::tr;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Code,
    Link,
    Color,
    Image,
    File,
}

/// Order in which Ctrl+Tab cycles through the kinds (None = all).
pub const KIND_CYCLE: [Option<Kind>; 7] = [
    None,
    Some(Kind::Text),
    Some(Kind::Code),
    Some(Kind::Link),
    Some(Kind::Color),
    Some(Kind::Image),
    Some(Kind::File),
];

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Code => "code",
            Kind::Link => "link",
            Kind::Color => "color",
            Kind::Image => "image",
            Kind::File => "file",
        }
    }
    pub fn parse(s: &str) -> Kind {
        match s {
            "code" => Kind::Code,
            "link" => Kind::Link,
            "color" => Kind::Color,
            "image" => Kind::Image,
            "file" => Kind::File,
            _ => Kind::Text,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::Text => tr("Text"),
            Kind::Code => tr("Code"),
            Kind::Link => tr("Link"),
            Kind::Color => tr("Color"),
            Kind::Image => tr("Image"),
            Kind::File => tr("File"),
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Text => "text-x-generic-symbolic",
            // text-x-script-symbolic doesn't exist in Mint-Y or Adwaita: GTK fell back to a color
            // icon.
            Kind::Code => "utilities-terminal-symbolic",
            Kind::Link => "insert-link-symbolic",
            Kind::Color => "applications-graphics-symbolic",
            Kind::Image => "image-x-generic-symbolic",
            Kind::File => "folder-symbolic",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: i64,
    pub kind: Kind,
    pub content: String,
    pub pinned: bool,
    pub tag: Option<u8>,
    pub created: i64,
    /// Its formatting was saved too; `Db::html` reads it (it can be large).
    pub rich: bool,
}

/// Pinned items first; within each group the order (by date) is kept, so an item goes back to its
/// place when unpinned. `Db::list` doesn't do this: `restore_latest` needs the last thing copied.
pub fn pinned_first(items: &mut [Item]) {
    items.sort_by_key(|i| !i.pinned); // stable
}

#[derive(Default, Clone)]
pub struct Filter {
    pub query: String,
    pub kind: Option<Kind>,
    pub tag: Option<u8>,
    pub pinned_only: bool,
}

pub struct Db {
    conn: Connection,
    pub images_dir: PathBuf,
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 64-bit FNV-1a: a hash that is stable across versions, good enough for deduplication.
pub fn hash(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// Schema migrations, in order. `PRAGMA user_version` stores how many have been applied. NEVER edit
/// or reorder a published one: add a new one at the end (see EXTENDING, recipe 7). Number 1 uses
/// `IF NOT EXISTS` because 0.1.0 databases already have these tables with `user_version = 0`.
const MIGRATIONS: &[&str] = &[
    // 1 — initial schema (0.1.0)
    "CREATE TABLE IF NOT EXISTS items(
        id INTEGER PRIMARY KEY,
        kind TEXT NOT NULL,
        content TEXT NOT NULL,
        hash TEXT NOT NULL UNIQUE,
        pinned INTEGER NOT NULL DEFAULT 0,
        tag INTEGER,
        created INTEGER NOT NULL);
     CREATE INDEX IF NOT EXISTS items_created ON items(created DESC);
     CREATE TABLE IF NOT EXISTS recents(
        kind TEXT NOT NULL,
        value TEXT NOT NULL,
        used INTEGER NOT NULL,
        PRIMARY KEY(kind, value));",
    // 2 — favorite emoji (and characters in the future), in the order they were marked (6.7)
    "CREATE TABLE IF NOT EXISTS favorites(
        kind TEXT NOT NULL,
        value TEXT NOT NULL,
        added INTEGER NOT NULL,
        PRIMARY KEY(kind, value));",
    // 3 — the formatting (HTML) that came with the text, if any (ADR-037)
    "ALTER TABLE items ADD COLUMN html TEXT;",
];

/// `~/.local/share/cinnaclip` (or `cinnaclip-dev` in debug builds).
pub fn data_dir() -> PathBuf {
    gtk::glib::user_data_dir().join(crate::DIR_NAME)
}

fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    let version: usize = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version) {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i + 1)?;
        tx.commit()?;
        crate::debug!("DB: migration {} applied", i + 1);
    }
    Ok(())
}

impl Db {
    pub fn open() -> rusqlite::Result<Db> {
        Self::open_at(&data_dir())
    }

    /// Opens (or creates) `history.db` and the `images/` folder inside `dir`. Tests use a temporary
    /// folder.
    pub fn open_at(dir: &Path) -> rusqlite::Result<Db> {
        let images_dir = dir.join("images");
        let _ = std::fs::create_dir_all(&images_dir);
        let conn = Connection::open(dir.join("history.db"))?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;
        migrate(&conn)?;
        Ok(Db { conn, images_dir })
    }

    /// Inserts it or, if it already exists (same hash), moves it to the top. Returns the id.
    pub fn add(
        &self,
        kind: Kind,
        content: &str,
        hash: &str,
        html: Option<&str>,
    ) -> rusqlite::Result<i64> {
        // The same text copied again: the formatting of the latest copy is the one that counts.
        self.conn.execute(
            "INSERT INTO items(kind, content, hash, created, html) VALUES(?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(hash) DO UPDATE SET created = excluded.created, html = excluded.html",
            params![kind.as_str(), content, hash, now_ms(), html],
        )?;
        self.conn
            .query_row("SELECT id FROM items WHERE hash = ?1", [hash], |r| r.get(0))
    }

    /// Formatting saved with the item, if any.
    pub fn html(&self, id: i64) -> Option<String> {
        self.conn
            .query_row("SELECT html FROM items WHERE id = ?1", [id], |r| r.get(0))
            .ok()
            .flatten()
    }

    pub fn exists(&self, hash: &str) -> bool {
        self.conn
            .query_row("SELECT 1 FROM items WHERE hash = ?1", [hash], |_| Ok(()))
            .optional()
            .ok()
            .flatten()
            .is_some()
    }

    pub fn list(&self, f: &Filter, limit: u32) -> Vec<Item> {
        let mut sql = String::from(
            "SELECT id, kind, content, pinned, tag, created, html IS NOT NULL FROM items WHERE 1=1",
        );
        let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        let q = f.query.trim();
        if !q.is_empty() {
            let esc = q
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            sql.push_str(" AND kind != 'image' AND content LIKE ? ESCAPE '\\'");
            args.push(Box::new(format!("%{esc}%")));
        }
        if let Some(k) = f.kind {
            sql.push_str(" AND kind = ?");
            args.push(Box::new(k.as_str()));
        }
        if let Some(t) = f.tag {
            sql.push_str(" AND tag = ?");
            args.push(Box::new(t as i64));
        }
        if f.pinned_only {
            sql.push_str(" AND pinned = 1");
        }
        sql.push_str(&format!(" ORDER BY created DESC LIMIT {limit}"));
        let Ok(mut stmt) = self.conn.prepare(&sql) else {
            return vec![];
        };
        let rows = stmt.query_map(
            rusqlite::params_from_iter(args.iter().map(|b| b.as_ref())),
            |r| {
                Ok(Item {
                    id: r.get(0)?,
                    kind: Kind::parse(&r.get::<_, String>(1)?),
                    content: r.get(2)?,
                    pinned: r.get::<_, i64>(3)? != 0,
                    tag: r.get::<_, Option<i64>>(4)?.map(|t| t as u8),
                    created: r.get(5)?,
                    rich: r.get(6)?,
                })
            },
        );
        match rows {
            Ok(rows) => rows.filter_map(Result::ok).collect(),
            Err(_) => vec![],
        }
    }

    pub fn touch(&self, id: i64) {
        let _ = self.conn.execute(
            "UPDATE items SET created = ?1 WHERE id = ?2",
            params![now_ms(), id],
        );
    }

    pub fn set_pinned(&self, id: i64, pinned: bool) {
        let _ = self.conn.execute(
            "UPDATE items SET pinned = ?1 WHERE id = ?2",
            params![pinned as i64, id],
        );
    }

    pub fn set_tag(&self, id: i64, tag: Option<u8>) {
        let _ = self.conn.execute(
            "UPDATE items SET tag = ?1 WHERE id = ?2",
            params![tag.map(|t| t as i64), id],
        );
    }

    fn remove_image_files(&self, where_sql: &str) {
        let sql = format!("SELECT content FROM items WHERE kind = 'image' AND ({where_sql})");
        if let Ok(mut stmt) = self.conn.prepare(&sql)
            && let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0))
        {
            for p in rows.flatten() {
                let _ = std::fs::remove_file(p);
            }
        }
    }

    pub fn delete(&self, id: i64) {
        self.remove_image_files(&format!("id = {id}"));
        let _ = self.conn.execute("DELETE FROM items WHERE id = ?1", [id]);
    }

    /// `all = false` keeps pinned and tagged items.
    pub fn clear(&self, all: bool) {
        let cond = if all {
            "1=1"
        } else {
            "pinned = 0 AND tag IS NULL"
        };
        self.remove_image_files(cond);
        let _ = self
            .conn
            .execute(&format!("DELETE FROM items WHERE {cond}"), []);
    }

    /// Deletes the oldest items beyond `max` (leaving pinned/tagged ones alone).
    pub fn prune(&self, max: u32) {
        let cond = format!(
            "pinned = 0 AND tag IS NULL AND id NOT IN (SELECT id FROM items WHERE pinned = 0 AND tag IS NULL ORDER BY created DESC LIMIT {max})"
        );
        self.remove_image_files(&cond);
        let _ = self
            .conn
            .execute(&format!("DELETE FROM items WHERE {cond}"), []);
    }

    pub fn add_recent(&self, kind: &str, value: &str) {
        let _ = self.conn.execute(
            "INSERT INTO recents(kind, value, used) VALUES(?1, ?2, ?3)
             ON CONFLICT(kind, value) DO UPDATE SET used = excluded.used",
            params![kind, value, now_ms()],
        );
        let _ = self.conn.execute(
            "DELETE FROM recents WHERE kind = ?1 AND value NOT IN
               (SELECT value FROM recents WHERE kind = ?1 ORDER BY used DESC LIMIT 60)",
            [kind],
        );
    }

    /// Marks or unmarks a favorite. Returns whether it ended up marked.
    pub fn toggle_favorite(&self, kind: &str, value: &str) -> bool {
        let removed = self
            .conn
            .execute(
                "DELETE FROM favorites WHERE kind = ?1 AND value = ?2",
                params![kind, value],
            )
            .unwrap_or(0);
        if removed > 0 {
            return false;
        }
        let _ = self.conn.execute(
            "INSERT INTO favorites(kind, value, added) VALUES(?1, ?2, ?3)",
            params![kind, value, now_ms()],
        );
        true
    }

    /// Favorites, in the order they were marked.
    pub fn favorites(&self, kind: &str) -> Vec<String> {
        let Ok(mut stmt) = self
            .conn
            .prepare("SELECT value FROM favorites WHERE kind = ?1 ORDER BY added, rowid")
        else {
            return vec![];
        };
        stmt.query_map([kind], |r| r.get(0))
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default()
    }

    pub fn remove_recent(&self, kind: &str, value: &str) {
        let _ = self.conn.execute(
            "DELETE FROM recents WHERE kind = ?1 AND value = ?2",
            params![kind, value],
        );
    }

    pub fn recents(&self, kind: &str) -> Vec<String> {
        let Ok(mut stmt) = self
            .conn
            .prepare("SELECT value FROM recents WHERE kind = ?1 ORDER BY used DESC")
        else {
            return vec![];
        };
        stmt.query_map([kind], |r| r.get(0))
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Temporary folder of its own for each test (deleted at the end).
    struct TmpDir(PathBuf);
    impl TmpDir {
        fn new() -> Self {
            static N: AtomicU32 = AtomicU32::new(0);
            let p = std::env::temp_dir().join(format!(
                "cinnaclip-test-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::SeqCst)
            ));
            let _ = std::fs::remove_dir_all(&p);
            TmpDir(p)
        }
    }
    impl Drop for TmpDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn add(db: &Db, kind: Kind, s: &str) -> i64 {
        db.add(kind, s, &hash(s.as_bytes()), None).unwrap()
    }

    #[test]
    fn stable_hash() {
        assert_eq!(hash(b""), "cbf29ce484222325");
        assert_eq!(hash(b"a"), hash(b"a"));
        assert_ne!(hash(b"a"), hash(b"b"));
    }

    #[test]
    fn idempotent_migrations() {
        let d = TmpDir::new();
        drop(Db::open_at(&d.0).unwrap());
        let db = Db::open_at(&d.0).unwrap();
        let v: usize = db
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, MIGRATIONS.len());
        assert!(d.0.join("images").is_dir());
    }

    #[test]
    fn migrates_db_from_0_1_0() {
        let d = TmpDir::new();
        std::fs::create_dir_all(&d.0).unwrap();
        {
            // 0.1.0 schema: same tables, no user_version.
            let c = Connection::open(d.0.join("history.db")).unwrap();
            c.execute_batch(MIGRATIONS[0]).unwrap();
            c.execute(
                "INSERT INTO items(kind, content, hash, created) VALUES('text', 'old', 'h', 1)",
                [],
            )
            .unwrap();
        }
        let db = Db::open_at(&d.0).unwrap();
        let items = db.list(&Filter::default(), 10);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].content, "old");
    }

    #[test]
    fn keeps_the_formatting_of_the_latest_copy() {
        let d = TmpDir::new();
        let db = Db::open_at(&d.0).unwrap();
        let h = hash(b"hi");
        let id = db.add(Kind::Text, "hi", &h, Some("<b>hi</b>")).unwrap();
        assert!(db.list(&Filter::default(), 1)[0].rich);
        assert_eq!(db.html(id).as_deref(), Some("<b>hi</b>"));
        db.touch(id);
        assert!(db.html(id).is_some());
        assert_eq!(db.add(Kind::Text, "hi", &h, None).unwrap(), id);
        assert!(!db.list(&Filter::default(), 1)[0].rich);
        assert_eq!(db.html(id), None);
    }

    #[test]
    fn deduplicates_and_moves_to_the_top() {
        let d = TmpDir::new();
        let db = Db::open_at(&d.0).unwrap();
        let a = add(&db, Kind::Text, "one");
        add(&db, Kind::Text, "two");
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert_eq!(add(&db, Kind::Text, "one"), a);
        let items = db.list(&Filter::default(), 10);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].content, "one");
        assert!(db.exists(&hash(b"two")));
    }

    #[test]
    fn search_and_filters() {
        let d = TmpDir::new();
        let db = Db::open_at(&d.0).unwrap();
        let link = add(&db, Kind::Link, "https://x.org/100%_real");
        add(&db, Kind::Text, "hello world");
        db.add(Kind::Image, "/tmp/hello.png", "img-1", None)
            .unwrap();
        let q = |f: Filter| db.list(&f, 10).len();
        assert_eq!(
            q(Filter {
                query: "hello".into(),
                ..Default::default()
            }),
            1,
            "images are not searched by path"
        );
        assert_eq!(
            q(Filter {
                query: "100%_".into(),
                ..Default::default()
            }),
            1,
            "% and _ are literal"
        );
        assert_eq!(
            q(Filter {
                query: "0%x".into(),
                ..Default::default()
            }),
            0
        );
        assert_eq!(
            q(Filter {
                kind: Some(Kind::Link),
                ..Default::default()
            }),
            1
        );
        db.set_pinned(link, true);
        db.set_tag(link, Some(3));
        assert_eq!(
            q(Filter {
                pinned_only: true,
                ..Default::default()
            }),
            1
        );
        assert_eq!(
            q(Filter {
                tag: Some(3),
                ..Default::default()
            }),
            1
        );
        assert_eq!(
            q(Filter {
                tag: Some(4),
                ..Default::default()
            }),
            0
        );
    }

    #[test]
    fn clear_keeps_pinned_and_tagged() {
        let d = TmpDir::new();
        let db = Db::open_at(&d.0).unwrap();
        let p = add(&db, Kind::Text, "pinned");
        let t = add(&db, Kind::Text, "tagged");
        add(&db, Kind::Text, "normal");
        db.set_pinned(p, true);
        db.set_tag(t, Some(0));
        db.clear(false);
        assert_eq!(db.list(&Filter::default(), 10).len(), 2);
        db.clear(true);
        assert_eq!(db.list(&Filter::default(), 10).len(), 0);
    }

    #[test]
    fn deleting_an_image_deletes_the_file() {
        let d = TmpDir::new();
        let db = Db::open_at(&d.0).unwrap();
        let png = db.images_dir.join("x.png");
        std::fs::write(&png, b"png").unwrap();
        let id = db
            .add(Kind::Image, &png.to_string_lossy(), "img-x", None)
            .unwrap();
        db.delete(id);
        assert!(!png.exists());
        assert!(db.list(&Filter::default(), 10).is_empty());
    }

    #[test]
    fn pinned_first_and_back_to_their_place() {
        let d = TmpDir::new();
        let db = Db::open_at(&d.0).unwrap();
        let ids: Vec<i64> = (0..4)
            .map(|i| {
                let id = add(&db, Kind::Text, &format!("t{i}"));
                db.conn
                    .execute("UPDATE items SET created = ?1 WHERE id = ?2", [i, id])
                    .unwrap();
                id
            })
            .collect();
        let order = || {
            let mut v = db.list(&Filter::default(), 100);
            pinned_first(&mut v);
            v.into_iter().map(|i| i.content).collect::<Vec<_>>()
        };
        assert_eq!(order(), ["t3", "t2", "t1", "t0"]);
        db.set_pinned(ids[1], true);
        db.set_pinned(ids[0], true);
        assert_eq!(order(), ["t1", "t0", "t3", "t2"]);
        assert_eq!(
            db.list(&Filter::default(), 1)[0].content,
            "t3",
            "the last thing copied"
        );
        db.set_pinned(ids[1], false);
        assert_eq!(order(), ["t0", "t3", "t2", "t1"]);
    }

    #[test]
    fn prune_keeps_pinned() {
        let d = TmpDir::new();
        let db = Db::open_at(&d.0).unwrap();
        let p = add(&db, Kind::Text, "pinned");
        db.set_pinned(p, true);
        for i in 0..10 {
            add(&db, Kind::Text, &format!("t{i}"));
        }
        db.prune(3);
        let items = db.list(&Filter::default(), 100);
        assert_eq!(items.len(), 4);
        assert!(items.iter().any(|i| i.pinned));
    }

    #[test]
    fn removes_one_recent() {
        let d = TmpDir::new();
        let db = Db::open_at(&d.0).unwrap();
        db.add_recent("char", "→");
        db.add_recent("char", "€");
        db.add_recent("emoji", "→");
        db.remove_recent("char", "→");
        assert_eq!(db.recents("char"), vec!["€"]);
        assert_eq!(db.recents("emoji"), vec!["→"]);
    }

    #[test]
    fn recents_sorted_and_limited() {
        let d = TmpDir::new();
        let db = Db::open_at(&d.0).unwrap();
        for i in 0..70 {
            db.add_recent("char", &i.to_string());
        }
        db.add_recent("emoji", "🌮");
        let r = db.recents("char");
        assert_eq!(r.len(), 60);
        assert_eq!(db.recents("emoji"), vec!["🌮"]);
    }

    #[test]
    fn favorites() {
        let d = TmpDir::new();
        let db = Db::open_at(&d.0).unwrap();
        assert!(db.toggle_favorite("emoji", "🌮"));
        assert!(db.toggle_favorite("emoji", "❤️"));
        assert!(db.toggle_favorite("char", "→"));
        assert_eq!(
            db.favorites("emoji"),
            vec!["🌮", "❤️"],
            "in the order they were marked"
        );
        assert!(
            !db.toggle_favorite("emoji", "🌮"),
            "second time: it is unmarked"
        );
        assert_eq!(db.favorites("emoji"), vec!["❤️"]);
        assert_eq!(db.favorites("char"), vec!["→"]);
        // Survives reopening (migration 2 applied only once).
        drop(db);
        assert_eq!(Db::open_at(&d.0).unwrap().favorites("emoji"), vec!["❤️"]);
    }

    #[test]
    fn kind_round_trip() {
        for k in KIND_CYCLE.iter().flatten() {
            assert_eq!(Kind::parse(k.as_str()), *k);
        }
        assert_eq!(Kind::parse("unknown"), Kind::Text);
    }
}
