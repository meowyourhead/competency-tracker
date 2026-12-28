//! An inverse edit on current data. The original chronological stack is
//! retained, so rolling back across this correction still reconstructs
//! precisely what was present at each point.
use super::*;
use std::collections::BTreeSet;

const CONFLICT: &str =
    "A later change depends on this action. Undo that change first or use the full rollback.";
type Result<T> = std::result::Result<T, String>;

/// Replace only affected fields. Object arrays use stable identities,
/// never the positions they occupied when the edit was made.
fn key(v: &Value) -> Result<String> {
    if let Some(id) = v.as_str().or_else(|| v.get("id")?.as_str()) {
        return Ok(id.to_owned());
    }
    if v.get("staff_id").is_some() && v.get("test_id").is_some() {
        return Ok(value(&(&v["staff_id"], &v["test_id"], &v["stage_index"])).to_string());
    }
    Err(CONFLICT.into())
}

fn keyed(items: &[Value]) -> Result<BTreeMap<String, &Value>> {
    let mut map = BTreeMap::new();
    for item in items {
        if map.insert(key(item)?, item).is_some() {
            return Err(CONFLICT.into());
        }
    }
    Ok(map)
}

fn inverse(before: &Value, after: &Value, current: &mut Value) -> Result<()> {
    if before == after {
        return Ok(());
    }
    if current == after {
        *current = before.clone();
        return Ok(());
    }
    match (before, after, current) {
        (Value::Object(b), Value::Object(a), Value::Object(c)) => {
            for k in b.keys().chain(a.keys()).collect::<BTreeSet<_>>() {
                if a.get(k) == b.get(k) {
                    continue;
                }
                match (b.get(k), a.get(k), c.get_mut(k)) {
                    (Some(old), Some(new), Some(cur)) => inverse(old, new, cur)?,
                    (None, Some(new), Some(cur)) if new == cur => {
                        c.remove(k);
                    }
                    (Some(old), None, None) => {
                        c.insert(k.clone(), old.clone());
                    }
                    _ => return Err(CONFLICT.into()),
                }
            }
        }
        (Value::Array(b), Value::Array(a), Value::Array(c)) => {
            let old = keyed(b)?;
            let new = keyed(a)?;
            let mut positions = BTreeMap::new();
            for (i, item) in c.iter().enumerate() {
                if positions.insert(key(item)?, i).is_some() {
                    return Err(CONFLICT.into());
                }
            }
            let order = |items: &[Value]| {
                items
                    .iter()
                    .filter_map(|v| key(v).ok())
                    .filter(|k| old.contains_key(k) && new.contains_key(k))
                    .collect::<Vec<_>>()
            };
            if order(a) != order(b) {
                return Err(CONFLICT.into());
            }
            let mut remove = BTreeSet::new();
            for (id, item) in &new {
                if old.get(id) == Some(item) {
                    continue;
                }
                let i = *positions.get(id).ok_or(CONFLICT)?;
                if let Some(prev) = old.get(id) {
                    inverse(prev, item, &mut c[i])?;
                } else if &c[i] == *item {
                    remove.insert(i);
                } else {
                    return Err(CONFLICT.into());
                }
            }
            // Reinsert deleted entries after the closest retained predecessor.
            // One pass keeps large record collections practical.
            let mut inserts: BTreeMap<usize, Vec<Value>> = BTreeMap::new();
            let mut pos = 0;
            for item in b {
                let id = key(item)?;
                if new.contains_key(&id) {
                    if let Some(i) = positions.get(&id) {
                        pos = i + 1;
                    }
                } else {
                    if positions.contains_key(&id) {
                        return Err(CONFLICT.into());
                    }
                    inserts.entry(pos).or_default().push(item.clone());
                }
            }
            if !inserts.is_empty() || !remove.is_empty() {
                let mut out = inserts.remove(&0).unwrap_or_default();
                for (i, v) in std::mem::take(c).into_iter().enumerate() {
                    if !remove.contains(&i) {
                        out.push(v);
                    }
                    if let Some(items) = inserts.remove(&(i + 1)) {
                        out.extend(items);
                    }
                }
                *c = out;
            }
        }
        _ => return Err(CONFLICT.into()),
    }
    Ok(())
}

// A completion, delay, override, skipped stage and assignment share a
// schedule. Editing a different record in that chain may still depend on it.
fn chains(d: &Data) -> BTreeMap<(&str, &str), Vec<Value>> {
    let mut out: BTreeMap<(&str, &str), Vec<Value>> = BTreeMap::new();
    for p in &d.staff {
        for (id, a) in &p.assignments {
            out.entry((&p.id, id)).or_default().push(value(a));
        }
    }
    macro_rules! collect { ($($field:ident),*) => {$(
        for item in &d.$field {
            out.entry((&item.staff_id,&item.test_id)).or_default().push(value(item));
        }
    )*}; }
    // Confirmation and comment edits do not change a schedule.
    for r in &d.records {
        out.entry((&r.staff_id, &r.test_id))
            .or_default()
            .push(value(&(&r.id, r.stage_index, r.completed_on)));
    }
    collect!(skipped, due_overrides, delay_notes);
    out
}

