//! Reads the file of a conversation, and what is added to it later.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

use serde_json::Value;

use super::changes::{self, Opened};
use super::codex;
use super::entries::{Conversation, Entry, Place};
use crate::agents::conversations::file_of;
use crate::sessions::event::Tool;

/// How many entries the window gets at once.
pub const PAGE: usize = 200;

pub struct Follower {
    tool: Tool,
    /// The folder of the tool.
    home: PathBuf,
    session: String,
    file: Option<Known>,
    /// Counts how often the conversation was read from the start.
    pub edition: u32,
    pub conversation: Conversation,
}

struct Known {
    path: PathBuf,
    /// A file that took the place of another has a different one.
    inode: u64,
    /// Everything before this was taken over.
    read: u64,
    /// How long it was at the last look.
    length: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum News {
    Nothing,
    /// Read from the start, so everything is new.
    Anew,
    /// The ids of new and changed entries.
    Changed(BTreeSet<usize>),
}

impl Follower {
    pub fn new(tool: Tool, home: PathBuf, session: String) -> Self {
        Self {
            tool,
            home,
            session,
            file: None,
            edition: 0,
            conversation: Conversation::default(),
        }
    }

    /// Takes over what was written since the last look.
    pub fn look(&mut self) -> io::Result<News> {
        let known = self.file.as_ref().map(|known| known.path.clone());
        let Some(path) = known.map_or_else(
            || match self.tool {
                Tool::Claude => file_of(&self.home, &self.session),
                Tool::Codex => crate::places::codex::file_of(&self.home, &self.session),
            },
            |path| Ok(Some(path)),
        )?
        else {
            return Ok(News::Nothing);
        };
        let mut file = match File::open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                // What was read stays. It may come back somewhere else.
                self.file = None;
                return Ok(News::Nothing);
            }
            Err(error) => return Err(error),
        };
        let now = file.metadata()?;
        let goes_on = self
            .file
            .as_ref()
            .filter(|known| known.inode == now.ino() && known.length <= now.len());
        let from = goes_on.map(|known| known.read);
        if goes_on.is_some_and(|known| known.length == now.len()) {
            return Ok(News::Nothing);
        }
        if from.is_none() {
            self.conversation = Conversation::default();
            self.edition += 1;
        }

        let mut read = from.unwrap_or(0);
        file.seek(SeekFrom::Start(read))?;
        let mut reader = BufReader::with_capacity(256 * 1024, file);
        let mut touched = BTreeSet::new();
        let mut line = Vec::new();
        let result = loop {
            line.clear();
            match reader.read_until(b'\n', &mut line) {
                // A line without an end is still being written.
                Ok(_) if line.last() != Some(&b'\n') => break Ok(()),
                Ok(length) => {
                    let place = Place {
                        start: read,
                        length,
                    };
                    match self.tool {
                        Tool::Claude => self.conversation.take(&line, place, &mut touched),
                        Tool::Codex => {
                            codex::take(&mut self.conversation, &line, place, &mut touched);
                        }
                    }
                    read += u64::try_from(length).unwrap_or(u64::MAX);
                }
                Err(error) => break Err(error),
            }
        };
        self.file = Some(Known {
            path,
            inode: now.ino(),
            read,
            length: now.len().max(read),
        });
        result?;
        Ok(match from {
            None => News::Anew,
            Some(_) if touched.is_empty() => News::Nothing,
            Some(_) => News::Changed(touched),
        })
    }

    /// The last entries before this one, or the very last.
    pub fn page(&self, before: Option<usize>) -> Vec<Entry> {
        let all = &self.conversation.entries;
        let end = before.unwrap_or(all.len()).min(all.len());
        all.get(end.saturating_sub(PAGE)..end)
            .unwrap_or_default()
            .to_vec()
    }

    /// Everything about a step. It is read again, because outputs are long and
    /// few are looked at.
    pub fn open(&self, id: usize) -> io::Result<Opened> {
        let gone = || io::Error::other("it is not there any more");
        let step = self.conversation.steps.get(&id).ok_or_else(gone)?;
        let known = self.file.as_ref().ok_or_else(gone)?;
        let mut file = File::open(&known.path)?;
        let asked = line_at(&mut file, step.asked)?;
        if self.tool == Tool::Codex {
            return Ok(codex::open(&asked));
        }
        let answered = step.answered.map(|at| line_at(&mut file, at)).transpose()?;
        Ok(changes::open(&step.call, &asked, answered.as_ref()))
    }
}

fn line_at(file: &mut File, place: Place) -> io::Result<Value> {
    file.seek(SeekFrom::Start(place.start))?;
    let mut line = vec![0; place.length];
    file.read_exact(&mut line)?;
    Ok(serde_json::from_slice(&line)?)
}

#[cfg(test)]
mod tests {
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::path::Path;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::details::entries::What;
    use serde_json::json;

