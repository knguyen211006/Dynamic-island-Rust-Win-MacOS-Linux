use crate::models::LifeDataState;
use crate::services::store::{load_json, save_json};
use std::path::PathBuf;

const FILE_NAME: &str = "life.json";

pub struct LifeService {
    data_dir: PathBuf,
    state: LifeDataState,
}

impl LifeService {
    pub fn new(data_dir: PathBuf) -> Self {
        let state: LifeDataState = load_json(&data_dir, FILE_NAME);
        Self { data_dir, state }
    }

    pub fn get(&self) -> LifeDataState {
        self.state.clone()
    }

    pub fn update(&mut self, next: LifeDataState) -> LifeDataState {
        self.state = next;
        save_json(&self.data_dir, FILE_NAME, &self.state);
        self.state.clone()
    }
}
