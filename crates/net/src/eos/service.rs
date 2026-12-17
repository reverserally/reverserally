//! Main-thread SDK ownership. The codec worker exchanges only bounded datagrams.
use super::{Invitation, InvitationFile, Options, Status};
use crate::eos_sdk::SessionClient;
use anyhow::{Result, ensure};
use std::{
    cell::{Cell, RefCell},
    marker::PhantomData,
    rc::Rc,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, SyncSender, TrySendError},
    },
    thread::{self, ThreadId},
    time::{Duration, Instant},
};

static OWNER: OnceLock<ThreadId> = OnceLock::new();
static REQUEST: Mutex<Option<Request>> = Mutex::new(None);
thread_local! {
    static ACTIVE: RefCell<Option<Active>> = const { RefCell::new(None) };
    static EXTERNAL_EVENT_LOOPS: Cell<usize> = const { Cell::new(0) };
    static WINDOW: Cell<WindowContext> = const { Cell::new(WindowContext { focused:None, minimized:None, racing:false }) };
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct WindowContext {
    pub focused: Option<bool>,
    pub minimized: Option<bool>,
    pub racing: bool,
}
/// Last state observed by the graphical loop; a stall delays observations too.
pub fn set_window_context(context: WindowContext) {
    WINDOW.with(|value| value.set(context));
}

/// Keeps native event processing with the caller's graphical event loop.
/// SDK ticking remains on the main thread; this guard must stay on that thread.
pub struct ExternalEventLoop(PhantomData<Rc<()>>);

/// Hold for the lifetime of a graphical app, including loading and shutdown.
pub fn enter_external_event_loop() -> ExternalEventLoop {
    EXTERNAL_EVENT_LOOPS.with(|count| count.set(count.get() + 1));
    ExternalEventLoop(PhantomData)
}
impl Drop for ExternalEventLoop {
    fn drop(&mut self) {
        EXTERNAL_EVENT_LOOPS.with(|count| count.set(count.get() - 1));
    }
}

pub(super) fn pump_native_events_if_needed(pump: impl FnOnce()) {
    if EXTERNAL_EVENT_LOOPS.with(|count| count.get() == 0) {
        pump();
    }
}

/// Create in the executable's main function and drop before process exit.
pub struct MainThread(PhantomData<Rc<()>>);
pub fn initialize_main_thread() -> MainThread {
    let owner = OWNER.get_or_init(|| thread::current().id());
    assert_eq!(*owner, thread::current().id());
    MainThread(PhantomData)
}
impl Drop for MainThread {
    fn drop(&mut self) {
        super::discovery::shutdown();
        super::lobby::shutdown();
        REQUEST.lock().unwrap().take();
        ACTIVE.with(|active| {
            active.borrow_mut().take();
        });
        crate::eos_sdk::shutdown_runtime();
    }
}

pub(crate) struct Request {
    pub options: Options,
    pub outgoing: Receiver<Vec<u8>>,
    pub incoming: SyncSender<(u8, Vec<u8>)>,
    pub stop: Arc<AtomicBool>,
    pub status: Arc<Mutex<Status>>,
    pub failure: Arc<Mutex<Option<String>>>,
}
impl Drop for Request {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
pub(crate) fn request(request: Request) -> Result<()> {
    ensure!(
        OWNER.get().is_some(),
        "EOS main-thread runtime is not initialized"
    );
    let mut pending = REQUEST.lock().unwrap();
    ensure!(pending.is_none(), "Another EOS session is starting");
    *pending = Some(request);
    Ok(())
}

/// Graphical callers must keep ticking while connecting, serving discovery,
/// browsing or draining a lobby, even without members or window focus.
/// Like SDK ticking, query this on the main thread.
pub fn needs_updates() -> bool {
    ACTIVE.with(|slot| slot.borrow().is_some())
        || REQUEST.lock().unwrap().is_some()
        || super::lobby::active()
        || super::discovery::active()
}

pub fn tick_main_thread() {
    if OWNER.get() != Some(&thread::current().id()) {
        return;
    }
    crate::eos_sdk::tick_idle();
    super::discovery::tick();
    super::lobby::tick();
    ACTIVE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none()
            && let Some(request) = REQUEST.lock().unwrap().take()
        {
            if request.stop.load(Ordering::Relaxed) {
                return;
            }
            let failure = request.failure.clone();
            let stop = request.stop.clone();
            match Active::open(request) {
                Ok(active) => *slot = Some(active),
                Err(error) => {
                    *failure.lock().unwrap() = Some(format!("{error:#}"));
                    stop.store(true, Ordering::Relaxed);
                    return;
                }
            }
        }
        if let Some(active) = slot.as_mut() {
            match active.tick() {
                Ok(false) => {}
                Ok(true) => {
                    slot.take();
                }
                Err(error) => {
                    active.attempt.outcome = failure_outcome(
                        active.request.status.lock().unwrap().race_completed,
                        &active.client.diagnostics(),
                    );
                    active.client.diagnostic_failure();
                    *active.request.failure.lock().unwrap() = Some(format!("{error:#}"));
                    active.request.stop.store(true, Ordering::Relaxed);
                    slot.take();
                }
            }
        }
    });
    if ACTIVE.with(|slot| slot.borrow().is_some())
        || super::lobby::active()
        || super::discovery::active()
    {
        // CLI/headless callers need native events for EOS authentication. A
        // graphical app already dispatches them and must never nest its loop.
        // Release the Active borrow before dispatching any native callbacks.
        pump_native_events_if_needed(crate::eos_sdk::pump_events);
    }
}

