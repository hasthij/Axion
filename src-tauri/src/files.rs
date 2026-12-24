//! Files waiting to go out with the next message. Their paths never reach the window.

use crate::bot::{pick, Reply};
use axion_bot::Upload;
use percent_encoding::percent_decode_str;
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
};
use tauri::{
    ipc::{InvokeBody, Request, Response},
    DragDropEvent, Emitter, Manager, State, WebviewWindow, Window,
};

/// Discord's limits for one message from a bot.
const MAX_FILES: usize = 10;
const MAX_BYTES: u64 = 10 * 1024 * 1024;
const TOO_BIG: &str = "Those files add up to more than 10 MB.";

#[derive(Default)]
pub struct Files {
    list: Mutex<List>,
    /// What was last dropped on the window, until the window says it wants it.
    dropped: Mutex<Vec<PathBuf>>,
}

#[derive(Default)]
struct List {
    last_id: u32,
    /// Goes up when the list is cleared, so files still being looked up then are not added.
    round: u32,
    items: Vec<Item>,
}

#[derive(Clone)]
struct Item {
    id: u32,
    name: String,
    size: u64,
    from: Source,
    /// On its way to Discord, so it can't go out twice.
    sending: bool,
}

#[derive(Clone)]
enum Source {
    Path(PathBuf),
    /// Pasted, so it may exist nowhere on disk.
    Bytes(Vec<u8>),
}

impl Source {
    async fn read(self) -> std::io::Result<Vec<u8>> {
        match self {
            Self::Path(p) => tokio::fs::read(p).await,
            Self::Bytes(b) => Ok(b),
        }
    }
}

struct New {
    name: String,
    size: u64,
    from: Source,
}