fn check_links(before: &Data, after: &Data, now: &Data, result: &Data) -> Result<()> {
    let b = chains(before);
    let a = chains(after);
    let c = chains(now);
    let r = chains(result);
    for &(p, t) in b
        .keys()
        .chain(a.keys())
        .chain(c.keys())
        .collect::<BTreeSet<_>>()
    {
        let k = (p, t);
        let earlier = b.get(&k) != a.get(&k);
        let later = a.get(&k) != c.get(&k);
        let changed_rule =
            |x: &Data, y: &Data| x.rule_for_test(t).stages != y.rule_for_test(t).stages;
        if earlier && (later || changed_rule(after, now)) || later && changed_rule(before, after) {
            return Err(CONFLICT.into());
        }
        if r.contains_key(&k) && (result.staff(p).is_none() || result.test(t).is_none()) {
            return Err(CONFLICT.into());
        }
    }
    // A later import or merge can leave an ordering or review reference
    // outside the assignment itself. Never introduce a dangling reference.
    if result.sections.iter().any(|s| {
        s.staff_order
            .iter()
            .any(|p| now.staff(p).is_some() && result.staff(p).is_none())
    }) {
        return Err(CONFLICT.into());
    }
    if !result.rules.iter().any(|r| r.id == result.default_rule_id)
        || result.sections.iter().flat_map(|s| &s.tests).any(|t| {
            t.rule_id
                .as_ref()
                .is_some_and(|id| !result.rules.iter().any(|r| &r.id == id))
        })
        || result.notes.iter().any(|n| {
            result.staff(&n.staff_id).is_none()
                || n.test_id
                    .as_ref()
                    .is_some_and(|id| result.test(id).is_none())
                || n.section_id
                    .as_ref()
                    .is_some_and(|id| result.section(id).is_none())
        })
        || result.review_ignored.iter().any(|id| {
            now.records.iter().any(|r| &r.id == id) && !result.records.iter().any(|r| &r.id == id)
        })
    {
        return Err(CONFLICT.into());
    }
    Ok(())
}

fn plan(data: &Data, index: usize) -> Result<(Data, String)> {
    let steps = steps_back_to(data, index).ok_or("This action is no longer available.")?;
    let mut after = data.clone();
    for _ in 1..steps {
        let u = after.undo.pop().ok_or(CONFLICT)?;
        apply_step(&mut after, u)?;
    }
    let entry = after.undo.pop().ok_or(CONFLICT)?;
    if entry.patch.contains_key("audit")
        || data
            .audit
            .get(entry.from..entry.to)
            .ok_or(CONFLICT)?
            .iter()
            .any(|e| e.action.starts_with("import."))
    {
        return Err("This transaction rewrites history or imports data. Use the full rollback to restore it together.".into());
    }
    let mut before = after.clone();
    let what = apply_step(&mut before, entry.clone())?;
    let mut result = data.clone();
    macro_rules! merge { ($($field:ident),*) => {$(
        if before.$field != after.$field {
            let mut cur=value(&data.$field);
            inverse(&value(&before.$field),&value(&after.$field),&mut cur)?;
            result.$field=serde_json::from_value(cur).map_err(|_|CONFLICT)?;
        }
    )*}; }
    lists!(merge);
    merge!(settings, default_rule_id, user_permissions, admin_accounts);
    if before.admin_accounts != after.admin_accounts {
        let mut seen = BTreeSet::new();
        if result
            .admin_accounts
            .iter()
            .any(|name| !seen.insert(name.to_ascii_lowercase()))
        {
            return Err(CONFLICT.into());
        }
    }
    check_links(&before, &after, data, &result)?;
    for log in &mut result.audit[entry.from..entry.to] {
        log.reverted = true;
    }
    Ok((result, what))
}

pub fn check_one(data: &Data, index: usize) -> Result<()> {
    plan(data, index).map(drop)
}

pub fn undo_one(data: &mut Data, index: usize, by: &str, now: Ts) -> Result<String> {
    let (mut result, what) = plan(data, index)?;
    result.audit.push(AuditEntry {
        at: now,
        by: by.into(),
        action: "history.undo_one".into(),
        detail: format!("Undid only: {what}"),
        refs: data.audit[index].refs.clone(),
        reverted: false,
    });
    record(data, &mut result, by, now);
    *data = result;
    Ok(what)
}
