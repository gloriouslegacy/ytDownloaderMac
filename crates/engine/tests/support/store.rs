//! MemStore: 이름 → `Loaded` 메모리 맵. 실제처럼 Corrupt 는 한 번 읽으면 `<name>.bak` 으로 옮겨진다.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use async_trait::async_trait;
use serde_json::Value;
use ytd_core::ports::{Loaded, Store, StoreError};

use super::lock;

#[derive(Default)]
pub struct MemStore {
    entries: Mutex<HashMap<String, Loaded>>,
    fail_load: Mutex<HashSet<String>>,
    fail_save: Mutex<HashSet<String>>,
}

impl MemStore {
    pub fn set(&self, name: &str, loaded: Loaded) {
        lock(&self.entries).insert(name.into(), loaded);
    }

    /// 저장된 값(없거나 Corrupt 면 None).
    pub fn get(&self, name: &str) -> Option<Value> {
        match lock(&self.entries).get(name) {
            Some(Loaded::Value(v)) => Some(v.clone()),
            _ => None,
        }
    }

    pub fn fail_load(&self, name: &str) {
        lock(&self.fail_load).insert(name.into());
    }

    pub fn fail_save(&self, name: &str) {
        lock(&self.fail_save).insert(name.into());
    }
}

#[async_trait]
impl Store for MemStore {
    async fn load(&self, name: &str) -> Result<Loaded, StoreError> {
        if lock(&self.fail_load).contains(name) {
            return Err(StoreError::Read {
                name: name.into(),
                message: "injected".into(),
            });
        }
        let mut entries = lock(&self.entries);
        let loaded = entries.remove(name).unwrap_or(Loaded::Missing);
        match &loaded {
            Loaded::Corrupt => entries.insert(format!("{name}.bak"), Loaded::Corrupt),
            Loaded::Value(_) => entries.insert(name.into(), loaded.clone()),
            Loaded::Missing => None,
        };
        Ok(loaded)
    }

    async fn save(&self, name: &str, value: &Value) -> Result<(), StoreError> {
        if lock(&self.fail_save).contains(name) {
            return Err(StoreError::Write {
                name: name.into(),
                message: "injected".into(),
            });
        }
        lock(&self.entries).insert(name.into(), Loaded::Value(value.clone()));
        Ok(())
    }
}
