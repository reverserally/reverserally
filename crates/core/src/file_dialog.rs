//! Native file pickers yield to the window loop while the user chooses a file.
use bevy::{prelude::*, tasks::futures::check_ready, winit::WINIT_WINDOWS};
use std::{future::Future, path::PathBuf, pin::Pin, sync::Mutex};

type Answer = Pin<Box<dyn Future<Output = Option<rfd::FileHandle>> + Send>>;

#[derive(Default)]
pub enum FileDialog<A> {
    #[default]
    Idle,
    Queued(A, Kind, rfd::AsyncFileDialog),
    Showing(A, Mutex<Answer>),
}

pub enum Kind {
    Open,
    Save,
    Folder,
}

impl<A: Copy> FileDialog<A> {
    pub fn request(&mut self, action: A, kind: Kind, dialog: rfd::AsyncFileDialog) {
        if !self.busy() {
            *self = Self::Queued(action, kind, dialog);
        }
    }

    pub fn busy(&self) -> bool {
        !matches!(self, Self::Idle)
    }

    pub fn poll(&mut self, owner: Entity) -> Option<(A, PathBuf)> {
        if let Self::Queued(action, kind, dialog) = self {
            let dialog = WINIT_WINDOWS.with_borrow(|windows| {
                let window = windows.get_window(owner)?;
                Some(dialog.clone().set_parent(&**window))
            })?;
            // Create the future on the main thread. On macOS this opens a
            // sheet on the game's window without entering AppKit's runModal.
            let answer: Answer = match kind {
                Kind::Open => Box::pin(dialog.pick_file()),
                Kind::Save => Box::pin(dialog.save_file()),
                Kind::Folder => Box::pin(dialog.pick_folder()),
            };
            *self = Self::Showing(*action, Mutex::new(answer));
        }
        let Self::Showing(action, answer) = self else {
            return None;
        };
        let selected = check_ready(answer.get_mut().unwrap())?;
        let action = *action;
        *self = Self::Idle;
        selected.map(|file| (action, file.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{future::poll_fn, sync::mpsc, task::Poll};

    #[test]
    fn file_dialog_waits_across_updates_and_consumes_selection_or_cancel_once() {
        for selected in [None, Some(PathBuf::from("selected.track"))] {
            let (send, receive) = mpsc::channel();
            let mut dialog = FileDialog::Showing(
                7,
                Mutex::new(Box::pin(poll_fn(move |_| match receive.try_recv() {
                    Ok(path) => Poll::Ready(path),
                    Err(mpsc::TryRecvError::Empty) => Poll::Pending,
                    Err(mpsc::TryRecvError::Disconnected) => panic!("dropped dialog response"),
                }))),
            );
            assert_eq!(dialog.poll(Entity::PLACEHOLDER), None);
            dialog.request(9, Kind::Save, rfd::AsyncFileDialog::new());
            assert!(dialog.busy());
            assert_eq!(dialog.poll(Entity::PLACEHOLDER), None);

            let expected = selected.clone().map(|path| (7, path));
            send.send(selected.map(rfd::FileHandle::from)).unwrap();
            assert_eq!(dialog.poll(Entity::PLACEHOLDER), expected);
            assert!(!dialog.busy());
            assert_eq!(dialog.poll(Entity::PLACEHOLDER), None);
        }
    }
}
