//! The thread that owns the 3D view and draws on demand.

use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

use core_api::{Core, View};

pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub renderer: String,
    /// how many frames were drawn, and how long the last one took with reading it back
    pub frames: u32,
    pub last_ms: f64,
}

struct Job {
    size: (u32, u32),
    limit: Duration,
    first: bool,
    reply: SyncSender<Result<Frame, String>>,
}

pub struct ViewThread {
    jobs: Sender<Job>,
}

impl ViewThread {
    pub fn start(core: Core) -> ViewThread {
        let (jobs, inbox) = channel::<Job>();
        thread::Builder::new().name("view".into()).spawn(move || work(core, inbox)).expect("a thread for the 3D view");
        ViewThread { jobs }
    }

    /// Draws until the picture is finished and stays the same. The answer comes through the channel.
    /// `first`: only one frame, as somebody sees it who is turning the view.
    pub fn draw(&self, size: (u32, u32), limit: Duration, first: bool) -> Receiver<Result<Frame, String>> {
        let (reply, answer) = sync_channel(1);
        // a view thread that ended drops `reply`, which the caller sees
        let _ = self.jobs.send(Job { size, limit, first, reply });
        answer
    }
}

fn work(core: Core, inbox: Receiver<Job>) {
    let mut view: Option<View> = None;
    for job in inbox {
        let opened = match view.take() {
            Some(v) if v.size() == job.size || v.resize(job.size.0, job.size.1) => Ok(v),
            Some(_) => Err(format!("no picture of {} x {}", job.size.0, job.size.1)),
            None => core.open_view(job.size.0, job.size.1).map_err(|e| e.to_string()),
        };
        let result = opened.and_then(|v| {
            let frame = finished_frame(&v, job.limit, job.first);
            view = Some(v);
            frame
        });
        let _ = job.reply.send(result);
    }
}

fn finished_frame(view: &View, limit: Duration, first: bool) -> Result<Frame, String> {
    let (width, height) = view.size();
    let start = Instant::now();
    let (mut rgba, mut before) = (Vec::new(), Vec::new());
    let mut frames = 0;
    loop {
        let t = Instant::now();
        let again = view.draw();
        view.read(&mut rgba).map_err(|e| e.to_string())?;
        let last_ms = t.elapsed().as_secs_f64() * 1000.;
        frames += 1;
        // the view leaves out what the engine is just changing, so one frame proves nothing
        if first || (!again && rgba == before) {
            return Ok(Frame { width, height, rgba, renderer: view.renderer(), frames, last_ms });
        }
        if start.elapsed() > limit {
            return Err(format!("the 3D view was not finished after {frames} frames in {} s", limit.as_secs()));
        }
        std::mem::swap(&mut rgba, &mut before);
        thread::sleep(Duration::from_millis(if again { 1 } else { 5 }));
    }
}

/// Writes the picture as PNG, without the unused transparency.
pub fn write_png(path: &std::path::Path, f: &Frame) -> Result<(), String> {
    let rgb: Vec<u8> = f.rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut png = png::Encoder::new(std::io::BufWriter::new(file), f.width, f.height);
    png.set_color(png::ColorType::Rgb);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().and_then(|mut w| w.write_image_data(&rgb)).map_err(|e| format!("{}: {e}", path.display()))
}
