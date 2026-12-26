use super::*;

#[test]
fn finds_referenced_folders_and_independent_files_without_selecting_their_neighbors() {
    let temp = tempfile::tempdir().unwrap();
    let separate = temp.path().join("OtherDrive").join("Tools");
    let cache = separate.join("Example Studio");
    let outside = temp.path().join("External").join("bin");
    fs::create_dir_all(&cache).unwrap();
    fs::create_dir_all(&outside).unwrap();
    let reference = separate.join("ExampleStudio.cfg");
    let neighbor = separate.join("unrelated.cfg");
    let matching = outside.join("Example Studio.ini");
    fs::write(&reference, b"settings").unwrap();
    fs::write(&neighbor, b"leave").unwrap();
    fs::write(&matching, b"settings").unwrap();
    fs::write(outside.join("Example Studio.pdf"), b"personal").unwrap();
    let app = App {
        title: "Example Studio".into(),
        hints: vec![
            reference.clone(),
            cache.join("uninstalled.exe"),
            neighbor.clone(),
        ],
        extra: Some(outside.clone()),
        ..Default::default()
    };
    let mut limited = false;
    let roots = app.locations(&AtomicBool::new(false), &mut limited);
    assert!(!limited);
    for p in [&reference, &cache, &matching] {
        assert!(roots.iter().any(|r| r.path == *p));
    }
    assert!(!roots.iter().any(|r| r.path == neighbor
        || r.path == outside
        || r.path == separate
        || r.path.ends_with("Example Studio.pdf")));
}

#[test]
fn shared_locations_are_checked_in_both_directions() {
    let root = Location {
        path: r"D:\Tools\Example".into(),
        why: "Fixture",
    };
    assert!(root.overlaps(Path::new(r"d:\tools")));
    assert!(root.overlaps(Path::new(r"D:\Tools\Example\Nested")));
    assert!(root.overlaps(Path::new(r"D:\Tools\Example")));
    assert!(!root.overlaps(Path::new(r"D:\Tools\ExamplePlus")));
}

#[test]
fn binary_product_metadata_can_match_an_unrelated_file_name() {
    let path = std::env::current_exe().unwrap();
    let mut app = App {
        title: "RockyKit".into(),
        ..Default::default()
    };
    let mut budget = 2;
    assert!(app.binary_match(&path, &mut budget));
    app.publisher = "Unrelated Publisher".into();
    assert!(!app.binary_match(&path, &mut budget));
    assert_eq!(budget, 0);
}

#[test]
fn only_exact_unambiguous_product_paths() {
    for unsafe_name in [
        "",
        "a",
        "..",
        "~user",
        "Temp",
        "SYSTEM32",
        "Apps\\Other",
        "C:example",
        "ProgramData",
        "Games",
        "Program Files",
        "classes",
        "con.",
        "a/../x",
        "com1",
        "*.ini",
        "example ",
    ] {
        assert!(!product(unsafe_name), "{unsafe_name}");
    }
    let app = App {
        title: "Example Studio".into(),
        publisher: r"..\Outside".into(),
        install: r"C:\Users\Public\Documents".into(),
        ..Default::default()
    };
    assert_eq!(app.relative_names(), vec![PathBuf::from("Example Studio")]);
    assert!(
        !app.locations(&AtomicBool::new(false), &mut false)
            .iter()
            .any(|root| root.path == app.install)
    );
    assert!(app.registered().is_none());
    assert!(registration(r"User|Bad\Path").is_none());
    assert!(registration("Wrong|Name").is_none());
}

#[test]
fn files_rechecked_and_partial_folders_preserved() {
    let temp = tempfile::tempdir().unwrap();
    let p = temp.path().join("Sample");
    let child = p.join("child");
    fs::create_dir_all(&child).unwrap();
    let file = child.join("cache.txt");
    fs::write(&file, b"before").unwrap();
    let other = temp.path().join("unrelated.txt");
    fs::write(&other, b"keep").unwrap();
    let stop = AtomicBool::new(false);
    assert!(local(&p));
    assert!(stamp(&open_entry(&p, FILE_READ_ATTRIBUTES).expect("folder metadata")).is_some());
    let mut scan = Scan::default();
    scan.disk(p.clone(), 0, &stop, "Fixture");
    scan.disk(other.clone(), 0, &stop, "Fixture");
    assert_eq!(scan.items.len(), 4);
    let roots = [Location {
        path: p.clone(),
        why: "Fixture",
    }];
    assert!(scan.items[2].still_matched(&roots));
    assert!(!scan.items[2].still_matched(&[]));
    assert!(!scan.items[3].still_matched(&roots));
    let mut selected = vec![false; 4];
    choose(&scan.items, &mut selected, 0);
    assert_eq!(selected, [true, true, true, false]);
    choose(&scan.items, &mut selected, 2);
    assert_eq!(selected, [false; 4]);
    choose(&scan.items, &mut selected, 1);
    assert_eq!(selected, [false, true, true, false]);
    fs::write(&file, b"changed after review").unwrap();
    assert!(!scan.items[2].remove(&stop));
    assert!(!scan.items[1].remove(&stop));
    assert!(file.exists());
    fs::remove_file(&file).unwrap();
    assert!(scan.items[1].remove(&stop));
    assert!(!child.exists());
    assert!(p.exists() && other.exists());
    let mut again = Scan::default();
    stop.store(true, Ordering::Release);
    again.disk(p, 0, &stop, "Fixture");
    assert!(again.items.is_empty());
    let mut capped = Scan {
        visited: 4096,
        ..Default::default()
    };
    assert!(!capped.room(0, &AtomicBool::new(false)));
    assert!(capped.limited);
}

