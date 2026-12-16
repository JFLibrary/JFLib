// view -- the plan in the window: render2d in a ui.gpu_view, as render2dtest's demo does it (docs/RENDER2D.md "Ohne GPU
// in der Oberfläche").  The drawing (draw.rs) is made without a device, hangs on the view's device while there is one
// (attach, detach) and paints itself through the CPU path where there is none (jfgui_GPU=0, headless scripts with
// --no-gpu, a lost device).  On top: the overlay of each frame (the line being drawn, the snap's marker, the grips of the
// selection, the selection box, the measure, the finding's ring) and the furniture (scale bar, north arrow), placed
// again when the camera changes.  lib/ui knows nothing of render2d.

use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use gpu::{ColorAttachment, CommandEncoder, Device, GpuError, Load, SubmitId};
use render2d::{Camera, Cap, Grip, Join, Renderer, RendererDesc, Scene, SnapKind, Space, Style, Unit};
use ui::*;

use crate::draw::{Drawing, OUTSIDE};
use crate::geo::P;

/// what the overlay shows this frame (set by the editor)
#[derive(Clone, Default, PartialEq)]
pub struct Marks {
    /// the line or area being drawn, the point under the pointer last
    pub draft: Vec<P>,
    pub draft_closed: bool,
    /// the snap under the pointer: an object snap's kind (None: the grid's)
    pub snap: Option<(Option<SnapKind>, P)>,
    /// grips of the selection
    pub grips: Vec<(P, Grip)>,
    /// a selection box (px of the view)
    pub boxed: Option<(P, P)>,
    /// the measure's points
    pub measure: Vec<P>,
    /// the chosen finding's place and radius
    pub ring: Option<(P, f64)>,
}

pub struct View {
    pub cam: Camera,
    pub size: (u32, u32),
    pub dev: Option<Device>,
    pub r: Option<Renderer>,
    /// (a RefCell: GpuContent::paint has &self, the CPU path needs the scene mutable)
    pub d: RefCell<Drawing>,
    pub marks: Marks,
    pub grid: bool,
    /// the names shown (Ansicht › Namen)
    pub labels: bool,
    /// where the furniture and the grid were placed last
    placed: Cell<Option<(Camera, (u32, u32), bool, bool)>>,
    pub paints: Cell<u32>,
}

fn style(color: u32, width: f32) -> Style {
    let mut s = Style::new(color);
    s.width = width;
    s.unit = Unit::Px;
    s.cap = Cap::Round;
    s.join = Join::Round;
    s
}

impl View {
    pub fn new(d: Drawing) -> View {
        View { cam: Camera::new([0.0, 0.0], 4.0), size: (0, 0), dev: None, r: None, d: RefCell::new(d), marks: Marks::default(), grid: true, labels: true, placed: Cell::new(None), paints: Cell::new(0) }
    }

    /// the camera that shows a box with a margin
    pub fn fit(&mut self, b: [f64; 4]) {
        if self.size.0 > 0 && self.size.1 > 0 {
            self.cam = crate::draw::fit(b, self.size, 0.04);
        }
    }

    /// a drag of the view: the drawing follows the pointer
    pub fn pan(&mut self, dx: f64, dy: f64) {
        self.cam.pan(dx, dy);
    }

    /// the wheel at a point of the view (px): a notch zooms by 2^(1/4), the point under the pointer stays
    pub fn wheel(&mut self, x: f64, y: f64, units: i32) {
        let f = pow2(units as f64 / 480.0);
        self.cam.zoom_at([x, y], f, self.size);
        self.cam.scale = self.cam.scale.clamp(0.005, 20.0);
    }

    pub fn to_drawing(&self, q: P) -> P {
        self.cam.to_drawing(q, self.size)
    }

    pub fn to_screen(&self, p: P) -> P {
        self.cam.to_screen(p, self.size)
    }

