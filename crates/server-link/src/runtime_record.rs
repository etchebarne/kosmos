use kosmos_contracts::{SERVER_RUNTIME_FILE, ServerRuntime};
use rustix::process::Pid;
use std::fs;
use std::path::Path;

/// The recorded server's process, when the record names one this platform can.
pub(crate) fn process_of(runtime: &ServerRuntime) -> Option<Pid> {
    Pid::from_raw(i32::try_from(runtime.pid).ok()?)
}

/// The record, if there is one and it reads as one.
pub(crate) fn read_runtime(data_dir: &Path) -> Option<ServerRuntime> {
    parse_runtime(&fs::read_to_string(data_dir.join(SERVER_RUNTIME_FILE)).ok()?)
}

fn parse_runtime(record: &str) -> Option<ServerRuntime> {
    serde_json::from_str::<ServerRuntime>(record).ok().filter(is_usable)
}

/// What the zod contract refines beyond the shape: a real process, a real port, a token.
fn is_usable(runtime: &ServerRuntime) -> bool {
    runtime.pid > 0 && (1..=u32::from(u16::MAX)).contains(&runtime.port) && !runtime.token.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_server_writes() {
        let runtime = parse_runtime(r#"{"pid":4242,"port":51000,"token":"abc","build":"17-3"}"#).unwrap();
        assert_eq!((runtime.pid, runtime.port), (4242, 51000));
        assert_eq!((runtime.token.as_str(), runtime.build.as_str()), ("abc", "17-3"));
    }

    #[test]
    fn refuses_a_record_the_contract_would() {
        assert_eq!(parse_runtime("not json"), None);
        assert_eq!(parse_runtime(r#"{"pid":0,"port":51000,"token":"abc","build":""}"#), None);
        assert_eq!(parse_runtime(r#"{"pid":4242,"port":0,"token":"abc","build":""}"#), None);
        assert_eq!(parse_runtime(r#"{"pid":4242,"port":51000,"token":"","build":""}"#), None);
        assert_eq!(parse_runtime(r#"{"pid":4242,"port":51000,"token":"abc"}"#), None);
        assert_eq!(parse_runtime(r#"{"pid":-1,"port":51000,"token":"abc","build":""}"#), None);
    }
}
