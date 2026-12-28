use crate::{Action, Section};
use std::collections::BTreeMap;

/// Encoded differently by each protocol. No client-provided path, field name
/// or program is accepted. The only dynamic path component is a checked ID.
#[derive(Clone)]
pub(crate) struct Command {
    pub section: Section,
    pub action: Option<Action>,
    pub id: Option<String>,
    pub values: BTreeMap<&'static str, String>,
}

impl Command {
    pub fn list(section: Section) -> Self {
        Self {
            section,
            action: None,
            id: None,
            values: BTreeMap::new(),
        }
    }

    pub fn method(&self) -> &'static str {
        match self.action {
            None => "GET",
            Some(Action::Add) => "PUT",
            Some(Action::Remove) => "DELETE",
            Some(_) if self.section == Section::Identity => "POST",
            Some(_) => "PATCH",
        }
    }

    pub fn path(&self) -> String {
        let base = format!("/rest/{}", self.section.path());
        if self.action.is_none() {
            format!("{base}?.proplist={}", self.section.properties())
        } else if self.section == Section::Identity {
            format!("{base}/set")
        } else if let Some(id) = &self.id {
            format!("{base}/{id}")
        } else {
            base
        }
    }

    pub fn api_words(&self) -> Vec<String> {
        let verb = match self.action {
            None => "print",
            Some(Action::Add) => "add",
            Some(Action::Remove) => "remove",
            Some(_) => "set",
        };
        let mut words = vec![format!("/{}/{verb}", self.section.path())];
        if self.action.is_none() {
            words.push(format!("=.proplist={}", self.section.properties()));
        }
        if let Some(id) = &self.id {
            words.push(format!("=.id={id}"));
        }
        for (key, value) in &self.values {
            words.push(format!("={key}={value}"));
        }
        words
    }
}
