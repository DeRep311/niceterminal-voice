use niceterminal_voice::instance::acquire;

fn lock_path(test: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("ntv-instance-{test}-{}.lock", std::process::id()))
}

#[test]
fn second_daemon_is_refused_while_the_first_runs() {
    let path = lock_path("second");
    let first = acquire(&path).unwrap();
    let error = acquire(&path).err().expect("second acquire must fail");
    assert_eq!(
        format!("{error:#}"),
        "another niceterminal-voice is already listening; stop it first (/voz off or close that terminal)"
    );
    drop(first);
}

#[test]
fn lock_is_free_again_after_the_first_daemon_stops() {
    let path = lock_path("again");
    drop(acquire(&path).unwrap());
    assert!(acquire(&path).is_ok());
}
