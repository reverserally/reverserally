//! JNI calls into the APK's NativeActivity subclass. No Java callbacks enter Bevy.
use anyhow::{Context, Result};
use jni::{
    JNIEnv, JavaVM,
    objects::{JObject, JString},
};

fn activity<T>(work: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> Result<T>) -> Result<T> {
    let app = bevy::android::ANDROID_APP
        .get()
        .context("Missing Android activity")?;
    // SAFETY: android-activity owns the VM and global activity reference for the
    // lifetime of this call. Never delete or retain that borrowed global ref.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }?;
    let mut env = vm.attach_current_thread()?;
    env.with_local_frame(16, |env| {
        let object = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
        let result = work(env, &object);
        if env.exception_check()? {
            env.exception_clear()?;
        }
        result
    })
}

pub fn begin() -> Result<()> {
    activity(|env, object| {
        env.call_method(object, "beginAssetImport", "()V", &[])?;
        Ok(())
    })
    .context("Open Android Files picker")
}

pub fn poll() -> Result<Option<String>> {
    activity(|env, object| {
        let value = env
            .call_method(object, "takeAssetImport", "()Ljava/lang/String;", &[])?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        Ok(Some(env.get_string(&JString::from(value))?.into()))
    })
    .context("Read Android Files selection")
}

pub fn finish() -> Result<()> {
    activity(|env, object| {
        env.call_method(object, "finishAssetImport", "()V", &[])?;
        Ok(())
    })
    .context("Clear private document copies")
}

pub fn begin_text(title: &str, value: &str, limit: i32, numeric: bool) -> Result<()> {
    activity(|env, object| {
        let title = env.new_string(title)?;
        let value = env.new_string(value)?;
        env.call_method(
            object,
            "beginTextEdit",
            "(Ljava/lang/String;Ljava/lang/String;IZ)V",
            &[
                (&title).into(),
                (&value).into(),
                limit.into(),
                numeric.into(),
            ],
        )?;
        Ok(())
    })
}

pub fn poll_text() -> Result<Option<Option<String>>> {
    activity(|env, object| {
        let value = env
            .call_method(object, "takeTextEdit", "()Ljava/lang/String;", &[])?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        let text: String = env.get_string(&JString::from(value))?.into();
        let value: serde_json::Value = serde_json::from_str(&text)?;
        Ok(Some(value["value"].as_str().map(str::to_owned)))
    })
}

#[cfg(feature = "ai-profile")]
pub fn external_files_dir() -> Result<Option<std::path::PathBuf>> {
    activity(|env, object| {
        let value = env
            .call_method(object, "externalFilesDir", "()Ljava/lang/String;", &[])?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        let text: String = env.get_string(&JString::from(value))?.into();
        Ok(Some(std::path::PathBuf::from(text)))
    })
    .context("Read Android external files directory")
}

#[cfg(feature = "ai-profile")]
pub fn launch_args_json() -> Result<Option<String>> {
    activity(|env, object| {
        let value = env
            .call_method(object, "launchArgsJson", "()Ljava/lang/String;", &[])?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        Ok(Some(env.get_string(&JString::from(value))?.into()))
    })
    .context("Read Android launch args extra")
}
