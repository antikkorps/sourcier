//! Exhaustive small-input checks for the on-disk decoder.

use super::test_support::{Rng, committed, dir, page};
use super::{FILE, Writer};
use crate::{Error, Limits, Scan, Settings};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

fn open_scan(dir: &Path) -> Result<Scan, Error> {
    match catch_unwind(AssertUnwindSafe(|| Scan::open(dir, Limits::default()))) {
        Ok(result) => result,
        Err(_) => panic!("Scan::open panicked"),
    }
}

fn open_writer(dir: &Path, settings: &Settings) -> Result<Writer, Error> {
    match catch_unwind(AssertUnwindSafe(|| Writer::open(dir, settings))) {
        Ok(result) => result,
        Err(_) => panic!("Writer::open panicked"),
    }
}

fn is_data_error(error: &Error) -> bool {
    !matches!(error, Error::WriterBusy | Error::NoStore | Error::Io { .. })
}

fn roundtrip(bytes: &[u8], scan: &Scan) {
    let dir = dir();
    let settings = Settings {
        accents: scan.accents(),
        ..Settings::default()
    };
    let mut writer = Writer::open(&dir, &settings).unwrap();
    for page in scan.pages() {
        writer.replace(page.clone()).unwrap();
    }
    writer.commit().unwrap();
    assert_eq!(std::fs::read(dir.join(FILE)).unwrap(), bytes);
}

fn check_mutation(dir: &Path, bytes: &[u8]) {
    std::fs::write(dir.join(FILE), bytes).unwrap();
    let scan = open_scan(dir);
    let settings = match &scan {
        Ok(scan) => Settings {
            accents: scan.accents(),
            ..Settings::default()
        },
        Err(_) => Settings::default(),
    };
    let writer = open_writer(dir, &settings);
    match (scan, writer) {
        (Ok(scan), Ok(writer)) => {
            drop(writer);
            roundtrip(bytes, &scan);
        }
        (Ok(_), Err(error)) => panic!("writer refused an accepted scan: {error}"),
        (Err(scan_error), Ok(writer)) => {
            drop(writer);
            panic!("writer accepted a refused scan: {scan_error}");
        }
        (Err(scan_error), Err(writer_error)) => {
            if !is_data_error(&scan_error) {
                panic!("unexpected scan error: {scan_error}");
            }
            if !is_data_error(&writer_error) {
                panic!(
                    "unexpected writer error in {}: {writer_error}",
                    dir.display()
                );
            }
        }
    }
}

#[test]
fn every_truncated_store_is_refused_by_scan_and_writer() {
    let dir = dir();
    let good = committed(
        &dir,
        &[
            page("https://a.test/", "one"),
            page("https://b.test/", "two"),
        ],
    );
    for cut in 0..good.len() {
        std::fs::write(dir.join(FILE), &good[..cut]).unwrap();
        match open_scan(&dir) {
            Ok(_) => panic!("scan accepted prefix {cut}"),
            Err(error) if is_data_error(&error) => {}
            Err(error) => panic!("unexpected scan error at prefix {cut}: {error}"),
        }
        match open_writer(&dir, &Settings::default()) {
            Ok(writer) => {
                drop(writer);
                panic!("writer accepted prefix {cut}");
            }
            Err(error) if is_data_error(&error) => {}
            Err(error) => panic!("unexpected writer error at prefix {cut}: {error}"),
        }
    }
    std::fs::write(dir.join(FILE), good).unwrap();
}

#[test]
fn accepted_mutations_round_trip_and_arbitrary_bytes_never_panic() {
    let dir = dir();
    let good = committed(
        &dir,
        &[
            page("https://a.test/", "one"),
            page("https://b.test/", "twö"),
        ],
    );
    for at in 0..good.len() {
        for mask in [1, 3, 0x80, 0xff] {
            let mut changed = good.clone();
            changed[at] ^= mask;
            check_mutation(&dir, &changed);
        }
    }

    let mut rng = Rng::new(0xbad5_eed5);
    for _ in 0..64 {
        let len = rng.below(180) as usize;
        let bytes = (0..len).map(|_| rng.next() as u8).collect::<Vec<_>>();
        check_mutation(&dir, &bytes);
    }
    for bytes in [vec![0; 128], vec![0xff; 128]] {
        check_mutation(&dir, &bytes);
    }
    std::fs::write(dir.join(FILE), good).unwrap();
}
