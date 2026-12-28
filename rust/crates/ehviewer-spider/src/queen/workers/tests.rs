use ehviewer_locks::Locked;

use super::{Place, Worker, Workers};

/// The worker a place was given, if it was.
fn given(place: &mut Place) -> Option<Worker> {
    place.worker.try_recv().ok()
}

/// The workers, one of them, and a job of each page of `pages` waiting for it.
fn busy(pages: &[usize]) -> (Workers, Worker, Vec<(usize, Place)>) {
    let workers = Workers::new(1);
    let mut first = workers.join(usize::MAX, false);
    let worker = given(&mut first).expect("a free worker is given at once");
    let waiting = pages
        .iter()
        .map(|&page| (page, workers.join(page, false)))
        .collect();
    (workers, worker, waiting)
}

/// Frees `worker` over and over and returns the pages in the order they got it.
fn served(worker: Worker, mut waiting: Vec<(usize, Place)>) -> Vec<usize> {
    let mut order = Vec::new();
    let mut held = Some(worker);
    while !waiting.is_empty() {
        drop(held.take());
        let mut chosen = Vec::new();
        waiting.retain_mut(|(page, place)| match given(place) {
            Some(worker) => {
                chosen.push((*page, worker));
                false
            }
            None => true,
        });
        assert_eq!(chosen.len(), 1, "one worker serves one job");
        let (page, worker) = chosen.remove(0);
        order.push(page);
        held = Some(worker);
    }
    order
}

#[test]
fn free_workers_go_to_the_jobs_as_they_join_and_no_further() {
    let workers = Workers::new(2);
    let mut places: Vec<Place> = (0..3).map(|page| workers.join(page, false)).collect();
    let held: Vec<Option<Worker>> = places.iter_mut().map(given).collect();
    assert_eq!(
        held.iter().map(Option::is_some).collect::<Vec<_>>(),
        [true, true, false]
    );
}

#[test]
fn without_a_reader_jobs_are_served_in_the_order_they_joined() {
    let (_workers, worker, waiting) = busy(&[7, 2, 9, 4]);
    assert_eq!(served(worker, waiting), [7, 2, 9, 4]);
}

#[test]
fn the_shown_page_goes_first_and_the_pages_around_it_by_need() {
    let (workers, worker, waiting) = busy(&[2, 9, 10, 4, 7, 3, 5]);
    // The jobs joined before the page was shown.
    workers.show(5, 4);
    // Page 2 behind and page 10 ahead lie outside the window.
    assert_eq!(served(worker, waiting), [5, 7, 4, 9, 3, 2, 10]);
}

#[test]
fn the_pages_passed_by_a_reader_turning_back_count_twice_as_far() {
    let (workers, worker, waiting) = busy(&[10, 7, 6, 3]);
    workers.show(9, 8);
    // A second look at the same page keeps the direction.
    workers.show(8, 8);
    workers.show(8, 8);
    assert_eq!(served(worker, waiting), [7, 6, 10, 3]);
}

#[test]
fn forced_requests_go_before_the_shown_page_in_the_order_they_joined() {
    let (workers, worker, mut waiting) = busy(&[1, 2]);
    waiting.push((30, workers.join(30, true)));
    waiting.push((20, workers.join(20, true)));
    workers.show(1, 4);
    assert_eq!(served(worker, waiting), [30, 20, 1, 2]);
}

#[test]
fn a_reader_that_is_gone_orders_nothing() {
    let (workers, worker, waiting) = busy(&[3, 4, 5]);
    workers.show(5, 4);
    workers.forget_reader();
    assert_eq!(served(worker, waiting), [3, 4, 5]);
}

#[test]
fn a_job_cancelled_while_it_waits_is_never_served() {
    let (workers, worker, mut waiting) = busy(&[1, 2, 3]);
    drop(waiting.remove(0));
    // It leaves the queue at once rather than when its turn comes.
    assert_eq!(workers.queue.locked().waiting.len(), 2);
    assert_eq!(served(worker, waiting), [2, 3]);
}

#[test]
fn a_job_cancelled_after_it_was_chosen_passes_its_worker_on() {
    let (_workers, worker, mut waiting) = busy(&[1, 2]);
    let (_, chosen) = waiting.remove(0);
    drop(worker);
    // The worker is on its way to page 1, which never takes it.
    assert!(given(&mut waiting[0].1).is_none());
    drop(chosen);
    assert!(given(&mut waiting[0].1).is_some());
}

#[test]
fn every_worker_comes_back_however_its_job_ends() {
    let workers = Workers::new(3);
    let mut places: Vec<Place> = (0..12).map(|page| workers.join(page, false)).collect();
    let mut held = Vec::new();
    for round in 0.. {
        held.extend(places.iter_mut().filter_map(given));
        assert!(held.len() <= 3);
        if places.is_empty() {
            break;
        }
        // In turn: a job that took its worker ends, one gives up its place,
        // whether it waits or was chosen.
        if round % 2 == 0 {
            held.pop();
        }
        places.remove(round % places.len());
    }
    held.clear();
    assert_eq!(workers.queue.locked().free, 3);
    assert!(workers.queue.locked().waiting.is_empty());
}
