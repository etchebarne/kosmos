/// An element's key for one of many alike. Rune reads a slash in a key as a path through the
/// tree, so an id that holds some (a folder's path) has them swapped out.
pub fn keyed(kind: &str, id: &str) -> String {
    format!("{kind}:{}", id.replace('/', "|"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folders_path_makes_a_key_without_slashes() {
        assert_eq!(keyed("workspace", "/home/ada/kosmos"), "workspace:|home|ada|kosmos");
    }
}
