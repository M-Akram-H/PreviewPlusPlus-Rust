//! The folders that workspaces trust. They are kept in the order in which they were added.

use crate::Result;
use model::pod::Pod;
use rusqlite::{Connection, Transaction, params};
use std::collections::HashMap;
use uuid::Uuid;

/// All Pods, by the id of their workspace.
pub(crate) fn read(connection: &Connection) -> rusqlite::Result<HashMap<String, Vec<Pod>>> {
    let mut statement = connection.prepare("SELECT workspace_id, name, folder FROM pods ORDER BY position, name")?;
    let mut all: HashMap<String, Vec<Pod>> = HashMap::new();
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        all.entry(row.get(0)?).or_default().push(Pod { name: row.get(1)?, folder: row.get(2)? });
    }
    Ok(all)
}

pub(crate) fn write(transaction: &Transaction<'_>, workspace: Uuid, pods: &[Pod]) -> Result<()> {
    let id = workspace.to_string();
    transaction.execute("DELETE FROM pods WHERE workspace_id = ?1", [&id])?;
    for (position, pod) in pods.iter().enumerate() {
        transaction.execute(
            "INSERT INTO pods (workspace_id, name, folder, position) VALUES (?1, ?2, ?3, ?4)",
            params![id, pod.name, pod.folder, position as i64],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;
    use model::workspace::{Workspace, WorkspaceColor};

    #[test]
    fn pods_stay_until_they_are_removed() {
        let store = Store::in_memory().unwrap();
        let pod = |name: &str, folder: &str| Pod { name: name.into(), folder: folder.into() };
        let mut course = Workspace::folder("Algebra", "/algebra", WorkspaceColor::Sage);
        course.pods = vec![pod("Papers", "/papers"), pod("Books", "/books")];
        let other =
            Workspace { pods: vec![pod("Books", "/books")], ..Workspace::folder("B", "/b", Default::default()) };
        store.save_workspace(&course).unwrap();
        store.save_workspace(&other).unwrap();
        assert_eq!(store.workspace(course.id).unwrap().unwrap().pods, course.pods);

        course.pods.remove(0);
        store.save_workspace(&course).unwrap();
        assert_eq!(store.workspace(course.id).unwrap().unwrap().pods, [pod("Books", "/books")]);
        store.delete_workspace(course.id).unwrap();
        assert_eq!(store.workspace(other.id).unwrap().unwrap().pods.len(), 1, "each workspace has its own");
    }
}
