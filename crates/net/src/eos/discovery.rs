//! Bounded public lobby discovery. Advertisements never authorize race control.
use super::{Invitation, Options, roster::Setup};
use anyhow::{Result, ensure};
use std::{
    cell::RefCell,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub const LIMIT: u32 = 20;
pub const REFRESH: Duration = Duration::from_secs(5);
pub const BUCKET: &str = "ReverseRallyPublic1";

#[derive(Clone, Debug)]
pub struct Selection {
    pub ping_socket: Option<String>,
    pub ping: super::discovery_ping::Status,
    pub invitation: Invitation,
    pub setup: Setup,
    pub members: u32,
    pub available: u32,
}
impl Selection {
    pub fn name(&self) -> String {
        let driver = &self.setup.drivers[0];
        format!(
            "{}'s race",
            driver
                .profile
                .as_ref()
                .map_or(driver.name.as_str(), |p| p.name.as_str())
        )
    }
    pub fn open_slots(&self) -> usize {
        let unassigned = self
            .setup
            .drivers
            .iter()
            .skip(1)
            .filter(|d| d.member.is_none())
            .count();
        let capacity = self.setup.drivers.len().min(crate::lan::MEMBER_LIMIT);
        unassigned
            .min(capacity.saturating_sub(self.members as usize))
            .min(self.available as usize)
    }
    pub fn unavailable(&self, build: &str) -> Option<&'static str> {
        if self.setup.build != build {
            Some("Different game build")
        } else if self.setup.editing {
            Some("Host is editing setup")
        } else if self.setup.starting {
            (self.available == 0 || self.members as usize >= crate::lan::MEMBER_LIMIT)
                .then_some("Lobby is full")
        } else if self.open_slots() == 0 {
            Some("Lobby is full")
        } else {
            None
        }
    }
    pub fn validate_join(&self, current: &Setup, members: &[String]) -> Result<()> {
        ensure!(
            !current.editing,
            "Host is editing setup. Refresh public races and try again."
        );
        let mut expected = self.setup.clone();
        let mut actual = current.clone();
        for s in [&mut expected, &mut actual] {
            s.revision = 1;
            s.starting = false;
            s.reconnecting.clear();
            for d in &mut s.drivers {
                d.member = None;
                d.profile = None;
            }
        }
        ensure!(
            expected == actual,
            "Race setup changed. Refresh public races and review it again."
        );
        let capacity = if current.starting {
            crate::lan::MEMBER_LIMIT
        } else {
            current.drivers.len().min(crate::lan::MEMBER_LIMIT)
        };
        let reserved = current
            .drivers
            .iter()
            .skip(1)
            .filter_map(|d| d.member.as_ref())
            .filter(|id| current.starting && current.reconnecting.contains(id))
            .filter(|id| !members.contains(id))
            .count();
        ensure!(
            members.len() + reserved <= capacity,
            "Race is now full or places are reserved. Refresh public races and choose another lobby."
        );
        Ok(())
    }
}

