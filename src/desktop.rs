use serde::de::DeserializeOwned;
use tauri::{
    plugin::{PermissionState, PluginApi},
    AppHandle, Runtime,
};

use crate::NotificationsBuilder;

// Signature must match the iOS/Android `init` so the cfg-gated call sites in `lib.rs::init` compile uniformly.
#[allow(clippy::unnecessary_wraps)]
pub fn init<R: Runtime, C: DeserializeOwned>(
    app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> crate::Result<Notifications<R>> {
    Ok(Notifications(app.clone()))
}

/// Access to the notification APIs.
///
/// You can get an instance of this type via [`NotificationsExt`](crate::NotificationsExt)
pub struct Notifications<R: Runtime>(AppHandle<R>);

// `async` and `Result` mirror the mobile/macOS plugin API so callers can `.await` and `?` uniformly.
#[allow(
    clippy::unused_async,
    clippy::unused_async_trait_impl,
    clippy::unnecessary_wraps
)]
impl<R: Runtime> crate::NotificationsBuilder<R> {
    pub async fn show(self) -> crate::Result<()> {
        let mut notification =
            imp::Notification::new(self.app.config().identifier.clone()).id(self.data.id);

        if let Some(title) = self
            .data
            .title
            .or_else(|| self.app.config().product_name.clone())
        {
            notification = notification.title(title);
        }
        if let Some(body) = self.data.body {
            notification = notification.body(body);
        }
        if let Some(icon) = self.data.icon {
            notification = notification.icon(icon);
        }

        notification.show().await?;

        Ok(())
    }
}

// `async` mirrors the mobile/macOS plugin API so callers can `.await` uniformly.
#[allow(clippy::unused_async, clippy::unused_async_trait_impl)]
impl<R: Runtime> Notifications<R> {
    pub fn builder(&self) -> NotificationsBuilder<R> {
        NotificationsBuilder::new(self.0.clone())
    }

    pub async fn request_permission(&self) -> crate::Result<PermissionState> {
        Ok(PermissionState::Granted)
    }

    pub async fn register_for_push_notifications(&self) -> crate::Result<String> {
        Err(crate::Error::Io(std::io::Error::other(
            "Push notifications are not supported on desktop platforms",
        )))
    }

    pub fn unregister_for_push_notifications(&self) -> crate::Result<()> {
        Err(crate::Error::Io(std::io::Error::other(
            "Push notifications are not supported on desktop platforms",
        )))
    }

    pub async fn permission_state(&self) -> crate::Result<PermissionState> {
        Ok(PermissionState::Granted)
    }

    pub async fn permission_details(&self) -> crate::Result<crate::PermissionDetails> {
        Ok(crate::PermissionDetails::from_state(
            PermissionState::Granted,
        ))
    }

    pub async fn pending(&self) -> crate::Result<Vec<crate::PendingNotification>> {
        Err(crate::Error::Io(std::io::Error::other(
            "Pending notifications are not supported with notify-rust",
        )))
    }

    pub async fn active(&self) -> crate::Result<Vec<crate::ActiveNotification>> {
        Err(crate::Error::Io(std::io::Error::other(
            "Active notifications are not supported with notify-rust",
        )))
    }

    pub fn set_click_listener_active(&self, _active: bool) -> crate::Result<()> {
        Err(crate::Error::Io(std::io::Error::other(
            "Click listeners are not supported with notify-rust",
        )))
    }

    /// Linux only: closes the notifications shown under these ids, as
    /// far as they are still remembered (see `imp::shown`).
    #[cfg(all(unix, not(target_os = "macos")))]
    pub fn remove_active(&self, ids: Vec<i32>) -> crate::Result<()> {
        imp::shown::close(move |id| ids.contains(&id));
        Ok(())
    }

    #[cfg(not(all(unix, not(target_os = "macos"))))]
    pub fn remove_active(&self, _ids: Vec<i32>) -> crate::Result<()> {
        Err(crate::Error::Io(std::io::Error::other(
            "Removing active notifications is not supported with notify-rust",
        )))
    }

