//! Parity lane runners (`datastore-serializer`, `ktor-cookies`, `jvm-utf8`)
//! and the download of the lanes' pinned inputs (`fetch`).

pub mod datastore_serializer;
pub mod inputs;
pub mod jvm_utf8;
pub mod ktor_cookies;

use std::path::Path;

pub fn run(root: &Path, lane: &str, args: &[String]) -> Result<(), String> {
    let mut update = false;
    for arg in args {
        match arg.as_str() {
            "--update" => update = true,
            other => return Err(format!("unknown parity flag: {other}")),
        }
    }
    match lane {
        "datastore-serializer" => datastore_serializer::run(root, update),
        "ktor-cookies" => ktor_cookies::run(root, update),
        "jvm-utf8" => {
            if update {
                return Err("jvm-utf8 takes no flags".to_owned());
            }
            jvm_utf8::run(root)
        }
        "fetch" => {
            if update {
                return Err("fetch takes no flags".to_owned());
            }
            inputs::fetch(root)
        }
        other => Err(format!(
            "unknown parity lane {other:?}; expected one of: datastore-serializer, ktor-cookies, jvm-utf8, fetch"
        )),
    }
}
