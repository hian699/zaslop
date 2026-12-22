#![cfg(target_os = "windows")]

use zalo_rust::winui::is_login_refresh;

#[test]
fn repeated_login_success_for_active_account_is_refresh_only() {
    // Worker profile sync re-emits LoginSuccess for the signed-in UIN; it must
    // never trigger a workspace reset plus another RefreshThreads cycle.
    assert!(is_login_refresh(true, "987650001", "987650001"));
    // First login, empty UINs, and account switches still take the full path.
    assert!(!is_login_refresh(false, "987650001", "987650001"));
    assert!(!is_login_refresh(true, "987650001", "987650002"));
    assert!(!is_login_refresh(true, "987650001", ""));
    assert!(!is_login_refresh(true, "", ""));
    assert!(!is_login_refresh(false, "", "987650001"));
}
