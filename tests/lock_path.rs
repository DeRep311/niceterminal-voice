//! Own test binary: it changes process-wide environment variables.

/// Gentle Shell gives each session (and each child agent) its own TEMP; the lock must still be
/// one per user, or two daemons type every dictation twice.
#[test]
fn lock_path_does_not_depend_on_the_temp_dir() {
    let before = niceterminal_voice::instance::lock_path();
    let other = std::env::temp_dir().join("ntv-other-session");
    unsafe {
        std::env::set_var("TMP", &other);
        std::env::set_var("TEMP", &other);
        std::env::set_var("TMPDIR", &other);
    }
    assert_eq!(niceterminal_voice::instance::lock_path(), before);
}
