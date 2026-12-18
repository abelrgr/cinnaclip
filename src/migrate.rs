//! Until 2026-12-18 the app was called Canela. On the first start with the new name, its history and
//! configuration are adopted (ADR-031): the folders are moved, and the image paths in the history,
//! which are absolute, are updated. Can be removed once nobody has data from Canela.
use std::path::Path;

const OLD_DIR_NAME: &str = if cfg!(debug_assertions) {
    "canela-dev"
} else {
    "canela"
};

/// Moves `old` to `new` if there is something to move and nothing would be overwritten.
fn adopt(old: &Path, new: &Path) -> bool {
    if !old.is_dir() || new.exists() {
        return false;
    }
    match std::fs::rename(old, new) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("could not move {} ({e})", old.display());
            false
        }
    }
}

fn fix_image_paths(db: &Path, old_data: &Path, new_data: &Path) -> rusqlite::Result<usize> {
    let prefix = |p: &Path| format!("{}/", p.display());
    let (old, new) = (prefix(old_data), prefix(new_data));
    rusqlite::Connection::open(db)?.execute(
        "UPDATE items SET content = ?2 || substr(content, length(?1) + 1)
         WHERE kind = 'image' AND substr(content, 1, length(?1)) = ?1",
        [old, new],
    )
}

/// Returns whether Canela's data folder was adopted.
fn run(old_data: &Path, new_data: &Path, old_config: &Path, new_config: &Path) -> bool {
    adopt(old_config, new_config);
    let moved = adopt(old_data, new_data);
    let db = new_data.join("history.db");
    if moved
        && db.exists()
        && let Err(e) = fix_image_paths(&db, old_data, new_data)
    {
        eprintln!("could not update the image paths ({e})");
    }
    moved
}

pub fn from_canela() {
    let (data, config) = (crate::db::data_dir(), crate::config::dir());
    if run(
        &data.with_file_name(OLD_DIR_NAME),
        &data,
        &config.with_file_name(OLD_DIR_NAME),
        &config,
    ) {
        crate::debug!("migrated the history and configuration from Canela");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Db, Filter, Kind};

    #[test]
    fn adopts_data_and_fixes_image_paths_once() {
        let base = std::env::temp_dir().join(format!("cinnaclip-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let p = |s: &str| base.join(s);
        std::fs::create_dir_all(p("config/canela")).unwrap();
        std::fs::write(p("config/canela/config.toml"), "max_history = 42").unwrap();
        {
            let db = Db::open_at(&p("data/canela")).unwrap();
            let png = db.images_dir.join("a.png");
            std::fs::write(&png, "png").unwrap();
            db.add(Kind::Image, png.to_str().unwrap(), "h1", None)
                .unwrap();
            db.add(Kind::Text, "/data/canela/images/a.png", "h2", None)
                .unwrap();
        }
        let go = || {
            run(
                &p("data/canela"),
                &p("data/cinnaclip"),
                &p("config/canela"),
                &p("config/cinnaclip"),
            )
        };
        assert!(go());
        assert!(!p("data/canela").exists() && !p("config/canela").exists());
        assert!(p("config/cinnaclip/config.toml").is_file());
        {
            let db = Db::open_at(&p("data/cinnaclip")).unwrap();
            let items = db.list(&Filter::default(), 10);
            assert_eq!(items.len(), 2);
            let image = items.iter().find(|i| i.kind == Kind::Image).unwrap();
            assert!(Path::new(&image.content).is_file(), "{}", image.content);
            assert!(
                items
                    .iter()
                    .any(|i| i.content == "/data/canela/images/a.png"),
                "a copied text is never touched"
            );
        }
        // With new data in place, an old folder that shows up again is left alone.
        std::fs::create_dir_all(p("data/canela")).unwrap();
        assert!(!go());
        assert!(p("data/canela").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }
}
