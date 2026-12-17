//! Almacenamiento SQLite: historial del portapapeles y recientes (emoji / caracteres).
use rusqlite::{Connection, OptionalExtension, params};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Code,
    Link,
    Color,
    Image,
    File,
}

/// Orden en que Ctrl+Tab recorre los tipos (None = todos).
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
            Kind::Text => "Texto",
            Kind::Code => "Código",
            Kind::Link => "Enlace",
            Kind::Color => "Color",
            Kind::Image => "Imagen",
            Kind::File => "Archivo",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Text => "text-x-generic-symbolic",
            Kind::Code => "text-x-script-symbolic",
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

/// FNV-1a de 64 bits: hash estable entre versiones, suficiente para deduplicar.
pub fn hash(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

impl Db {
    pub fn open() -> rusqlite::Result<Db> {
        let dir = gtk::glib::user_data_dir().join(crate::BIN);
        let images_dir = dir.join("images");
        let _ = std::fs::create_dir_all(&images_dir);
        let conn = Connection::open(dir.join("history.db"))?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=NORMAL;
             CREATE TABLE IF NOT EXISTS items(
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
        )?;
        Ok(Db { conn, images_dir })
    }

    /// Inserta o, si ya existe (mismo hash), lo sube al principio. Devuelve el id.
    pub fn add(&self, kind: Kind, content: &str, hash: &str) -> rusqlite::Result<i64> {
        self.conn.execute(
            "INSERT INTO items(kind, content, hash, created) VALUES(?1, ?2, ?3, ?4)
             ON CONFLICT(hash) DO UPDATE SET created = excluded.created",
            params![kind.as_str(), content, hash, now_ms()],
        )?;
        self.conn
            .query_row("SELECT id FROM items WHERE hash = ?1", [hash], |r| r.get(0))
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
        let mut sql =
            String::from("SELECT id, kind, content, pinned, tag, created FROM items WHERE 1=1");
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
        if let Ok(mut stmt) = self.conn.prepare(&sql) {
            if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
                for p in rows.flatten() {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
    }

    pub fn delete(&self, id: i64) {
        self.remove_image_files(&format!("id = {id}"));
        let _ = self.conn.execute("DELETE FROM items WHERE id = ?1", [id]);
    }

    /// `all = false` conserva los fijados y los etiquetados.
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

    /// Borra los más antiguos que excedan `max` (sin tocar fijados/etiquetados).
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
