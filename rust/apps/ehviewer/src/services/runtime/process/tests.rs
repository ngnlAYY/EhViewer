use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{Process, process};
use crate::services::testing::{closed_origin, routes};
use crate::services::{Desktop, Error, Services};

/// Services whose hosts are a loopback port nobody listens on.
fn start(root: &std::path::Path) -> Result<Services, Error> {
    let services = Services::start(&Desktop::new(root).with_routes(routes(&closed_origin())))?;
    services.wait_for_background();
    Ok(services)
}

#[test]
fn every_caller_gets_the_services_the_first_start_built() {
    let root = tempfile::tempdir().unwrap();
    let process = Process::new();
    assert!(process.started().is_none());
    let starts = AtomicUsize::new(0);
    let first = Arc::clone(
        process
            .services(|| {
                starts.fetch_add(1, Ordering::SeqCst);
                start(root.path())
            })
            .unwrap(),
    );
    let second = process
        .services(|| {
            starts.fetch_add(1, Ordering::SeqCst);
            start(root.path())
        })
        .unwrap();
    assert!(Arc::ptr_eq(&first, second));
    assert_eq!(starts.load(Ordering::SeqCst), 1);
    assert!(process.started().is_some_and(|started| started.is_ok()));
}

#[test]
fn a_failed_start_stays_failed_for_every_caller() {
    let process = Process::new();
    let error = process
        .services(|| Err(Error::Setting("kept")))
        .err()
        .unwrap();
    assert!(matches!(error, Error::Setting("kept")));
    let root = tempfile::tempdir().unwrap();
    let again = process.services(|| start(root.path())).err().unwrap();
    assert!(matches!(again, Error::Setting("kept")));
    assert!(process.started().is_some_and(|started| started.is_err()));
}

#[test]
fn callers_on_other_threads_share_one_start() {
    let root = tempfile::tempdir().unwrap();
    let process = Process::new();
    let starts = AtomicUsize::new(0);
    let services: Vec<usize> = std::thread::scope(|scope| {
        let callers: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    let services = process
                        .services(|| {
                            starts.fetch_add(1, Ordering::SeqCst);
                            start(root.path())
                        })
                        .unwrap();
                    Arc::as_ptr(services) as usize
                })
            })
            .collect();
        callers
            .into_iter()
            .map(|caller| caller.join().unwrap())
            .collect()
    });
    assert_eq!(starts.load(Ordering::SeqCst), 1);
    assert!(services.windows(2).all(|pair| pair[0] == pair[1]));
}

#[test]
fn the_application_has_one_process() {
    assert!(std::ptr::eq(process(), process()));
}
