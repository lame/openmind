//! A service that keeps videos, for tests.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_core::cloud::CloudAccess;
use openmind_core::secret::Secret;
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step, Written};
use openmind_ports::videos::{
    HostedState, HostedVideo, NewUpload, UploadPlace, VideoHost, VideoHosts,
};

pub const PLAYER: &str = "customer-a1.cloudflarestream.com";

#[derive(Debug, Default)]
pub struct Shelf {
    pub videos: RefCell<Vec<HostedVideo>>,
    pub minutes_left: Cell<Option<u64>>,
    /// Why nothing can be asked of it.
    pub closed: Cell<Option<FaultKind>>,
    /// Those that someone got a pass for.
    pub passes: RefCell<Vec<(String, Timestamp)>>,
}

#[derive(Clone, Debug, Default)]
pub struct VideoShelf(pub Rc<Shelf>);

pub fn video_fault(kind: FaultKind) -> ServiceFault {
    ServiceFault {
        service: Service::CloudflareStream,
        step: Step("stream.look"),
        kind,
        status: None,
        code: None,
        retry_after: None,
    }
}

impl VideoShelf {
    fn check(&self) -> Result<(), ServiceFault> {
        self.0
            .closed
            .get()
            .map_or(Ok(()), |kind| Err(video_fault(kind)))
    }

    /// The service has got further with one.
    pub fn move_to(&self, host_ref: &str, state: HostedState) {
        let mut videos = self.0.videos.borrow_mut();
        let Some(video) = videos.iter_mut().find(|one| one.host_ref == host_ref) else {
            return;
        };
        video.state = state;
        video.player = Some(PLAYER.to_owned());
        if state == HostedState::Ready {
            video.percent = 100;
            video.seconds = Some(1_800);
        }
    }
}

impl VideoHosts for VideoShelf {
    fn open(&self, _access: CloudAccess) -> Rc<dyn VideoHost> {
        Rc::new(self.clone())
    }
}

#[async_trait(?Send)]
impl VideoHost for VideoShelf {
    async fn minutes_left(&self) -> Result<Option<u64>, ServiceFault> {
        self.check().map(|()| self.0.minutes_left.get())
    }

    async fn make_place(&self, upload: &NewUpload) -> Written<UploadPlace> {
        if let Err(fault) = self.check() {
            return Written::Not(fault);
        }
        let mut videos = self.0.videos.borrow_mut();
        let host_ref = format!("v{}", videos.len().saturating_add(1));
        videos.push(HostedVideo {
            host_ref: host_ref.clone(),
            state: HostedState::Waiting,
            percent: 0,
            seconds: None,
            is_locked: true,
            player: None,
            name: upload.name.clone(),
            company: Some(upload.company.clone()),
            created_at: Timestamp::UNIX_EPOCH,
        });
        let address = Secret::new(format!("https://upload.cloudflarestream.com/{host_ref}"));
        Written::Done(UploadPlace { host_ref, address })
    }

    async fn all(&self) -> Result<Vec<HostedVideo>, ServiceFault> {
        self.check().map(|()| self.0.videos.borrow().clone())
    }

    async fn look(&self, host_ref: &str) -> Result<HostedVideo, ServiceFault> {
        self.check()?;
        let videos = self.0.videos.borrow();
        let found = videos.iter().find(|one| one.host_ref == host_ref).cloned();
        found.ok_or_else(|| video_fault(FaultKind::NotFound))
    }

    async fn lock(&self, host_ref: &str) -> Written<()> {
        if let Err(fault) = self.check() {
            return Written::Not(fault);
        }
        let mut videos = self.0.videos.borrow_mut();
        for video in videos.iter_mut().filter(|one| one.host_ref == host_ref) {
            video.is_locked = true;
        }
        Written::Done(())
    }

    async fn remove(&self, host_ref: &str) -> Written<()> {
        if let Err(fault) = self.check() {
            return Written::Not(fault);
        }
        self.0
            .videos
            .borrow_mut()
            .retain(|one| one.host_ref != host_ref);
        Written::Done(())
    }

    async fn pass(&self, host_ref: &str, until: Timestamp) -> Result<Secret, ServiceFault> {
        self.check()?;
        self.0
            .passes
            .borrow_mut()
            .push((host_ref.to_owned(), until));
        Ok(Secret::new(format!("pass-{host_ref}")))
    }
}
