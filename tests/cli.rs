use std::process::Command;

use niceterminal_voice::instance::acquire;

/// While another daemon holds the lock, `listen` must refuse before hooking the keyboard.
/// (If a real daemon is running on this machine it holds the lock, which is just as good.)
#[test]
fn listen_refuses_to_start_a_second_daemon() {
    let _held = acquire(&std::env::temp_dir().join("niceterminal-voice.lock")).ok();

    let output = Command::new(env!("CARGO_BIN_EXE_niceterminal-voice"))
        .arg("listen")
        .env_remove("NICETERMINAL_VOICE_DRY_RUN")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty(), "must not report ready");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("another niceterminal-voice is already listening"),
        "{stderr}"
    );
}
