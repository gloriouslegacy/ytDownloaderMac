//! ytd-desktop 조립 루트. 플러그인·명령·Engine 조립은 4단계에서 붙인다.

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("tauri 앱 실행 실패");
}