#[derive(Clone, Default)]
pub struct View {
    pub results: Vec<Selection>,
    pub complete: bool,
    pub probing: bool,
    pub error: Option<String>,
}
struct Request {
    options: Options,
    view: Arc<Mutex<View>>,
    stop: Arc<AtomicBool>,
}
static REQUEST: Mutex<Option<Request>> = Mutex::new(None);
thread_local! { static ACTIVE: RefCell<Option<Active>> = const { RefCell::new(None) }; }
pub struct Browser {
    pub view: Arc<Mutex<View>>,
    stop: Arc<AtomicBool>,
}
impl Browser {
    pub fn open(options: Options) -> Result<Self> {
        let mut pending = REQUEST.lock().unwrap();
        ensure!(pending.is_none(), "A public search is already starting");
        let view = Arc::new(Mutex::new(View::default()));
        let stop = Arc::new(AtomicBool::new(false));
        *pending = Some(Request {
            options,
            view: view.clone(),
            stop: stop.clone(),
        });
        Ok(Self { view, stop })
    }
}
impl Drop for Browser {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
struct Active {
    search: crate::eos_sdk::discovery::Search,
    request: Request,
    started: Instant,
}
pub(crate) fn active() -> bool {
    ACTIVE.with(|a| a.borrow().is_some())
        || REQUEST
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|r| !r.stop.load(Ordering::Relaxed))
}
pub(crate) fn tick() {
    ACTIVE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot
            .as_ref()
            .is_some_and(|a| a.request.stop.load(Ordering::Relaxed))
        {
            slot.take();
        }
        if slot.is_none()
            && let Some(request) = REQUEST.lock().unwrap().take()
        {
            if request.stop.load(Ordering::Relaxed) {
                return;
            }
            match crate::eos_sdk::discovery::Search::open(&request.options) {
                Ok(search) => {
                    *slot = Some(Active {
                        search,
                        request,
                        started: Instant::now(),
                    })
                }
                Err(error) => {
                    let mut view = request.view.lock().unwrap();
                    view.complete = true;
                    view.error = Some(format!("Public search unavailable: {error:#}"));
                }
            }
        }
        let Some(a) = slot.as_mut() else {
            return;
        };
        let result = if a.started.elapsed() > Duration::from_secs(60) {
            Err(anyhow::anyhow!(
                "Public search timed out. Check your connection and retry."
            ))
        } else {
            a.search.tick()
        };
        match result {
            Ok(None) => {}
            result => {
                let mut view = a.request.view.lock().unwrap();
                view.complete = true;
                match result {
                    Ok(Some(results)) => {
                        view.results = results;
                        view.probing = !a.search.finished();
                    }
                    Err(e) => {
                        view.error = Some(format!("{e:#}"));
                        view.probing = false;
                        for row in &mut view.results {
                            if row.ping == super::discovery_ping::Status::Measuring {
                                row.ping = super::discovery_ping::Status::Unavailable;
                            }
                        }
                    }
                    _ => unreachable!(),
                }
                let finished = view.error.is_some() || !view.probing;
                drop(view);
                if finished {
                    slot.take();
                }
            }
        }
    });
}
pub(crate) fn shutdown() {
    REQUEST.lock().unwrap().take();
    ACTIVE.with(|a| {
        a.borrow_mut().take();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eos::roster::Driver;
    fn selection() -> Selection {
        Selection {
            ping_socket: None,
            ping: Default::default(),
            invitation: Invitation {
                lobby: Some("lobby".into()),
                host: "1".repeat(32),
                socket: "a".repeat(32),
            },
            members: 1,
            available: 3,
            setup: Setup {
                version: 4,
                revision: 1,
                build: "build".into(),
                track: "Track".into(),
                rules: "3 laps".into(),
                assets: ["tracks", "car-packs"]
                    .map(|kind| crate::lan::Asset {
                        kind: kind.into(),
                        name: kind.into(),
                        sha256: "a".repeat(64),
                        reversed: false,
                    })
                    .into(),
                cars: vec![crate::eos::roster::Car {
                    name: "Car".into(),
                    index: 0,
                    sha256: "b".repeat(64),
                }],
                drivers: (0..4)
                    .map(|i| Driver {
                        id: format!("driver-{i}"),
                        name: format!("Driver {i}"),
                        car: "Car".into(),
                        profile: None,
                        car_index: 0,
                        primary_color: [255, 110, 26],
                        secondary_color: [230, 235, 240],
                        helmet_color: None,
                        member: (i == 0).then(|| "1".repeat(32)),
                    })
                    .collect(),
                starting: false,
                editing: false,
                reconnecting: Vec::new(),
                series: None,
            },
        }
    }
    #[test]
    fn browser_counts_every_unassigned_driver_within_eos_capacity() {
        let mut row = selection();
        row.setup.validate().unwrap();
        assert_eq!(row.open_slots(), 3);
        assert_eq!(row.unavailable("old-build"), Some("Different game build"));
        row.setup.drivers[1].member = Some("2".repeat(32));
        row.members = 2;
        assert_eq!(row.open_slots(), 2);
        row.members = 4;
        assert_eq!(row.open_slots(), 0);
        assert_eq!(row.unavailable("build"), Some("Lobby is full"));
        row.setup.starting = true;
        row.members = 3;
        assert_eq!(row.unavailable("build"), None);
        row.available = 0;
        assert_eq!(row.unavailable("build"), Some("Lobby is full"));
        row.setup.starting = false;
        row.setup.editing = true;
        assert_eq!(row.unavailable("build"), Some("Host is editing setup"));
    }
    #[test]
    fn a_full_grid_offers_only_the_guest_places() {
        let mut row = selection();
        let driver = row.setup.drivers[1].clone();
        row.setup
            .drivers
            .extend((4..crate::lan::CAR_LIMIT).map(|i| Driver {
                id: format!("driver-{i}"),
                name: format!("Driver {i}"),
                ..driver.clone()
            }));
        row.setup.validate().unwrap();
        assert_eq!(row.open_slots(), crate::lan::GUEST_LIMIT);
        row.members = crate::lan::MEMBER_LIMIT as u32;
        assert_eq!(row.open_slots(), 0);
        assert_eq!(row.unavailable("build"), Some("Lobby is full"));
        let members: Vec<_> = (1..=crate::lan::MEMBER_LIMIT + 1)
            .map(|n| n.to_string().repeat(32))
            .collect();
        let current = row.setup.clone();
        row.validate_join(&current, &members[..crate::lan::MEMBER_LIMIT])
            .unwrap();
        assert!(row.validate_join(&current, &members).is_err());
        let mut current = current;
        current.drivers.push(Driver {
            id: "one-too-many".into(),
            ..driver
        });
        assert!(current.validate().is_err());
    }
    #[test]
    fn stale_join_rechecks_setup_capacity_without_rejecting_assignment_revision() {
        let row = selection();
        let members = vec!["1".repeat(32), "2".repeat(32)];
        let mut current = row.setup.clone();
        current.assign_members(&members[0], &members);
        current.revision += 1;
        row.validate_join(&current, &members).unwrap();
        for mutate in [
            (|s: &mut Setup| s.editing = true) as fn(&mut Setup),
            |s| s.build.push('x'),
            |s| s.rules.push('x'),
            |s| s.assets[0].sha256 = "b".repeat(64),
            |s| s.drivers[1].car.push_str("changed"),
        ] {
            let mut changed = current.clone();
            mutate(&mut changed);
            assert!(row.validate_join(&changed, &members).is_err());
        }
        let full = vec![
            "1".repeat(32),
            "2".repeat(32),
            "3".repeat(32),
            "4".repeat(32),
            "5".repeat(32),
        ];
        assert!(row.validate_join(&current, &full).is_err());
        current.drivers[2].member = Some("5".repeat(32));
        row.validate_join(&current, &full[..4]).unwrap();
    }
    #[test]
    fn racing_browser_admission_allows_rejoin_and_spectating_but_preserves_reserved_capacity() {
        let row = selection();
        let mut current = row.setup.clone();
        current.starting = true;
        let members = vec!["1".repeat(32), "2".repeat(32)];
        // The race can start after discovery; unchanged content remains valid.
        row.validate_join(&current, &members).unwrap();
        current.drivers[1].member = Some("2".repeat(32));
        current.reconnecting = vec!["2".repeat(32)];
        row.validate_join(&current, &members).unwrap();
        let strangers = vec![
            "1".repeat(32),
            "3".repeat(32),
            "4".repeat(32),
            "5".repeat(32),
        ];
        assert!(row.validate_join(&current, &strangers).is_err());
        current.reconnecting.clear();
        row.validate_join(&current, &strangers).unwrap();
        current.assets[0].sha256 = "b".repeat(64);
        assert!(row.validate_join(&current, &members).is_err());
    }
    #[test]
    fn cancelling_queued_search_never_opens_sdk_or_publishes_results() {
        let options = Options {
            public_lobby: false,
            discovery: None,
            diagnostics_root: "unused".into(),
            library: "missing".into(),
            config: Some("missing".into()),
            cache: "unused".into(),
            p2p_log: false,
            invitation: None,
            invite_out: None,
        };
        let browser = Browser::open(options).unwrap();
        let view = browser.view.clone();
        drop(browser);
        tick();
        assert!(!active());
        assert!(!view.lock().unwrap().complete);
        assert!(REQUEST.lock().unwrap().is_none());
    }
}
