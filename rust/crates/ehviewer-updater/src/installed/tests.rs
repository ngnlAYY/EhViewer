use super::*;

#[test]
fn a_new_build_is_a_release_of_the_running_abi() {
    let installed = Installed::new("moe.example.app", "1.2.3");
    assert_eq!(installed.package, "moe.example.app");
    assert_eq!(installed.version_name, "1.2.3");
    assert_eq!(installed.commit_sha, "");
    assert_eq!(installed.commit_time, 0);
    assert!(!installed.snapshot);
    assert_eq!(installed.flavor, "");
    assert_eq!(
        installed.abis.len(),
        usize::from(abi_of(std::env::consts::ARCH).is_some())
    );
}

#[test]
fn an_architecture_names_the_abi_of_its_binaries() {
    assert_eq!(abi_of("aarch64"), Some("arm64-v8a"));
    assert_eq!(abi_of("x86_64"), Some("x86_64"));
    assert_eq!(abi_of("arm"), Some("armeabi-v7a"));
    assert_eq!(abi_of("riscv64"), None);
}
