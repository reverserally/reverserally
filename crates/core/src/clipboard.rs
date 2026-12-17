//! Desktop text clipboard.

#[cfg(target_os = "linux")]
thread_local! {
    // Under X11 and Wayland, clipboard data is served by the owning application.
    static OWNER: std::cell::RefCell<Option<arboard::Clipboard>> = const { std::cell::RefCell::new(None) };
}

pub fn get_text() -> anyhow::Result<String> {
    #[cfg(not(target_os = "android"))]
    return Ok(arboard::Clipboard::new()?.get_text()?);
    #[cfg(target_os = "android")]
    anyhow::bail!("Clipboard is unavailable in the Android race spike")
}

pub fn set_text(text: &str) -> anyhow::Result<()> {
    #[cfg(target_os = "linux")]
    return OWNER.with(|owner| {
        let mut owner = owner.borrow_mut();
        if owner.is_none() {
            *owner = Some(arboard::Clipboard::new()?);
        }
        Ok(owner.as_mut().unwrap().set_text(text)?)
    });
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    return Ok(arboard::Clipboard::new()?.set_text(text)?);
    #[cfg(target_os = "android")]
    {
        let _ = text;
        anyhow::bail!("Clipboard is unavailable in the Android race spike")
    }
}
