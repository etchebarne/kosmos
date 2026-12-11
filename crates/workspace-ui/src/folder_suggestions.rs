use kosmos_contracts::ThreadProject;

const SUGGESTED_FOLDERS: usize = 6;

/// Folders the user's threads ran in that aren't open as workspaces, in the order given (most recent first).
pub fn suggested_folders<'a>(from_threads: impl IntoIterator<Item = Option<&'a ThreadProject>>, open: &[&str]) -> Vec<&'a ThreadProject> {
    let mut suggestions: Vec<&ThreadProject> = Vec::new();
    for project in from_threads.into_iter().flatten() {
        let known = open.contains(&project.path.as_str()) || suggestions.iter().any(|suggested| suggested.path == project.path);
        if !known {
            suggestions.push(project);
        }
    }
    suggestions.truncate(SUGGESTED_FOLDERS);
    suggestions
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(path: &str) -> ThreadProject {
        ThreadProject { path: path.into(), name: path.trim_start_matches('/').into() }
    }

    #[test]
    fn each_folder_is_offered_once_most_recent_first_unless_already_open() {
        let projects = [project("/a"), project("/b"), project("/a"), project("/c")];
        let from_threads = [Some(&projects[0]), None, Some(&projects[1]), Some(&projects[2]), Some(&projects[3])];
        let paths = |open: &[&str]| suggested_folders(from_threads, open).into_iter().map(|folder| folder.path.as_str()).collect::<Vec<_>>();
        assert_eq!(paths(&[]), ["/a", "/b", "/c"]);
        assert_eq!(paths(&["/b"]), ["/a", "/c"]);
    }

    #[test]
    fn no_more_than_six_are_offered() {
        let projects: Vec<ThreadProject> = (0..9).map(|index| project(&format!("/p{index}"))).collect();
        assert_eq!(suggested_folders(projects.iter().map(Some), &[]).len(), SUGGESTED_FOLDERS);
    }
}
