//! Files in memory, and the tests that every keeper of files must pass.

use std::cell::RefCell;
use std::collections::BTreeMap;

use async_trait::async_trait;
use openmind_core::id::Id;
use openmind_ports::files::{FilePart, Files};
use openmind_ports::service::{ServiceFault, Written};

#[derive(Debug, Default)]
pub struct MemoryFiles(pub RefCell<BTreeMap<String, Vec<u8>>>);

/// A second and a half of grey, 64 by 36, with a silent track. It says it was made on
/// 2026-01-01 at `+48.8584+002.2945`.
pub const CLIP: &[u8] = include_bytes!("../files/clip.mp4");

fn name(part: &FilePart) -> String {
    format!("{}/{}", part.file, part.number)
}

#[async_trait(?Send)]
impl Files for MemoryFiles {
    async fn put(&self, part: &FilePart, bytes: Vec<u8>) -> Written<()> {
        self.0.borrow_mut().insert(name(part), bytes);
        Written::Done(())
    }

    async fn get(&self, part: &FilePart) -> Result<Option<Vec<u8>>, ServiceFault> {
        Ok(self.0.borrow().get(&name(part)).cloned())
    }

    async fn delete(&self, part: &FilePart) -> Written<()> {
        self.0.borrow_mut().remove(&name(part));
        Written::Done(())
    }
}

/// What `files` gave back at each step, and what it should have given.
async fn steps(files: &dyn Files) -> Vec<(Option<Vec<u8>>, Option<Vec<u8>>)> {
    let part = |file, number| FilePart {
        file: Id::example(file),
        number,
    };
    let (one, other, next) = (part(1, 0), part(2, 0), part(1, 1));
    let got = async |part| files.get(part).await.unwrap_or(Some(b"a fault".to_vec()));
    let mut steps = vec![(got(&one).await, None)];
    for bytes in [vec![1, 0, 255], vec![2]] {
        let kept = files.put(&one, bytes.clone()).await;
        steps.push((
            got(&one).await,
            (kept == Written::Done(())).then_some(bytes),
        ));
    }
    steps.push((got(&other).await, None));
    steps.push((got(&next).await, None));
    // The second time there is nothing left to delete.
    for _ in 0..2 {
        let gone = files.delete(&one).await == Written::Done(());
        steps.push((got(&one).await, (!gone).then(Vec::new)));
    }
    steps
}

/// What is wrong with how `files` keeps what it is given. Empty when nothing is.
pub async fn faults_in(files: &dyn Files) -> String {
    let steps = steps(files).await.into_iter().enumerate();
    let wrong = steps.filter(|(_, (got, expected))| got != expected);
    let words: Vec<_> = wrong
        .map(|(step, pair)| format!("{step}: {pair:?}"))
        .collect();
    words.join("\n")
}