#[derive(Serialize)]
pub struct FileView {
    id: u32,
    name: String,
    size: u64,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Files {
    fn views(&self) -> Vec<FileView> {
        lock(&self.list).items.iter().filter(|i| !i.sending).map(|i| FileView { id: i.id, name: i.name.clone(), size: i.size }).collect()
    }

    fn round(&self) -> u32 {
        lock(&self.list).round
    }

    /// Adds all of them, or none if that would break a limit or the list was cleared since `round`.
    fn add(&self, round: u32, new: Vec<New>) -> Reply<Vec<FileView>> {
        {
            let mut list = lock(&self.list);
            if list.round != round {
                return Err("You switched servers, so nothing was attached.".into());
            }
            if list.items.len() + new.len() > MAX_FILES {
                return Err(format!("A message can have {MAX_FILES} files at most."));
            }
            if list.items.iter().map(|i| i.size).chain(new.iter().map(|n| n.size)).sum::<u64>() > MAX_BYTES {
                return Err(TOO_BIG.into());
            }
            for n in new {
                list.last_id += 1;
                let id = list.last_id;
                list.items.push(Item { id, name: n.name, size: n.size, from: n.from, sending: false });
            }
        }
        Ok(self.views())
    }

    async fn add_paths(&self, round: u32, paths: Vec<PathBuf>) -> Reply<Vec<FileView>> {
        let mut new = Vec::with_capacity(paths.len());
        for path in paths {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or("That isn't a file.")?;
            let meta = tokio::fs::metadata(&path).await.map_err(|e| format!("{name}: {e}"))?;
            if !meta.is_file() {
                return Err(format!("{name} is a folder. Add the files inside it instead."));
            }
            new.push(New { name, size: meta.len(), from: Source::Path(path) });
        }
        self.add(round, new)
    }

    /// Reads the files the window listed with a message and holds them back from any other one,
    /// until `remove` or `put_back`. Takes none if one of them is gone or already on its way.
    pub async fn take(&self, ids: &[u32]) -> Reply<Vec<Upload>> {
        let items = {
            let mut list = lock(&self.list);
            let mut found: Vec<_> = list.items.iter_mut().filter(|i| !i.sending && ids.contains(&i.id)).collect();
            if found.len() != ids.len() {
                return Err("The attached files changed. Check them and send again.".into());
            }
            found.iter_mut().for_each(|i| i.sending = true);
            found.into_iter().map(|i| i.clone()).collect()
        };
        let uploads = Self::read(items).await;
        if uploads.is_err() {
            self.put_back(ids);
        }
        uploads
    }

    async fn read(items: Vec<Item>) -> Reply<Vec<Upload>> {
        let mut out = Vec::with_capacity(items.len());
        let mut total = 0;
        for i in items {
            let bytes = i.from.read().await.map_err(|e| format!("{}: {e}", i.name))?;
            // a file can grow after it was picked
            total += bytes.len() as u64;
            if total > MAX_BYTES {
                return Err(TOO_BIG.into());
            }
            out.push(Upload { name: i.name, bytes });
        }
        Ok(out)
    }

    fn clear(&self) {
        let mut list = lock(&self.list);
        list.items.clear();
        list.round += 1;
    }

    /// The message didn't go out, so its files wait again.
    pub fn put_back(&self, ids: &[u32]) {
        lock(&self.list).items.iter_mut().filter(|i| ids.contains(&i.id)).for_each(|i| i.sending = false);
    }

    pub fn remove(&self, ids: &[u32]) {
        lock(&self.list).items.retain(|i| !ids.contains(&i.id));
    }
}

/// Tells the window about files dragged over it, without their paths.
pub fn on_drag(window: &Window, event: &DragDropEvent) {
    let what = match event {
        DragDropEvent::Enter { paths, .. } if !paths.is_empty() => "enter",
        DragDropEvent::Drop { paths, .. } if !paths.is_empty() => {
            *lock(&window.state::<Files>().dropped) = paths.clone();
            "drop"
        }
        DragDropEvent::Leave => "leave",
        _ => return,
    };
    // fails only while the window is closing
    let _ = window.emit("drag", what);
}

/// Adds files to the next message.
#[tauri::command]
pub async fn files_pick(window: WebviewWindow, files: State<'_, Files>) -> Reply<Vec<FileView>> {
    let round = files.round();
    let paths = pick(&window, |d| d.set_title("Attach files")).await?;
    files.add_paths(round, paths).await
}

/// Adds what was just dropped on the window.
#[tauri::command]
pub async fn files_take_drop(files: State<'_, Files>) -> Reply<Vec<FileView>> {
    let round = files.round();
    let paths = std::mem::take(&mut *lock(&files.dropped));
    files.add_paths(round, paths).await
}

/// Adds a pasted file: the body is its content, the `name` header its URI-encoded name.
#[tauri::command]
pub fn files_paste(files: State<'_, Files>, request: Request<'_>) -> Reply<Vec<FileView>> {
    let InvokeBody::Raw(bytes) = request.body() else { return Err("That paste had no file in it.".into()) };
    let name = request.headers().get("name").and_then(|n| n.to_str().ok()).unwrap_or_default();
    let name = percent_decode_str(name).decode_utf8_lossy().trim().to_string();
    let name = if name.is_empty() { "pasted file".into() } else { name };
    files.add(files.round(), vec![New { name, size: bytes.len() as u64, from: Source::Bytes(bytes.clone()) }])
}

/// The content of a waiting file, for its thumbnail.
#[tauri::command]
pub async fn files_read(files: State<'_, Files>, id: u32) -> Reply<Response> {
    let from = lock(&files.list).items.iter().find(|i| i.id == id).map(|i| i.from.clone()).ok_or("That file is gone.")?;
    Ok(Response::new(from.read().await.map_err(|e| e.to_string())?))
}

/// Takes one file off the next message.
#[tauri::command]
pub fn files_remove(files: State<'_, Files>, id: u32) -> Vec<FileView> {
    files.remove(&[id]);
    files.views()
}

#[tauri::command]
pub fn files_clear(files: State<'_, Files>) {
    files.clear();
}

#[tauri::command]
pub fn files_list(files: State<'_, Files>) -> Vec<FileView> {
    files.views()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasted(name: &str, size: usize) -> New {
        New { name: name.into(), size: size as u64, from: Source::Bytes(vec![0; size]) }
    }

    #[test]
    fn a_limit_adds_nothing() {
        let files = Files::default();
        files.add(0, (0..9).map(|_| pasted("a", 1)).collect()).unwrap();
        assert!(files.add(0, vec![pasted("b", 1), pasted("c", 1)]).is_err());
        assert!(files.add(0, vec![pasted("big", MAX_BYTES as usize)]).is_err());
        assert_eq!(files.views().len(), 9);
    }

    #[tokio::test]
    async fn only_the_listed_files_go_out() {
        let files = Files::default();
        files.add(0, vec![pasted("first", 3)]).unwrap();
        files.add(0, vec![pasted("second", 1)]).unwrap();
        let uploads = files.take(&[1]).await.unwrap();
        files.remove(&[1]);
        assert_eq!(uploads.iter().map(|u| u.bytes.len()).collect::<Vec<_>>(), [3]);
        assert!(files.take(&[1]).await.is_err());
        assert_eq!(files.views().iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["second"]);
    }

    #[tokio::test]
    async fn a_file_goes_out_once_and_comes_back_when_that_fails() {
        let files = Files::default();
        files.add(0, vec![pasted("a", 1)]).unwrap();
        files.take(&[1]).await.unwrap();
        assert!(files.views().is_empty());
        assert!(files.take(&[1]).await.is_err());
        files.put_back(&[1]);
        assert_eq!(files.views().len(), 1);

        let gone = std::env::temp_dir().join("axion-no-such-file");
        files.add(0, vec![New { name: "gone".into(), size: 1, from: Source::Path(gone) }]).unwrap();
        assert!(files.take(&[1, 2]).await.is_err());
        assert_eq!(files.views().len(), 2);
    }

    #[test]
    fn a_slow_file_misses_the_next_server() {
        let files = Files::default();
        let round = files.round();
        files.clear();
        assert!(files.add(round, vec![pasted("late", 1)]).is_err());
        assert!(files.add(files.round(), vec![pasted("new", 1)]).is_ok());
    }

    #[tokio::test]
    async fn folders_are_refused() {
        let files = Files::default();
        let err = files.add_paths(0, vec![std::env::temp_dir()]).await.err().unwrap();
        assert!(err.contains("folder"), "{err}");
        assert!(files.views().is_empty());
    }
}