fn failure_outcome(completed: bool, diagnostics: &crate::eos_sdk::Diagnostics) -> &'static str {
    if completed
        && diagnostics.close_reason_code
            == Some(eos_sys::EOS_EConnectionClosedReason_EOS_CCR_ClosedByPeer)
        && diagnostics.incoming_queue_full_events == 0
    {
        "completed"
    } else {
        "failed"
    }
}

struct Active {
    attempt: super::attempt::Attempt,
    context: Option<(bool, WindowContext, &'static str)>,
    client: SessionClient,
    request: Request,
    socket: String,
    started: Instant,
    announced: bool,
    connecting: Option<Instant>,
    draining: Option<Instant>,
    sending: Option<Vec<u8>>,
    received: Option<(u8, Vec<u8>)>,
    invitation_file: Option<InvitationFile>,
}
impl Active {
    fn open(request: Request) -> Result<Self> {
        let options = &request.options;
        let (mut attempt, events) = super::attempt::Attempt::create(
            &options.diagnostics_root,
            options.invitation.is_none(),
        )?;
        let socket = options
            .invitation
            .as_ref()
            .map(|i| Ok(i.socket.clone()))
            .unwrap_or_else(Invitation::socket)?;
        let mut client = SessionClient::open_socket(
            &options.library,
            options.read_config()?,
            &options.cache,
            false, // Try direct connectivity first; relay remains available as fallback.
            &socket,
            options.invitation.is_none(),
        )?;
        client.retain_timeline(events);
        attempt.enable_p2p_log(&mut client, options.p2p_log)?;
        attempt.outcome = "stopped";
        Ok(Self {
            attempt,
            context: None,
            client,
            request,
            socket,
            started: Instant::now(),
            announced: false,
            connecting: None,
            draining: None,
            sending: None,
            received: None,
            invitation_file: None,
        })
    }
    fn tick(&mut self) -> Result<bool> {
        let context = (
            EXTERNAL_EVENT_LOOPS.with(|count| count.get() != 0),
            WINDOW.with(Cell::get),
            self.client.phase(),
        );
        if self.context != Some(context) {
            self.client.diagnostic_context(
                context.0,
                context.1.focused,
                context.1.minimized,
                context.1.racing,
            );
            self.context = Some(context);
        }
        if self.request.stop.load(Ordering::Relaxed) {
            let since = self.draining.get_or_insert_with(Instant::now);
            if !self.client.has_peer() || since.elapsed() >= Duration::from_secs(2) {
                return Ok(true);
            }
        }
        self.client.tick()?;
        if !self.announced
            && let Some(id) = self.client.local_id()?
        {
            self.announced = true;
            if let Some(invitation) = &self.request.options.invitation {
                self.client.set_peer(&invitation.host)?;
            } else {
                let invitation = Invitation {
                    lobby: None,
                    host: id,
                    socket: self.socket.clone(),
                }
                .encode();
                if let Some(path) = &self.request.options.invite_out {
                    self.invitation_file =
                        Some(InvitationFile::create(path.clone(), invitation.clone())?);
                }
                eprintln!("EOS host ready. Private invitation: {invitation}");
                self.request.status.lock().unwrap().invitation = Some(invitation);
            }
        }
        if !self.announced {
            ensure!(
                self.started.elapsed() < Duration::from_secs(60),
                "EOS login timed out"
            );
        }
        if self.client.has_peer() {
            self.invitation_file.take();
            if self.client.network().is_none() {
                ensure!(
                    self.connecting.get_or_insert_with(Instant::now).elapsed()
                        < Duration::from_secs(60),
                    "EOS connection timed out"
                );
            } else {
                self.connecting = None;
            }
        } else {
            ensure!(
                self.started.elapsed().as_millis()
                    < crate::lan::private::INVITE_LIFETIME_MS as u128,
                "EOS invitation expired; host again"
            );
        }
        if self.client.network().is_some() {
            for _ in 0..256 {
                if self.sending.is_none() {
                    self.sending = self.request.outgoing.try_recv().ok();
                }
                let Some(bytes) = &self.sending else {
                    break;
                };
                if !self.client.send(0, bytes)? {
                    break;
                }
                self.sending = None;
            }
            for _ in 0..256 {
                if self.received.is_none() {
                    self.received = self.client.receive()?;
                }
                let Some(packet) = self.received.take() else {
                    break;
                };
                match self.request.incoming.try_send(packet) {
                    Ok(()) => {}
                    Err(TrySendError::Full(packet)) => {
                        self.received = Some(packet);
                        break;
                    }
                    Err(_) if self.draining.is_some() => break,
                    Err(_) => anyhow::bail!("EOS codec worker stopped receiving"),
                }
            }
        }
        self.request.status.lock().unwrap().diagnostics = self.client.diagnostics();
        Ok(false)
    }
}
impl Drop for Active {
    fn drop(&mut self) {
        if self.attempt.outcome == "stopped" && self.request.status.lock().unwrap().race_completed {
            self.attempt.outcome = "completed";
        }
        let diagnostics = self.client.diagnostics();
        self.attempt.diagnostics = Some(diagnostics.clone());
        self.request.status.lock().unwrap().diagnostics = diagnostics;
        self.request.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peer_close_is_success_only_after_results_and_without_queue_loss() {
        use crate::eos_sdk::Diagnostics;
        use eos_sys::{
            EOS_EConnectionClosedReason_EOS_CCR_ClosedByPeer,
            EOS_EConnectionClosedReason_EOS_CCR_TimedOut,
        };
        let mut d = Diagnostics {
            close_reason_code: Some(EOS_EConnectionClosedReason_EOS_CCR_ClosedByPeer),
            ..Default::default()
        };
        assert_eq!(failure_outcome(false, &d), "failed");
        assert_eq!(failure_outcome(true, &d), "completed");
        d.incoming_queue_full_events = 1;
        assert_eq!(failure_outcome(true, &d), "failed");
        d.incoming_queue_full_events = 0;
        d.close_reason_code = Some(EOS_EConnectionClosedReason_EOS_CCR_TimedOut);
        assert_eq!(failure_outcome(true, &d), "failed");
        assert_eq!(failure_outcome(true, &Diagnostics::default()), "failed");
    }

    #[test]
    fn graphical_loop_ownership_suppresses_native_pumping_until_all_apps_drop() {
        let calls = Cell::new(0);
        let pump = || calls.set(calls.get() + 1);
        pump_native_events_if_needed(pump);
        assert_eq!(calls.get(), 1, "CLI sessions must dispatch native events");

        let first_app = enter_external_event_loop();
        let second_app = enter_external_event_loop();
        pump_native_events_if_needed(pump);
        assert_eq!(
            calls.get(),
            1,
            "graphical updates must not re-enter the loop"
        );
        drop(first_app);
        pump_native_events_if_needed(pump);
        assert_eq!(calls.get(), 1, "another graphical app still owns events");
        drop(second_app);
        pump_native_events_if_needed(pump);
        assert_eq!(calls.get(), 2, "headless cleanup must regain native events");
    }

    #[test]
    fn graphical_loop_ownership_is_released_after_failed_app_startup() {
        let result = std::panic::catch_unwind(|| {
            let _app = enter_external_event_loop();
            panic!("graphical startup failed");
        });
        assert!(result.is_err());
        let pumped = Cell::new(false);
        pump_native_events_if_needed(|| pumped.set(true));
        assert!(
            pumped.get(),
            "failed startup must not disable later CLI login"
        );
    }
}
