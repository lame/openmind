//! Keeps the words a person is found by. Whatever writes a name or a contact point calls it.

use openmind_core::id::{Id, Person};
use openmind_core::search::{word_of_email, words_of_name, words_of_phone};
use openmind_ports::database::{DbFault, Sql};

use super::SqlRepos;
use crate::columns::parsed;

impl<S: Sql> SqlRepos<'_, S> {
    pub(crate) fn keep_words(&self, person: &Id<Person>) -> Result<(), DbFault> {
        let id = [person.as_str().into()];
        self.0
            .run("DELETE FROM person_words WHERE person_id = ?", &id)?;
        let mut words = self.words_of_contacts(person)?;
        let names = self.0.rows(
            "SELECT given_name || ' ' || family_name AS name FROM people WHERE person_id = ?",
            &id,
            |row| row.text("name"),
        )?;
        words.extend(names.iter().flat_map(|name| words_of_name(name)));
        words.sort();
        words.dedup();
        for word in &words {
            self.0.run(
                "INSERT INTO person_words (word, person_id) VALUES (?, ?)",
                &[word.as_str().into(), person.as_str().into()],
            )?;
        }
        Ok(())
    }

    fn words_of_contacts(&self, person: &Id<Person>) -> Result<Vec<String>, DbFault> {
        let id = [person.as_str().into()];
        let emails = self.0.rows(
            "SELECT value FROM contact_points WHERE person_id = ? AND kind = 'email'",
            &id,
            |row| parsed(row, "value"),
        )?;
        let phones = self.0.rows(
            "SELECT value FROM contact_points WHERE person_id = ? AND kind = 'phone'",
            &id,
            |row| parsed(row, "value"),
        )?;
        let emails = emails.iter().map(word_of_email);
        let phones = phones.iter().flat_map(words_of_phone);
        Ok(emails.chain(phones).collect())
    }
}
