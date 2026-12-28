//! Open documents and their render cache.
//!
//! A *document* is one photo opened in the GUI: the decoded image, where it
//! came from, and a cache that makes re-rendering cheap while a slider moves.
//!
//! Previews run the recipe on a screen-sized copy of the image (SPEC D-26):
//! a 26 MP photo shrunk to a phone screen is about 1/20 of the samples, so
//! even heavy steps answer quickly. Sizes in the recipe are mapped to the
//! smaller raster ([`Units`]), so the preview looks like the export without
//! being byte-identical to it.
//!
//! The cache keeps the preview-sized base and the raster after each step,
//! keyed by the step itself (with its encoding), so when only step 3 of 4
//! changes, steps 1 and 2 are not re-run. A step carries its own seed, so
//! "the same step" really does mean "the same bytes out".
//!
//! Exports run the recipe on the full raster, exactly as the CLI does, and
//! so do exact previews and zoomed crops. A second cache keeps two
//! full-resolution rasters ([`FullCache`]): the picture just before the
//! step being edited, and the last finished render. Editing one step over
//! and over re-runs only that step and the ones after it; panning a zoomed
//! view, or exporting what the preview just showed, re-runs nothing.
//!
//! Everything runs at the setlist's depth (D-97): a 16-bit setlist keeps
//! 16-bit pictures in both caches (twice the memory), and a preview is
//! rounded to 8 bits only at the end, to be shown.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use glitchrx_core::codec::{self, Image};
use glitchrx_core::recipe::{self, Cancel};

use glitchrx_core::group::{self, Span};
use glitchrx_core::mask::{Area, Mask, Original};
use glitchrx_core::project::{self, Project};
use glitchrx_core::raster::{Depth, Picture, Raster16, fit_size};
use glitchrx_core::raw::{self, Develop};
use glitchrx_core::recipe::{Heard, Prepared, give_original, reads_original};
use glitchrx_core::scan;
use glitchrx_core::{Encoding, Raster, Recipe, Result, Step, Units};

use crate::panics::Hold;

/// What decides the canvas: the work size, crop, quarter turns and tilt
/// (`Recipe::framing`), the depth, and a smush's picture (by fingerprint),
/// which stands in for the canvas.
type Framing = (recipe::Framing, Depth, Option<String>);

/// Which original photo: the framing, a one-way smush's picture (which
/// stands in for the photo), and the size.
type OriginalOf = (recipe::Framing, Option<String>, (usize, usize));

/// How many of them are kept: the preview's, the full size's, and one more.
const ORIGINALS_KEPT: usize = 3;

/// The longest side of a whole-canvas preview made larger for a crop of
/// the result: a small frame on a large photo would otherwise ask for a
/// preview as large as an export.
const MAX_WHOLE_SIDE: usize = 8192;

/// Upper bound on cached per-step preview rasters, in bytes, per document.
/// A 4096-pixel preview is about 50 MB, a phone-sized one about 5 MB.
const STEP_CACHE_BYTES: usize = 96 << 20;

/// A project's picture files, by fingerprint (0.10.0).
pub type PictureFiles = std::collections::BTreeMap<String, Vec<u8>>;

/// A photo or project opened: the doc, and from a project its setlist,
/// picture and sound files, and smushed picture's PNG.
pub type Opened = (
    Doc,
    Option<Recipe>,
    PictureFiles,
    PictureFiles,
    Option<Vec<u8>>,
);

