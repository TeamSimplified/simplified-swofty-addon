use swofty_formats::gvdb::{Gvdb, Record};
use swofty_formats::hash::fnv1a64;

/// The game database, as the grids read its tables. Its records keep their own index by
/// key, which adding a record and changing one's value leave standing, so the addons'
/// operations and the thousands of reads between them share one.
pub struct Db {
    pub gvdb: Gvdb,
}

impl Db {
    /// The game keeps the last record of a key it finds twice, while the records' index
    /// gives the first, so the first takes the last one's value here.
    pub fn new(gvdb: Gvdb) -> Db {
        gvdb.records.index_keys();
        let again: Vec<Record> = gvdb
            .records
            .iter()
            .enumerate()
            .filter(|(i, r)| gvdb.records.position(r.key) != Some(*i))
            .map(|(_, r)| r.clone())
            .collect();
        let mut db = Db { gvdb };
        for r in again {
            db.put_key(r.key, r.tag, r.value);
        }
        db
    }

    pub fn record(&self, key: u64) -> Option<&Record> {
        self.gvdb.get_key(key)
    }

    pub fn put_key(&mut self, key: u64, tag: u8, value: Vec<u8>) {
        match self.gvdb.records.value_mut(key) {
            Some((was, old)) => {
                *was = tag;
                *old = value;
            }
            None => self.gvdb.records.push(Record { key, tag, value }),
        }
    }

    pub fn text(&self, path: &str) -> Option<String> {
        self.record(fnv1a64(path)).map(|r| r.text().into_owned())
    }

    pub fn field(&self, row: &str, name: &str) -> String {
        self.text(&format!("{row}.{name}")).unwrap_or_default()
    }

    pub fn int(&self, row: &str, name: &str) -> Option<i64> {
        self.field(row, name).trim().parse::<f64>().ok().map(|v| v as i64)
    }

    pub fn count(&self, container: &str, row: &str) -> usize {
        self.text(&format!("{container}._{row}_instancecount_"))
            .and_then(|t| t.trim().parse().ok())
            .unwrap_or(0)
    }

    /// The paths of a table's rows, up to its row count.
    pub fn rows(&self, container: &str, row: &str) -> Vec<String> {
        (0..self.count(container, row))
            .map(|i| format!("{container}.{row}_{i}"))
            .collect()
    }

    /// The row of a table with this label.
    pub fn find(&self, container: &str, row: &str, label: &str) -> Option<String> {
        self.rows(container, row)
            .into_iter()
            .find(|r| self.field(r, "_metadata_") == label)
    }
}
