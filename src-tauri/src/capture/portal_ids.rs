/// Portal shortcut id. The first accelerator keeps the action id; later ones are `{id}.2`, `{id}.3`, …
pub(crate) fn portal_id(action: &str, ordinal: usize) -> String {
    if ordinal == 0 {
        action.to_string()
    } else {
        format!("{action}.{}", ordinal + 1)
    }
}

/// Action id from a portal shortcut id. A trailing `.<n>` is an accelerator ordinal when `n >= 2`.
pub(crate) fn portal_action(id: &str) -> &str {
    match id.rsplit_once('.') {
        Some((action, suffix))
            if !action.is_empty()
                && !action.contains('.')
                && suffix.bytes().all(|byte| byte.is_ascii_digit())
                && suffix.parse::<usize>().ok().is_some_and(|n| n >= 2) =>
        {
            action
        }
        _ => id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portal_ids_stay_with_their_action() {
        assert_eq!(portal_id("sshot", 0), "sshot");
        assert_eq!(portal_id("record", 0), "record");
        assert_eq!(portal_id("wiki", 0), "wiki");
        assert_eq!(portal_id("wiki", 1), "wiki.2");
        assert_eq!(portal_id("newAqw", 0), "newAqw");
        assert_eq!(portal_action("wiki"), "wiki");
        assert_eq!(portal_action("wiki.2"), "wiki");
        assert_eq!(portal_action("wiki.10"), "wiki");
        assert_eq!(portal_action("newAqw"), "newAqw");
        assert_eq!(portal_action("wiki.1"), "wiki.1");
        let mut ordinals = std::collections::HashMap::<&str, usize>::new();
        let mut kept = Vec::new();
        for (action, ok) in [("wiki", false), ("wiki", true), ("sshot", true)] {
            let ordinal = ordinals.entry(action).or_insert(0);
            let id = portal_id(action, *ordinal);
            *ordinal += 1;
            if ok {
                kept.push(id);
            }
        }
        assert_eq!(kept, vec!["wiki.2".to_string(), "sshot".to_string()]);
    }
}