/// A picture with transparency (R, G, B, A) made smaller. Each pixel counts by
/// how solid it is: averaged plainly, the black of the clear ones darkens the
/// edges. (photoRx's edit::shrink_clear.)
fn shrink_clear(rgba: &[u8], (w, h): (usize, usize), (ow, oh): (usize, usize)) -> Vec<u8> {
    let of = |f: &dyn Fn(&[u8]) -> [u8; 3]| {
        Raster::new(w, h, rgba.chunks_exact(4).flat_map(f).collect()).shrink_exact(ow, oh)
    };
    let part = |v: u8, a: u8| ((v as u16 * a as u16 + 127) / 255) as u8;
    let solid = of(&|p| [part(p[0], p[3]), part(p[1], p[3]), part(p[2], p[3])]);
    let alpha = of(&|p| [p[3]; 3]);
    let pixels = solid.bytes.chunks_exact(3).zip(alpha.bytes.chunks_exact(3));
    pixels
        .flat_map(|(rgb, a)| {
            let a = a[0];
            let full = |v: u8| ((v as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
            match a {
                0 => [0; 4],
                _ => [full(rgb[0]), full(rgb[1]), full(rgb[2]), a],
            }
        })
        .collect()
}

/// A piece of a collage, cut out ([`Doc::cutout`]).
pub struct Cutout {
    /// Where it lies: x, y, width and height, as shares of the photo.
    pub place: [f64; 4],
    /// Its size in pixels, and its R, G, B, A bytes.
    pub size: (usize, usize),
    pub rgba: Vec<u8>,
}

/// One open photo.
/// Whose mask the mask view shows: a jam's (its index, from 0) or a
/// group's (its number, from 1).
#[derive(Debug, Clone, Copy)]
pub enum MaskOf {
    Step(usize),
    Group(usize),
}

pub struct Doc {
    pub id: String,
    /// File name shown in the UI and used to name downloads.
    pub name: String,
    /// Absolute path when the photo was opened from the server's `--root`
    /// (so results can be saved next to it); `None` for uploads.
    pub source: Option<PathBuf>,
    /// Size of the original file.
    pub file_len: usize,
    /// The original file itself, kept for project files (D-63), which
    /// carry it as it was rather than re-encoded.
    pub file: Arc<Vec<u8>>,
    /// Opened from a project (`.glrx`): `source`, when set, is the project
    /// file, and `project` its name.
    pub project: Option<String>,
    /// The decoded, upright image.
    pub image: Arc<Image>,
    /// For a raw: the settings it was developed with (D-98). A request
    /// whose setlist says otherwise gets a doc developed anew
    /// ([`Doc::redeveloped`]); a raw is never developed twice at once for
    /// the same doc ([`Doc::developing`]).
    pub develop: Option<Develop>,
    /// The version it was developed with as it was opened, which stands for
    /// a setlist that does not say (`DocDto::developing`).
    pub opened_with: Option<u32>,
    developing: Mutex<()>,
    /// Bumped by every preview request; a request that finds it changed by
    /// the time it gets to run has been superseded and is dropped.
    generation: AtomicU64,
    /// The same for zoomed crops, which run beside the whole-picture
    /// preview: neither may cancel the other.
    zoom_generation: AtomicU64,
    /// And for the lens on the photo, which stands beside a zoomed view.
    lens_generation: AtomicU64,
    cache: Mutex<RenderCache>,
    full: Mutex<FullCache>,
    /// The framing (work size and crop) last asked for, and the image
    /// cropped and shrunk to it (none for the whole photo at full size:
    /// the canvas is then the image itself, not a copy). Both caches above
    /// hold renders of this canvas, so they are cleared when it changes.
    canvas: Mutex<(Framing, Option<Arc<Picture>>)>,
    /// The framings used before the current one, the latest first, with
    /// their canvases and renders (0.4.2 phase 3b), so switching back to a
    /// work size shows its render at once instead of starting over.
    earlier: Mutex<VecDeque<Earlier>>,
    /// The original photo as masks read it, by framing and size, the latest
    /// first ([`Doc::untouched`]).
    originals: Mutex<VecDeque<(OriginalOf, Arc<Original>)>>,
    /// What the last few renders did, by their number, for the opened
    /// bottom bar, which asks for the one it is showing.
    renders: Mutex<VecDeque<(u64, Ran)>>,
    /// The name (without extension) this photo was last exported under,
    /// so Export suggests it again (D-93). Kept for the session only: lost
    /// when the photo is closed or the server restarts.
    export_name: Mutex<Option<String>>,
    /// The last save to a file on the server, so Export can save over it
    /// (D-96). Session only, as `export_name`.
    last_save: Mutex<Option<LastSave>>,
}

/// Where and how a photo was last saved on the server (D-96): Save over
/// writes the same file the same way.
#[derive(Clone, Debug)]
pub struct LastSave {
    /// The file written (the picture or project).
    pub path: PathBuf,
    /// Its folder as the GUI shows it (`~/Pictures/glitch`, root-relative,
    /// or a full path in the desktop app).
    pub folder: String,
    pub format: crate::render::Format,
    pub quality: Option<u8>,
    pub lossless: bool,
    pub speed: Option<u8>,
    pub project: bool,
    /// The setlist was saved beside it.
    pub with_recipe: bool,
    /// The size it prints at, if it was given one.
    pub print: Option<glitchrx_core::paper::Print>,
}

/// The picture a recipe's steps run on: the image itself, at its own
/// depth, or a copy (cropped, shrunk, or an 8-bit photo promoted to 16).
pub enum Canvas<'a> {
    Eight(&'a Raster),
    Sixteen(&'a Raster16),
    Made(Arc<Picture>),
}

impl Canvas<'_> {
    pub fn view(&self) -> View<'_> {
        match self {
            Canvas::Eight(r) => View::Eight(r),
            Canvas::Sixteen(r) => View::Sixteen(r),
            Canvas::Made(p) => View::of(p),
        }
    }

    pub fn size(&self) -> (usize, usize) {
        self.view().size()
    }

    /// The size it takes fitted into `max_w` x `max_h`.
    pub fn fit(&self, max_w: usize, max_h: usize) -> (usize, usize) {
        let (w, h) = self.size();
        fit_size(w, h, max_w, max_h)
    }
}

/// A picture at either depth, borrowed. Code that works on both depths
/// matches on it once and calls the same generic function in each arm.
#[derive(Clone, Copy)]
pub enum View<'a> {
    Eight(&'a Raster),
    Sixteen(&'a Raster16),
}

impl<'a> View<'a> {
    pub fn of(p: &'a Picture) -> View<'a> {
        match p {
            Picture::Eight(r) => View::Eight(r),
            Picture::Sixteen(r) => View::Sixteen(r),
        }
    }

    pub fn size(self) -> (usize, usize) {
        match self {
            View::Eight(r) => (r.width, r.height),
            View::Sixteen(r) => (r.width, r.height),
        }
    }

    fn to_picture(self) -> Picture {
        match self {
            View::Eight(r) => Picture::Eight(r.clone()),
            View::Sixteen(r) => Picture::Sixteen(r.clone()),
        }
    }

    /// Shrunk to be looked at (`Raster::shrink_exact`), so the quick
    /// render lies exactly under the sharp one that replaces it.
    fn shrink_exact(self, w: usize, h: usize) -> Picture {
        match self {
            View::Eight(r) => Picture::Eight(r.shrink_exact(w, h)),
            View::Sixteen(r) => Picture::Sixteen(r.shrink_exact(w, h)),
        }
    }
}

/// Run one prepared step on a picture, at its depth.
fn apply(
    p: &Prepared,
    pic: &mut Picture,
    units: &Units,
    cancel: Cancel<'_>,
    heard: &mut Option<Heard>,
) -> Result<()> {
    match pic {
        Picture::Eight(r) => p.apply_heard(&mut r.bytes, units, cancel, heard),
        Picture::Sixteen(r) => p.apply_heard(&mut r.bytes, units, cancel, heard),
    }
}

/// A group's blend (see `glitchrx_core::group`): the picture out of its
/// last jam over the one going into its first, at their depth.
fn blend(
    s: &Span,
    before: &Picture,
    pic: &mut Picture,
    units: &Units,
    cancel: Cancel<'_>,
) -> Result<()> {
    match (before, pic) {
        (Picture::Eight(b), Picture::Eight(r)) => {
            s.composite(&b.bytes, &mut r.bytes, units, cancel)
        }
        (Picture::Sixteen(b), Picture::Sixteen(r)) => {
            s.composite(&b.bytes, &mut r.bytes, units, cancel)
        }
        _ => unreachable!("a run keeps one depth"),
    }
}

/// The memory a picture's samples take.
fn byte_len(pic: &Picture) -> usize {
    match pic {
        Picture::Eight(r) => r.bytes.len(),
        Picture::Sixteen(r) => r.bytes.len() * 2,
    }
}

/// A picture as shown: at 8 bits, rounded if it has 16.
fn into_8(pic: Picture) -> Raster {
    match pic {
        Picture::Eight(r) => r,
        Picture::Sixteen(r) => r.to_8(),
    }
}

/// A ScanRx frame that names itself nothing, called after its file.
fn scan_name(file: &str) -> String {
    let stem = std::path::Path::new(file).file_stem();
    format!("{}.tif", stem.unwrap_or_default().to_string_lossy())
}

#[derive(Default)]
struct RenderCache {
    base: Option<Base>,
}

/// A step as it ran: the step and the sample format it ran with.
type StepKey = (Step, Encoding, usize);

/// Full-resolution renders kept between requests. A 26 MP raster is about
/// 78 MB (156 MB at 16 bits), so only two are kept, and opening another
/// photo drops them.
#[derive(Default)]
struct FullCache {
    /// The steps of the last recipe asked for. The first step that differs
    /// in the next one is the step being edited.
    last: Vec<StepKey>,
    /// The picture after the first `keys.len()` steps of `keys`: just
    /// before the step being edited.
    before: Option<(Vec<StepKey>, Arc<Picture>)>,
    /// The last finished render, with all its steps.
    done: Option<(Vec<StepKey>, Arc<Picture>)>,
}

/// A framing set aside by [`Doc::canvas`]: its canvas, its preview cache
/// and its last finished full render.
struct Earlier {
    framing: Framing,
    canvas: Option<Arc<Picture>>,
    cache: RenderCache,
    done: Option<(Vec<StepKey>, Arc<Picture>)>,
}

/// How many framings besides the current one keep their renders. With the
/// current one that makes three: Full, 4K and 1K, say.
const EARLIER_KEPT: usize = 2;

/// The preview-sized original plus per-step snapshots.
struct Base {
    raster: Picture,
    /// `steps[i]` holds step `i` and the picture after steps `0..=i`.
    steps: Vec<(StepKey, Picture)>,
}

impl Doc {
    /// The name this photo was last exported under (D-93), if any.
    pub fn export_name(&self) -> Option<String> {
        self.export_name.hold().clone()
    }

    /// Remember the file just written or downloaded (a path or a name)
    /// as this photo's export name: its stem, without the extension.
    pub fn remember_export(&self, file: &std::path::Path) {
        if let Some(stem) = file.file_stem() {
            *self.export_name.hold() = Some(stem.to_string_lossy().into_owned());
        }
    }

    /// The last save to a file on the server (D-96), if any.
    pub fn last_save(&self) -> Option<LastSave> {
        self.last_save.hold().clone()
    }

    /// Remember a save to a file on the server: its name for the next
    /// suggestion, and where and how, for Save over.
    pub fn remember_save(&self, save: LastSave) {
        self.remember_export(&save.path);
        *self.last_save.hold() = Some(save);
    }

    /// Decode `bytes` (JPEG, PNG, TIFF; a raw as shot) and wrap it as a
    /// document.
    pub fn new(id: String, name: String, source: Option<PathBuf>, bytes: &[u8]) -> Result<Doc> {
        Doc::developed(id, name, source, bytes, &raw::as_shot())
    }

    /// As [`Doc::new`], a raw developed with `settings`.
    pub fn developed(
        id: String,
        name: String,
        source: Option<PathBuf>,
        bytes: &[u8],
        settings: &Develop,
    ) -> Result<Doc> {
        let image = codec::decode_developed(bytes, settings)?;
        let develop = image.format.is_raw().then_some(*settings);
        Ok(Doc {
            develop,
            opened_with: develop.map(|d| d.version),
            developing: Mutex::new(()),
            id,
            name,
            source,
            file_len: bytes.len(),
            file: Arc::new(bytes.to_vec()),
            project: None,
            generation: AtomicU64::new(0),
            zoom_generation: AtomicU64::new(0),
            lens_generation: AtomicU64::new(0),
            cache: Mutex::new(RenderCache::default()),
            full: Mutex::new(FullCache::default()),
            canvas: Mutex::new(((Recipe::default().framing(), Depth::Eight, None), None)),
            earlier: Mutex::new(VecDeque::new()),
            originals: Mutex::new(VecDeque::new()),
            renders: Mutex::default(),
            export_name: Mutex::new(None),
            last_save: Mutex::new(None),
            image: Arc::new(image),
        })
    }

    /// Open a photo or a project file (`file_name` is what it is called on
    /// disk or in the browser). A project opens as its original, named as
    /// the original was, and hands back its recipe, pictures and sounds.
    pub fn open(
        id: String,
        file_name: String,
        source: Option<PathBuf>,
        bytes: &[u8],
    ) -> Result<Opened> {
        if scan::is_scan(bytes) {
            // A ScanRx frame: its finished picture is the photo. The file
            // itself is only read, as a photo is.
            let s = scan::read(std::io::Cursor::new(bytes))?;
            let name = s.name.unwrap_or_else(|| scan_name(&file_name));
            return Ok((
                Doc::new(id, name, source, &s.positive)?,
                None,
                Default::default(),
                Default::default(),
                None,
            ));
        }
        if !project::is_project(bytes) {
            return Ok((
                Doc::new(id, file_name, source, bytes)?,
                None,
                Default::default(),
                Default::default(),
                None,
            ));
        }
        let p = Project::from_bytes(bytes)?;
        let settings = p.recipe.develop_settings();
        let mut doc = Doc::developed(id, p.name, source, &p.original, &settings)?;
        doc.project = Some(file_name);
        Ok((doc, Some(p.recipe), p.pictures, p.sounds, p.smushed))
    }

    /// Whether `recipe` asks for this raw developed otherwise than it is
    /// (never for other photos).
    pub fn needs_developing(&self, recipe: &Recipe) -> bool {
        self.develop.is_some_and(|d| d != recipe.develop_settings())
    }

    /// Held while this doc's raw is being developed anew, so a second
    /// request waits and then finds the new doc rather than developing it
    /// again.
    pub fn developing(&self) -> MutexGuard<'_, ()> {
        self.developing.hold()
    }

    /// This raw developed with `recipe`'s settings: a new doc with the same
    /// id, file and names (and what Export remembers), and empty caches.
    pub fn redeveloped(&self, recipe: &Recipe) -> Result<Doc> {
        let mut doc = Doc::developed(
            self.id.clone(),
            self.name.clone(),
            self.source.clone(),
            &self.file,
            &recipe.develop_settings(),
        )?;
        doc.opened_with = self.opened_with;
        doc.project = self.project.clone();
        *doc.export_name.get_mut().unwrap_or_else(|p| p.into_inner()) = self.export_name();
        *doc.last_save.get_mut().unwrap_or_else(|p| p.into_inner()) = self.last_save();
        Ok(doc)
    }

    /// Register a new render request and return its generation number.
    pub fn begin(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// True if no newer request arrived after `generation`.
    pub fn is_current(&self, generation: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == generation
    }

    /// The same pair for zoomed crops.
    pub fn begin_zoom(&self) -> u64 {
        self.zoom_generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn is_current_zoom(&self, generation: u64) -> bool {
        self.zoom_generation.load(Ordering::SeqCst) == generation
    }

    /// The same pair for the lens.
    pub fn begin_lens(&self) -> u64 {
        self.lens_generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn is_current_lens(&self, generation: u64) -> bool {
        self.lens_generation.load(Ordering::SeqCst) == generation
    }

    /// Keep what a render did, and give the number to ask for it by.
    pub fn keep_ran(&self, ran: Ran) -> u64 {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let mut renders = self.renders.hold();
        renders.push_front((id, ran));
        renders.truncate(RENDERS_KEPT);
        id
    }

    /// Look at what render `id` did, while it is kept.
    pub fn ran<R>(&self, id: u64, look: impl FnOnce(&Ran) -> R) -> Option<R> {
        let renders = self.renders.hold();
        renders.iter().find(|(n, _)| *n == id).map(|(_, r)| look(r))
    }

    /// What this photo takes in memory; none while a render has the caches,
    /// as this must not wait for it.
    pub fn memory(&self) -> Option<Memory> {
        let cache = self.cache.try_lock().ok()?;
        let full = self.full.try_lock().ok()?;
        let earlier = self.earlier.try_lock().ok()?;
        let base = |c: &RenderCache| {
            c.base.as_ref().map_or((0, 0), |b| {
                let jams: usize = b.steps.iter().map(|(_, p)| byte_len(p)).sum();
                (b.steps.len(), byte_len(&b.raster) + jams)
            })
        };
        let (jams, mut previews) = base(&cache);
        // One picture may be held in two places: count it once.
        let mut held: Vec<&Arc<Picture>> = Vec::new();
        let mut hold = |p| {
            if !held.iter().any(|h| Arc::ptr_eq(h, p)) {
                held.push(p);
            }
        };
        full.before.iter().for_each(|(_, p)| hold(p));
        full.done.iter().for_each(|(_, p)| hold(p));
        for e in earlier.iter() {
            previews += base(&e.cache).1;
            e.done.iter().for_each(|(_, p)| hold(p));
            e.canvas.iter().for_each(&mut hold);
        }
        Some(Memory {
            file: self.file_len,
            photo: self.image.raster.bytes.len()
                + self.image.wide.as_ref().map_or(0, |w| w.bytes.len() * 2),
            jams,
            previews,
            previews_limit: STEP_CACHE_BYTES,
            fulls: held.len(),
            full: held.iter().map(|p| byte_len(p)).sum(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, RenderCache> {
        // A panic while rendering leaves at worst a stale cache; recover it.
        self.cache.hold()
    }

    fn lock_full(&self) -> MutexGuard<'_, FullCache> {
        self.full.hold()
    }

    /// Free the full-resolution rasters (another photo is being worked on),
    /// the earlier framings' too.
    fn drop_full(&self) {
        *self.lock_full() = FullCache::default();
        self.originals.hold().clear();
        for e in self.lock_earlier().iter_mut() {
            e.done = None;
        }
    }

    fn lock_earlier(&self) -> MutexGuard<'_, VecDeque<Earlier>> {
        self.earlier.hold()
    }

    /// The picture `recipe`'s steps run on: the image at the recipe's
    /// depth, cropped and shrunk to its work size. A new framing sets the current one's renders
    /// aside, and takes back its own if it was used lately (0.4.2 phase
    /// 3b); otherwise it starts with none.
    pub fn canvas(&self, recipe: &Recipe) -> Canvas<'_> {
        let mut c = self.canvas.hold();
        let framing = (
            recipe.framing(),
            recipe.depth,
            recipe.smush.as_ref().map(|s| s.picture.clone()),
        );
        if c.0 != framing {
            let mut earlier = self.lock_earlier();
            // Set the current framing aside. The picture before the step
            // being edited is not kept: only the finished render is shown.
            let done = std::mem::take(&mut *self.lock_full()).done;
            earlier.push_front(Earlier {
                framing: c.0.clone(),
                canvas: c.1.take(),
                cache: std::mem::take(&mut *self.lock()),
                done,
            });
            let back = earlier
                .iter()
                .position(|e| e.framing == framing)
                .and_then(|i| earlier.remove(i));
            earlier.truncate(EARLIER_KEPT);
            match back {
                Some(e) => {
                    *c = (framing, e.canvas);
                    *self.lock() = e.cache;
                    self.lock_full().done = e.done;
                }
                None if recipe.smush.is_some() => {
                    // The smushed picture is the canvas (checked by
                    // `Doc::smushed` before any render). One that does not
                    // fit leaves the photo's canvas, never a wrong size.
                    let photo = self.photo_size();
                    let made = recipe.smush.as_ref().and_then(|s| {
                        s.picture_for(recipe.canvas_size(photo.0, photo.1), recipe.depth)
                            .ok()
                    });
                    *c = (framing, made);
                }
                None => {
                    let img = &self.image;
                    let (w, h) = (img.raster.width, img.raster.height);
                    let whole = recipe.turns() == 0
                        && recipe.photo_tilt().is_none()
                        && recipe.crop_rect(w, h) == (0, 0, w, h)
                        && recipe.canvas_size(w, h) == (w, h);
                    // As `Recipe::render_image` does, so an export here is
                    // the CLI's: an 8-bit photo is promoted before the
                    // canvas is cut from it.
                    let made = match (recipe.depth, &img.wide) {
                        (Depth::Eight, _) => {
                            (!whole).then(|| Picture::Eight(recipe.canvas(&img.raster)))
                        }
                        (Depth::Sixteen, Some(wide)) => {
                            (!whole).then(|| Picture::Sixteen(recipe.canvas(wide)))
                        }
                        (Depth::Sixteen, None) => {
                            Some(Picture::Sixteen(recipe.canvas(&img.raster.to_16())))
                        }
                    };
                    *c = (framing, made.map(Arc::new));
                }
            }
        }
        match (&c.1, &self.image.wide) {
            (Some(p), _) => Canvas::Made(p.clone()),
            (None, _) if c.0.2.is_some() => {
                // A smushed picture that did not fit: the photo's own
                // canvas, made apart (the renders refuse it anyway).
                let unsmushed = Recipe {
                    smush: None,
                    ..recipe.clone()
                };
                drop(c);
                self.canvas(&unsmushed)
            }
            (None, Some(wide)) if c.0.1 == Depth::Sixteen => Canvas::Sixteen(wide),
            (None, _) => Canvas::Eight(&self.image.raster),
        }
    }

    /// Check that `recipe`'s smush, if any, has its picture and still fits
    /// the canvas (see `glitchrx_core::smush`).
    fn smushed(&self, recipe: &Recipe) -> Result<()> {
        if let Some(s) = &recipe.smush {
            let (w, h) = self.photo_size();
            s.picture_for(recipe.canvas_size(w, h), recipe.depth)?;
        }
        Ok(())
    }

    /// The original photo as the masks read it (`Recipe::untouched`), at
    /// `size`: the canvas before any jam. The last few are kept, so an edit
    /// to a jam does not make it anew, and the masks drawn from it stay good.
    fn untouched(&self, recipe: &Recipe, size: (usize, usize)) -> Result<Arc<Original>> {
        let one_way = recipe.smush.as_ref().filter(|s| !s.kept());
        let key = (recipe.framing(), one_way.map(|s| s.picture.clone()), size);
        let mut kept = self.originals.hold();
        if let Some(i) = kept.iter().position(|(k, _)| *k == key) {
            let found = kept.remove(i).expect("found");
            let o = found.1.clone();
            kept.push_front(found);
            return Ok(o);
        }
        let small = if recipe.smush.is_some() && one_way.is_none() {
            // Under a smush that keeps its jams, the photo's own canvas.
            let canvas = recipe.canvas(&self.image.raster);
            Picture::Eight(canvas.shrink_exact(size.0, size.1))
        } else {
            self.canvas(recipe).view().shrink_exact(size.0, size.1)
        };
        let rgb = small.to_8().into_owned().bytes;
        let o = Original::new(Area::whole(size.0, size.1), rgb);
        kept.push_front((key, o.clone()));
        kept.truncate(ORIGINALS_KEPT);
        Ok(o)
    }

    /// The photo's upright size, which masks are measured against.
    fn photo_size(&self) -> (usize, usize) {
        (self.image.raster.width, self.image.raster.height)
    }

    /// Units for a raster of `w` x `h` standing in for a canvas of
    /// `canvas` (its width and height).
    fn units(canvas: (usize, usize), w: usize, h: usize) -> Units {
        Units {
            full_width: canvas.0,
            full_height: canvas.1,
            width: w,
            height: h,
        }
    }

    /// The untouched image, fitted to `max_w` x `max_h`.
    pub fn original(&self, max_w: usize, max_h: usize) -> Raster {
        let r = &self.image.raster;
        let (w, h) = r.fit(max_w, max_h);
        r.shrink_exact(w, h)
    }

    /// Bend a preview-sized copy with `recipe`, reusing cached work. Stops
    /// with [`glitchrx_core::Error::Cancelled`] when `cancel` says so; the
    /// steps finished so far stay cached.
    pub fn preview(
        &self,
        recipe: &Recipe,
        max_w: usize,
        max_h: usize,
        cancel: Cancel<'_>,
    ) -> Result<Raster> {
        self.preview_ran(recipe, max_w, max_h, cancel, &mut Ran::default())
    }

    /// [`Doc::preview`], saying in `ran` what it did jam by jam, also when
    /// it is stopped part of the way.
    fn preview_ran(
        &self,
        recipe: &Recipe,
        max_w: usize,
        max_h: usize,
        cancel: Cancel<'_>,
        ran: &mut Ran,
    ) -> Result<Raster> {
        // Validate every step before touching the cache.
        let mut prepared = recipe.prepare_for(self.photo_size())?;
        let mut spans = recipe.spans_for(self.photo_size());
        self.smushed(recipe)?;
        let canvas = self.canvas(recipe);
        let size = canvas.fit(max_w, max_h);
        if reads_original(&prepared, &spans) {
            give_original(&mut prepared, &mut spans, &self.untouched(recipe, size)?);
        }

        let mut cache = self.lock();
        if !matches!(&cache.base, Some(b) if b.raster.size() == size) {
            cache.base = Some(Base {
                raster: canvas.view().shrink_exact(size.0, size.1),
                steps: Vec::new(),
            });
        }
        let base = cache.base.as_mut().expect("base was just set");
        let keys = step_keys(recipe, &prepared, &spans);

        // Longest prefix of steps that is already cached.
        let keep = base
            .steps
            .iter()
            .zip(&keys)
            .take_while(|((cached, _), key)| cached == *key)
            .count();
        // Drop the cache from the first difference on. A recipe that is a
        // prefix of the cached chain (the mask view asks for the picture as
        // it arrives at a step) differs nowhere, so the tail is kept.
        if keep < keys.len() {
            base.steps.truncate(keep);
        }

        // The picture after the first `n` jams, from the cache.
        let after = |n: usize| match n {
            0 => base.raster.clone(),
            n => base.steps[n - 1].1.clone(),
        };
        let mut pic = after(keep);
        // Starting inside a group that blends: the picture going into it,
        // also from the cache (every jam before `keep` is cached).
        let mut held = group::inside(&spans, keep).map(|s| after(s.start));
        let units = Self::units(canvas.size(), size.0, size.1);
        let max_cached = (STEP_CACHE_BYTES / byte_len(&pic).max(1)).max(1);
        let mut timings = Timings::new("preview", size, keep);
        *ran = Ran::from(keep, prepared.len(), size);
        for (i, (key, p)) in keys.into_iter().zip(&prepared).enumerate().skip(keep) {
            let t = Instant::now();
            if group::starting(&spans, i).is_some() {
                held = Some(pic.clone());
            }
            let mut heard = None;
            apply(p, &mut pic, &units, cancel, &mut heard)?;
            if let Some(s) = group::ending(&spans, i)
                && let Some(before) = held.take()
            {
                blend(s, &before, &mut pic, &units, cancel)?;
            }
            ran.ms.push(timings.jam(p, t));
            ran.heard.push(heard);
            if base.steps.len() < max_cached {
                base.steps.push((key, pic.clone()));
            }
        }
        timings.log();
        Ok(into_8(pic))
    }

    /// The box a preview of the whole canvas is fitted into: `max_w` x
    /// `max_h`, or with a crop of the result (D-69), larger, so that the
    /// framed part alone fills the box (at most [`MAX_WHOLE_SIDE`]).
    fn whole_box(&self, recipe: &Recipe, max_w: usize, max_h: usize) -> (usize, usize) {
        let (cw, ch) = self.canvas(recipe).size();
        let Some((_, _, rw, rh)) = recipe.result_rect(cw, ch) else {
            return (max_w, max_h);
        };
        let (fw, fh) = fit_size(rw, rh, max_w, max_h);
        let (bw, bh) = ((cw * fw).div_ceil(rw), (ch * fh).div_ceil(rh));
        fit_size(bw, bh, MAX_WHOLE_SIDE, MAX_WHOLE_SIDE)
    }

    /// A preview of what the file shows: [`Doc::preview`], then a tilt of
    /// the result, and with a crop of the result, that part of it. `ran` is told what each jam did.
    pub fn preview_framed(
        &self,
        recipe: &Recipe,
        max_w: usize,
        max_h: usize,
        cancel: Cancel<'_>,
        ran: &mut Ran,
    ) -> Result<Raster> {
        let (bw, bh) = self.whole_box(recipe, max_w, max_h);
        let whole = self.preview_ran(recipe, bw, bh, cancel, ran)?;
        // As the file is finished; the size stays the preview's.
        let part = recipe.result_rect(whole.width, whole.height);
        Ok(match (part, recipe.result_tilt()) {
            (None, None) => whole,
            (part, _) => {
                let part = part.unwrap_or((0, 0, whole.width, whole.height));
                recipe.shown_part(&whole, part)
            }
        })
    }

    /// The picture as it reaches jam `index` (from 0), over the whole canvas
    /// and sized as the preview it lies on, from the preview's cache.
    pub fn before(
        &self,
        recipe: &Recipe,
        index: usize,
        (max_w, max_h): (usize, usize),
        cancel: Cancel<'_>,
    ) -> Result<Raster> {
        recipe.validate()?;
        if index > recipe.steps.len() {
            return Err(glitchrx_core::Error::Recipe(format!(
                "there is no jam {}",
                index + 1
            )));
        }
        let (bw, bh) = self.whole_box(recipe, max_w, max_h);
        self.preview(&recipe.upto(index), bw, bh, cancel)
    }

    /// Step `index`'s mask at preview size, as coverage 0..1 per pixel, with
    /// the preview's width and height. Brightness operations read the
    /// picture as it arrives at the step, which comes from the cache. A step
    /// without a mask shows everywhere. Drawn as drawn: the mask's and its
    /// components' off switches are ignored (they change the render, not
    /// the overlay).
    pub fn mask(
        &self,
        recipe: &Recipe,
        which: MaskOf,
        max_w: usize,
        max_h: usize,
        cancel: Cancel<'_>,
    ) -> Result<(usize, usize, Vec<f32>)> {
        // A group's mask reads the picture going into its first jam, as
        // its blend does (glitchrx_core::group::Span).
        let (index, mask) = match which {
            MaskOf::Step(index) => {
                let step = recipe.steps.get(index).ok_or_else(|| {
                    glitchrx_core::Error::Recipe(format!("there is no jam {}", index + 1))
                })?;
                (index, step.mask.as_ref())
            }
            MaskOf::Group(g) => {
                let group = g.checked_sub(1).and_then(|i| recipe.groups.get(i));
                let first = recipe.steps.iter().position(|s| s.group == Some(g));
                let (Some(group), Some(first)) = (group, first) else {
                    return Err(glitchrx_core::Error::Recipe(format!(
                        "there is no group {g} with jams"
                    )));
                };
                (first, group.mask.as_ref())
            }
        };
        recipe.validate()?;
        let before = recipe.upto(index);
        // Over the whole canvas, sized as the preview it lies on.
        let (bw, bh) = self.whole_box(recipe, max_w, max_h);
        let input = self.preview(&before, bw, bh, cancel)?;
        let (w, h) = (input.width, input.height);
        // Drawn on the whole photo; moved onto the cropped canvas.
        let frame = recipe.mask_frame(self.photo_size());
        let drawn = mask.map(|m| m.as_drawn());
        let coverage = match &drawn {
            Some(m) => {
                // With the named masks and pieces it uses (0.12.0).
                let m = recipe.lists().resolve(m)?;
                let m = frame.map_or_else(|| m.clone(), |f| m.reframed(&f));
                let original = match m.reads_original() {
                    true => Some(self.untouched(recipe, (w, h))?),
                    false => None,
                };
                let kept = m.for_step(w, h, &input.bytes, original.as_deref(), cancel)?;
                Arc::unwrap_or_clone(kept)
            }
            None => vec![1.0; w * h],
        };
        // With a crop of the result, only the framed part is shown.
        Ok(match recipe.result_rect(w, h) {
            Some((x, y, rw, rh)) => {
                let rows = coverage.chunks_exact(w).skip(y).take(rh);
                let cut = rows.flat_map(|row| &row[x..x + rw]).copied().collect();
                (rw, rh, cut)
            }
            None => (w, h, coverage),
        })
    }

    /// One of a collage jam's pieces (its number in the setlist), cut out of
    /// the picture as it reaches the jam, for the page to drag about: where
    /// it lies, as shares of the whole photo the right way up (x, y, w, h),
    /// its size in pixels, and R, G, B, A bytes. It is as large as in the
    /// preview, or as on a canvas `long` pixels on its long edge if that is
    /// less: a big one is many megabytes for a phone to fetch. None while its
    /// outline covers nothing of the canvas. Its copies change nothing here.
    pub fn cutout(
        &self,
        recipe: &Recipe,
        index: usize,
        piece: usize,
        (max_w, max_h): (usize, usize),
        long: Option<usize>,
        cancel: Cancel<'_>,
    ) -> Result<Option<Cutout>> {
        let photo = self.photo_size();
        let prepared = recipe.prepare_for(photo)?;
        let Some(collage) = prepared.get(index).and_then(|p| p.collage.as_ref()) else {
            return Err(glitchrx_core::Error::Recipe(format!(
                "jam {} has no pieces",
                index + 1
            )));
        };
        // As the mask view: over the whole canvas, sized as the preview.
        let (bw, bh) = self.whole_box(recipe, max_w, max_h);
        let input = self.preview(&recipe.upto(index), bw, bh, cancel)?;
        let (w, h) = (input.width, input.height);
        let original = match collage.reads_original() {
            true => Some(self.untouched(recipe, (w, h))?),
            false => None,
        };
        let cut = collage.cutout(piece, &input.bytes, (w, h), original.as_deref(), cancel)?;
        Ok(cut.map(|(a, mut rgba)| {
            // The photo is still there under what is clear: out with it, or a
            // small piece is as big a file as the whole photo.
            for px in rgba.chunks_exact_mut(4).filter(|px| px[3] == 0) {
                px.fill(0);
            }
            let mut size = (a.w, a.h);
            if let Some(long) = long.filter(|&l| l < w.max(h)) {
                let k = long as f64 / w.max(h) as f64;
                let side = |v: usize| ((v as f64 * k).round() as usize).max(1);
                let to = (side(a.w), side(a.h));
                rgba = shrink_clear(&rgba, size, to);
                size = to;
            }
            // From shares of the canvas to shares of the photo it was cut from.
            let (fx, fy, sx, sy) = recipe
                .mask_frame(photo)
                .map_or((0.0, 0.0, 1.0, 1.0), |f| (f.x, f.y, f.sx, f.sy));
            let (w, h) = (w as f64, h as f64);
            Cutout {
                place: [
                    fx + a.x as f64 / w / sx,
                    fy + a.y as f64 / h / sy,
                    a.w as f64 / w / sx,
                    a.h as f64 / h / sy,
                ],
                size,
                rgba,
            }
        }))
    }

    /// Histograms of the picture as it arrives at step `index`, at preview
    /// size (from the cache, like the mask view): 256 counts each for red,
    /// green, blue and brightness (Rec. 709, as pixel sorting and the
    /// adjustments measure it). For the curves editor.
    pub fn histogram(
        &self,
        recipe: &Recipe,
        index: usize,
        max_w: usize,
        max_h: usize,
        cancel: Cancel<'_>,
    ) -> Result<[Vec<u32>; 4]> {
        if index > recipe.steps.len() {
            return Err(glitchrx_core::Error::Recipe(format!(
                "there is no jam {}",
                index + 1
            )));
        }
        let before = recipe.upto(index);
        let input = self.preview(&before, max_w, max_h, cancel)?;
        let mut h: [Vec<u32>; 4] = std::array::from_fn(|_| vec![0; 256]);
        for p in input.bytes.chunks_exact(3) {
            h[0][p[0] as usize] += 1;
            h[1][p[1] as usize] += 1;
            h[2][p[2] as usize] += 1;
            // Integer weights summing to 10000, rounded to the nearest level.
            let l = (2126 * p[0] as u32 + 7152 * p[1] as u32 + 722 * p[2] as u32 + 5000) / 10000;
            h[3][l as usize] += 1;
        }
        Ok(h)
    }

    /// Bend the full-resolution image, exactly as the CLI would, starting
    /// from the cache where it can ([`FullCache`]). Running the steps after
    /// a cached intermediate gives the same bytes as running them all,
    /// since each step only sees the bytes the one before it left.
    pub fn render_full(&self, recipe: &Recipe, cancel: Cancel<'_>) -> Result<Arc<Picture>> {
        self.render_full_ran(recipe, cancel, &|_, _| {}, &mut Ran::default())
    }

    /// [`Doc::render_full`], telling `progress` how many of the jams are
    /// done after each one (an export's progress bar, D-85). Jams the cache
    /// already holds count as done from the start.
    pub fn render_full_with(
        &self,
        recipe: &Recipe,
        cancel: Cancel<'_>,
        progress: &dyn Fn(usize, usize),
    ) -> Result<Arc<Picture>> {
        self.render_full_ran(recipe, cancel, progress, &mut Ran::default())
    }

    /// [`Doc::render_full_with`], saying in `ran` what it did jam by jam,
    /// also when it is stopped part of the way.
    pub fn render_full_ran(
        &self,
        recipe: &Recipe,
        cancel: Cancel<'_>,
        progress: &dyn Fn(usize, usize),
        ran: &mut Ran,
    ) -> Result<Arc<Picture>> {
        let mut prepared = recipe.prepare_for(self.photo_size())?;
        let mut spans = recipe.spans_for(self.photo_size());
        self.smushed(recipe)?;
        let canvas = self.canvas(recipe);
        if reads_original(&prepared, &spans) {
            let original = self.untouched(recipe, canvas.size())?;
            give_original(&mut prepared, &mut spans, &original);
        }
        let keys = step_keys(recipe, &prepared, &spans);
        let (start, mut pic, edit) = {
            let mut full = self.lock_full();
            if let Some((done, picture)) = &full.done
                && *done == keys
            {
                *ran = Ran::from(keys.len(), keys.len(), canvas.size());
                return Ok(picture.clone());
            }
            // With nothing to compare with yet, guess the last step: it is
            // the one usually being tuned.
            let edit = if full.last.is_empty() {
                keys.len().saturating_sub(1)
            } else {
                full.last
                    .iter()
                    .zip(&keys)
                    .take_while(|(a, b)| a == b)
                    .count()
            };
            // Inside a group that blends, keep the picture going into the
            // group instead: its blend needs that one.
            let edit = group::inside(&spans, edit).map_or(edit, |s| s.start);
            full.last = keys.clone();
            match &full.before {
                Some((k, b)) if keys.starts_with(k) && group::inside(&spans, k.len()).is_none() => {
                    (k.len(), b.as_ref().clone(), edit)
                }
                _ => (0, canvas.view().to_picture(), edit),
            }
        };
        let mut held = None;
        let (w, h) = canvas.size();
        let units = Self::units((w, h), w, h);
        progress(start, prepared.len());
        let mut timings = Timings::new("full", (w, h), start);
        *ran = Ran::from(start, prepared.len(), (w, h));
        for (i, p) in prepared.iter().enumerate().skip(start) {
            if i == edit && i > start {
                // Keep the picture as it arrives at the step being edited,
                // so the next change to it starts here. Stored at once, so
                // it survives a cancel.
                self.lock_full().before = Some((keys[..i].to_vec(), Arc::new(pic.clone())));
            }
            let t = Instant::now();
            if group::starting(&spans, i).is_some() {
                held = Some(pic.clone());
            }
            let mut heard = None;
            apply(p, &mut pic, &units, cancel, &mut heard)?;
            if let Some(s) = group::ending(&spans, i)
                && let Some(before) = held.take()
            {
                blend(s, &before, &mut pic, &units, cancel)?;
            }
            ran.ms.push(timings.jam(p, t));
            ran.heard.push(heard);
            progress(i + 1, prepared.len());
        }
        timings.log();
        let picture = Arc::new(pic);
        self.lock_full().done = Some((keys, picture.clone()));
        Ok(picture)
    }
}

/// How many renders' [`Ran`] a photo keeps: the page asks right after one,
/// and zoomed tiles may finish in between.
const RENDERS_KEPT: usize = 8;

/// What a photo takes in memory, in bytes ([`Doc::memory`]).
#[derive(Debug, serde::Serialize)]
pub struct Memory {
    /// The file as it was opened, kept for project files.
    pub file: usize,
    /// The photo, decoded.
    pub photo: usize,
    /// Jams whose preview is kept, and all previews' size.
    pub jams: usize,
    pub previews: usize,
    /// The most one framing's previews may take.
    pub previews_limit: usize,
    /// Full-size pictures kept, and their size.
    pub fulls: usize,
    pub full: usize,
}

/// What a render did, jam by jam, for the page's opened bottom bar. A
/// render that was stopped has times for the jams it finished: the next one
/// is where it stopped.
#[derive(Debug, Default)]
pub struct Ran {
    /// Jams whose picture was already in the cache, from the top.
    pub kept: usize,
    /// Jams in the setlist sent.
    pub total: usize,
    /// How long each jam that ran took, in ms, in order after the kept ones.
    /// A group's blend counts in its last jam.
    pub ms: Vec<f64>,
    /// The bytes each of those read and wrote, a short stretch of them.
    pub heard: Vec<Option<Heard>>,
    /// The size it ran at.
    pub size: (usize, usize),
}

impl Ran {
    fn from(kept: usize, total: usize, size: (usize, usize)) -> Ran {
        Ran {
            kept,
            total,
            size,
            ..Ran::default()
        }
    }

    /// As the `X-Jams` header: `3/5 412.0,1204.3`.
    pub fn header(&self) -> String {
        let ms: Vec<String> = self.ms.iter().map(|ms| format!("{ms:.1}")).collect();
        format!("{}/{} {}", self.kept, self.total, ms.join(","))
    }
}

/// How long a render took, for the log:
///
/// ```text
/// INFO glitchrx_serve::docs: rendered what="preview" size=1600x1067 jams=5 cached=3 ms=1616
/// ```
///
/// With `GLITCHRX_TIMINGS` set (0.4.2 phase 3a), or at debug, each jam's
/// own time is there too: `each="echo 412 ms, flanger 1204 ms"`.
struct Timings {
    /// Each jam's time as well, not only the whole.
    each: bool,
    what: &'static str,
    size: (usize, usize),
    cached: usize,
    jams: Vec<(&'static str, f64)>,
}

impl Timings {
    fn new(what: &'static str, size: (usize, usize), cached: usize) -> Timings {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let each = *ON.get_or_init(|| {
            std::env::var_os("GLITCHRX_TIMINGS").is_some_and(|v| !v.is_empty() && v != "0")
        });
        Timings {
            each,
            what,
            size,
            cached,
            jams: Vec::new(),
        }
    }

    /// A jam just finished, started at `t`: how long it took, in ms.
    fn jam(&mut self, p: &Prepared, t: Instant) -> f64 {
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        self.jams.push((p.info.id, ms));
        ms
    }

    fn log(&self) {
        // Everything cached: nothing was rendered.
        if self.jams.is_empty() {
            return;
        }
        let total: f64 = self.jams.iter().map(|(_, ms)| ms).sum();
        let each = (self.each || tracing::enabled!(tracing::Level::DEBUG)).then(|| {
            let each: Vec<String> = self
                .jams
                .iter()
                .map(|(id, ms)| format!("{id} {ms:.0} ms"))
                .collect();
            each.join(", ")
        });
        tracing::info!(
            what = self.what,
            size = %format_args!("{}x{}", self.size.0, self.size.1),
            jams = self.cached + self.jams.len(),
            cached = self.cached,
            ms = total.round() as u64,
            each,
            "rendered"
        );
    }
}

/// Each step of `recipe` with the sample format it runs with: what decides
/// the bytes it gives, and so what the caches compare.
fn step_keys(recipe: &Recipe, prepared: &[Prepared], spans: &[Span]) -> Vec<StepKey> {
    recipe
        .steps
        .iter()
        .zip(prepared)
        .enumerate()
        .map(|(i, (s, p))| {
            let mut s = s.clone();
            // Being in a group changes nothing by itself (and the group's
            // number moves as others come and go)...
            s.group = None;
            // ...but a group's blend changes the picture after its last
            // jam (0.10.0).
            if let Some(g) = group::ending(spans, i) {
                s.params
                    .insert("\u{0}group".into(), format!("{} {:?}", g.opacity, g.mask));
            }
            // What a named mask or a piece holds: the jam only has its
            // number (0.12.0).
            if s.mask.as_ref().is_some_and(Mask::is_new) {
                s.params.insert("\u{0}mask".into(), format!("{:?}", p.mask));
            }
            if let Some(c) = &p.collage {
                s.params.insert("\u{0}piece".into(), format!("{c:?}"));
            }
            // A jam whose picture is missing gives other bytes than with
            // it: marked so, the cache never mixes the two.
            if let Some((id, _)) = p.effect.picture()
                && !p.pictures.contains(id)
            {
                s.params.insert("\u{0}missing".into(), id.to_string());
            }
            // The same for a sound (which wins over a picture).
            if let Some((id, _, _)) = p.effect.sound()
                && !p.sounds.contains(id)
            {
                s.params.insert("\u{0}missing-sound".into(), id.to_string());
            }
            // The pixel layout (0.10.0) the jam reads in, which may be
            // the setlist's rather than its own.
            if !p.layout.is_normal() {
                s.params.insert("\u{0}layout".into(), p.layout.name());
            }
            (s, p.encoding, p.channels)
        })
        .collect()
}

/// The set of open documents, most recently used first.
pub struct Store {
    docs: Mutex<VecDeque<Arc<Doc>>>,
    max_docs: usize,
}

impl Store {
    pub fn new(max_docs: usize) -> Store {
        Store {
            docs: Mutex::new(VecDeque::new()),
            max_docs: max_docs.max(1),
        }
    }

    fn lock(&self) -> MutexGuard<'_, VecDeque<Arc<Doc>>> {
        self.docs.hold()
    }

    /// Add a document, closing the least recently used one if full. The
    /// others keep their preview caches but drop their full-resolution
    /// rasters: only the photo being worked on needs them.
    pub fn insert(&self, doc: Doc) -> Arc<Doc> {
        let doc = Arc::new(doc);
        let mut docs = self.lock();
        for other in docs.iter() {
            other.drop_full();
        }
        docs.push_front(doc.clone());
        docs.truncate(self.max_docs);
        doc
    }

    /// Put `doc` in place of the document with its id (a raw developed
    /// anew), keeping its place as the most recently used.
    pub fn replace(&self, doc: Doc) -> Arc<Doc> {
        let doc = Arc::new(doc);
        let mut docs = self.lock();
        docs.retain(|d| d.id != doc.id);
        docs.push_front(doc.clone());
        doc
    }

    /// Look up a document and mark it as recently used.
    pub fn get(&self, id: &str) -> Option<Arc<Doc>> {
        let mut docs = self.lock();
        let pos = docs.iter().position(|d| d.id == id)?;
        let doc = docs.remove(pos)?;
        docs.push_front(doc.clone());
        Some(doc)
    }
}

/// A random hex string with `bytes` bytes of entropy, for document ids and
/// auto-generated tokens. Reads the OS generator where there is one.
pub fn random_hex(bytes: usize) -> String {
    use std::hash::{BuildHasher, RandomState};
    use std::io::Read;

    let mut buf = vec![0u8; bytes];
    let ok = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut buf))
        .is_ok();
    if !ok {
        // RandomState is keyed from OS randomness once per process; hashing
        // a counter with fresh states gives unpredictable bytes everywhere.
        for (i, chunk) in buf.chunks_mut(8).enumerate() {
            let h = RandomState::new().hash_one(i).to_le_bytes();
            chunk.copy_from_slice(&h[..chunk.len()]);
        }
    }
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use glitchrx_core::layout::Layout;
    use glitchrx_core::recipe::NEVER;

    fn fixture(name: &str) -> Vec<u8> {
        let path = format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read(path).unwrap()
    }

    fn doc(name: &str) -> Doc {
        Doc::new("t".into(), name.into(), None, &fixture(name)).unwrap()
    }

    fn recipe(steps: &[(&str, &str, u64)], encoding: Encoding) -> Recipe {
        Recipe {
            encoding,
            steps: steps
                .iter()
                .map(|(e, p, s)| Step::new(e, p, *s).unwrap())
                .collect(),
            ..Recipe::default()
        }
    }

    /// Every other pixel clear: half as solid, and the same color.
    #[test]
    fn a_smaller_cutout_keeps_its_color_to_the_edge() {
        let two = [200, 40, 10, 255, 0, 0, 0, 0];
        for px in shrink_clear(&two.repeat(16), (8, 4), (4, 2)).chunks_exact(4) {
            for (v, want) in px.iter().zip([200u8, 40, 10, 128]) {
                assert!(v.abs_diff(want) <= 2, "{px:?}");
            }
        }
    }

    /// Whatever order edits arrive in, the cached preview equals a fresh
    /// run of the recipe on the same preview-sized raster.
    #[test]
    fn cached_preview_matches_a_fresh_run() {
        let d = doc("baseline-420.jpg");
        let sequence = [
            recipe(&[("echo", "", 1)], Encoding::U8),
            recipe(&[("echo", "", 1), ("shift", "", 2)], Encoding::U8),
            recipe(&[("echo", "", 1), ("shift", "by=50", 2)], Encoding::U8),
            recipe(
                &[("echo", "", 1), ("shift", "by=50", 2), ("stutter", "", 3)],
                Encoding::U8,
            ),
            recipe(
                &[("echo", "decay=0.9", 1), ("shift", "by=50", 2)],
                Encoding::U8,
            ),
            // Same steps, different recipe-wide encoding: must not reuse.
            recipe(
                &[("echo", "decay=0.9", 1), ("shift", "by=50", 2)],
                Encoding::ULaw,
            ),
            recipe(&[], Encoding::U8),
            recipe(&[("backwards", "", 4)], Encoding::S16Le),
            // The same jams in other pixel layouts (0.10.0): the
            // setlist's, then a jam's own.
            Recipe {
                layout: Layout::parse("bmp+8bit").unwrap(),
                ..recipe(
                    &[("echo", "decay=0.9", 1), ("shift", "by=50", 2)],
                    Encoding::U8,
                )
            },
            Recipe {
                layout: Layout::Planar,
                ..recipe(
                    &[("echo", "decay=0.9", 1), ("shift", "by=50", 2)],
                    Encoding::U8,
                )
            },
            recipe(
                &[("echo", "decay=0.9,layout=bmp", 1), ("shift", "by=50", 2)],
                Encoding::U8,
            ),
        ];
        for (w, h) in [(120, 120), (480, 480), (120, 120)] {
            for r in &sequence {
                let got = d.preview(r, w, h, NEVER).unwrap();
                let mut want = d.original(w, h);
                let units = Doc::units(d.photo_size(), want.width, want.height);
                r.apply_with(&mut want.bytes, &units, NEVER).unwrap();
                assert_eq!(got, want, "{r:?} at {w}x{h}");
            }
        }
    }

    /// At 16 bits (D-97): a 16-bit photo, and an 8-bit one promoted, render
    /// in full exactly as the CLI renders them (`Recipe::render_image`),
    /// with a work size and a crop too, and cached previews equal fresh
    /// runs, rounded to 8 bits to be shown.
    #[test]
    fn sixteen_bits_render_as_the_cli_does() {
        for name in ["rgb16.png", "baseline-420.jpg"] {
            let d = doc(name);
            let mut r = recipe(
                &[("levels", "black=20,gamma=1.3", 1), ("echo", "", 2)],
                Encoding::U8,
            );
            r.depth = Depth::Sixteen;
            for (work, crop) in [(None, None), (Some(100), None), (Some(100), Some(0.2))] {
                r.work_size = work;
                r.crop = crop.map(|x| recipe::Crop {
                    x,
                    y: 0.0,
                    w: 0.7,
                    h: 1.0,
                });
                let want = r.render_image(&d.image).unwrap();
                assert_eq!(want.depth(), Depth::Sixteen);
                // render_image includes the scale back and crop of the
                // result (none here): the bent canvas is the picture.
                assert_eq!(
                    *d.render_full(&r, NEVER).unwrap(),
                    want,
                    "{name} {work:?} {crop:?}"
                );
                let got = d.preview(&r, 120, 120, NEVER).unwrap();
                let canvas = d.canvas(&r);
                let size = canvas.fit(120, 120);
                let mut small = canvas.view().shrink_exact(size.0, size.1);
                let units = Doc::units(canvas.size(), size.0, size.1);
                for p in r.prepare_for(d.photo_size()).unwrap() {
                    apply(&p, &mut small, &units, NEVER, &mut None).unwrap();
                }
                assert_eq!(got, into_8(small), "{name} {work:?} {crop:?}");
            }
            // Back at 8 bits, the 8-bit render.
            r.depth = Depth::Eight;
            let full = d.render_full(&r, NEVER).unwrap();
            assert_eq!(*full, Picture::Eight(r.render(&d.image.raster).unwrap()));
        }
    }

    /// A group that blends (0.10.0) renders as the core renders it, in
    /// full and in previews, whichever jam is edited: one inside the group
    /// makes the caches start inside it, and they must find the picture
    /// going into the group for its blend.
    #[test]
    fn groups_render_as_the_core_does_from_any_cached_jam() {
        let d = doc("baseline-420.jpg");
        let with = |seeds: [u64; 4], opacity: f64| {
            let mut r = recipe(
                &[
                    ("echo", "", seeds[0]),
                    ("shift", "hits=6", seeds[1]),
                    ("stutter", "hits=3", seeds[2]),
                    ("echo", "delay=0.2rows", seeds[3]),
                ],
                Encoding::U8,
            );
            r.groups.push(glitchrx_core::group::Group {
                opacity,
                ..Default::default()
            });
            r.steps[1].group = Some(1);
            r.steps[2].group = Some(1);
            r
        };
        let fresh = |r: &Recipe| {
            let canvas = d.canvas(r);
            let size = canvas.fit(120, 120);
            let mut small = canvas.view().shrink_exact(size.0, size.1);
            let units = Doc::units(canvas.size(), size.0, size.1);
            match &mut small {
                Picture::Eight(x) => glitchrx_core::recipe::run_all(
                    &r.prepare_for(d.photo_size()).unwrap(),
                    &r.spans_for(d.photo_size()),
                    &mut x.bytes,
                    &units,
                    NEVER,
                )
                .unwrap(),
                Picture::Sixteen(_) => unreachable!(),
            }
            into_8(small)
        };
        // Edit the jam after the group, then inside it (its last jam, its
        // first), then the group's opacity, then the jam before it.
        for r in [
            with([1, 2, 3, 4], 0.5),
            with([1, 2, 3, 5], 0.5),
            with([1, 2, 6, 5], 0.5),
            with([1, 2, 7, 5], 0.5),
            with([1, 8, 7, 5], 0.5),
            with([1, 8, 7, 5], 0.25),
            with([9, 8, 7, 5], 0.25),
        ] {
            assert_eq!(
                *d.render_full(&r, NEVER).unwrap(),
                Picture::Eight(r.render(&d.image.raster).unwrap())
            );
            assert_eq!(d.preview(&r, 120, 120, NEVER).unwrap(), fresh(&r));
        }
    }

    #[test]
    fn a_smush_renders_as_its_jams_did_and_unsmush_comes_back() {
        use glitchrx_core::smush::Smush;
        let d = doc("baseline-420.jpg");
        let mut plain = recipe(
            &[
                ("echo", "", 1),
                ("shift", "hits=6", 2),
                ("echo", "delay=0.2rows", 3),
            ],
            Encoding::U8,
        );
        plain.work_size = Some(200);
        let whole = d.render_full(&plain, NEVER).unwrap();
        // Smush the first two, kept, as the endpoint does.
        let top = d.render_full(&plain.upto(2), NEVER).unwrap();
        let mut r = plain.clone();
        r.smush = Some(Smush::new(top, 2, plain.steps[..2].to_vec()));
        r.steps = plain.steps[2..].to_vec();
        assert_eq!(*d.render_full(&r, NEVER).unwrap(), *whole);
        // The preview runs the jam below on the smushed picture, shrunk.
        let small = d.preview(&r, 120, 120, NEVER).unwrap();
        assert!(small.width <= 120 && small.height <= 120);
        // Unsmushed: the jams again, from the photo.
        assert_eq!(*d.render_full(&r.unsmushed(), NEVER).unwrap(), *whole);
        // A canvas that changed under the smush is refused.
        let mut moved = r.clone();
        moved.work_size = Some(100);
        assert!(d.render_full(&moved, NEVER).is_err());
        assert!(d.preview(&moved, 120, 120, NEVER).is_err());
    }

    #[test]
    fn full_render_matches_apply() {
        let d = doc("rgb8.png");
        let r = recipe(&[("reverb", "", 9)], Encoding::S8);
        let mut want = d.image.raster.clone();
        r.apply(&mut want).unwrap();
        assert_eq!(*d.render_full(&r, NEVER).unwrap(), Picture::Eight(want));
    }

    /// What a render says it did: every jam the first time, only the edited
    /// one after that, none when nothing changed, and where it stopped.
    #[test]
    fn a_render_says_what_each_jam_did() {
        let d = doc("baseline-420.jpg");
        let at = |seed| {
            recipe(
                &[("echo", "", 1), ("shift", "", 2), ("stutter", "", seed)],
                Encoding::U8,
            )
        };
        let live = |r: &Recipe| {
            let mut ran = Ran::default();
            d.preview_framed(r, 120, 120, NEVER, &mut ran).unwrap();
            (ran.kept, ran.total, ran.ms.len())
        };
        let exact = |r: &Recipe| {
            let mut ran = Ran::default();
            d.render_full_ran(r, NEVER, &|_, _| {}, &mut ran).unwrap();
            (ran.kept, ran.total, ran.ms.len())
        };
        assert_eq!(live(&at(3)), (0, 3, 3));
        assert_eq!(live(&at(4)), (2, 3, 1));
        assert_eq!(live(&at(4)), (3, 3, 0));
        assert_eq!(exact(&at(3)), (0, 3, 3));
        assert_eq!(exact(&at(4)), (2, 3, 1));
        assert_eq!(exact(&at(4)), (3, 3, 0));

        // Stopped at once, in the first jam it had to run.
        let mut ran = Ran::default();
        let r = recipe(&[("echo", "", 9), ("shift", "", 2)], Encoding::U8);
        assert!(
            d.render_full_ran(&r, &|| true, &|_, _| {}, &mut ran)
                .is_err()
        );
        assert_eq!((ran.kept, ran.total, ran.ms.len()), (0, 2, 0));

        let ran = Ran {
            kept: 1,
            total: 3,
            ms: vec![412.04, 7.0],
            ..Ran::default()
        };
        assert_eq!(ran.header(), "1/3 412.0,7.0");
    }

    /// Whatever order edits arrive in, and even after a cancelled render,
    /// the cached full render equals a fresh run of the recipe.
    #[test]
    fn cached_full_render_matches_a_fresh_run() {
        let d = doc("baseline-420.jpg");
        // Banded steps (D-56 made the whole picture the default): many
        // windows, so the cancelled render below stops part of the way.
        let sequence = [
            recipe(
                &[
                    ("echo", "", 1),
                    ("shift", "hits=6", 2),
                    ("stutter", "hits=3", 3),
                ],
                Encoding::U8,
            ),
            // Edit the last step twice: the second starts from the cache.
            recipe(
                &[
                    ("echo", "", 1),
                    ("shift", "hits=6", 2),
                    ("stutter", "hits=3", 4),
                ],
                Encoding::U8,
            ),
            recipe(
                &[
                    ("echo", "", 1),
                    ("shift", "hits=6", 2),
                    ("stutter", "hits=3", 5),
                ],
                Encoding::U8,
            ),
            // Then an earlier one, then one past the cached picture.
            recipe(
                &[
                    ("echo", "", 1),
                    ("shift", "by=9,hits=6", 2),
                    ("stutter", "hits=3", 5),
                ],
                Encoding::U8,
            ),
            recipe(
                &[
                    ("echo", "", 1),
                    ("shift", "by=9,hits=6", 2),
                    ("stutter", "hits=3", 6),
                ],
                Encoding::U8,
            ),
            // A step added, one removed, the encoding changed, none left.
            recipe(
                &[
                    ("echo", "", 1),
                    ("shift", "by=9,hits=6", 2),
                    ("stutter", "hits=3", 6),
                    ("invert", "hits=4", 7),
                ],
                Encoding::U8,
            ),
            recipe(
                &[("echo", "", 1), ("shift", "by=9,hits=6", 2)],
                Encoding::U8,
            ),
            recipe(
                &[("echo", "", 1), ("shift", "by=9,hits=6", 2)],
                Encoding::ULaw,
            ),
            recipe(&[], Encoding::U8),
            recipe(
                &[("echo", "", 1), ("shift", "by=9,hits=6", 2)],
                Encoding::U8,
            ),
        ];
        for (i, r) in sequence.iter().enumerate() {
            if i == 4 {
                // Cancel part of the way through first.
                let calls = AtomicU64::new(0);
                let stop = || calls.fetch_add(1, Ordering::SeqCst) >= 3;
                assert!(d.render_full(r, &stop).is_err());
            }
            let got = d.render_full(r, NEVER).unwrap();
            let mut want = d.image.raster.clone();
            r.apply(&mut want).unwrap();
            assert_eq!(*got, Picture::Eight(want), "edit {i}: {r:?}");
        }
    }

    /// An export's progress: every jam reported as it finishes, and jams
    /// the cache holds counted as done from the start (D-85).
    /// Switching work size and back finds the render made before (0.4.2
    /// phase 3b), up to three framings; a fourth pushes the oldest out.
    /// Each kept render still equals a fresh run.
    #[test]
    fn switching_work_size_back_keeps_its_render() {
        let d = doc("baseline-420.jpg");
        let at = |size: Option<u32>| {
            let mut r = recipe(&[("echo", "", 1), ("invert", "", 2)], Encoding::U8);
            r.work_size = size;
            r
        };
        let full = d.render_full(&at(None), NEVER).unwrap();
        let small = d.render_full(&at(Some(64)), NEVER).unwrap();
        assert!(!Arc::ptr_eq(&full, &small));
        // Back to Full, and to 64: the same renders, not new ones.
        assert!(Arc::ptr_eq(
            &full,
            &d.render_full(&at(None), NEVER).unwrap()
        ));
        assert!(Arc::ptr_eq(
            &small,
            &d.render_full(&at(Some(64)), NEVER).unwrap()
        ));
        let mut want = d.canvas(&at(Some(64))).view().to_picture();
        let Picture::Eight(ref mut w) = want else {
            panic!("an 8-bit canvas")
        };
        at(Some(64)).apply(w).unwrap();
        assert_eq!(*small, want);
        // Two more framings: Full, the oldest, is no longer kept.
        d.render_full(&at(Some(48)), NEVER).unwrap();
        d.render_full(&at(Some(32)), NEVER).unwrap();
        let again = d.render_full(&at(None), NEVER).unwrap();
        assert!(!Arc::ptr_eq(&full, &again));
        assert_eq!(*again, *full);
    }

    #[test]
    fn full_render_reports_each_jam() {
        let d = doc("baseline-420.jpg");
        let r = recipe(
            &[("echo", "", 1), ("invert", "", 2), ("bitcrush", "", 3)],
            Encoding::U8,
        );
        let seen = std::sync::Mutex::new(Vec::new());
        let log = |done: usize, total: usize| seen.lock().unwrap().push((done, total));
        d.render_full_with(&r, NEVER, &log).unwrap();
        assert_eq!(*seen.lock().unwrap(), [(0, 3), (1, 3), (2, 3), (3, 3)]);
        // The same recipe again comes from the cache, all done at once.
        seen.lock().unwrap().clear();
        d.render_full_with(&r, NEVER, &log).unwrap();
        assert!(seen.lock().unwrap().is_empty());
    }

    /// Editing one step keeps the picture before it; asking again for the
    /// same recipe (a pan, an export) gives back the finished render.
    #[test]
    fn full_cache_keeps_the_edit_point_and_the_result() {
        let d = doc("baseline-420.jpg");
        let at = |s: u64| {
            recipe(
                &[("echo", "", 1), ("shift", "", 2), ("stutter", "", s)],
                Encoding::U8,
            )
        };
        let before = || d.lock_full().before.as_ref().map(|b| b.0.len());
        d.render_full(&at(3), NEVER).unwrap();
        assert_eq!(before(), Some(2), "a first render guesses the last step");
        d.render_full(&at(4), NEVER).unwrap();
        assert_eq!(before(), Some(2));
        // Editing the middle step moves the kept picture back to it.
        let mut middle = at(4);
        middle.steps[1] = Step::new("shift", "by=9", 2).unwrap();
        d.render_full(&middle, NEVER).unwrap();
        assert_eq!(before(), Some(1));
        let a = d.render_full(&at(5), NEVER).unwrap();
        let b = d.render_full(&at(5), NEVER).unwrap();
        assert!(Arc::ptr_eq(&a, &b), "the same recipe is not rendered twice");
    }

    #[test]
    fn opening_a_photo_drops_the_others_full_renders() {
        let store = Store::new(3);
        let a = store.insert(doc("baseline-420.jpg"));
        a.render_full(&recipe(&[("echo", "", 1)], Encoding::U8), NEVER)
            .unwrap();
        assert!(a.lock_full().done.is_some());
        store.insert(doc("grayscale.jpg"));
        assert!(a.lock_full().done.is_none());
    }

    #[test]
    fn cancelled_preview_is_an_error_and_cache_survives() {
        let d = doc("baseline-420.jpg");
        let r = recipe(&[("echo", "", 1)], Encoding::U8);
        let err = d.preview(&r, 200, 200, &|| true);
        assert!(matches!(err, Err(glitchrx_core::Error::Cancelled)));
        assert!(d.preview(&r, 200, 200, NEVER).is_ok());
    }

    #[test]
    fn bad_step_is_an_error_not_a_panic() {
        let d = doc("grayscale.jpg");
        let mut r = recipe(&[("echo", "", 1)], Encoding::U8);
        r.steps[0].params.insert("decay".into(), "7".into());
        assert!(d.preview(&r, 100, 100, NEVER).is_err());
    }

    #[test]
    fn store_evicts_least_recently_used() {
        let store = Store::new(2);
        let make = |id: &str| {
            Doc::new(id.into(), "x.jpg".into(), None, &fixture("grayscale.jpg")).unwrap()
        };
        store.insert(make("a"));
        store.insert(make("b"));
        assert!(store.get("a").is_some()); // a is now most recent
        store.insert(make("c")); // evicts b
        assert!(store.get("b").is_none());
        assert!(store.get("a").is_some());
        assert!(store.get("c").is_some());
    }

    #[test]
    fn generations_supersede() {
        let d = doc("grayscale.jpg");
        let first = d.begin();
        let second = d.begin();
        assert!(!d.is_current(first));
        assert!(d.is_current(second));
    }

    #[test]
    fn random_hex_has_requested_length() {
        let a = random_hex(16);
        assert_eq!(a.len(), 32);
        assert_ne!(a, random_hex(16));
    }

    /// A group's mask view is its own mask, over the picture going into
    /// its first jam; asking for a group that is not there says so.
    #[test]
    fn the_mask_view_shows_a_groups_mask() {
        use glitchrx_core::mask::{Mask, MaskOp, Mode, Shape};
        let d = doc("baseline-420.jpg");
        let mut r = recipe(
            &[("echo", "", 1), ("shift", "", 2), ("stutter", "", 3)],
            Encoding::U8,
        );
        // The left half.
        let half = Mask {
            invert: false,
            off: false,
            ops: vec![MaskOp::new(
                Shape::Rect {
                    center: [0.25, 0.5],
                    size: [0.5, 1.0],
                    angle: 0.0,
                },
                Mode::Add,
            )],
        };
        r.groups.push(glitchrx_core::group::Group {
            mask: Some(half),
            ..Default::default()
        });
        r.steps[1].group = Some(1);
        r.steps[2].group = Some(1);
        let (w, h, m) = d.mask(&r, MaskOf::Group(1), 120, 120, NEVER).unwrap();
        assert_eq!(m.len(), w * h);
        let row = &m[(h / 2) * w..(h / 2 + 1) * w];
        assert!(row[2] > 0.9 && row[w - 3] < 0.1, "left half covered");
        // A jam with no mask is covered all over.
        let (_, _, jam) = d.mask(&r, MaskOf::Step(1), 120, 120, NEVER).unwrap();
        assert!(jam.iter().all(|&v| v == 1.0));
        assert!(d.mask(&r, MaskOf::Group(2), 120, 120, NEVER).is_err());
    }

    /// Jams name masks and pieces by number, so a change to a list leaves
    /// them equal: the caches must see it all the same, and draw what a
    /// fresh run draws, at either size.
    #[test]
    fn a_change_to_a_named_mask_or_a_piece_renders_anew() {
        let d = doc("baseline-420.jpg");
        let text = include_str!("../../glitchrx-core/tests/collage.toml");
        let first = Recipe::from_toml(text).unwrap();
        let mut moved = first.clone();
        moved.pieces[0].copies[0].offset = [0.35, 0.1];
        let mut grown = first.clone();
        grown.masks[0].ops[0].grow = 0.03;
        let mut inverted = first.clone();
        inverted.masks[1].invert = false;
        let mut seen = Vec::new();
        for r in [&first, &moved, &grown, &inverted, &first] {
            let full = d.render_full(r, NEVER).unwrap();
            assert!(*full == Picture::Eight(r.render(&d.image.raster).unwrap()));
            let small = d.preview(r, 160, 160, NEVER).unwrap();
            let fresh = doc("baseline-420.jpg");
            assert!(small == fresh.preview(r, 160, 160, NEVER).unwrap());
            // The mask view can show it too.
            d.mask(r, MaskOf::Step(1), 160, 160, NEVER).unwrap();
            seen.push(small.bytes);
        }
        assert_eq!(seen[0], seen[4]);
        assert!(seen[1] != seen[0] && seen[2] != seen[0] && seen[3] != seen[0]);
    }

    /// Asking for the picture before a step (the mask view does) keeps the
    /// steps after it cached.
    #[test]
    fn a_prefix_keeps_the_cached_tail() {
        let d = doc("baseline-420.jpg");
        let full = recipe(
            &[("echo", "", 1), ("shift", "", 2), ("stutter", "", 3)],
            Encoding::U8,
        );
        d.preview(&full, 120, 120, NEVER).unwrap();
        d.mask(&full, MaskOf::Step(1), 120, 120, NEVER).unwrap();
        let cached = d.lock().base.as_ref().unwrap().steps.len();
        assert_eq!(cached, 3);
    }
}