    pub fn remove_active_identifiers(
        &self,
        notifications: Vec<crate::models::NotificationIdentifier>,
    ) -> crate::Result<()> {
        self.remove_active(notifications.into_iter().map(|n| n.id).collect())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    pub fn remove_all_active(&self) -> crate::Result<()> {
        imp::shown::close(|_| true);
        Ok(())
    }

    #[cfg(not(all(unix, not(target_os = "macos"))))]
    pub fn remove_all_active(&self) -> crate::Result<()> {
        Err(crate::Error::Io(std::io::Error::other(
            "Removing active notifications is not supported with notify-rust",
        )))
    }

    pub fn cancel(&self, _notifications: Vec<i32>) -> crate::Result<()> {
        Err(crate::Error::Io(std::io::Error::other(
            "Canceling notifications is not supported with notify-rust",
        )))
    }

    pub fn cancel_all(&self) -> crate::Result<()> {
        Err(crate::Error::Io(std::io::Error::other(
            "Canceling notifications is not supported with notify-rust",
        )))
    }

    pub fn register_action_types(&self, _types: Vec<crate::ActionType>) -> crate::Result<()> {
        Err(crate::Error::Io(std::io::Error::other(
            "Action types are not supported with notify-rust",
        )))
    }

    pub fn create_channel(&self, _channel: crate::Channel) -> crate::Result<()> {
        Err(crate::Error::Io(std::io::Error::other(
            "Notification channels are not supported with notify-rust",
        )))
    }

    pub fn delete_channel(&self, _id: impl Into<String>) -> crate::Result<()> {
        Err(crate::Error::Io(std::io::Error::other(
            "Notification channels are not supported with notify-rust",
        )))
    }

    pub fn list_channels(&self) -> crate::Result<Vec<crate::Channel>> {
        Err(crate::Error::Io(std::io::Error::other(
            "Notification channels are not supported with notify-rust",
        )))
    }
}

mod imp {
    //! Types and functions related to desktop notifications.

    #[cfg(windows)]
    use std::path::MAIN_SEPARATOR as SEP;

    /// The desktop notification definition.
    ///
    /// Allows you to construct a Notification data and send it.
    #[allow(dead_code)]
    #[derive(Debug, Default)]
    pub struct Notification {
        /// The notification body.
        body: Option<String>,
        /// The notification title.
        title: Option<String>,
        /// The notification icon.
        icon: Option<String>,
        /// The notification identifier
        identifier: String,
        /// The id the caller addresses this notification by.
        id: i32,
    }

    /// The notifications shown lately, by the id the caller gave them, so
    /// that one can be replaced or closed again. The handle `show()`
    /// returns is what closes a notification (`CloseNotification` with
    /// the id the server gave it), and it knows that server id.
    ///
    /// Everything runs on one worker thread, in the order it was asked
    /// for, D-Bus calls included: a show and a removal of the same id can
    /// never overlap, and what was asked first happens first. The thread
    /// is a plain one, as the calls block (see `show()` below).
    #[cfg(all(unix, not(target_os = "macos")))]
    pub mod shown {
        use std::sync::mpsc::{channel, Sender};
        use std::sync::OnceLock;

        /// Each handle keeps its D-Bus connection open, so only so many
        /// are kept — more than are on screen at once. The oldest makes
        /// room by being closed: one that is no longer remembered could
        /// never be taken back.
        const REMEMBERED: usize = 16;

        struct Shown {
            id: i32,
            handle: notify_rust::NotificationHandle,
        }

        enum Job {
            Show {
                id: i32,
                notification: Box<notify_rust::Notification>,
                done: Sender<()>,
            },
            Close(Box<dyn Fn(i32) -> bool + Send>),
        }

        fn worker() -> &'static Sender<Job> {
            static WORKER: OnceLock<Sender<Job>> = OnceLock::new();
            WORKER.get_or_init(|| {
                let (jobs, queue) = channel::<Job>();
                std::thread::Builder::new()
                    .name("notifications".into())
                    .spawn(move || {
                        let mut shown: Vec<Shown> = Vec::new();
                        for job in queue {
                            match job {
                                Job::Show {
                                    id,
                                    notification,
                                    done,
                                } => {
                                    show_now(&mut shown, id, *notification);
                                    let _ = done.send(());
                                }
                                Job::Close(wanted) => {
                                    let (closing, kept): (Vec<_>, Vec<_>) =
                                        shown.drain(..).partition(|s| wanted(s.id));
                                    shown = kept;
                                    for s in closing {
                                        s.handle.close();
                                    }
                                }
                            }
                        }
                    })
                    .expect("failed to start the notification worker");
                jobs
            })
        }

