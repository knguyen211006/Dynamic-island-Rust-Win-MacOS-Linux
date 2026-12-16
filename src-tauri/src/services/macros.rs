use crate::models::{MacroStep, WorkflowMacro};
use crate::services::store::{load_json, save_json};
use std::path::Path;

const FILE: &str = "macros.json";

pub fn builtin_macros() -> Vec<WorkflowMacro> {
    use MacroStep::*;

    let builtin = |id: &str, name: &str, icon: &str, steps| WorkflowMacro {
        id: id.into(),
        name: name.into(),
        icon: icon.into(),
        description: String::new(),
        steps,
        builtin: true,
    };
    vec![
        builtin(
            "macro-deep-work",
            "Deep Work",
            "flame",
            vec![SetCaffeine(true), SetZenMode(true), SwitchTab("tools".into())],
        ),
        builtin(
            "macro-meeting-shield",
            "Meeting Shield",
            "shield",
            vec![
                SetHideFromCapture(true),
                SetCaffeine(true),
                SetZenMode(true),
                MediaCommand("pause".into()),
            ],
        ),
        builtin(
            "macro-dev-mode",
            "Dev Mode",
            "terminal",
            vec![SwitchTab("tools".into())],
        ),
        builtin(
            "macro-capture-ocr-note",
            "Capture + OCR + Note",
            "scan",
            vec![CaptureOcrToNote, SwitchTab("notes".into())],
        ),
    ]
}

pub fn load_macros(data_dir: &Path) -> Vec<WorkflowMacro> {
    let mut list: Vec<WorkflowMacro> = load_json(data_dir, FILE);
    if list.is_empty() {
        list = builtin_macros();
        save_json(data_dir, FILE, &list);
    }
    list
}

fn persist(
    data_dir: &Path,
    list: &mut Vec<WorkflowMacro>,
    updated: Vec<WorkflowMacro>,
) -> Result<Vec<WorkflowMacro>, String> {
    crate::services::store::try_save_json(data_dir, FILE, &updated)
        .map_err(|error| error.to_string())?;
    *list = updated;
    Ok(list.clone())
}

pub fn save_macro(
    data_dir: &Path,
    list: &mut Vec<WorkflowMacro>,
    mut item: WorkflowMacro,
) -> Result<Vec<WorkflowMacro>, String> {
    let mut updated = list.clone();
    if let Some(existing) = updated.iter_mut().find(|entry| entry.id == item.id) {
        item.builtin = existing.builtin;
        *existing = item;
    } else {
        updated.push(item);
    }
    persist(data_dir, list, updated)
}

pub fn delete_macro(
    data_dir: &Path,
    list: &mut Vec<WorkflowMacro>,
    id: &str,
) -> Result<Vec<WorkflowMacro>, String> {
    if list.iter().any(|entry| entry.id == id && entry.builtin) {
        return Err("Cannot delete a built-in macro".into());
    }
    let mut updated = list.clone();
    updated.retain(|entry| entry.id != id);
    persist(data_dir, list, updated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_macros_are_protected() {
        let mut list = builtin_macros();
        assert_eq!(list.len(), 4);
        assert!(list.iter().all(|entry| entry.builtin));
        assert!(delete_macro(&std::env::temp_dir(), &mut list, "macro-deep-work").is_err());
        assert_eq!(list, builtin_macros());
    }

    #[test]
    fn seeds_and_persists_custom_macro_changes() {
        let dir = std::env::temp_dir().join(format!("axiom-macros-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut list = load_macros(&dir);
        assert_eq!(load_json::<Vec<WorkflowMacro>>(&dir, FILE), builtin_macros());
        let mut item = list[0].clone();
        item.id = "custom".into();
        item.builtin = false;
        save_macro(&dir, &mut list, item.clone()).unwrap();
        item.name = "Updated".into();
        save_macro(&dir, &mut list, item.clone()).unwrap();
        assert_eq!(list.len(), 5);
        assert_eq!(load_macros(&dir).last(), Some(&item));
        delete_macro(&dir, &mut list, &item.id).unwrap();
        assert_eq!(load_macros(&dir), builtin_macros());
        std::fs::remove_file(dir.join(FILE)).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
