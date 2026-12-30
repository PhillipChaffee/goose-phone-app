//! Android supplies an Activity and app-private storage, but no Unix home directory.

use std::path::{Path, PathBuf};
use std::sync::{mpsc, OnceLock};
use std::time::Duration;

use dioxus::mobile::wry::prelude::{dispatch, jni::errors::Result as JniResult, JString};
use dioxus::prelude::*;

pub(super) fn launch() {
    if storage_dir().is_some() {
        dioxus::launch(crate::app::App);
    } else {
        dioxus::launch(storage_error);
    }
}

fn storage_error() -> Element {
    rsx! {
        document::Meta { name: "viewport", content: "width=device-width, initial-scale=1" }
        main {
            h1 { "Goose couldn’t open its storage" }
            p { "Check that your device has free space, then close and reopen Goose." }
        }
    }
}

/// The SDK and atomic cache writes must use the same directory, including
/// when Android recreates the Activity in an existing process.
pub(super) fn storage_dir() -> Option<&'static Path> {
    static DIRECTORY: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIRECTORY
        .get_or_init(|| {
            let directory = data_directory()?;
            std::fs::create_dir_all(&directory).ok()?;
            dioxus_sdk_storage::set_directory(directory.clone());
            Some(directory)
        })
        .as_deref()
}

fn data_directory() -> Option<PathBuf> {
    let name = env!("CARGO_PKG_NAME");
    // Preserve data on installations that supplied a home directory.
    if let Some(dirs) = directories::BaseDirs::new() {
        let previous = dirs.data_local_dir().join(name);
        if previous.is_absolute() && previous.try_exists().ok()? {
            return Some(previous);
        }
    }

    // Wry registers its Activity before Rust main, even before the WebView
    // exists. Ask its UI thread for storage excluded from Android backups.
    let (sender, receiver) = mpsc::sync_channel(1);
    dispatch(move |env, activity, _| {
        let path: JniResult<String> = env.with_local_frame(4, |env| {
            let directory = env
                .call_method(activity, "getNoBackupFilesDir", "()Ljava/io/File;", &[])?
                .l()?;
            let path = env
                .call_method(directory, "getAbsolutePath", "()Ljava/lang/String;", &[])?
                .l()?;
            let path = JString::from(path);
            let value = env.get_string(&path)?;
            Ok(value.into())
        });
        if path.is_err() {
            // A pending Java exception would also prevent showing the error.
            let _ = env.exception_clear();
        }
        let _ = sender.send(path.ok());
    });
    let path = PathBuf::from(receiver.recv_timeout(Duration::from_secs(30)).ok()??);
    path.is_absolute().then(|| path.join(name))
}