    /// the overlay and the furniture of this frame into the scene
    fn prepare_scene(&self, s: &mut Drawing) {
        let (cam, size) = (self.cam, self.size);
        if self.placed.get() != Some((cam, size, self.grid, self.labels)) {
            let _ = s.furniture(&cam, size, "");
            let _ = s.grid_for(&cam, self.grid, self.labels);
            self.placed.set(Some((cam, size, self.grid, self.labels)));
        }
        let m = &self.marks;
        let ov = s.s.overlay();
        ov.clear();
        if let Some((c, r)) = m.ring {
            ov.circle(c, r, Space::Drawing, &style(0xFFEB_1E1E, 3.0));
        }
        if m.draft.len() >= 2 {
            let mut st = style(0xFF1E_64FF, 2.0);
            st = st.dashed(&[8.0, 5.0], Unit::Px, 0.0);
            ov.polyline(&m.draft, m.draft_closed, Space::Drawing, &st);
        }
        for p in &m.draft {
            ov.circle(*p, 3.0, Space::Px, &style(0xFF1E_64FF, 1.5));
        }
        if m.measure.len() >= 2 {
            ov.polyline(&m.measure, false, Space::Drawing, &style(0xFFE0_6010, 2.0));
        }
        for p in &m.measure {
            ov.circle(*p, 4.0, Space::Px, &style(0xFFE0_6010, 2.0));
        }
        for (p, g) in &m.grips {
            ov.grip(*p, Space::Drawing, *g);
        }
        if let Some((a, b)) = m.boxed {
            ov.selection_box(a, b, Space::Px);
        }
        match m.snap {
            Some((Some(k), p)) => ov.marker(k, p, Space::Drawing),
            Some((None, p)) => {
                let q = cam.to_screen(p, size);
                let st = style(0xFF20_A040, 1.5);
                ov.line([q[0] - 6.0, q[1]], [q[0] + 6.0, q[1]], Space::Px, &st);
                ov.line([q[0], q[1] - 6.0], [q[0], q[1] + 6.0], Space::Px, &st);
            }
            None => {}
        }
    }
}

/// 2^x for the zoom (no libm)
fn pow2(x: f64) -> f64 {
    let k = if x < 0.0 { (x - 1.0) as i64 } else { x as i64 };
    let r = (x - k as f64) * core::f64::consts::LN_2;
    let (mut term, mut sum) = (1.0, 1.0);
    for n in 1..20 {
        term *= r / n as f64;
        sum += term;
    }
    sum * f64::from_bits(((k + 1023).clamp(1, 2046) as u64) << 52)
}

/// a colour as a clear value (sRGB codes)
fn clear_of(c: u32) -> [f32; 4] {
    let k = |s: u32| ((c >> s) & 255) as f32 / 255.0;
    [k(16), k(8), k(0), 1.0]
}

impl GpuContent for View {
    fn attach(&mut self, dev: &Device) -> gpu::Result<()> {
        let r = Renderer::new(dev, &RendererDesc::new(GPU_VIEW_FORMAT))?;
        self.d.get_mut().s.attach(&r)?;
        self.r = Some(r);
        self.dev = Some(dev.clone());
        Ok(())
    }

    fn detach(&mut self) {
        self.d.get_mut().s.detach();
        self.r = None;
        self.dev = None;
    }

    fn draw<'a>(&'a mut self, e: &mut CommandEncoder<'a>, target: ColorAttachment<'a>, size: (u32, u32)) -> gpu::Result<()> {
        {
            self.size = size;
            let cam = self.cam;
            let mut d = self.d.borrow_mut();
            self.prepare_scene(&mut d);
            let Some(r) = self.r.as_mut() else { return Err(GpuError::Invalid("View: not attached")) };
            d.s.set_camera(&cam)?;
            d.s.prepare(r, size)?;
        }
        let me: &'a mut View = self;
        let (Some(r), d) = (me.r.as_ref(), me.d.get_mut()) else { return Err(GpuError::Invalid("View: not attached")) };
        let s: &'a Scene = &d.s;
        r.record(e, s, ColorAttachment { load: Load::Clear, clear: clear_of(OUTSIDE), ..target })
    }

    fn submitted(&mut self, id: SubmitId) {
        self.d.get_mut().s.submitted(id);
    }

    /// without a device: the same scene through the CPU path
    fn paint(&self, g: &mut Gfx, r: [i32; 4]) {
        g.dc.set_color(OUTSIDE);
        g.dc.fill(g.sf, r[0], r[1], r[2], r[3]);
        let Ok(mut d) = self.d.try_borrow_mut() else { return };
        if d.s.set_camera(&self.cam).is_err() {
            return;
        }
        self.prepare_scene(&mut d);
        d.s.draw_cpu(g.dc, g.sf, r);
        self.paints.set(self.paints.get() + 1);
    }

    fn paints(&self) -> bool {
        true
    }
}
