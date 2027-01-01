//! The words for a setting or a choice, which a person knows by them and not by its key in the configuration (ACS-3.7).

use ornis_catalog::{Key, Message};

/// The words of `item`, as the record names it, when it has some.
pub fn words_of(item: &str) -> Option<Key> {
    Some(match item {
        "backup.folder" => Key::ITEM_BACKUP_FOLDER,
        "backup.daily_kept" | "backup.weekly_kept" => Key::ITEM_BACKUPS_KEPT,
        "seals.outside_copy" | "outside-copy" => Key::ITEM_OUTSIDE_COPY,
        _ => return None,
    })
}

/// The text of `action`, which the record shows, done to `item`. One without words stays as the record names it.
pub fn action_on(action: Key, item: Option<&str>) -> Message {
    let message = Message::new(action);
    let Some(item) = item else { return message };
    match words_of(item) {
        Some(words) => message.with_text("item", Message::new(words)),
        None => message.with("item", item),
    }
}