    const SESSION: &str = "11111111-2222-3333-4444-555555555555";

    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("ddet-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            Self(folder)
        }

        fn follower(&self) -> Follower {
            Follower::new(Tool::Claude, self.0.clone(), SESSION.to_owned())
        }

        fn file(&self) -> PathBuf {
            let folder = self.0.join("projects/-a");
            fs::create_dir_all(&folder).unwrap();
            folder.join(SESSION).with_extension("jsonl")
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn reply(text: &str) -> String {
        json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": text }] } })
            .to_string()
            + "\n"
    }

    fn add(file: &Path, text: &str) {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
            .unwrap();
        file.write_all(text.as_bytes()).unwrap();
    }

    fn texts(entries: &[Entry]) -> Vec<&str> {
        let texts = entries.iter().map(|entry| match &entry.what {
            What::Reply { text } => text.as_str(),
            _ => "?",
        });
        texts.collect()
    }

    fn changed(ids: &[usize]) -> News {
        News::Changed(ids.iter().copied().collect())
    }

    #[test]
    fn it_follows_a_file_that_grows_and_starts_over() {
        let home = Home::new("grows");
        let mut follower = home.follower();
        assert_eq!(follower.look().unwrap(), News::Nothing);

        let file = home.file();
        add(&file, &reply("one"));
        assert_eq!(follower.look().unwrap(), News::Anew);
        assert_eq!(follower.look().unwrap(), News::Nothing);

        // Half a line waits for its other half.
        let two = reply("two");
        let (start, end) = two.split_at(20);
        add(&file, start);
        assert_eq!(follower.look().unwrap(), News::Nothing);
        add(&file, end);
        assert_eq!(follower.look().unwrap(), changed(&[1]));
        assert_eq!(texts(&follower.page(None)), ["one", "two"]);
        assert!(!follower.conversation.has_gaps);

        // Shorter, and then another file in its place.
        fs::write(&file, reply("new")).unwrap();
        assert_eq!(follower.look().unwrap(), News::Anew);
        assert_eq!(texts(&follower.page(None)), ["new"]);
        let other = file.with_extension("other");
        fs::write(&other, reply("other") + &reply("longer")).unwrap();
        fs::rename(&other, &file).unwrap();
        assert_eq!(follower.look().unwrap(), News::Anew);
        assert_eq!(follower.edition, 3);

        // Gone, but what was read can still be looked at.
        fs::remove_file(&file).unwrap();
        assert_eq!(follower.look().unwrap(), News::Nothing);
        assert_eq!(texts(&follower.page(None)), ["other", "longer"]);
    }

    #[test]
    fn it_gives_pages_and_opens_steps() {
        let home = Home::new("steps");
        let file = home.file();
        for number in 0..450 {
            add(&file, &reply(&number.to_string()));
        }
        let call = json!({ "type": "tool_use", "id": "a", "name": "Bash", "input": { "command": "ls é" } });
        add(
            &file,
            &format!(
                "{}\n",
                json!({ "type": "assistant", "message": { "content": [call] } })
            ),
        );
        let mut follower = home.follower();
        follower.look().unwrap();
        let first = |entries: Vec<Entry>| (entries.len(), entries.first().map(|entry| entry.id));
        assert_eq!(first(follower.page(None)), (PAGE, Some(251)));
        assert_eq!(first(follower.page(Some(251))), (PAGE, Some(51)));
        assert_eq!(first(follower.page(Some(51))), (51, Some(0)));
        assert_eq!(first(follower.page(Some(0))), (0, None));

        assert_eq!(follower.open(450).unwrap().output, None);
        let answer = json!({ "type": "tool_result", "tool_use_id": "a", "content": "a.rs" });
        add(
            &file,
            &format!(
                "{}\n",
                json!({ "type": "user", "message": { "content": [answer] } })
            ),
        );
        assert_eq!(follower.look().unwrap(), changed(&[450]));
        let opened = follower.open(450).unwrap();
        assert_eq!(opened.input.as_deref(), Some("ls é"));
        assert_eq!(opened.output.as_deref(), Some("a.rs"));
        assert!(follower.open(3).is_err());
    }

    #[test]
    #[ignore = "measures time, so run it with --release"]
    fn a_long_conversation_opens_fast() {
        let home = Home::new("long");
        let file = home.file();
        let answer =
            json!({ "type": "tool_result", "tool_use_id": "a", "content": "x\n".repeat(20_000) });
        let answer = json!({ "type": "user", "message": { "content": [answer] } });
        let text = format!("{}{answer}\n", reply("Some words. ").repeat(5));
        add(&file, &text.repeat(26_000_000 / text.len()));
        let mut follower = home.follower();
        let start = Instant::now();
        follower.look().unwrap();
        let took = start.elapsed();
        println!(
            "{took:?} for {} entries",
            follower.conversation.entries.len()
        );
        assert!(took < Duration::from_secs(1));
    }
}
