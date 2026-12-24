use janitor_core::environment::{data_dir, display_language, language_for, region};
use std::path::Path;

#[test]
fn data_dir_can_be_redirected() {
    // The only test that touches this variable.
    std::env::remove_var("JANITOR_DATA");
    assert!(data_dir().ends_with(r"AppData\Local\Janitor"));
    std::env::set_var("JANITOR_DATA", r"C:\Temp\probe");
    assert_eq!(data_dir(), Path::new(r"C:\Temp\probe"));
}

#[test]
fn language_follows_windows_and_falls_back_to_english() {
    for (display, language) in
        [("de-CH", "de"), ("en-US", "en"), ("fr-CH", "fr"), ("it-IT", "it"), ("IT", "it"), ("pt-PT", "en"), ("", "en")]
    {
        assert_eq!(language_for(display), language, "{display}");
    }
}

#[test]
fn windows_knows_its_language_and_region() {
    for text in [display_language(), region()] {
        assert!(text.len() >= 2 && text.is_ascii(), "{text}");
    }
}
