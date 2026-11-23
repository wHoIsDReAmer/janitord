use anyhow::Result;
use jiff::ZonedDateTime;

use crate::core::{Element, parallel, policy::Policy};

#[derive(Debug)]
pub enum Outcome {
    Deleted,
    Skipped,
    Failed(anyhow::Error),
}

#[derive(Debug)]
pub struct Deletion<'a> {
    pub element: &'a Element,
    pub outcome: Outcome,
}

pub fn select(found: Vec<Element>, policy: &Policy, now: &ZonedDateTime) -> Result<Vec<Element>> {
    let mut selected = Vec::new();

    for element in found {
        if element.deletable(policy, now)? {
            selected.push(element);
        }
    }

    Ok(selected)
}

pub fn delete_all(targets: &[Element]) -> Vec<Deletion<'_>> {
    parallel::map(targets, |element| Deletion {
        element,
        outcome: match element.delete() {
            Ok(true) => Outcome::Deleted,
            Ok(false) => Outcome::Skipped,
            Err(err) => Outcome::Failed(err),
        },
    })
}