#[test]
#[ignore = "needs a local filesystem with hard link support"]
fn shared_files_are_never_offered() {
    let temp = tempfile::tempdir().unwrap();
    let other = temp.path().join("keep.txt");
    let hardlink = temp.path().join("linked.txt");
    fs::write(&other, b"sample").unwrap();
    fs::hard_link(&other, &hardlink).unwrap();
    let mut scan = Scan::default();
    scan.disk(hardlink, 0, &AtomicBool::new(false), "Fixture");
    assert!(scan.items.is_empty());
}

#[test]
#[ignore = "moves one generated test file to the Windows Recycle Bin when explicitly enabled"]
fn shell_recycles_one_selected_file() {
    if std::env::var_os("ROCKYKIT_TEST_RECYCLE").is_none() {
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("RockyKit disposable cleanup sample.txt");
    let keep = temp.path().join("keep.txt");
    fs::write(&path, b"RockyKit cleanup verification").unwrap();
    fs::write(&keep, b"untouched").unwrap();
    let mut scan = Scan::default();
    let stop = AtomicBool::new(false);
    scan.disk(path.clone(), 0, &stop, "Fixture");
    assert_eq!(scan.items.len(), 1);
    assert!(scan.items[0].remove(&stop));
    assert!(!path.exists());
    assert_eq!(fs::read(keep).unwrap(), b"untouched");
}

#[test]
#[ignore = "uses a new, temporary HKCU key to verify selective registry removal"]
fn disposable_registry_review() {
    use std::ptr::null;
    let title = format!(
        "RockyKitReviewTest{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let path = format!(r"Software\{title}");
    let mut raw = null_mut();
    let mut created = 0;
    assert_eq!(
        unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                wide(&path).as_ptr(),
                0,
                null(),
                REG_OPTION_VOLATILE,
                KEY_ALL_ACCESS,
                null(),
                &mut raw,
                &mut created,
            )
        },
        0
    );
    let key = Key(raw);
    assert_eq!(created, REG_CREATED_NEW_KEY);
    struct Temporary(String);
    impl Drop for Temporary {
        fn drop(&mut self) {
            unsafe {
                RegDeleteKeyW(HKEY_CURRENT_USER, wide(&self.0).as_ptr());
            }
        }
    }
    let _guard = Temporary(path.clone());
    let write = |name: &str, b: u8| {
        assert_eq!(
            unsafe { RegSetValueExW(key.0, wide(name).as_ptr(), 0, REG_BINARY, &b, 1) },
            0
        );
    };
    write("Preference", 1);
    write("Keep", 2);
    let stop = Arc::new(AtomicBool::new(false));
    let mut review = Review {
        app: Some(App {
            key: format!("User|{title}"),
            title,
            ..Default::default()
        }),
        ..Default::default()
    };
    let report = review.job(None, vec![])(&stop);
    assert_eq!(report.rows.len(), 3, "{}", report.summary);
    let idx = report
        .rows
        .iter()
        .position(|r| r.title.ends_with("Preference"))
        .unwrap();
    write("Preference", 3);
    let changed = review.job(None, vec![idx])(&stop);
    assert_eq!(changed.rows.len(), 3);
    let idx = changed
        .rows
        .iter()
        .position(|r| r.title.ends_with("Preference"))
        .unwrap();
    let kept = review.job(None, vec![0, idx])(&stop);
    assert_eq!(kept.rows.len(), 2, "{}", kept.summary);
    assert!(kept.rows[1].title.ends_with("Keep"));
    drop(key);
    let done = review.job(None, vec![0, 1])(&stop);
    assert!(done.rows.is_empty(), "{}", done.summary);
    assert!(Key::open(HKEY_CURRENT_USER, &path).is_none());
}
