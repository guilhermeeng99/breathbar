//! One app icon → a 40 × 40 px PNG on Windows (SPEC-0032 §3.8).

use std::mem::size_of;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};

use tauri::AppHandle;
use windows::Win32::Foundation::{LPARAM, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    GetDIBits, GetObjectW, HBITMAP,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_APP,
};
use windows::core::{HSTRING, Owned};

use super::Job;
#[cfg(test)]
pub use super::png_url::DATA_URL_PREFIX;
pub use super::png_url::encode;
use super::rgba::{shell_name, to_rgba};

/// The panel draws icons at 20 px, on screens of up to 200 %.
const SIDE: i32 = 40;
/// The shell may answer with another size, but not with a huge one.
const MAX_SIDE: i32 = 256;

/// `data:image/png;base64,…` of the program or package; `None` on any failure.
pub fn data_url(path: &Path) -> Option<String> {
    png(path).map(|bytes| encode(&bytes))
}

/// Call it on the `icons` thread: the shell needs COM.
fn png(path: &Path) -> Option<Vec<u8>> {
    let name = HSTRING::from(shell_name(path.to_str()?)?);
    // SAFETY: the name is valid for the call, and no binding context is allowed.
    let item: IShellItemImageFactory = unsafe { SHCreateItemFromParsingName(&name, None) }.ok()?;
    let size = SIZE { cx: SIDE, cy: SIDE };
    // SAFETY: plain values. The bitmap is ours to delete, which `Owned` does.
    let bitmap = unsafe { Owned::new(item.GetImage(size, SIIGBF_ICONONLY).ok()?) };
    let (mut pixels, width, height) = pixels(&bitmap)?;
    // Nothing was drawn. As "no alpha" it would become a black square.
    if pixels.iter().all(|&byte| byte == 0) {
        return None;
    }
    to_rgba(&mut pixels);
    write_png(&pixels, width, height)
}

/// Four bytes per pixel (`BGRA`), from the top; width and height.
fn pixels(bitmap: &HBITMAP) -> Option<(Vec<u8>, u32, u32)> {
    let mut shape = BITMAP::default();
    let want = i32::try_from(size_of::<BITMAP>()).ok()?;
    // SAFETY: the bitmap is alive, and `shape` has the size that is given.
    let got = unsafe { GetObjectW((*bitmap).into(), want, Some((&raw mut shape).cast())) };
    let (width, height) = (shape.bmWidth, shape.bmHeight.checked_abs()?);
    if got != want || !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
        return None;
    }
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).ok()?,
            biWidth: width,
            // Negative: the first line is the top one.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let (columns, lines) = (u32::try_from(width).ok()?, u32::try_from(height).ok()?);
    let mut pixels = vec![0u8; columns as usize * lines as usize * 4];
    // SAFETY: a device context of our own; the result is checked.
    let dc = unsafe { CreateCompatibleDC(None) };
    if dc.is_invalid() {
        return None;
    }
    // SAFETY: `pixels` has room for all lines at 32 bits, which need no padding,
    // and `info` describes just that. The bitmap is not selected in any context.
    let copied = unsafe {
        let buffer = pixels.as_mut_ptr().cast();
        GetDIBits(
            dc,
            *bitmap,
            0,
            lines,
            Some(buffer),
            &mut info,
            DIB_RGB_COLORS,
        )
    };
    // SAFETY: made above, and not used again.
    let _ = unsafe { DeleteDC(dc) };
    (copied == height).then_some((pixels, columns, lines))
}

