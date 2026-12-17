//! Parity lane runners (`datastore-serializer`, `ktor-cookies`, `jvm-utf8`, `secure-text`).

pub mod datastore_serializer;
pub mod jvm_utf8;
pub mod ktor_cookies;
pub mod secure_text;

use std::path::Path;

pub fn run(root: &Path, lane: &str, args: &[String]) -> Result<(), String> {
    let mut update = false;
    let mut coverage = false;
    for arg in args {
        match arg.as_str() {
            "--update" => update = true,
            "--coverage" => coverage = true,
            other => return Err(format!("unknown parity flag: {other}")),
        }
    }
    match lane {
        "datastore-serializer" => {
            if coverage {
                return Err("--coverage is only supported for secure-text".to_owned());
            }
            datastore_serializer::run(root, update)
        }
        "ktor-cookies" => {
            if coverage {
                return Err("--coverage is only supported for secure-text".to_owned());
            }
            ktor_cookies::run(root, update)
        }
        "jvm-utf8" => {
            if update || coverage {
                return Err("jvm-utf8 takes no flags".to_owned());
            }
            jvm_utf8::run(root)
        }
        "secure-text" => {
            if update {
                return Err("secure-text does not support --update".to_owned());
            }
            secure_text::run(root, coverage)
        }
        other => Err(format!(
            "unknown parity lane {other:?}; expected one of: datastore-serializer, ktor-cookies, jvm-utf8, secure-text"
        )),
    }
}
