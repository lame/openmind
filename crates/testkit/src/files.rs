//! Files in memory, and the tests that every keeper of files must pass.

use std::cell::RefCell;
use std::collections::BTreeMap;

use async_trait::async_trait;
use openmind_core::id::{Id, StoredFile};
use openmind_ports::files::Files;
use openmind_ports::service::{ServiceFault, Written};

#[derive(Debug, Default)]
pub struct MemoryFiles(pub RefCell<BTreeMap<String, Vec<u8>>>);

#[async_trait(?Send)]
impl Files for MemoryFiles {
    async fn put(&self, file: &Id<StoredFile>, bytes: Vec<u8>) -> Written<()> {
        self.0.borrow_mut().insert(file.as_str().to_owned(), bytes);
        Written::Done(())
    }

    async fn get(&self, file: &Id<StoredFile>) -> Result<Option<Vec<u8>>, ServiceFault> {
        Ok(self.0.borrow().get(file.as_str()).cloned())
    }

    async fn delete(&self, file: &Id<StoredFile>) -> Written<()> {
        self.0.borrow_mut().remove(file.as_str());
        Written::Done(())
    }
}

/// What `files` gave back at each step, and what it should have given.
async fn steps(files: &dyn Files) -> Vec<(Option<Vec<u8>>, Option<Vec<u8>>)> {
    let (one, other) = (Id::example(1), Id::example(2));
    let got = async |id| files.get(id).await.unwrap_or(Some(b"a fault".to_vec()));
    let mut steps = vec![(got(&one).await, None)];
    for bytes in [vec![1, 0, 255], vec![2]] {
        let kept = files.put(&one, bytes.clone()).await;
        steps.push((
            got(&one).await,
            (kept == Written::Done(())).then_some(bytes),
        ));
    }
    steps.push((got(&other).await, None));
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
