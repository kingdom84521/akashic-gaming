//! 程式進入點：把 App 掛到網頁上。

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(akashic_gaming::app::App);
}