fn write_png(rgba: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = ::png::Encoder::new(&mut out, width, height);
    encoder.set_color(::png::ColorType::Rgba);
    encoder.set_depth(::png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(rgba).ok()?;
    writer.finish().ok()?;
    Some(out)
}

/// Runs a render on the lasting `icons` thread: Microsoft advises against the
/// UI thread.
pub fn dispatch(_app: &AppHandle, job: Job) -> Result<(), String> {
    enqueue(job)
}

struct IconThread {
    jobs: Mutex<Sender<Job>>,
    id: u32,
}

/// Starts the thread with the first icon that the panel asks for.
fn enqueue(job: Job) -> Result<(), String> {
    static THREAD: OnceLock<Result<IconThread, String>> = OnceLock::new();
    let thread = THREAD.get_or_init(start).as_ref().map_err(Clone::clone)?;
    let jobs = thread.jobs.lock().unwrap_or_else(|p| p.into_inner());
    jobs.send(job).map_err(|e| e.to_string())?;
    // SAFETY: a message with no pointer, which only wakes the thread up.
    unsafe { PostThreadMessageW(thread.id, WM_APP, WPARAM(0), LPARAM(0)) }
        .map_err(|e| e.to_string())
}

fn start() -> Result<IconThread, String> {
    let (jobs, waiting) = channel::<Job>();
    let (ready, started) = channel::<Result<u32, String>>();
    std::thread::Builder::new()
        .name("icons".into())
        .spawn(move || {
            // SAFETY: the first COM call of this thread, which lives as long as
            // the program, so nothing has to undo it.
            let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            if com.is_err() {
                let _ = ready.send(Err(format!("COM: {com}")));
                return;
            }
            let mut message = MSG::default();
            // SAFETY: `message` is valid for the call, which gives the thread
            // its message queue: `PostThreadMessageW` needs it.
            let _ = unsafe { PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE) };
            // SAFETY: no preconditions.
            let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));
            run(&waiting);
        })
        .map_err(|e| e.to_string())?;
    let id = started.recv().map_err(|e| e.to_string())??;
    let jobs = Mutex::new(jobs);
    Ok(IconThread { jobs, id })
}

/// An apartment has to answer window messages, also while it waits for work.
fn run(waiting: &Receiver<Job>) {
    let mut message = MSG::default();
    loop {
        // SAFETY: `message` is valid for the call.
        if unsafe { GetMessageW(&mut message, None, 0, 0) }.0 <= 0 {
            return;
        }
        // All of them: the shell may have taken a wake-up of its own loop.
        while let Ok(job) = waiting.try_recv() {
            job();
        }
        // SAFETY: the message that Windows just gave. A wake-up has no window,
        // and then this does nothing.
        unsafe { DispatchMessageW(&message) };
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// On the thread that the app uses.
    fn rendered(path: PathBuf) -> Option<Vec<u8>> {
        let (tx, rx) = channel();
        enqueue(Box::new(move || {
            let _ = tx.send(png(&path));
        }))
        .expect("the icons thread");
        rx.recv().expect("an answer")
    }

    /// AC-13.
    #[test]
    fn notepad_has_a_40_px_icon() {
        let windows = std::env::var_os("SystemRoot").expect("the Windows folder");
        let notepad = PathBuf::from(windows).join("System32").join("notepad.exe");
        let bytes = rendered(notepad).expect("an icon");
        let mut reader = ::png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .expect("a PNG");
        let mut rgba = vec![0; reader.output_buffer_size().expect("a small image")];
        let info = reader.next_frame(&mut rgba).expect("its pixels");
        assert_eq!((info.width, info.height), (40, 40));
        let (pixels, _) = rgba.as_chunks::<4>();
        let clear = pixels.iter().filter(|p| p[3] == 0).count();
        let solid = pixels.iter().filter(|p| p[3] == 255).count();
        println!("icon: {clear} clear and {solid} solid pixels of 1600");
        assert!(solid > 200, "something is drawn");
        assert!(clear > 10, "the icon is not a filled square");
    }

    /// A second job works on the same thread, and a bad name is only `None`.
    #[test]
    fn a_program_that_is_not_there_has_no_icon() {
        assert_eq!(rendered(PathBuf::from("C:\\no such folder\\x.exe")), None);
        assert_eq!(rendered(PathBuf::from("notepad")), None);
    }
}