        /// Shows the notification under `id`, in place of the one already
        /// on screen under that id.
        fn show_now(shown: &mut Vec<Shown>, id: i32, mut notification: notify_rust::Notification) {
            if let Some(on_screen) = shown.iter().find(|s| s.id == id) {
                notification.id(on_screen.handle.id());
            }
            let Ok(handle) = notification.show() else {
                return;
            };
            // The previous handle under this id is for the notification
            // this one replaced.
            shown.retain(|s| s.id != id);
            if shown.len() == REMEMBERED {
                shown.remove(0).handle.close();
            }
            shown.push(Shown { id, handle });
        }

        /// Queues the notification; the receiver fires once it is out.
        pub fn show(
            id: i32,
            notification: notify_rust::Notification,
        ) -> std::sync::mpsc::Receiver<()> {
            let (done, shown) = channel();
            let _ = worker().send(Job::Show {
                id,
                notification: Box::new(notification),
                done,
            });
            shown
        }

        /// Queues closing the remembered notifications `wanted` picks by id.
        pub fn close(wanted: impl Fn(i32) -> bool + Send + 'static) {
            let _ = worker().send(Job::Close(Box::new(wanted)));
        }
    }

    impl Notification {
        /// Initializes a instance of a Notification.
        pub fn new(identifier: impl Into<String>) -> Self {
            Self {
                identifier: identifier.into(),
                ..Default::default()
            }
        }

        /// Sets the id the caller addresses the notification by.
        #[must_use]
        pub const fn id(mut self, id: i32) -> Self {
            self.id = id;
            self
        }

        /// Sets the notification body.
        #[must_use]
        pub fn body(mut self, body: impl Into<String>) -> Self {
            self.body = Some(body.into());
            self
        }

        /// Sets the notification title.
        #[must_use]
        pub fn title(mut self, title: impl Into<String>) -> Self {
            self.title = Some(title.into());
            self
        }

        /// Sets the notification icon.
        #[must_use]
        pub fn icon(mut self, icon: impl Into<String>) -> Self {
            self.icon = Some(icon.into());
            self
        }

        /// Shows the notification.
        // `current_exe()?` returns Result on Windows; Result is kept for that branch.
        #[allow(clippy::unnecessary_wraps)]
        pub async fn show(self) -> crate::Result<()> {
            let mut notification = notify_rust::Notification::new();
            if let Some(body) = self.body {
                notification.body(&body);
            }
            if let Some(title) = self.title {
                notification.summary(&title);
            }
            if let Some(icon) = self.icon {
                notification.icon(&icon);
            } else {
                notification.auto_icon();
            }
            #[cfg(windows)]
            {
                let exe = tauri::utils::platform::current_exe()?;
                let exe_dir = exe.parent().expect("failed to get exe directory");
                let curr_dir = exe_dir.display().to_string();
                // set the notification's System.AppUserModel.ID only when running the installed app
                if !(curr_dir.ends_with(format!("{SEP}target{SEP}debug").as_str())
                    || curr_dir.ends_with(format!("{SEP}target{SEP}release").as_str()))
                {
                    notification.app_id(&self.identifier);
                }
            }
            #[cfg(target_os = "macos")]
            {
                let _ = notify_rust::set_application(if tauri::is_dev() {
                    "com.apple.Terminal"
                } else {
                    &self.identifier
                });
            }

            // `show()` is synchronous and, with zbus built on tokio (any
            // host crate that enables that feature, e.g. ashpd), blocks on
            // zbus' own runtime — which panics on a tokio worker thread.
            // So it runs off them: on the notification worker on Linux,
            // on the blocking pool elsewhere.
            // Awaited: when this returns the notification is out, so
            // removing it right away finds it.
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                // Queued here, in the caller's order; only the wait for
                // the worker goes to the blocking pool.
                let shown = shown::show(self.id, notification);
                let _ = tauri::async_runtime::spawn_blocking(move || shown.recv()).await;
            }
            #[cfg(not(all(unix, not(target_os = "macos"))))]
            let _ = tauri::async_runtime::spawn_blocking(move || {
                let _ = notification.show();
            })
            .await;

            Ok(())
        }
    }
}
