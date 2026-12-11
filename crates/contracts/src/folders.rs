use serde::{Deserialize, Serialize};

use crate::method::define_method;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderEntry {
    pub name: String,
    pub path: String,
}

/// One folder on the server's machine and the folders in it, for choosing a workspace from a client that can't see that disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderListing {
    pub path: String,
    /// Null at the root.
    pub parent: Option<String>,
    /// By name; hidden folders are left out.
    pub folders: Vec<FolderEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoldersListParams {
    pub path: Option<String>,
}

/// A folder's git branches; `current` is null outside a repository or on a detached HEAD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Branches {
    pub current: Option<String>,
    /// Local branches, most recently committed first.
    pub branches: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchesListParams {
    pub cwd: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchesSwitchParams {
    pub cwd: String,
    pub branch: String,
}

define_method!(
    /// Lists `path`, or the home folder of whoever runs the server when it's null.
    FoldersListMethod, "folders.list", FoldersListParams => FolderListing
);
define_method!(BranchesListMethod, "branches.list", BranchesListParams => Branches);
define_method!(
    /// Checks the branch out in that folder; git refuses when uncommitted work would be lost.
    BranchesSwitchMethod, "branches.switch", BranchesSwitchParams => Branches
);
