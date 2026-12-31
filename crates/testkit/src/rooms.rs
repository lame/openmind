//! A service with live rooms, for tests.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use async_trait::async_trait;
use openmind_core::cloud::CloudAccess;
use openmind_core::online::Stay;
use openmind_core::secret::Secret;
use openmind_ports::rooms::{Entrant, NewRoom, RoomAt, RoomHost, RoomHosts, Stays};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step, Written};

#[derive(Debug, Default)]
pub struct House {
    pub rooms: RefCell<Vec<NewRoom>>,
    /// Everyone who got a pass, with the room.
    pub admitted: RefCell<Vec<(String, Entrant)>>,
    pub closed: RefCell<Vec<String>>,
    pub stays: RefCell<Stays>,
    /// How many times `forget` still finds someone.
    pub to_forget: Cell<u32>,
    /// Why nothing can be asked of it.
    pub fault: Cell<Option<FaultKind>>,
}

#[derive(Clone, Debug, Default)]
pub struct LiveHouse(pub Rc<House>);

impl LiveHouse {
    fn check(&self) -> Result<(), ServiceFault> {
        let fault = |kind| ServiceFault {
            service: Service::RealtimeKit,
            step: Step("realtime.test"),
            kind,
            status: None,
            code: None,
            retry_after: None,
        };
        self.0.fault.get().map_or(Ok(()), |kind| Err(fault(kind)))
    }

    fn write<T>(&self, act: impl FnOnce() -> T) -> Written<T> {
        match self.check() {
            Ok(()) => Written::Done(act()),
            Err(fault) => Written::Not(fault),
        }
    }

    pub fn was_there(&self, id: &str, stay: Stay) {
        let mut stays = self.0.stays.borrow_mut();
        stays.entry(id.to_owned()).or_default().push(stay);
    }
}

impl RoomHosts for LiveHouse {
    fn open(&self, _access: CloudAccess) -> Rc<dyn RoomHost> {
        Rc::new(self.clone())
    }
}

#[async_trait(?Send)]
impl RoomHost for LiveHouse {
    async fn prepare(&self, company: &str) -> Written<String> {
        self.write(|| format!("place-{company}"))
    }

    async fn make_room(&self, _place: &str, room: &NewRoom) -> Written<String> {
        self.write(|| {
            let mut rooms = self.0.rooms.borrow_mut();
            rooms.push(room.clone());
            format!("room{}", rooms.len())
        })
    }

    async fn admit(&self, room: RoomAt<'_>, who: &Entrant) -> Written<Secret> {
        self.write(|| {
            let entry = (room.room.to_owned(), who.clone());
            self.0.admitted.borrow_mut().push(entry);
            Secret::new(format!("pass-{}", who.id))
        })
    }

    async fn close(&self, room: RoomAt<'_>) -> Written<()> {
        self.write(|| self.0.closed.borrow_mut().push(room.room.to_owned()))
    }

    async fn stays(&self, _room: RoomAt<'_>) -> Result<Stays, ServiceFault> {
        self.check().map(|()| self.0.stays.borrow().clone())
    }

    async fn forget(&self, _room: RoomAt<'_>) -> Written<bool> {
        self.write(|| {
            let left = self.0.to_forget.get();
            self.0.to_forget.set(left.saturating_sub(1));
            left == 0
        })
    }
}
